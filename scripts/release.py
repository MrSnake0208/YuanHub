"""Freeze main, test locally and prebuild releases, then explicitly publish components."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import PurePosixPath
import re
import subprocess
import time
import uuid
from urllib.parse import urlsplit
from urllib.request import Request, build_opener

from scripts.changelog import CHANGELOG, plan_archive
from scripts.release_gate import (
    NoRedirect,
    REPO,
    ROOT,
    command,
    deployed,
    frontend_site_revision,
    release_metadata_token,
    verify,
    version,
)

STATE = ROOT / '.dev/release/candidate.json'
TRACE = uuid.uuid4().hex if os.getenv('YUANHUB_RELEASE_TIMING') == '1' else None


def timing_event(stage, event, **fields):
    if not TRACE:
        return
    try:
        path = STATE.with_name('timing.jsonl')
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('a', encoding='utf-8') as log:
            log.write(json.dumps(dict(trace=TRACE, at=time.time(), stage=stage, event=event, **fields)) + '\n')
    except OSError:
        pass  # Optional telemetry must never change release or recovery behavior.


@contextmanager
def timed(stage, **fields):
    if not TRACE:
        yield fields
        return
    start = time.monotonic()
    timing_event(stage, 'start', **fields)
    outcome = 'error'
    try:
        yield fields
        outcome = 'ok'
    except KeyboardInterrupt:
        outcome = 'interrupted'
        raise
    finally:
        timing_event(stage, outcome, seconds=round(time.monotonic() - start, 3), **fields)


def write_state(state):
    STATE.parent.mkdir(parents=True, exist_ok=True)
    temporary = STATE.with_suffix('.tmp')
    temporary.write_text(json.dumps(state, indent=2) + '\n')
    os.replace(temporary, STATE)


def plan(frontend, backend, sha):
    rows = []
    for component, value in [('backend', backend), ('frontend', frontend)]:
        if value is None:
            continue
        if value == 'auto':
            # Offline legacy preview only; prepare resolves auto from the deployed version.
            if component != 'frontend':
                raise ValueError('offline backend preview requires an explicit version')
            value = (ROOT / 'frontend/VERSION').read_text().strip()
        value = version(value)
        rows.append(dict(component=component, version=value, tag=f'{component}/v{value}', commit=sha,
                         workflow=f'{component}-release.yml',
                         artifact='frontend/dist' if component == 'frontend' else 'yuanhub-rust.tar.gz'))
    if not rows:
        raise ValueError('select a component or use --prepare for automatic change detection')
    return rows


def require_main():
    if command('git', 'branch', '--show-current') != 'main':
        raise ValueError('prepare/publish only from the main branch')
    if command('git', 'status', '--porcelain'):
        raise ValueError('worktree is dirty; commit and push explicitly before preparing')
    origin = command('git', 'remote', 'get-url', 'origin')
    if origin not in (f'https://github.com/{REPO}.git', f'https://github.com/{REPO}', f'git@github.com:{REPO}.git'):
        raise ValueError('origin must be the YuanHub Monorepo')
    command('git', 'fetch', 'origin', 'main')
    sha = command('git', 'rev-parse', 'HEAD')
    if sha != command('git', 'rev-parse', 'origin/main'):
        raise ValueError('local HEAD differs from remote main; no automatic merge/reset')
    return sha


def variables():
    return {v['name']: v['value'] for v in json.loads(command(
        'gh', 'variable', 'list', '--repo', REPO, '--json', 'name,value'))}


def next_patch(value):
    major, minor, patch = value.split('-', 1)[0].split('.')
    return f'{major}.{minor}.{int(patch) + 1}'


def client_version_share(title, counts):
    total = sum(counts.values())
    print(title)
    if not total:
        print('  no requests recorded')
        return
    for release_version, count in sorted(counts.items(), key=lambda item: (-item[1], item[0])):
        print(f'  {release_version}: {count} ({100 * count / total:.1f}%)')


def print_client_versions(config):
    """Best-effort frontend client version shares for status.

    Reads the backend /version/clients statistics endpoint with the same release
    metadata credential the /version baseline check uses.
    """
    base = config.get('YUANHUB_BACKEND_URL', '').rstrip('/')
    token = release_metadata_token()
    if not base.startswith('https://') or not token:
        print('Client versions: unavailable (YUANHUB_BACKEND_URL or release metadata token missing)')
        return
    url = base + '/version/clients?release-check=' + uuid.uuid4().hex
    try:
        request = Request(url, headers={'X-Release-Metadata': token})
        with build_opener(NoRedirect).open(request, timeout=15) as response:
            days = json.load(response).get('data') or []
        daily = {day['date']: {v: int(c) for v, c in day['versions'].items()}
                for day in days if day.get('date') and isinstance(day.get('versions'), dict)}
    except (ValueError, KeyError, TypeError, OSError) as error:
        print(f'Client versions: unavailable ({error})')
        return
    if not daily:
        print('Client versions: no data recorded yet')
        return
    latest = max(daily)
    client_version_share(f'Client versions, last 1 day ({latest}):', daily[latest])
    week = {}
    for counts in daily.values():
        for release_version, count in counts.items():
            week[release_version] = week.get(release_version, 0) + count
    client_version_share('Client versions, last 7 days:', week)


def check_baseline_ancestor(commit, sha):
    try:
        command('git', 'cat-file', '-e', commit)
    except subprocess.CalledProcessError as error:
        if error.returncode != 1:
            raise
        mapping = json.loads((ROOT / 'scripts/release-baseline-map.json').read_text())
        commit = mapping.get(commit, commit)
    command('git', 'cat-file', '-e', commit + '^{commit}')
    command('git', 'merge-base', '--is-ancestor', commit, sha)
    return commit


def release_infrastructure_changed(base, sha):
    return bool(command(
        'git', 'diff', '--name-only', '--no-renames', base, sha, '--',
        '.github/workflows/', 'release.sh', 'scripts/release*', 'scripts/changelog.py',
        'scripts/deploy/', 'scripts/testing/', 'backend/deploy/', 'backend-rs/deploy/', 'tools/release-card/',
        'frontend/scripts/check-ocr-cdn.mjs',
    ))


def changed(component, baseline, sha):
    base = check_baseline_ancestor(baseline['commit'], sha)
    paths = command('git', 'diff', '--name-only', '--no-renames', '-z', base, sha, '--').split('\0')
    selected = []
    for path in paths:
        if not path:
            continue
        if path.startswith('backend/'):
            if deployable(path) and (component == 'backend' or path == 'backend/src/main/resources/star/wear-restrictions.json'):
                selected.append(path)
        elif path.startswith('backend-rs/'):
            if component == 'backend':
                selected.append(path)
        elif path.startswith('frontend/scripts/portraits/'):
            # Only these inputs go into the Rust package.
            if component == 'backend' and (path.startswith('frontend/scripts/portraits/references/') or path in {
                    'frontend/scripts/portraits/normalize.py', 'frontend/scripts/portraits/config.json',
                    'frontend/scripts/portraits/requirements.txt'}):
                selected.append(path)
        elif path.startswith('tools/release-card/') or path in {
            'CHANGELOG.md', 'scripts/changelog.py', 'scripts/testing/test_changelog.py',
            '.github/workflows/frontend-release.yml',
        }:
            if component == 'frontend':
                selected.append(path)
        elif path.startswith(component + '/') or not path.startswith(('frontend/', 'docs/')):
            selected.append(path)
    return selected


def dispatch(workflow, inputs, title):
    with timed('dispatch') as fields:
        run_id = dispatch_run(workflow, inputs, title)
        if type(run_id) is int:
            fields['run_id'] = run_id
        return run_id


def dispatch_run(workflow, inputs, title):
    response = command('gh', 'workflow', 'run', workflow, '--repo', REPO, '--ref', 'main',
                       *[arg for key, value in inputs.items() for arg in ('-f', f'{key}={value}')])
    run_id = response.removeprefix(f'https://github.com/{REPO}/actions/runs/')
    if run_id != response and run_id.isdecimal():
        return int(run_id)
    # A unique request id avoids selecting somebody else's run for the same SHA.
    for _ in range(30):
        runs = json.loads(command('gh', 'run', 'list', '--repo', REPO, '--workflow', workflow,
                                  '--event', 'workflow_dispatch', '--limit', '100',
                                  '--json', 'databaseId,displayTitle'))
        matches = [r for r in runs if r['displayTitle'] == title]
        if len(matches) == 1:
            return matches[0]['databaseId']
        time.sleep(2)
    raise ValueError('dispatch accepted but run not located; inspect Actions before retrying')


def deployable(path):
    # Rust embeds these resources at compile time. The remaining Kotlin tree is offline only.
    if path.startswith('backend/'):
        return path.startswith('backend/src/main/resources/')
    # Exclude known tooling only. Public frontend docs, Rust inputs and
    # unknown shared files still participate in automatic selection.
    if path.startswith(('.github/', 'android/', 'scripts/agent-test/', 'scripts/testing/',
                        'scripts/deploy/', 'scripts/legacy-release/', 'tools/web-test/',
                        'tools/yuanhub-feedback-mcp/', 'backend-rs/deploy/', 'frontend/.github/',
                        'frontend/test/', 'frontend/behavior/', 'frontend/test-support/',
                        'frontend/docs/standards/', 'frontend/design-references/')):
        return False
    return path not in {
        'AGENTS.md', 'backend-rs/AGENTS.md', 'backend-rs/README.md', 'frontend/AGENTS.md',
        'README.md', 'frontend/README.md',
        '.gitignore', '.gitattributes', 'dev.sh', 'release.sh', 'scripts/test.sh',
        'scripts/check_local_services.py', 'scripts/dev_preview.py', 'scripts/worktree_env.py',
        'scripts/release.py', 'scripts/release_gate.py', 'scripts/release-baseline-map.json',
        'frontend/vitest.config.js',
    }


def local_test_commands(component):
    # Rust checks are bound to the same Linux build as the delivered binary.
    return [('frontend', ['npm', 'run', 'test:static'])] if component == 'frontend' else []


def run_local_tests(state):
    started = time.time()
    folder = ROOT / '.dev/release/logs' / state['sha']
    folder.mkdir(parents=True, exist_ok=True)
    components = [row['component'] for row in state['rows']]

    def run_component(component):
        results = []
        commands = local_test_commands(component)
        for index, (cwd, args) in enumerate(commands, 1):
            log = folder / f'{component}-{index}.log'
            result = dict(component=component, cwd=cwd, command=args, log=str(log), started_at=time.time())
            print(f'Local: {cwd}: {" ".join(args)} -> {log}', flush=True)
            env = os.environ.copy()
            with log.open('w') as output:
                try:
                    result['returncode'] = subprocess.run(args, cwd=ROOT / cwd, env=env,
                                                          stdout=output, stderr=subprocess.STDOUT).returncode
                except OSError as error:
                    result['returncode'] = None
                    output.write(str(error) + '\n')
            result['finished_at'] = time.time()
            results.append(result)
        return results

    with ThreadPoolExecutor(max_workers=2) as pool:
        results = [result for group in pool.map(run_component, components) for result in group]
    return dict(sha=state['sha'], components=components, stress=state['stress'], commands=results,
                started_at=started, finished_at=time.time(), success=all(r['returncode'] == 0 for r in results))


def run_status(run_id):
    with timed('view', run_id=run_id if type(run_id) is int else None) as fields:
        result = dict(run_id=run_id, **json.loads(command('gh', 'run', 'view', str(run_id), '--repo', REPO,
                                                        '--json', 'status,conclusion,headSha,url,attempt')))
        if type(result.get('attempt')) is int:
            fields['attempt'] = result['attempt']
        return result


def watch_run(run_id):
    with timed('watch', run_id=run_id if type(run_id) is int else None):
        command('gh', 'run', 'watch', str(run_id), '--repo', REPO, '--exit-status')


def wait_run(run_id):
    try:
        watch_run(run_id)
    except subprocess.CalledProcessError:
        pass  # Read the terminal status even when watch reports a failed job.
    return run_status(run_id)


def require_deploy_enabled(config):
    if config.get('YUANHUB_MONOREPO_DEPLOY_ENABLED') != 'true':
        raise ValueError('deployment channel is disabled; enable only after a separate approved cutover')


def require_rust(config):
    if config.get('YUANHUB_RUST_DEPLOY_ENABLED') != 'true':
        raise ValueError('YUANHUB_RUST_DEPLOY_ENABLED 未开启')


def transfer_modes(config, components):
    modes = {c: config.get(f'YUANHUB_{c.upper()}_TRANSFER_MODE') or 'pull'
             for c in components}
    if any(mode not in ('push', 'pull') for mode in modes.values()):
        raise ValueError('transfer mode must be push or pull')
    return modes


def refresh_preparation(state):
    for row in state['rows']:
        component = row['component']
        key = component + '_prepare_run'
        previous = state.get(key) or {}
        if not previous.get('run_id'):
            raise ValueError(f'missing {component} prebuild; rerun ./release.sh --prepare')
        current = run_status(previous['run_id'])
        if previous.get('attempt') and current.get('attempt') != previous['attempt']:
            raise ValueError(f'{component} prebuild attempt changed; rerun ./release.sh --prepare')
        state[key] = current


def validate_preparation(state):
    local = state.get('local_tests') or {}
    components = {row['component'] for row in state['rows']}
    results = local.get('commands', [])
    recorded = {(r['component'], r['cwd'], tuple(r['command'])) for r in results}
    required = {(c, cwd, tuple(args)) for c in components
                for cwd, args in local_test_commands(c)}
    if (local.get('sha') != state['sha'] or local.get('success') is not True or
            local.get('stress') != state['stress'] or not components.issubset(local.get('components', [])) or
            not required.issubset(recorded) or any(r.get('returncode') != 0 for r in results)):
        raise ValueError('local tests are missing, failed or mismatched; rerun ./release.sh --prepare')
    for component in components:
        result = state.get(component + '_prepare_run') or {}
        pull = state.get('transfer_modes', {}).get(component) == 'pull'
        if (not result.get('run_id') or result.get('headSha') != state['sha'] or
                result.get('status') != 'completed' or result.get('conclusion') != 'success' or
                ((pull or component == 'backend') and not result.get('attempt'))):
            raise ValueError(f'{component} prebuild is missing or unsuccessful; rerun ./release.sh --prepare')


def commit_changelog(block, contents):
    CHANGELOG.write_bytes(contents.encode('utf-8'))
    command('git', 'add', 'CHANGELOG.md')
    command('git', 'commit', '-m', f'docs(changelog): 归档 frontend v{block.version}')
    sha = command('git', 'rev-parse', 'HEAD')
    try:
        command('git', 'push', 'origin', f'{sha}:refs/heads/main')
        command('git', 'fetch', 'origin', 'main')
        if sha != command('git', 'rev-parse', 'origin/main'):
            raise ValueError('origin/main 未指向归档提交')
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        raise ValueError(
            f'无法确认归档提交 {sha} 已到达 origin/main，本次未冻结候选：{error}\n'
            '保留本地归档提交。先运行 git fetch origin main 确认远端状态；'
            '若只是本地领先，由发布者重试 git push origin main；若已分叉，先将归档提交整合到最新 main 再推送。'
            f'待本地与 origin/main 一致后，重新 prepare 并选择同一前端版本 {block.version}。'
        ) from error
    print(f'changelog: 已归档 {block.total()} 条到 [{block.version}]@{sha[:7]}', flush=True)
    return sha


def prepare(args):
    sha = require_main()
    config = variables()
    if args.backend is not None:
        require_rust(config)
    with ThreadPoolExecutor(max_workers=2) as pool:
        requests = {c: pool.submit(deployed, config, c) for c in ('frontend', 'backend')}
        baselines = {c: request.result() for c, request in requests.items()}
    selected = {}
    changes = {}
    explicit = args.frontend is not None or args.backend is not None
    for component in ('frontend', 'backend'):
        changes[component] = changed(component, baselines[component], sha)
        if component == 'backend' and config.get('YUANHUB_RUST_DEPLOY_ENABLED') != 'true':
            continue
        value = getattr(args, component)
        if (not explicit and any(map(deployable, changes[component]))) or value is not None:
            selected[component] = next_patch(baselines[component]['version']) if value in (None, 'auto') else version(value)
            if selected[component] == baselines[component]['version']:
                raise ValueError('choose a new version; deployed versions are immutable')
    if not selected:
        raise ValueError('no deployable changes since the current production versions')
    flag = getattr(args, 'data_compatible', None)
    fp = getattr(args, 'fingerprint', '') or ''
    if 'backend' in selected:
        if args.stress:
            raise ValueError('--stress only applied to the retired Kotlin release channel')
        if flag not in ('true', 'false') and not (args.dry_run and flag is None):
            raise ValueError('Rust requires explicit --data-compatible true or false')
        if fp and not re.fullmatch('sha256:[0-9a-f]{64}', fp):
            raise ValueError('expected an approved sha256 fingerprint')
    elif flag or fp:
        raise ValueError('backend options require a Rust candidate')
    modes = transfer_modes(config, selected)
    if not args.dry_run:
        require_deploy_enabled(config)
        if 'frontend' in selected:
            root = PurePosixPath(config.get('YUANHUB_FRONTEND_DEPLOY_DIR', ''))
            if not root.is_absolute() or not root.name or '..' in root.parts:
                raise ValueError('YUANHUB_FRONTEND_DEPLOY_DIR must be an absolute non-root directory')
            api = urlsplit(config.get('YUANHUB_FRONTEND_API_BASE', ''))
            if api.scheme != 'https' or not api.hostname or api.username is not None or api.query or api.fragment:
                raise ValueError('invalid YUANHUB_FRONTEND_API_BASE')
    site_revision = frontend_site_revision(
        config.get('YUANHUB_SITE_CONFIG'), config.get('YUANHUB_FRONTEND_URL'), config.get('YUANHUB_FRONTEND_API_BASE')
    ) if 'frontend' in selected else ''
    frontend_version = selected.get('frontend')
    changelog_state = dict(announce=False, archived=False, version=frontend_version, entries=0)
    archived_contents = None
    if frontend_version is not None:
        if args.no_changelog:
            print('changelog: 按 --no-changelog 跳过归档与整条公告链路', flush=True)
        else:
            block, archived_contents = plan_archive(frontend_version, path=CHANGELOG)
            changelog_state.update(announce=True, entries=block.total())
            if archived_contents is None:
                print(f'changelog: [{frontend_version}] 已有条目，跳过归档', flush=True)
            elif args.dry_run:
                print(f'changelog: --dry-run [{frontend_version}] 归档后共 {block.total()} 条', flush=True)
    rows = plan(frontend_version, selected.get('backend'), sha)
    for row in rows:
        ensure_tag(row, new_commit=archived_contents is not None)
    if archived_contents is not None and not args.dry_run:
        sha = commit_changelog(block, archived_contents)
        changelog_state['archived'] = True
        rows = plan(frontend_version, selected.get('backend'), sha)
    state = dict(sha=sha, rows=rows, baselines=baselines, changes=changes, changelog=changelog_state, transfer_modes=modes,
                 frontend_api_base=config.get('YUANHUB_FRONTEND_API_BASE', ''), stress=args.stress,
                 request=uuid.uuid4().hex)
    if 'backend' in selected:
        state.update(data_compatible=flag, fingerprint=fp)
    if site_revision:
        state['frontend_site_revision'] = site_revision
    print(json.dumps(state, indent=2, ensure_ascii=False), flush=True)
    if args.dry_run:
        return
    timing_event('candidate', 'freeze', request=state['request'], sha=sha)
    write_state(state)
    inputs = dict(commit=sha, frontend_version=selected.get('frontend', ''),
                  backend_version=selected.get('backend', ''), stress=str(args.stress).lower(), request=state['request'], baselines=json.dumps(baselines))
    if 'backend' in selected:
        inputs.update(data_compatible=flag, fingerprint=fp)
    failures = []
    def queue_prebuild(component):
        row = next(r for r in rows if r['component'] == component)
        request = state['request']
        params = dict(tag=row['tag'], phase='prepare', commit=sha, request=request,
                      check_run=str(state['run_id']), confirmation=f'deploy {row["tag"]}@{sha}')
        params['transfer_mode'] = modes[component]
        if component == 'backend':
            backend_inputs(params, state)
        run_id = dispatch(row['workflow'], params, f'Deploy {row["tag"]} [{request}]')
        key = component + '_prepare_run'
        state[key] = dict(run_id=run_id, status='queued', conclusion=None)
        write_state(state)
        pending[key] = pool.submit(wait_run, run_id)

    with ThreadPoolExecutor(max_workers=3) as pool:
        pending = {'local_tests': pool.submit(run_local_tests, state)}
        try:
            state['run_id'] = dispatch('release-check.yml', inputs, f'Check {sha} [{state["request"]}]')
            write_state(state)
            check = pool.submit(wait_run, state['run_id'])
            pending['check_run'] = check
            if 'frontend' in selected:
                queue_prebuild('frontend')
            if 'backend' in selected:
                # Installation requires the successful check and its exact archive.
                result = check.result()
                if (result['status'] == 'completed' and result['conclusion'] == 'success'
                        and result['headSha'] == sha):
                    state['check_run'] = result
                    queue_prebuild('backend')
        except (ValueError, OSError, subprocess.CalledProcessError) as error:
            failures.append(f'dispatch: {error}; Actions: https://github.com/{REPO}/actions')
        for name, future in pending.items():
            try:
                state[name] = future.result()
                if name == 'local_tests':
                    failures.extend(f'local: {r["cwd"]}: {" ".join(r["command"])} -> {r["log"]}'
                                    for r in state[name]['commands'] if r['returncode'] != 0)
                elif (state[name]['status'] != 'completed' or state[name]['conclusion'] != 'success' or
                      state[name]['headSha'] != sha):
                    failures.append(f'{name}: {state[name]}')
            except (ValueError, OSError, subprocess.CalledProcessError) as error:
                run_id = state.get('run_id') if name == 'check_run' else (state.get(name) or {}).get('run_id')
                failures.append(f'{name}: {error}; https://github.com/{REPO}/actions/runs/{run_id}'
                                if run_id else f'{name}: {error}; logs: {ROOT / ".dev/release/logs" / sha}')
            write_state(state)
    if not failures:
        try:
            candidate_evidence(state, config)
        except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
            failures.append(f'candidate evidence: {error}; https://github.com/{REPO}/actions/runs/{state["run_id"]}')
    if command('git', 'rev-parse', 'HEAD') != sha or command('git', 'status', '--porcelain'):
        failures.append('HEAD or worktree changed during prepare; rerun ./release.sh --prepare')
    if failures:
        if 'local_tests' in state:
            state['local_tests']['success'] = False
        write_state(state)
        raise ValueError('Prepare failed:\n' + '\n'.join(failures))
    validate_preparation(state)
    print(f'ready: {sha}\nLogs: {ROOT / ".dev/release/logs" / sha}\n'
          f'Check: https://github.com/{REPO}/actions/runs/{state["run_id"]}\nNext: ./release.sh --publish')


def ensure_tag(row, create=False, *, new_commit=False):
    tag = row['tag']
    refs = command('git', 'ls-remote', '--tags', 'origin', 'refs/tags/' + tag, 'refs/tags/' + tag + '^{}').splitlines()
    if refs:
        resolved = {line.split()[1]: line.split()[0] for line in refs}
        target = resolved.get('refs/tags/' + tag + '^{}', resolved.get('refs/tags/' + tag))
        if new_commit or target != row['commit']:
            raise ValueError(tag + ' exists; never move an immutable tag')
        return
    local = command('git', 'tag', '--list', tag)
    if local and (new_commit or command('git', 'rev-parse', tag + '^{commit}') != row['commit']):
        raise ValueError('conflicting local tag: ' + tag)
    if create:
        if not local:
            command('git', 'tag', '-a', tag, row['commit'], '-m', f'{tag} verified release')
        command('git', 'push', 'origin', 'refs/tags/' + tag)


def candidate_evidence(state, config, manifest_cache=None):
    modes = transfer_modes(config, (row['component'] for row in state['rows']))
    if 'backend' in modes:
        require_rust(config)
    if modes != state.get('transfer_modes', dict.fromkeys(modes, 'push')):
        raise ValueError('transfer mode changed; rerun ./release.sh --prepare')
    manifest = verify(state['run_id'], state['sha'], api_base=config.get('YUANHUB_FRONTEND_API_BASE', ''),
                      manifest_cache=manifest_cache)
    if ('backend' in modes or 'pull' in modes.values()) and manifest['attempt'] != (state.get('check_run') or {}).get('attempt'):
        raise ValueError('release check attempt changed; rerun ./release.sh --prepare')
    expected = {c: next((r['version'] for r in state['rows'] if r['component'] == c), '') for c in ('frontend', 'backend')}
    if expected['frontend']:
        site_revision = frontend_site_revision(
            config.get('YUANHUB_SITE_CONFIG'), config.get('YUANHUB_FRONTEND_URL'), config.get('YUANHUB_FRONTEND_API_BASE'))
        if site_revision != state.get('frontend_site_revision', '') or site_revision != manifest.get('frontend_site_revision', ''):
            raise ValueError('frontend site settings changed; rerun ./release.sh --prepare')
    if state['rows'] != plan(expected['frontend'] or None, expected['backend'] or None, state['sha']):
        raise ValueError('local candidate tags/commits/workflows differ from the frozen plan')
    if expected['backend'] and (state.get('data_compatible') != str(manifest['rust']['dataCompatible']).lower()
                                or state.get('fingerprint', '') != manifest.get('fingerprint', '')):
        raise ValueError('data compatibility or approved fingerprint changed')
    if (manifest['versions'] != expected or manifest.get('stress') != state['stress'] or
            manifest.get('baselines') != state['baselines']):
        raise ValueError('local candidate differs from validated versions/risk checks; prepare again')
    return manifest


def backend_inputs(inputs, state):
    flag, fp = state['data_compatible'], state.get('fingerprint', '')
    verb = 'offline' if flag == 'false' and inputs['phase'] == 'release' else 'deploy'
    inputs.update(check_run=f"{state['run_id']}-{state['check_run']['attempt']}", data_compatible=flag, fingerprint=fp,
                  confirmation=f"{verb} {inputs['tag']}@{state['sha']} {flag}" + (f' {fp}' if fp else ''))


def publish(args, state):
    validate_preparation(state)
    manifest_cache = {}
    with ThreadPoolExecutor(max_workers=2) as pool:
        settings = pool.submit(variables)
        refreshed = pool.submit(refresh_preparation, state)
        require_main()
        refreshed.result()
        validate_preparation(state)
        config = settings.result()
        candidate_evidence(state, config, manifest_cache)
        require_deploy_enabled(config)
        # Read-only preflight. Creation below still rechecks each immutable tag.
        command('git', 'merge-base', '--is-ancestor', state['sha'], 'origin/main')
        list(pool.map(ensure_tag, state['rows']))
    print(json.dumps(state, indent=2, ensure_ascii=False), flush=True)
    if args.dry_run:
        return
    if (state.get('data_compatible') == 'false') != getattr(args, 'confirm_incompatible', False):
        raise ValueError('only an incompatible release requires separate --confirm-incompatible approval')
    if not args.yes and input(f'Publish frozen {state["sha"]} to production? Type publish: ') != 'publish':
        raise ValueError('publication cancelled')
    for row in state['rows']:  # backend first; watch includes readiness and public health checks.
        current = deployed(config, row['component'])
        expected = dict(version=row['version'], commit=state['sha'])
        if current == expected:
            if row['component'] == 'backend' and state.get('fingerprint'):
                live = deployed(config, 'backend', fingerprint=True)
                if live['fingerprint'] != state['fingerprint']:
                    raise ValueError('version active with unexpected configuration; inspect --backend-status')
            print(row['tag'] + ' already deployed; skipping')
            if row['component'] == 'frontend':
                print('线上版本已切换，跳过发布不会补清缓存或补发公告。若清缓存失败，核对健康检查和 JobId 后，'
                      '由所有者从 main 手动运行 frontend-purge.yml，另行核对 GitHub Release 与公告。')
            continue
        if current != state['baselines'][row['component']]:
            raise ValueError('production changed since prepare; freeze a new candidate')
        candidate_evidence(state, config, manifest_cache)
        ensure_tag(row, create=True)
        key = row['component'] + '_deploy_run'
        if key not in state:
            request = uuid.uuid4().hex
            inputs = dict(tag=row['tag'], phase='release', commit=state['sha'], request=request,
                          check_run=str(state['run_id']), confirmation=f'deploy {row["tag"]}@{state["sha"]}')
            inputs['transfer_mode'] = state.get('transfer_modes', {}).get(row['component'], 'push')
            if row['component'] == 'backend':
                backend_inputs(inputs, state)
            if inputs['transfer_mode'] == 'pull' and row['component'] == 'frontend':
                prepared = state['frontend_prepare_run']
                inputs['prepared_run'] = f"{prepared['run_id']}-{prepared['attempt']}"
            if row['component'] == 'frontend':
                changelog = state.get('changelog', {})
                inputs['announce'] = str(changelog.get('announce', changelog.get('required', True))).lower()
            state[key] = dispatch(row['workflow'], inputs, f'Deploy {row["tag"]} [{request}]')
            write_state(state)
        try:
            watch_run(state[key])
        except subprocess.CalledProcessError:
            failed = state[key] if row['component'] == 'backend' else state.pop(key)
            write_state(state)
            hint = (' 若已切换但清缓存失败，重跑 publish 会跳过。核对 JobId 后用 frontend-purge.yml 补清。'
                    if row['component'] == 'frontend' else ' 查看 --backend-status，核对回退结果，不重复发布。')
            raise ValueError(f'Deploy failed: https://github.com/{REPO}/actions/runs/{failed}; inspect failure before retry/rollback{hint}')
        if deployed(config, row['component']) != expected:
            raise ValueError(row['component'] + ' production metadata mismatch after deployment')
        print(row['tag'] + ' healthy')


def backend_operation(args):
    config = variables()
    require_rust(config)
    if config.get('YUANHUB_MONOREPO_DEPLOY_ENABLED') != 'true':
        raise ValueError('deployment channel is disabled')
    phase = 'status' if args.backend_status else 'rollback' if args.backend_rollback else 'config'
    request = uuid.uuid4().hex
    inputs = dict(phase=phase, tag='', request=request, confirmation='status',
                  transfer_mode=transfer_modes(config, ['backend'])['backend'])
    if phase != 'status':
        live = deployed(config, 'backend', fingerprint=True)
        tag, sha = 'backend/v' + live['version'], live['commit']
        inputs.update(tag=tag, commit=sha)
        if phase == 'config' and args.backend_config != 'apply':
            from scripts.deploy.backend_entry import arguments, unique
            changes = json.loads(args.backend_config, object_pairs_hook=unique)
            arguments(dict(command='config', changes=changes))
            inputs.update(changes=json.dumps(changes), confirmation=f'preview {tag}@{sha}')
        else:
            fp = live['fingerprint'] if phase == 'rollback' else args.fingerprint
            if not re.fullmatch('sha256:[0-9a-f]{64}', fp or '') or not args.yes:
                raise ValueError('approval requires --yes and config apply requires --fingerprint')
            inputs.update(fingerprint=fp, confirmation=f'{phase} {tag}@{sha} {fp}')
    run = dispatch('backend-release.yml', inputs, f"Deploy {inputs['tag']} [{request}]")
    result = wait_run(run)
    print(result['url'])
    for line in command('gh', 'run', 'view', str(run), '--repo', REPO, '--log').splitlines():
        if 'Backend result ' in line:
            print(line.partition('Backend result ')[2])
    if result['conclusion'] != 'success':
        raise ValueError('backend operation failed; inspect --backend-status before further action')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--prepare', action='store_true')
    mode.add_argument('--publish', action='store_true')
    mode.add_argument('--status', action='store_true')
    mode.add_argument('--backend-status', action='store_true')
    mode.add_argument('--backend-rollback', action='store_true')
    mode.add_argument('--backend-config', metavar='JSON_OR_apply')
    parser.add_argument('--data-compatible', choices=('true', 'false'))
    parser.add_argument('--fingerprint')
    parser.add_argument('--confirm-incompatible', action='store_true')
    parser.add_argument('--frontend', nargs='?', const='auto')
    parser.add_argument('--backend', nargs='?', const='auto')
    parser.add_argument('--stress', action='store_true', help=argparse.SUPPRESS)
    parser.add_argument('--no-changelog', action='store_true',
                        help='Skip CHANGELOG archiving and all frontend announcement steps during prepare/publish')
    parser.add_argument('--dry-run', action='store_true')
    parser.add_argument('--yes', action='store_true', help='Explicit approval for production publication')
    args = parser.parse_args()
    if not args.dry_run and (args.prepare or args.publish or args.status):
        with timed('prepare' if args.prepare else 'publish' if args.publish else 'status'):
            return execute(args)
    return execute(args)


def execute(args):
    if (args.confirm_incompatible and not args.publish) or (args.data_compatible and not args.prepare) or (
            args.fingerprint and not (args.prepare or args.backend_config == 'apply')):
        raise ValueError('unexpected approval options for this command')
    if args.backend_status or args.backend_rollback or args.backend_config:
        if args.dry_run or args.frontend or args.backend or args.stress or args.no_changelog:
            raise ValueError('use a standalone backend operation')
        backend_operation(args)
    elif args.status or args.publish:
        if args.frontend or args.backend or args.stress or args.no_changelog:
            raise ValueError('status/publish use the frozen candidate; prepare again to change it')
        state = json.loads(STATE.read_text())
        if TRACE and isinstance(state, dict) and re.fullmatch('[0-9a-f]{32}', str(state.get('request'))):
            timing_event('candidate', 'resume', request=state['request'])
        if args.publish:
            publish(args, state)
        else:
            print('Local tests: ' + json.dumps(state.get('local_tests'), indent=2))
            print('Release check: ' + json.dumps(run_status(state['run_id']) if state.get('run_id') else None))
            refresh_preparation(state)
            if state.get('backend_prepare_run'):
                print('Backend prepare: ' + json.dumps(state['backend_prepare_run']))
            print('Frontend prepare: ' + json.dumps(state.get('frontend_prepare_run')))
            config = variables()
            if any(row['component'] == 'backend' for row in state.get('rows', [])):
                try:
                    print_client_versions(config)
                except (ValueError, OSError, subprocess.CalledProcessError) as error:
                    print(f'Client versions: unavailable ({error})')
            validate_preparation(state)
            evidence = candidate_evidence(state, config)
            if evidence['versions']['backend']:
                print('Rust ' + json.dumps(dict(evidence['rust'], fingerprint=evidence.get('fingerprint', ''))))
            print('This candidate passed; production publication still requires explicit approval.')
    elif args.dry_run and not args.prepare:
        print(json.dumps(plan(args.frontend, args.backend, command('git', 'rev-parse', 'HEAD')), indent=2))
    elif args.prepare:
        prepare(args)
    else:
        raise ValueError('choose --prepare, --status, --publish or --dry-run; no implicit publication')


if __name__ == '__main__':
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error))
