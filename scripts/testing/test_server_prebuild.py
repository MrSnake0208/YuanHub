"""Run actual server prepare/activation scripts offline in disposable directories.

Run: python3 scripts/testing/test_server_prebuild.py
Compilers, service commands, curl and sleep are replaced; no real services are used.
"""
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import shutil
import signal
import subprocess
import sys
import tempfile
import tarfile
import time
import unittest
from unittest.mock import Mock, patch
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
PROXY = r'''
import fcntl, hashlib, json, os, pathlib, subprocess, sys, time
name, args = pathlib.Path(sys.argv[0]).name, sys.argv[1:]
root = pathlib.Path(os.environ['SERVER_FIXTURE'])
with (root / 'events.jsonl').open('a') as stream:
    stream.write(json.dumps(dict(tool=name, args=args)) + '\n')
if name == 'sudo':
    assert args[0] == '-n' and pathlib.Path(args[1]).parent == root / 'bin'
    assert pathlib.Path(args[1]).name in ('systemctl', 'nginx')
    sys.exit(subprocess.run(args[1:]).returncode)
if name == 'setsid':
    os.setsid()
    os.execvp(args[0], args)
if name == 'flock':
    fcntl.flock(int(args[-1]), fcntl.LOCK_EX)
    sys.exit(0)
if name == 'sleep':
    if args == ['45'] and os.environ.get('DRAIN_HOLD_FILE'):
        while not pathlib.Path(os.environ['DRAIN_HOLD_FILE']).exists():
            time.sleep(0.01)
    sys.exit(0)
if name in ('systemctl', 'nginx'):
    if name == 'systemctl' and args[0] == 'stop' and os.environ.get('STOP_FAIL'):
        sys.exit(7)
    sys.exit(0)
if name == 'java':
    print('openjdk version "21.0.1"', file=sys.stderr)
elif name == 'ssh-keyscan':
    print('fixture key')
elif name == 'ssh':
    assert 'fixture-token' not in args[-1] and 'fixture-secret' not in args[-1]
    if args[-1] == 'frontend-deploy':
        import runpy
        assert 'GlobalKnownHostsFile=/dev/null' in args and 'StrictHostKeyChecking=yes' in args
        known = next(arg.split('=', 1)[1] for arg in args if arg.startswith('UserKnownHostsFile='))
        assert pathlib.Path(known).read_text().strip() == 'fixture-host-key'
        entry = runpy.run_path(str(root / 'scripts/deploy/frontend_entry.py'))
        policy = dict(FRONTEND_ROOT=str(root / 'server'), API_BASE='https://fixture.invalid/api', KEEP_RELEASES='0')
        entry['receive'](policy)
        sys.exit(0)
    sys.exit(subprocess.run(['sh', '-c', args[-1]]).returncode)
elif name == 'gh':
    if '--slurp' in args:
        # The first listing after upload does not yet include the archive.
        pending = root / 'upload-pending'
        if os.environ['DEPLOY_PHASE'] == 'prepare' and pending.exists():
            pending.unlink()
            print(json.dumps([dict(artifacts=[])]))
        else:
            print(json.dumps([dict(artifacts=[json.loads(os.environ['ARTIFACT'])])]))
    else:
        print(json.dumps(dict(id=13, head_sha=os.environ['REQUESTED_COMMIT'], head_branch='main', event='workflow_dispatch',
                             path='.github/workflows/frontend-release.yml',run_attempt=1,status='completed',conclusion='success')))
elif name == 'javac':
    print('javac 21.0.1')
elif name == 'node':
    print('22')
elif name == 'python3':
    if args[:2] != ['-m', 'venv']:
        os.execv(sys.executable, [sys.executable, *args])
    if os.environ.get('FAIL_VENV'):
        sys.exit(1)
    interpreter = pathlib.Path(args[2]) / 'bin' / 'python'
    interpreter.parent.mkdir(parents=True)
    interpreter.write_text('#!/bin/sh\nexit 0\n')
    interpreter.chmod(0o755)
elif name in ('gradlew', 'npm'):
    if os.environ.get('BUILD_FAIL'):
        sys.exit(9)
    if name == 'gradlew':
        assert not pathlib.Path('build/resources/main/git.properties').exists()
        pathlib.Path('build/libs').mkdir(parents=True, exist_ok=True)
        pathlib.Path('build/libs/app.jar').write_bytes(b'fixture jar')
    elif args[:2] == ['run', 'build']:
        pathlib.Path('dist/assets').mkdir(parents=True)
        pathlib.Path('dist/index.html').write_text('fixture')
        pathlib.Path('dist/sw.js').write_text('fixture service worker')
        pathlib.Path('dist/assets/app.js').write_text(os.environ['RELEASE_VERSION'] + os.environ['VITE_API_BASE'])
    else:
        assert args[0] == 'ci'
elif name == 'curl':
    url = args[-1]
    if '/actuator/health/readiness' in url:
        print('{"status":"UP"}')
    elif '/v1/beta/status' in url:
        print('{"data":{}}')
    else:
        assert '@-' in args and sys.stdin.readline().strip() == 'X-Release-Metadata: fixture-readonly'
        old_port = '8081' if os.environ.get('TARGET_PORT') == '8080' else '8080'
        old = (':' + old_port + '/') in url or (url.startswith('https://') and os.environ.get('PUBLIC_FAIL'))
        print(json.dumps({'data': {'backend_version': 'v0.1.12' if old else os.environ['RELEASE_VERSION'],
                                  'backend_commit': 'b'*40 if old else os.environ['RELEASE_COMMIT']}}))
elif name == 'sha256sum':
    print(hashlib.sha256(pathlib.Path(args[0]).read_bytes()).hexdigest() + '  ' + args[0])
elif name == 'mv':
    if args[:2] == ['-T', '-n']:
        if not pathlib.Path(args[3]).exists():
            os.rename(args[2], args[3])
    elif args[0] == '-T':
        os.replace(args[1], args[2])  # GNU mv's atomic symlink replacement, also runnable on macOS.
    else:
        sys.exit(subprocess.run([os.environ['REAL_MV'], *args]).returncode)
else:
    raise AssertionError('Unexpected proxy: ' + name)
'''


class ServerPrebuildTest(unittest.TestCase):
    def setUp(self):
        artifacts = ROOT / '.test-artifacts'
        artifacts.mkdir(exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(prefix='yuanhub-server-test-', dir=artifacts)
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.bin = self.root / 'bin'
        self.bin.mkdir()
        self.env = dict(os.environ, SERVER_FIXTURE=str(self.root), REAL_MV=shutil.which('mv'),
                        GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM='1', GIT_TERMINAL_PROMPT='0')
        for key in list(self.env):
            if key.startswith('GIT_') and key not in {'GIT_CONFIG_GLOBAL', 'GIT_CONFIG_NOSYSTEM', 'GIT_TERMINAL_PROMPT'}:
                del self.env[key]
        for name in ('sudo', 'systemctl', 'nginx', 'sleep', 'java', 'javac', 'node', 'npm', 'curl', 'sha256sum', 'mv', 'setsid', 'flock', 'python3'):
            self.proxy(self.bin / name)
        self.env['PATH'] = str(self.bin) + os.pathsep + self.env['PATH']
        self.source = self.root / 'server/.monorepo-source'
        self.source.mkdir(parents=True)
        self.git('init', '-b', 'main')
        self.git('config', 'user.name', 'Server Fixture')
        self.git('config', 'user.email', 'fixture@example.invalid')
        (self.source / 'frontend').mkdir()
        (self.source / 'backend').mkdir()
        (self.source / 'frontend/VERSION').write_text('0.0.1-beta.20\n')
        self.proxy(self.source / 'backend/gradlew')
        self.git('add', '.')
        self.git('commit', '-m', 'fixture')
        self.sha = self.git('rev-parse', 'HEAD')
        self.server = self.source.parent
        self.addCleanup(self.stop_pending_drain)
        self.ci_jar = self.root / 'ci-app.jar'
        with ZipFile(self.ci_jar, 'w') as jar:
            prefix = 'BOOT-INF/classes/portrait-normalizer/'
            jar.writestr(prefix + 'config.json', '{"references":[]}')
            jar.writestr(prefix + 'normalize.py', '')
            jar.writestr(prefix + 'requirements.txt', '')
        self.env['PREBUILT_JAR'] = str(self.ci_jar)
        self.env.update(BACKEND_ROOT=str(self.server), FRONTEND_ROOT=str(self.server),
                        RELEASE_COMMIT=self.sha, KEEP_RELEASES='0', PRODUCT_VERSION='0.0.1-beta.20',
                        BACKEND_URL='https://fixture.invalid/api', API_BASE='https://fixture.invalid/api',
                        SYSTEMCTL=str(self.bin / 'systemctl'), NGINX=str(self.bin / 'nginx'))

    def proxy(self, path):
        path.write_text('#!' + sys.executable + '\n' + PROXY)
        path.chmod(0o755)

    def git(self, *args):
        return subprocess.check_output(['git', '-C', str(self.source), *args], env=self.env,
                                       text=True, stderr=subprocess.DEVNULL).strip()

    def events(self, tool):
        path = self.root / 'events.jsonl'
        return [json.loads(line) for line in path.read_text().splitlines()
                if json.loads(line)['tool'] == tool] if path.exists() else []

    def backend(self, phase='prepare', **env):
        return subprocess.run(['bash', str(ROOT / 'backend/deploy/blue-green-deploy.sh')],
                              env=dict(self.env, RELEASE_VERSION='v0.1.13', DEPLOY_PHASE=phase) | env,
                              text=True, capture_output=True, timeout=10)

    def stop_pending_drain(self):
        pid_file = self.server / 'state/drain.pid'
        if pid_file.is_file():
            try:
                os.killpg(int(pid_file.read_text().split()[0]), signal.SIGTERM)
            except (FileNotFoundError, ProcessLookupError):
                pass

    def wait_for(self, predicate):
        deadline = time.monotonic() + 5
        while not predicate():
            self.assertLess(time.monotonic(), deadline, 'drain task did not reach the expected state')
            time.sleep(0.01)

    def bootstrap_backend(self, jar_version='v0.1.12'):
        for directory in ('slots', 'state', 'nginx', 'shared', 'releases/' + jar_version):
            (self.server / directory).mkdir(parents=True, exist_ok=True)
        jar = self.server / 'releases' / jar_version / 'app.jar'
        jar.write_bytes(b'old jar')
        (self.server / 'slots/blue.env').write_text('YUANHUB_JAR=' + str(jar) + '\n')
        (self.server / 'state/active-slot').write_text('blue\n')
        (self.server / 'nginx/active.conf').write_text('server 127.0.0.1:8080 max_fails=1 fail_timeout=3s;\n')
        (self.server / 'shared/backend.env').write_text('YUANHUB_RELEASE_METADATA_TOKEN=fixture-readonly\n')

    def active_backend(self):
        return [(self.server / path).read_bytes() for path in
                ('slots/blue.env', 'state/active-slot', 'nginx/active.conf', 'releases/v0.1.12/app.jar')]

    def frontend(self, phase='prepare', **env):
        bundle = self.root / 'frontend.tar.gz'
        args = [sys.executable, str(ROOT / 'scripts/deploy/frontend-receiver.py'), phase,
                str(self.server), '0.0.1-beta.20', self.sha, env.get('API_BASE', self.env['API_BASE'])]
        data = bundle.read_bytes() if phase == 'prepare' else b''
        if phase == 'prepare':
            args.append(hashlib.sha256(data).hexdigest())
            if env.get('TRUNCATE_UPLOAD'):
                data = data[:len(data) // 2]
        return subprocess.run(args, input=data, capture_output=True, timeout=10)

    def bootstrap_frontend(self):
        dist = self.root / 'dist'
        (dist / 'assets').mkdir(parents=True)
        (dist / 'assets/app.js').write_text('fixture frontend')
        (dist / 'index.html').write_text('fixture')
        (dist / 'sw.js').write_text('fixture worker')
        (dist / 'build-info.json').write_text(json.dumps(
            dict(productVersion='0.0.1-beta.20', frontendCommit=self.sha)))
        with tarfile.open(self.root / 'frontend.tar.gz', 'w:gz') as archive:
            archive.add(dist, arcname='.')
        old = self.server / 'releases/old'
        old.mkdir(parents=True)
        (old / 'index.html').write_text('old frontend')
        (self.server / 'current').symlink_to('releases/old')

    def assert_ok(self, result):
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)

    def pull_fixture(self):
        # Real SSH payload and downloader, with a local shell and an in-memory HTTP response.
        for tool in ('ssh-keyscan', 'ssh', 'gh'):
            self.proxy(self.bin / tool)
        scripts = self.root / 'scripts/deploy'
        scripts.mkdir(parents=True)
        for name in ('pull_release.py', 'pull_receiver.py', 'frontend-receiver.py', 'frontend_entry.py', 'frontend-transfer.sh'):
            shutil.copy(ROOT / 'scripts/deploy' / name, scripts)
        (scripts / 'download_artifact.py').write_text("""
import io, http.client, os, pathlib
from unittest.mock import MagicMock
data = (pathlib.Path(os.environ['SERVER_FIXTURE']) / 'artifact.zip').read_bytes()
def response():
    stream = io.BytesIO(data)
    stream.status = 206
    stream.length = len(data)
    stream.getheader = lambda k, default=None: f'bytes 0-{len(data)-1}/{len(data)}' if k == 'Content-Range' else default
    return stream
http.client.HTTPSConnection = MagicMock()
http.client.HTTPSConnection.return_value.getresponse.side_effect = response
""" + (ROOT / 'scripts/deploy/download_artifact.py').read_text())
        archive = self.root / 'artifact.zip'
        self.bootstrap_frontend()
        key = self.root / 'test-key'
        subprocess.run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', str(key)], check=True)
        timeout = self.bin / 'timeout'
        timeout.write_text('#!/bin/sh\nshift 3; exec "$@"\n')
        timeout.chmod(0o755)
        self.env.update(DEPLOY_PORT='22', DEPLOY_KNOWN_HOSTS='fixture-host-key',
                        RUNNER_TEMP=str(self.root), GITHUB_STEP_SUMMARY=str(self.root / 'summary'))
        with ZipFile(archive, 'w') as z:
            z.write(self.root / 'frontend.tar.gz', 'frontend-dist.tar.gz')
        name, version = f'yuanhub-frontend-12-{self.sha}-1-1', '0.0.1-beta.20'
        source = dict(id=123, name=name, expired=False, size_in_bytes=archive.stat().st_size,
                      digest='sha256:' + hashlib.sha256(archive.read_bytes()).hexdigest())
        self.env.update(DEPLOY_HOST='fixture', DEPLOY_USER='fixture',
                        DEPLOY_KEY=key.read_text(),
                        GH_TOKEN='fixture-token', GITHUB_REPOSITORY='MrSnake0208/YuanHub', REPO_VISIBILITY='public', CHECK_RUN='12',
                        GITHUB_RUN_ID='13', GITHUB_RUN_ATTEMPT='1', PREPARED_RUN='13-1', ARTIFACT=json.dumps(source),
                        TRANSFER_MODE='pull', REQUESTED_MODE='pull', CI_ARTIFACT_SUFFIX=self.sha+'-1',
                        REQUESTED_COMMIT=self.sha, RELEASE_TAG=f'frontend/v{version}', DRAIN_SECONDS='0')

        def execute(phase, **override):
            cmd = ['bash', str(scripts / 'frontend-transfer.sh'), phase]
            return subprocess.run(cmd,
                                  env=dict(self.env, DEPLOY_PHASE=phase) | override,
                                  text=True, capture_output=True, timeout=20)
        return execute

    def test_frontend_pull_requires_same_attempt_and_intact_site(self):
        pull = self.pull_fixture()
        current = self.server / 'current'
        self.assertNotEqual(pull('prepare', REPO_VISIBILITY='private').returncode, 0)
        self.assertEqual([], self.events('ssh'))
        self.assertNotEqual(pull('release').returncode, 0)
        (self.root / 'upload-pending').touch()
        self.assert_ok(pull('prepare'))
        (self.root / 'artifact.zip').unlink()  # Activation cannot download again.
        self.assertNotEqual(pull('release', PREPARED_RUN='13-2').returncode, 0)
        site = next((self.server / 'releases').glob('*-p*'))
        asset = site / 'assets/app.js'
        asset.write_text('modified')
        self.assertNotEqual(pull('release').returncode, 0)
        self.assertEqual(current.resolve().name, 'old')
        asset.write_text('fixture frontend')
        self.assert_ok(pull('release'))
        self.assertEqual(current.resolve(), site)
        self.assertEqual([], self.events('ssh-keyscan'))

    def test_rust_pull_rejects_extra_fields_and_requires_explicit_offline_approval(self):
        entry = runpy.run_path(str(ROOT / 'scripts/deploy/backend_entry.py'))
        digest = 'a' * 64
        source = dict(id=123, size=500, digest='sha256:' + digest)
        req = dict(command='prepare', version='v1.2.3', product='test', commit='a'*40, run='12', attempt='1',
                   manifest=digest, archive=digest, dataCompatible=True, source=source)
        def read(request):
            return entry['read_request'](io.BytesIO(json.dumps(request).encode() + b'\n'))[1]
        self.assertIn('--data-compatible', read(req))
        for change in (dict(source=dict(source, url='https://example.com')), dict(source=dict(source, digest='')),
                       dict(dataCompatible=1), dict(product='--help'), dict(path='/tmp'), dict(command='_boot')):
            with self.assertRaises(ValueError):
                read(req | change)
        activate = dict(command='activate', version='v1.2.3', manifest=digest, dataCompatible=False,
                        base=digest, current='sha256:' + digest)
        with self.assertRaises((KeyError, ValueError)):
            read(activate)
        self.assertIn('--confirm-incompatible', read(dict(activate, offline='offline v1.2.3@' + digest)))
        with self.assertRaises(ValueError):
            read(dict(command='rollback', base=digest, current='sha256:' + digest, data_restored=True))

    def test_retired_backend_sender_cannot_invoke_ssh(self):
        self.proxy(self.bin / 'ssh')
        result = subprocess.run([sys.executable, str(ROOT / 'scripts/deploy/pull_release.py'), 'backend'],
                                env=self.env, capture_output=True)
        self.assertNotEqual(0, result.returncode)
        self.assertEqual([], self.events('ssh'))

    def test_backend_prepare_needs_no_live_services_and_reuses_artifact(self):
        # No slots, shared environment, Nginx upstream or running application are present.
        del self.env['PRODUCT_VERSION']
        del self.env['BACKEND_URL']
        self.assert_ok(self.backend())
        meta = json.loads((self.server / 'releases/v0.1.13/deploy-meta.json').read_text())
        self.assertEqual(self.sha, meta['commit'])
        self.assert_ok(self.backend())
        self.assertEqual([], self.events('gradlew'))
        for tool in ('sudo', 'curl', 'systemctl', 'nginx', 'sleep'):
            self.assertEqual([], self.events(tool))
        self.assertFalse((self.server / 'slots').exists())

    def test_backend_prepare_missing_ci_jar_preserves_active_state(self):
        self.bootstrap_backend()
        before = self.active_backend()
        self.assertNotEqual(0, self.backend(PREBUILT_JAR=str(self.root / 'missing-ci.jar')).returncode)
        self.assertEqual(before, self.active_backend())
        self.assertEqual([], self.events('sudo'))
        self.assertFalse((self.server / 'releases/v0.1.13').exists())

    def test_portrait_environment_is_pinned_per_dependency_set(self):
        def prepare(version):
            self.assert_ok(self.backend(RELEASE_VERSION=version))
            return (self.server / 'releases' / version / 'portrait-normalizer/.venv').resolve(strict=True)
        first = prepare('v0.1.13')
        self.assertEqual(first, prepare('v0.1.14'))
        with ZipFile(self.ci_jar, 'w') as jar:
            prefix = 'BOOT-INF/classes/portrait-normalizer/'
            jar.writestr(prefix + 'config.json', '{"references":[]}')
            jar.writestr(prefix + 'normalize.py', '')
            jar.writestr(prefix + 'requirements.txt', 'fixture==2\n')
        self.assertNotEqual(first, prepare('v0.1.15'))
        self.assertTrue((first / 'bin/python').is_file())
        self.assertEqual(len([e for e in self.events('python3') if e['args'][:2] == ['-m', 'venv']]), 2)

    def test_unusable_environment_rebuild_keeps_previous_release_pinned(self):
        self.assert_ok(self.backend())
        previous = self.server / 'releases/v0.1.13/portrait-normalizer/.venv'
        original = previous.resolve(strict=True)
        (original / 'bin/python').write_text('#!/bin/sh\nexit 1\n')
        self.assertNotEqual(self.backend(RELEASE_VERSION='v0.1.14', FAIL_VENV='1').returncode, 0)
        self.assertFalse((self.server / 'releases/v0.1.14').exists())
        self.assert_ok(self.backend(RELEASE_VERSION='v0.1.14'))
        current = self.server / 'releases/v0.1.14/portrait-normalizer/.venv'
        self.assertNotEqual(current.resolve(strict=True), original)
        self.assertEqual(previous.resolve(strict=True), original)

    def test_same_version_and_commit_cannot_reuse_different_jar(self):
        self.assert_ok(self.backend())
        installed = self.server / 'releases/v0.1.13/app.jar'
        original = installed.read_bytes()
        self.ci_jar.write_bytes(b'different jar')
        self.assertNotEqual(self.backend().returncode, 0)
        self.assertEqual(installed.read_bytes(), original)

    def test_portrait_model_cache_checks_digest_and_isolates_old_releases(self):
        with patch.dict(sys.modules, {'numpy': Mock(), 'PIL': Mock()}):
            fetch = runpy.run_path(str(ROOT / 'frontend/scripts/portraits/normalize.py'))['fetch_model']
        payload = b'model'
        digest = hashlib.sha256(payload).hexdigest()
        cache = self.root / 'models'
        first, second = self.root / 'first', self.root / 'second'
        with patch.dict(fetch.__globals__, MODEL_SHA256=digest), \
                patch('urllib.request.urlopen', side_effect=[io.BytesIO(payload), io.BytesIO(b'bad')]) as download:
            fetch(first, cache)
            fetch(second, cache)
            self.assertEqual(download.call_count, 1)
            self.assertEqual(second.read_bytes(), payload)
            (cache / (digest + '.onnx')).write_bytes(b'corrupt')
            with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
                fetch(self.root / 'third', cache)
            self.assertFalse((self.root / 'third').exists())
            self.assertEqual(first.read_bytes(), payload)

    def assert_backend_preserves_slot_rollback_artifact(self, slot):
        self.bootstrap_backend(jar_version='v0.1.13')
        (self.server / ('slots/' + slot + '.env')).write_text(
            'YUANHUB_JAR=' + str(self.server / 'releases/v0.1.13/app.jar') + '\n')
        result = self.backend()
        self.assertNotEqual(0, result.returncode)
        self.assertIn('Refusing to replace', result.stderr)
        self.assertEqual(b'old jar', (self.server / 'releases/v0.1.13/app.jar').read_bytes())
        self.assertEqual([], self.events('gradlew'))

    def test_backend_preserves_blue_rollback_artifact(self):
        self.assert_backend_preserves_slot_rollback_artifact('blue')

    def test_backend_preserves_green_rollback_artifact(self):
        self.assert_backend_preserves_slot_rollback_artifact('green')

    def test_backend_activation_reuses_prepare_and_preserves_drain(self):
        self.bootstrap_backend()
        before = self.active_backend()
        self.assert_ok(self.backend())
        self.assertEqual(before, self.active_backend())
        self.assert_ok(self.backend('release'))
        self.wait_for(lambda: not (self.server / 'state/drain.pid').exists())
        self.assertEqual([], self.events('gradlew'))
        self.assertEqual('green\n', (self.server / 'state/active-slot').read_text())
        self.assertIn('8081', (self.server / 'nginx/active.conf').read_text())
        self.assertTrue((self.server / 'releases/v0.1.12/app.jar').is_file())
        history = next(self.server.glob('.deploy-history.*'))
        self.assertEqual('blue\n', (history / 'active-slot').read_text())
        self.assertIn(['45'], [e['args'] for e in self.events('sleep')])
        self.assertIn(['stop', 'yuanhub-backend@blue.service'], [e['args'] for e in self.events('systemctl')])

    def test_delayed_drain_is_detached_and_rechecks_active_slot(self):
        self.bootstrap_backend()
        hold = self.root / 'finish-drain'
        result = self.backend('release', DRAIN_HOLD_FILE=str(hold))
        self.assert_ok(result)
        self.assertIn('Blue/green release complete', result.stdout)
        pid_file = self.server / 'state/drain.pid'
        pid, old, target = pid_file.read_text().split()
        self.assertEqual(('blue', 'green'), (old, target))
        os.kill(int(pid), 0)
        self.assertTrue(self.events('setsid'))
        self.assertNotIn(['stop', 'yuanhub-backend@blue.service'], [e['args'] for e in self.events('systemctl')])
        (self.server / 'state/active-slot').write_text('blue\n')
        hold.touch()
        self.wait_for(lambda: not pid_file.exists())
        self.assertNotIn(['stop', 'yuanhub-backend@blue.service'], [e['args'] for e in self.events('systemctl')])
        self.assertIn('Drain abandoned', (self.server / 'state/drain.log').read_text())

    def test_next_release_cancels_pending_drain_and_stops_old_slot_before_start(self):
        self.bootstrap_backend()
        hold = self.root / 'finish-drain'
        self.assert_ok(self.backend('release', DRAIN_HOLD_FILE=str(hold)))
        pid_file = self.server / 'state/drain.pid'
        pending = pid_file.read_text()
        before = self.events('systemctl')
        # Prepare neither cancels the pending drain nor touches live services.
        self.assert_ok(self.backend('prepare'))
        self.assertEqual(pending, pid_file.read_text())
        self.assertEqual(before, self.events('systemctl'))
        self.assert_ok(self.backend('release', RELEASE_VERSION='v0.1.14', TARGET_PORT='8080', DRAIN_SECONDS='0'))
        self.assertFalse(pid_file.exists())
        commands = [e['args'] for e in self.events('systemctl')]
        stop_old = commands.index(['stop', 'yuanhub-backend@blue.service'])
        start_new = commands.index(['restart', 'yuanhub-backend@blue.service'])
        self.assertLess(stop_old, start_new)
        self.assertEqual(1, commands.count(['stop', 'yuanhub-backend@blue.service']))
        self.assertIn(['stop', 'yuanhub-backend@green.service'], commands)
        self.assertEqual('blue\n', (self.server / 'state/active-slot').read_text())

    def test_zero_drain_is_synchronous_and_stop_failure_is_logged(self):
        self.bootstrap_backend()
        self.assert_ok(self.backend('release', DRAIN_SECONDS='0', STOP_FAIL='1'))
        self.assertFalse((self.server / 'state/drain.pid').exists())
        self.assertEqual([], self.events('setsid'))
        self.assertNotIn(['0'], [e['args'] for e in self.events('sleep')])
        self.assertIn('Warning: could not stop yuanhub-backend@blue.service',
                      (self.server / 'state/drain.log').read_text())

    def test_backend_public_failure_rolls_back_prepared_release(self):
        self.bootstrap_backend()
        before = self.active_backend()
        self.assert_ok(self.backend())
        result = self.backend('release', PUBLIC_FAIL='1')
        self.assertNotEqual(0, result.returncode)
        self.assertEqual(before, self.active_backend())
        commands = [e['args'] for e in self.events('systemctl')]
        self.assertIn(['stop', 'yuanhub-backend@green.service'], commands)
        self.assertNotIn(['stop', 'yuanhub-backend@blue.service'], commands)
        self.assertEqual([], self.events('gradlew'))

    def test_backend_incomplete_existing_release_is_preserved(self):
        self.bootstrap_backend()
        release = self.server / 'releases/v0.1.13'
        release.mkdir()
        marker = release / 'important'
        marker.write_text('keep')
        self.assertNotEqual(0, self.backend('release').returncode)
        self.assertEqual('keep', marker.read_text())
        self.assertEqual([], self.events('systemctl'))

    def test_backend_missing_ci_jar_does_not_activate_or_compile(self):
        self.bootstrap_backend()
        self.assert_ok(self.backend())
        before = self.active_backend()
        self.assertNotEqual(0, self.backend('release', PREBUILT_JAR=str(self.root / 'missing.jar')).returncode)
        self.assertEqual(before, self.active_backend())
        self.assertEqual([], self.events('gradlew'))
        self.assertEqual([], self.events('sudo'))

    def test_frontend_prepare_leaves_current_and_reuses_for_activation(self):
        self.bootstrap_frontend()
        self.assert_ok(self.frontend())
        self.assertEqual('releases/old', os.readlink(self.server / 'current'))
        self.assertEqual('old frontend', (self.server / 'releases/old/index.html').read_text())
        meta = json.loads((self.server / ('releases/0.0.1-beta.20-' + self.sha) / 'deploy-meta.json').read_text())
        self.assertEqual(self.sha, meta['commit'])
        self.assertEqual(self.env['API_BASE'], meta['apiBase'])
        self.assert_ok(self.frontend())
        self.assert_ok(self.frontend('release'))
        self.assertEqual(b'ready', self.frontend('probe').stdout.strip())
        self.assertEqual('releases/0.0.1-beta.20-' + self.sha, os.readlink(self.server / 'current'))
        self.assertEqual('releases/old', os.readlink(next(self.server.glob('.switch.*')) / 'previous'))
        self.assertEqual('old frontend', (self.server / 'releases/old/index.html').read_text())

    def test_frontend_entry_rejects_untrusted_settings_and_header(self):
        entry = runpy.run_path(str(ROOT / 'scripts/deploy/frontend_entry.py'))
        policy = {k: self.env[k] for k in entry['POLICY']}
        settings = dict(policy, DEPLOY_PHASE='probe', REQUESTED_COMMIT=self.sha,
                        RELEASE_TAG='frontend/v1.2.3', FRONTEND_SITE_REVISION='')
        request = dict(mode='push', source='', settings=settings, tools=entry['tools_digest']())
        for change in (dict(FRONTEND_ROOT=str(self.root)), dict(API_BASE='https://other.invalid'), dict(LD_PRELOAD='x')):
            data = json.dumps(dict(request, settings=settings | change)).encode() + b'\n'
            with self.assertRaisesRegex(ValueError, 'policy'):
                entry['read_request'](io.BytesIO(data), policy)
        data = json.dumps(dict(request, tools='0'*64)).encode() + b'\n'
        with self.assertRaisesRegex(ValueError, 'reinstall'):
            entry['read_request'](io.BytesIO(data), policy)
        with self.assertRaisesRegex(ValueError, 'oversized'):
            entry['read_request'](io.BytesIO(b' ' * entry['MAX_LINE'] + b'\n'), policy)

    def test_frontend_push_streams_archive_after_header(self):
        transfer = self.pull_fixture()
        self.env.update(TRANSFER_MODE='push', REQUESTED_MODE='push')
        (self.root / 'frontend.tar.gz').rename(self.root / 'frontend-dist.tar.gz')
        for key in ('DEPLOY_HOST', 'DEPLOY_PORT', 'DEPLOY_USER', 'DEPLOY_KEY', 'DEPLOY_KNOWN_HOSTS'):
            self.assertNotEqual(transfer('probe', **{key: ''}).returncode, 0)
        self.assertEqual([], self.events('ssh'))
        for mode in ['probe', 'prepare', 'probe', 'release']:
            result = transfer(mode)
            self.assert_ok(result)
            if mode == 'prepare':
                self.assertEqual('releases/old', os.readlink(self.server / 'current'))
        self.assertIn('bytes in', (self.root / 'summary').read_text())
        self.assertEqual([], self.events('ssh-keyscan'))
        self.assertEqual('fixture frontend', (self.server / 'current/assets/app.js').read_text())

    def test_frontend_changed_config_preserves_prepared_release(self):
        self.bootstrap_frontend()
        self.assert_ok(self.frontend())
        release = self.server / ('releases/0.0.1-beta.20-' + self.sha)
        before = (release / 'deploy-meta.json').read_bytes()
        self.assertNotEqual(0, self.frontend('release', API_BASE='https://new.invalid/api').returncode)
        self.assertEqual(before, (release / 'deploy-meta.json').read_bytes())
        self.assertEqual('releases/old', os.readlink(self.server / 'current'))

    def test_frontend_incomplete_existing_release_is_preserved(self):
        self.bootstrap_frontend()
        release = self.server / ('releases/0.0.1-beta.20-' + self.sha)
        release.mkdir()
        marker = release / 'important'
        marker.write_text('keep')
        self.assertNotEqual(0, self.frontend('release').returncode)
        self.assertEqual('keep', marker.read_text())
        self.assertEqual('releases/old', os.readlink(self.server / 'current'))

    def test_frontend_legacy_deployed_metadata_can_be_released_again(self):
        self.bootstrap_frontend()
        self.assert_ok(self.frontend())
        self.assert_ok(self.frontend('release'))
        path = self.server / 'current/deploy-meta.json'
        meta = json.loads(path.read_text())
        del meta['apiBase']
        path.write_text(json.dumps(meta, separators=(',', ':')))
        self.assert_ok(self.frontend('release'))
        self.assertEqual([], self.events('npm'))

    def test_frontend_reuses_matching_legacy_candidate_without_build(self):
        self.bootstrap_frontend()
        release = self.server / 'releases/0.0.1-beta.20'
        (release / 'assets').mkdir(parents=True)
        (release / 'assets/app.js').write_text('old candidate')
        (release / 'index.html').write_text('old candidate')
        (release / 'sw.js').write_text('old worker')
        (release / 'deploy-meta.json').write_text(json.dumps({
            'version': '0.0.1-beta.20', 'commit': self.sha, 'apiBase': self.env['API_BASE']
        }, separators=(',', ':')))
        self.assert_ok(self.frontend('release'))
        self.assertEqual('releases/0.0.1-beta.20', os.readlink(self.server / 'current'))
        self.assertEqual([], self.events('npm'))

    def test_both_servers_preserve_artifacts_with_wrong_commit_metadata(self):
        self.bootstrap_frontend()
        for prepare, version in ((self.backend, 'v0.1.13'),
                                 (self.frontend, '0.0.1-beta.20-' + self.sha)):
            with self.subTest(version=version):
                self.assert_ok(prepare())
                path = self.server / 'releases' / version / 'deploy-meta.json'
                meta = json.loads(path.read_text())
                meta['commit'] = 'a' * 40
                path.write_text(json.dumps(meta, separators=(',', ':')))
                before = path.read_bytes()
                self.assertNotEqual(0, prepare().returncode)
                self.assertEqual(before, path.read_bytes())
        self.assertEqual('releases/old', os.readlink(self.server / 'current'))

    def test_frontend_truncated_upload_preserves_current(self):
        self.bootstrap_frontend()
        self.assertEqual(b'missing', self.frontend('probe').stdout.strip())
        self.assertNotEqual(0, self.frontend('release').returncode)
        self.assertNotEqual(0, self.frontend(TRUNCATE_UPLOAD=True).returncode)
        self.assertEqual('releases/old', os.readlink(self.server / 'current'))
        self.assertFalse((self.server / ('releases/0.0.1-beta.20-' + self.sha)).exists())

    def test_frontend_refuses_overwriting_active_release_on_config_change(self):
        self.bootstrap_frontend()
        self.assert_ok(self.frontend())
        self.assert_ok(self.frontend('release'))
        before = (self.server / 'current/deploy-meta.json').read_bytes()
        result = self.frontend(API_BASE='https://new.invalid/api')
        self.assertNotEqual(0, result.returncode)
        self.assertIn(b'Refusing to replace', result.stderr)
        self.assertEqual(before, (self.server / 'current/deploy-meta.json').read_bytes())


if __name__ == '__main__':
    unittest.main()
