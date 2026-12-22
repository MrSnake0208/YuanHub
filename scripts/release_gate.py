"""Validate one immutable release-check run. No tags or deployment writes."""
import argparse
from datetime import datetime, timezone, timedelta
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import uuid
from urllib.request import HTTPRedirectHandler, Request, build_opener, urlopen

ROOT = Path(__file__).resolve().parents[1]
REPO = 'MrSnake0208/YuanHub'
VERSION = r'(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?'


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def version(value):
    value = value.removeprefix('v')
    if not re.fullmatch(VERSION, value):
        raise ValueError('invalid version: ' + value)
    return value


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def release_metadata_token():
    """Release metadata credential: env var first, then the local token file.

    The local file keeps owner-run releases from being blocked when the shell
    forgot to export the variable; CI always sets the env var and has no file.
    """
    token = os.environ.get('YUANHUB_RELEASE_METADATA_TOKEN')
    if token:
        return token
    local = Path(os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config')) / 'yuanhub' / 'release-metadata.token'
    try:
        return local.read_text().strip() or None
    except OSError:
        return None


def deployed(config, component, *, fingerprint=False):
    key = f'YUANHUB_{component.upper()}_URL'
    base = config.get(key, '').rstrip('/')
    if not base.startswith('https://'):
        raise ValueError(f'{key} must be configured with HTTPS')
    endpoint = '/deploy-meta.json' if component == 'frontend' else '/version'
    url = base + endpoint + '?release-check=' + uuid.uuid4().hex
    token = release_metadata_token() if component == 'backend' else None
    if token:
        request = Request(url, headers={'X-Release-Metadata': token})
        response = build_opener(NoRedirect).open(request, timeout=15)
    else:
        response = urlopen(url, timeout=15)
    with response:
        data = json.load(response)
    if component == 'backend':
        data = data['data']
        commit = (data.get('git') or {}).get('commit_id')
        if not commit:
            raise ValueError('backend build metadata unavailable; check YUANHUB_RELEASE_METADATA_TOKEN')
        result = dict(version=version(data['backend_version']), commit=commit)
        if fingerprint:
            result['fingerprint'] = data['feature_config']['input_fingerprint']
            if not re.fullmatch('sha256:[0-9a-f]{64}', result['fingerprint']):
                raise ValueError('missing backend feature fingerprint')
    else:
        result = dict(version=version(data['version']), commit=data['commit'])
    if not re.fullmatch('[0-9a-f]{40}', result['commit']):
        raise ValueError('deployed metadata requires a full commit SHA')
    return result


def validate_run(run, sha, now=None, phase='release'):
    if not re.fullmatch(r'[0-9a-f]{40}', sha):
        raise ValueError('candidate requires full SHA')
    expected = dict(head_sha=sha, head_branch='main', event='workflow_dispatch',
                    path='.github/workflows/release-check.yml')
    for key, value in expected.items():
        if run.get(key) != value:
            raise ValueError(f'release check {key}: expected {value}, got {run.get(key)}')
    if run.get('repository', {}).get('full_name') != REPO:
        raise ValueError('release check belongs to another repository')
    if phase == 'prepare':
        if (run.get('status') not in ('queued', 'in_progress', 'completed') or
                run.get('conclusion') not in (None, '', 'success')):
            raise ValueError('release check failed or cannot admit prebuild')
        return
    if run.get('status') != 'completed' or run.get('conclusion') != 'success':
        raise ValueError('release check must be completed successfully')
    completed = datetime.fromisoformat(run['updated_at'].replace('Z', '+00:00'))
    age = (now or datetime.now(timezone.utc)) - completed
    if age < timedelta(0) or age > timedelta(days=7):
        raise ValueError('release check is expired; prepare a new candidate')


def frontend_site_revision(raw, site_url, api_base):
    if not raw:
        return ''
    config = json.loads(raw)
    if (not isinstance(config, dict) or not site_url or not api_base or
            config.get('origin') != site_url.removesuffix('/') or config.get('apiOrigin') != api_base):
        raise ValueError('site configuration does not match the frontend and API destinations')
    return hashlib.sha256(raw.encode()).hexdigest()


def validate_manifest(manifest, run, sha, component=None, release_version=None, api_base=None):
    if (manifest.get('sha') != sha or manifest.get('run_id') != run['id'] or
            manifest.get('attempt') != run['run_attempt']):
        raise ValueError('candidate SHA/run/attempt mismatch')
    if manifest.get('checks') != 'artifact-only':
        raise ValueError('candidate checks are incomplete')
    versions = manifest.get('versions', {})
    if not any(versions.values()):
        raise ValueError('candidate has no selected components')
    for name in ('frontend', 'backend'):
        if versions.get(name):
            version(versions[name])
    if versions.get('backend'):
        rust = manifest.get('rust', {})
        if (type(rust.get('dataCompatible')) is not bool or not re.fullmatch('[a-zA-Z0-9._+][a-zA-Z0-9._+-]*', rust.get('product', ''))
                or any(not re.fullmatch('[a-f0-9]{64}', rust.get(k, '')) for k in ('archive', 'manifest'))):
            raise ValueError('missing Rust compatibility, product or checksums')
    if component and (not release_version or versions.get(component) != release_version):
        raise ValueError('candidate component/version mismatch')
    if api_base is not None and manifest.get('frontend_api_base') != api_base:
        raise ValueError('frontend API configuration changed; prepare again')


def verify(run_id, sha, component=None, release_version=None, api_base=None, phase='release', *, manifest_cache=None):
    if not str(run_id).isdigit():
        raise ValueError('invalid run id')
    run = json.loads(command('gh', 'api', f'repos/{REPO}/actions/runs/{run_id}'))
    validate_run(run, sha, phase=phase)
    if run['id'] != int(run_id):
        raise ValueError('unexpected release check run')
    if phase == 'prepare':
        return run
    name = f'release-candidate-{run_id}-{run["run_attempt"]}'
    # Artifacts are immutable and attempt-specific; a rerun cannot inherit old evidence.
    artifacts = json.loads(command('gh', 'api', '--paginate', '--slurp',
                                   f'repos/{REPO}/actions/runs/{run_id}/artifacts?per_page=100'))
    matches = [a for page in artifacts for a in page['artifacts'] if a['name'] == name]
    if len(matches) != 1 or matches[0]['expired']:
        raise ValueError('candidate evidence is missing or expired')
    # Only the immutable file is reusable within a single publish invocation.
    # Always re-read live run status, expiry and artifact inventory above.
    artifact = matches[0]
    rust_name = f'yuanhub-backend-rust-{sha}-{run["run_attempt"]}'
    packages = [a for page in artifacts for a in page['artifacts'] if a['name'] == rust_name and not a['expired']]
    key = (sha, run['id'], run['run_attempt'], artifact.get('id'), artifact.get('digest'),
           tuple((package.get('id'), package.get('digest')) for package in packages))
    if manifest_cache:
        if key not in manifest_cache:
            raise ValueError('candidate attempt or evidence changed during publication')
        manifest = manifest_cache[key]
    else:
        temp_root = ROOT / '.test-artifacts/release'
        temp_root.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=temp_root) as folder:
            command('gh', 'run', 'download', str(run_id), '--repo', REPO, '--name', name, '--dir', folder)
            manifest = json.loads((Path(folder) / 'candidate.json').read_text())
    validate_manifest(manifest, run, sha, component, release_version, api_base)
    if manifest['versions'].get('backend') and len(packages) != 1:
        raise ValueError('verified backend artifact missing or expired; prepare again')
    if manifest_cache is not None and artifact.get('id'):
        manifest_cache[key] = manifest
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', required=True)
    parser.add_argument('--commit', required=True)
    parser.add_argument('--component', choices=['frontend', 'backend'])
    parser.add_argument('--version')
    parser.add_argument('--api-base')
    parser.add_argument('--deployment-url')
    parser.add_argument('--backend-url')
    parser.add_argument('--phase', choices=['prepare', 'release', 'config'], default='release')
    args = parser.parse_args()
    if args.phase == 'config' and (args.component != 'backend' or not args.deployment_url):
        raise ValueError('configuration requires the active backend deployment URL')
    manifest = verify(args.run, args.commit, args.component, args.version, args.api_base, phase=args.phase)
    if args.component == 'frontend':
        revision = frontend_site_revision(os.environ.get('YUANHUB_SITE_CONFIG'), args.deployment_url, args.api_base)
        if args.phase != 'prepare' and manifest.get('frontend_site_revision', '') != revision:
            raise ValueError('frontend site settings changed; prepare again')
        if 'GITHUB_ENV' in os.environ:
            with open(os.environ['GITHUB_ENV'], 'a') as output:
                output.write(f'FRONTEND_SITE_REVISION={revision}\n')
    if args.phase == 'prepare':
        if 'GITHUB_ENV' in os.environ:
            with open(os.environ['GITHUB_ENV'], 'a') as output:
                output.write(f'CI_ARTIFACT_SUFFIX={args.commit}-{manifest["run_attempt"]}\n')
        print(json.dumps(manifest, indent=2))
        return
    if args.deployment_url:
        if not args.component:
            raise ValueError('deployment requires a component')
        current = deployed({f'YUANHUB_{args.component.upper()}_URL': args.deployment_url}, args.component)
        target = dict(version=args.version, commit=args.commit)
        if args.phase == 'config' and current != target:
            raise ValueError('configuration can only be applied to the current backend tag and commit')
        if current not in (manifest['baselines'][args.component], target):
            raise ValueError('production changed since this candidate; prepare again or use explicit rollback')
    if args.component == 'frontend' and args.phase == 'release' and manifest['versions'].get('backend'):
        backend = deployed({'YUANHUB_BACKEND_URL': args.backend_url or ''}, 'backend')
        if backend != dict(version=manifest['versions']['backend'], commit=args.commit):
            raise ValueError('candidate backend is not ready; frontend activation blocked')
    if 'GITHUB_ENV' in os.environ:
        with open(os.environ['GITHUB_ENV'], 'a') as output:
            output.write(f'CI_ARTIFACT_SUFFIX={args.commit}-{manifest["attempt"]}\n')
    print(json.dumps(manifest, indent=2))


if __name__ == '__main__':
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error))
