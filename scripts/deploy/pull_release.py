"""Runner side of opt-in server pulls. Only trusted code and metadata cross SSH."""
import io
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[2]
REPO = 'MrSnake0208/YuanHub'


def artifact(component, env):
    check = env['CHECK_RUN']
    suffix = env['CI_ARTIFACT_SUFFIX']
    if not check.isdecimal() or not re.fullmatch(re.escape(env['REQUESTED_COMMIT']) + r'-[1-9]\d*', suffix):
        raise ValueError('Invalid release-check identity')
    if component == 'backend':
        run = check
        name = f'yuanhub-backend-jar-{suffix}'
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
    pages = json.loads(subprocess.check_output([
        'gh', 'api', '--paginate', '--slurp', f'repos/{REPO}/actions/runs/{run}/artifacts?per_page=100']))
    matches = [a for page in pages for a in page['artifacts'] if a['name'] == name]
    if len(matches) != 1 or matches[0]['expired']:
        raise ValueError('Missing or expired pull artifact')
    item = matches[0]
    if (not re.fullmatch('sha256:[a-f0-9]{64}', item.get('digest') or '')
            or item['size_in_bytes'] <= 0 or item['id'] <= 0):
        raise ValueError('Missing trusted artifact digest, ID or size')
    return dict(run=int(run), id=item['id'], size=item['size_in_bytes'], digest=item['digest'])


def send(component, env):
    if (env.get('TRANSFER_MODE') != 'pull' or env.get('REQUESTED_MODE') != 'pull'
            or env.get('REPO_VISIBILITY') != 'public'
            or env.get('GITHUB_REPOSITORY') != REPO or env['DEPLOY_PHASE'] not in ('prepare', 'release')):
        raise ValueError('Server pull is not enabled for this request')
    source = artifact(component, env)
    names = ('FRONTEND_ROOT', 'API_BASE', 'FRONTEND_SITE_REVISION') if component == 'frontend' else (
        'BACKEND_ROOT', 'BACKEND_URL', 'PRODUCT_VERSION', 'DRAIN_SECONDS', 'LEGACY_SERVICE')
    # Explicit allowlist: never pass runner credentials or environment to the host.
    settings = {k: env.get(k, '') for k in (*names, 'KEEP_RELEASES', 'DEPLOY_PHASE', 'REQUESTED_COMMIT', 'RELEASE_TAG')}
    request = json.dumps(dict(component=component, source=source, settings=settings))
    receiver = 'scripts/deploy/frontend-receiver.py' if component == 'frontend' else 'backend/deploy/blue-green-deploy.sh'
    payload = io.BytesIO()
    with tarfile.open(fileobj=payload, mode='w:gz') as bundle:
        for path in ('scripts/deploy/download_artifact.py', 'scripts/deploy/pull_receiver.py', receiver):
            bundle.add(ROOT / path, arcname=Path(path).name, recursive=False)

    host, user = env['DEPLOY_HOST'], env['DEPLOY_USER']
    port = env.get('DEPLOY_PORT') or '22'
    if not port.isdecimal() or not host or not user or user.startswith('-'):
        raise ValueError('Invalid SSH configuration')
    with tempfile.TemporaryDirectory() as tmp:
        key, known = Path(tmp) / 'key', Path(tmp) / 'known_hosts'
        key.write_text(env['DEPLOY_KEY'].strip() + '\n')
        key.chmod(0o600)
        known.write_bytes(subprocess.check_output(['ssh-keyscan', '-T', '10', '-p', port, host],
                                                  stderr=subprocess.DEVNULL))
        command = ('set -eu; work=$(mktemp -d); trap \'rm -rf -- "$work"\' EXIT; '
                   'tar -xzf - -C "$work"; python3 -I -B "$work/pull_receiver.py" ' + shlex.quote(request))
        subprocess.run(['ssh', '-F', '/dev/null', '-T', '-i', str(key), '-p', port, '-o', 'BatchMode=yes',
                        '-o', 'IdentitiesOnly=yes', '-o', 'ConnectTimeout=15', '-o', 'ServerAliveInterval=10',
                        '-o', 'ServerAliveCountMax=3', '-o', 'StrictHostKeyChecking=yes',
                        '-o', f'UserKnownHostsFile={known}', f'{user}@{host}', command],
                       input=payload.getvalue(), check=True)


if __name__ == '__main__':
    if sys.argv[1:] not in (['frontend'], ['backend']):
        raise SystemExit('Expected frontend or backend')
    send(sys.argv[1], os.environ)
