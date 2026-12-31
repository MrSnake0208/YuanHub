"""Resolve Actions artifacts and construct the frontend forced-command request."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
REPO = 'MrSnake0208/YuanHub'


def artifact(component, env):
    check = env['CHECK_RUN']
    suffix = env['CI_ARTIFACT_SUFFIX']
    if not check.isdecimal() or not re.fullmatch(re.escape(env['REQUESTED_COMMIT']) + r'-[1-9]\d*', suffix):
        raise ValueError('Invalid release-check identity')
    if component == 'backend':
        run = check
        name = f'yuanhub-backend-rust-{suffix}'
    else:
        if env['DEPLOY_PHASE'] == 'prepare':
            run, attempt = env['GITHUB_RUN_ID'], env['GITHUB_RUN_ATTEMPT']
        else:
            prepared = env.get('PREPARED_RUN', '')
            if not re.fullmatch(r'[1-9]\d*-[1-9]\d*', prepared):
                raise ValueError('Missing frontend prepare run and attempt')
            run, attempt = prepared.split('-')
            info = json.loads(subprocess.check_output(['gh', 'api', f'repos/{REPO}/actions/runs/{run}']))
            expected = dict(id=int(run), head_sha=env['REQUESTED_COMMIT'], head_branch='main', event='workflow_dispatch',
                            path='.github/workflows/frontend-release.yml', run_attempt=int(attempt),
                            status='completed', conclusion='success')
            if any(info.get(k) != v for k, v in expected.items()):
                raise ValueError('Frontend prepare run changed or was unsuccessful')
        name = f'yuanhub-frontend-{check}-{suffix}-{attempt}'
    # A newly uploaded frontend archive can take a few seconds to appear in the run listing.
    delays = (0, 1, 2, 4) if component == 'frontend' and env['DEPLOY_PHASE'] == 'prepare' else (0,)
    for delay in delays:
        if delay:
            print(f'Waiting {delay}s for frontend artifact in run {run}', file=sys.stderr)
            time.sleep(delay)
        pages = json.loads(subprocess.check_output([
            'gh', 'api', '--paginate', '--slurp', f'repos/{REPO}/actions/runs/{run}/artifacts?per_page=100']))
        matches = [a for page in pages for a in page['artifacts'] if a['name'] == name]
        if matches:
            break
    if len(matches) != 1 or matches[0]['expired']:
        raise ValueError('Missing or expired pull artifact')
    item = matches[0]
    if (not re.fullmatch('sha256:[a-f0-9]{64}', item.get('digest') or '')
            or item['size_in_bytes'] <= 0 or item['id'] <= 0):
        raise ValueError('Missing trusted artifact digest, ID or size')
    return dict(run=int(run), id=item['id'], size=item['size_in_bytes'], digest=item['digest'])


def pull_source(component, env):
    if (env.get('TRANSFER_MODE') != 'pull' or env.get('REQUESTED_MODE') != 'pull'
            or env.get('REPO_VISIBILITY') != 'public'
            or env.get('GITHUB_REPOSITORY') != REPO or env['DEPLOY_PHASE'] not in ('prepare', 'release')):
        raise ValueError('Server pull is not enabled for this request')
    return artifact(component, env)


def frontend_request(env):
    from frontend_entry import POLICY, tools_digest
    from pull_receiver import checksum

    mode = env['TRANSFER_MODE']
    if mode == 'pull':
        source = pull_source('frontend', env)
    elif mode == env['REQUESTED_MODE'] == 'push':
        source = checksum(Path(env['RUNNER_TEMP']) / 'frontend-dist.tar.gz') if env['DEPLOY_PHASE'] == 'prepare' else ''
    else:
        raise ValueError('Invalid frontend transfer mode')
    fields = (*POLICY, 'FRONTEND_SITE_REVISION', 'DEPLOY_PHASE', 'REQUESTED_COMMIT', 'RELEASE_TAG')
    return dict(mode=mode, source=source, tools=tools_digest(), settings={k: env.get(k, '') for k in fields})


if __name__ == '__main__':
    if sys.argv[1:] != ['frontend']:
        raise SystemExit('Expected frontend')
    print(json.dumps(frontend_request(os.environ)))
