"""Freeze main, test locally and prebuild releases, then explicitly publish components."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
import subprocess
import time
import uuid
from urllib.request import Request, build_opener

from scripts.changelog import CHANGELOG, plan_archive
from scripts.release_gate import (
    NoRedirect,
    REPO,
    ROOT,
    command,
    deployed,
    release_metadata_token,
    verify,
    version,
)

STATE = ROOT / '.dev/release/candidate.json'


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
                         artifact='frontend/dist' if component == 'frontend' else 'backend/build/libs/*.jar'))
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
        'scripts/deploy/', 'scripts/testing/', 'backend/deploy/', 'tools/release-card/',
        'frontend/scripts/check-ocr-cdn.mjs',
    ))


def changed(component, baseline, sha):
    base = check_baseline_ancestor(baseline['commit'], sha)
    paths = command('git', 'diff', '--name-only', '--no-renames', '-z', base, sha, '--').split('\0')
    selected = []
    for path in paths:
        if not path:
            continue
        if path.startswith('tools/release-card/') or path in {
            'CHANGELOG.md', 'scripts/changelog.py', 'scripts/testing/test_changelog.py',
            '.github/workflows/frontend-release.yml',
        }:
            if component == 'frontend':
                selected.append(path)
        elif (path.startswith(component + '/') or not path.startswith(('frontend/', 'backend/', 'docs/')) or
              (component == 'frontend' and path == 'backend/src/main/resources/star/wear-restrictions.json') or
              (component == 'backend' and (
                  path.startswith('frontend/scripts/portraits/references/') or path in {
                      'frontend/scripts/portraits/normalize.py', 'frontend/scripts/portraits/config.json',
                      'frontend/scripts/portraits/requirements.txt',
                  }
              ))):
            selected.append(path)
    return selected


def dispatch(workflow, inputs, title):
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
    # frontend/docs includes public assets imported by the production bundle.
    return (not path.startswith(('frontend/test/', 'frontend/behavior/', 'frontend/test-support/',
                                 'backend/src/test/', 'scripts/testing/')) and
            path not in {'AGENTS.md', 'frontend/AGENTS.md', 'backend/AGENTS.md',
                         'README.md', 'frontend/README.md', 'backend/README.md'})


def critical_checks(paths):
    # Limit filtering to leaf services. Shared code, mixed modules and new paths
    # keep the entire criticalTest suite, including cross-module contracts.
    if paths and all(p.startswith(('backend/docs/', 'backend/src/main/resources/static/',
                                   'backend/scripts/beta/', 'frontend/scripts/portraits/')) for p in paths):
        return []
    for domain in ('help', 'ledger', 'redeem', 'stronghold', 'recruitment', 'calendar'):
        prefix = f'backend/src/main/kotlin/com/lhs/share/hub/service/{domain}/'
        if paths and all(p.startswith(prefix) for p in paths):
            checks = ['criticalTest', '--tests', f'com.lhs.share.hub.service.{domain}.*']
            if domain == 'recruitment':
                checks.extend(['--tests', '*OpenApiRecruitmentControllerContractTest'])
            if domain == 'calendar':
                checks.extend(['--tests', '*RedeemCodeServiceTest'])
            return checks
    return ['criticalTest']


def local_test_commands(component, stress, paths=None):
    if component == 'frontend':
        return [('frontend', ['npm', 'run', 'test:static'])]
    # No usable baseline (including an explicit rebuild) keeps the full checks.
    full = stress or not paths
    gradle = ['./gradlew', 'test', *critical_checks(None if full else paths), '--console=plain']
    if stress:
        gradle.append('stressTest')
    commands = [('backend', gradle)]
    if full or any('migration' in path.lower() for path in paths):
        commands.append(('backend', ['node', '--test',
                                     'scripts/migrations/20260907-level-catalog.test.js',
                                     'scripts/migrations/20261015-recruitment-duplicate-pools.test.js']))
    if full or any('beta' in path.lower() for path in paths):
        commands.append(('backend/scripts/beta', ['npm', 'test']))
    return commands


def run_local_tests(state):
    started = time.time()
    folder = ROOT / '.dev/release/logs' / state['sha']
    folder.mkdir(parents=True, exist_ok=True)
    components = [row['component'] for row in state['rows']]

    def run_component(component):
        results = []
        commands = local_test_commands(component, state['stress'], state.get('changes', {}).get(component))
        if commands[-1][0] == 'backend/scripts/beta' and not (ROOT / 'backend/scripts/beta/node_modules').is_dir():
            commands.insert(-1, ('backend/scripts/beta', ['npm', 'ci']))
        for index, (cwd, args) in enumerate(commands, 1):
            log = folder / f'{component}-{index}.log'
            result = dict(component=component, cwd=cwd, command=args, log=str(log), started_at=time.time())
            print(f'Local: {cwd}: {" ".join(args)} -> {log}', flush=True)
            env = os.environ.copy()
            if cwd == 'backend/scripts/beta':
                # Keep the existing beta Mongo coverage enabled on the local test instance.
                env['BETA_TEST_MONGO_URI'] = 'mongodb://127.0.0.1:27017/yuanhub_test_beta_release?replicaSet=rs0&directConnection=true'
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
    return dict(run_id=run_id, **json.loads(command('gh', 'run', 'view', str(run_id), '--repo', REPO,
                                                  '--json', 'status,conclusion,headSha,url')))


def wait_run(run_id):
    try:
        command('gh', 'run', 'watch', str(run_id), '--repo', REPO, '--exit-status')
    except subprocess.CalledProcessError:
        pass  # Read the terminal status even when watch reports a failed job.
    return run_status(run_id)


def validate_preparation(state):
    local = state.get('local_tests') or {}
    components = {row['component'] for row in state['rows']}
    results = local.get('commands', [])
    recorded = {(r['component'], r['cwd'], tuple(r['command'])) for r in results}
    # Derive required checks from Git again, never from editable local change lists.
    paths = changed('backend', state['baselines']['backend'], state['sha']) if 'backend' in components else None
    required = {(c, cwd, tuple(args)) for c in components
                for cwd, args in local_test_commands(c, state['stress'], paths)}
    if (local.get('sha') != state['sha'] or local.get('success') is not True or
            local.get('stress') != state['stress'] or not components.issubset(local.get('components', [])) or
            not required.issubset(recorded) or any(r.get('returncode') != 0 for r in results)):
        raise ValueError('local tests are missing, failed or mismatched; rerun ./release.sh --prepare')
    if 'frontend' in components:
        frontend = state.get('frontend_prepare_run') or {}
        if (not frontend.get('run_id') or frontend.get('headSha') != state['sha'] or
                frontend.get('status') != 'completed' or frontend.get('conclusion') != 'success'):
            raise ValueError('frontend prebuild is missing or unsuccessful; rerun ./release.sh --prepare')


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
    baselines = {c: deployed(config, c) for c in ('frontend', 'backend')}
    selected = {}
    changes = {}
    explicit = args.frontend is not None or args.backend is not None
    for component in ('frontend', 'backend'):
        changes[component] = changed(component, baselines[component], sha)
        value = getattr(args, component)
        if (not explicit and any(map(deployable, changes[component]))) or value is not None:
            selected[component] = next_patch(baselines[component]['version']) if value in (None, 'auto') else version(value)
            if selected[component] == baselines[component]['version']:
                raise ValueError('choose a new version; deployed versions are immutable')
    if not selected:
        raise ValueError('no deployable changes since the current production versions')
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
    state = dict(sha=sha, rows=rows, baselines=baselines, changes=changes, changelog=changelog_state,
                 frontend_api_base=config.get('YUANHUB_FRONTEND_API_BASE', ''), stress=args.stress,
                 request=uuid.uuid4().hex)
    print(json.dumps(state, indent=2, ensure_ascii=False), flush=True)
    if args.dry_run:
        return
    write_state(state)
    inputs = dict(commit=sha, frontend_version=selected.get('frontend', ''),
                  backend_version=selected.get('backend', ''), stress=str(args.stress).lower(), request=state['request'], baselines=json.dumps(baselines))
    failures = []
    with ThreadPoolExecutor(max_workers=3) as pool:
        pending = {'local_tests': pool.submit(run_local_tests, state)}
        try:
            state['run_id'] = dispatch('release-check.yml', inputs, f'Check {sha} [{state["request"]}]')
            write_state(state)
            pending['check_run'] = pool.submit(wait_run, state['run_id'])
            if 'frontend' in selected:
                row = next(r for r in rows if r['component'] == 'frontend')
                frontend_inputs = dict(tag=row['tag'], phase='prepare', commit=sha, request=state['request'],
                                       check_run=str(state['run_id']), confirmation=f'deploy {row["tag"]}@{sha}')
                frontend_id = dispatch(row['workflow'], frontend_inputs, f'Deploy {row["tag"]} [{state["request"]}]')
                state['frontend_prepare_run'] = dict(run_id=frontend_id, status='queued', conclusion=None)
                write_state(state)
                pending['frontend_prepare_run'] = pool.submit(wait_run, frontend_id)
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


def candidate_evidence(state, config):
    manifest = verify(state['run_id'], state['sha'], api_base=config.get('YUANHUB_FRONTEND_API_BASE', ''))
    expected = {c: next((r['version'] for r in state['rows'] if r['component'] == c), '') for c in ('frontend', 'backend')}
    if state['rows'] != plan(expected['frontend'] or None, expected['backend'] or None, state['sha']):
        raise ValueError('local candidate tags/commits/workflows differ from the frozen plan')
    if (manifest['versions'] != expected or manifest.get('stress') != state['stress'] or
            manifest.get('baselines') != state['baselines']):
        raise ValueError('local candidate differs from validated versions/risk checks; prepare again')
    return manifest


def publish(args, state):
    validate_preparation(state)
    if state.get('frontend_prepare_run'):
        state['frontend_prepare_run'] = run_status(state['frontend_prepare_run']['run_id'])
        validate_preparation(state)
    require_main()
    config = variables()
    candidate_evidence(state, config)
    command('git', 'merge-base', '--is-ancestor', state['sha'], 'origin/main')
    if config.get('YUANHUB_MONOREPO_DEPLOY_ENABLED') != 'true':
        raise ValueError('deployment channel is disabled; enable only after a separate approved cutover')
    for row in state['rows']:
        ensure_tag(row)
    print(json.dumps(state, indent=2, ensure_ascii=False), flush=True)
    if args.dry_run:
        return
    if not args.yes and input(f'Publish frozen {state["sha"]} to production? Type publish: ') != 'publish':
        raise ValueError('publication cancelled')
    for row in state['rows']:  # backend first; watch includes readiness and public health checks.
        current = deployed(config, row['component'])
        expected = dict(version=row['version'], commit=state['sha'])
        if current == expected:
            print(row['tag'] + ' already deployed; skipping')
            continue
        if current != state['baselines'][row['component']]:
            raise ValueError('production changed since prepare; freeze a new candidate')
        candidate_evidence(state, config)
        ensure_tag(row, create=True)
        key = row['component'] + '_deploy_run'
        if key not in state:
            request = uuid.uuid4().hex
            inputs = dict(tag=row['tag'], phase='release', commit=state['sha'], request=request,
                          check_run=str(state['run_id']), confirmation=f'deploy {row["tag"]}@{state["sha"]}')
            if row['component'] == 'frontend':
                changelog = state.get('changelog', {})
                inputs['announce'] = str(changelog.get('announce', changelog.get('required', True))).lower()
            state[key] = dispatch(row['workflow'], inputs, f'Deploy {row["tag"]} [{request}]')
            write_state(state)
        try:
            command('gh', 'run', 'watch', str(state[key]), '--repo', REPO, '--exit-status')
        except subprocess.CalledProcessError:
            failed = state.pop(key)
            write_state(state)
            raise ValueError(f'Deploy failed: https://github.com/{REPO}/actions/runs/{failed}; inspect failure before retry/rollback')
        if deployed(config, row['component']) != expected:
            raise ValueError(row['component'] + ' production metadata mismatch after deployment')
        print(row['tag'] + ' healthy')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--prepare', action='store_true')
    mode.add_argument('--publish', action='store_true')
    mode.add_argument('--status', action='store_true')
    parser.add_argument('--frontend', nargs='?', const='auto')
    parser.add_argument('--backend', nargs='?', const='auto')
    parser.add_argument('--stress', action='store_true', help='Include scale-sensitive isolated backend suite')
    parser.add_argument('--no-changelog', action='store_true',
                        help='Skip CHANGELOG archiving and all frontend announcement steps during prepare/publish')
    parser.add_argument('--dry-run', action='store_true')
    parser.add_argument('--yes', action='store_true', help='Explicit approval for production publication')
    args = parser.parse_args()
    if args.status or args.publish:
        if args.frontend or args.backend or args.stress or args.no_changelog:
            raise ValueError('status/publish use the frozen candidate; prepare again to change it')
        state = json.loads(STATE.read_text())
        if args.publish:
            publish(args, state)
        else:
            print('Local tests: ' + json.dumps(state.get('local_tests'), indent=2))
            print('Release check: ' + json.dumps(run_status(state['run_id']) if state.get('run_id') else None))
            if state.get('frontend_prepare_run'):
                state['frontend_prepare_run'] = run_status(state['frontend_prepare_run']['run_id'])
            print('Frontend prepare: ' + json.dumps(state.get('frontend_prepare_run')))
            config = variables()
            if any(row['component'] == 'backend' for row in state.get('rows', [])):
                try:
                    print_client_versions(config)
                except (ValueError, OSError, subprocess.CalledProcessError) as error:
                    print(f'Client versions: unavailable ({error})')
            validate_preparation(state)
            candidate_evidence(state, config)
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
