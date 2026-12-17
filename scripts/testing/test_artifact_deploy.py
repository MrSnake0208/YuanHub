"""Exercise artifact installation in owned directories; never connect to a server."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
SHA = 'a' * 40


class PullTransferTest(unittest.TestCase):
    def test_primary_timeout_retries_complete_range_and_verifies_file(self):
        from scripts.deploy import download_artifact as pull
        primary, alternate = pull.MIRRORS
        payload = b'x' * pull.PROBE + b'next range' * 4
        args = argparse.Namespace(run_id=12, artifact_id=123, size=len(payload), timeout=10, mirror=None,
                                  ordered_mirrors=True, workers=4, part_mib=4,
                                  sha256=hashlib.sha256(payload).hexdigest())
        downloader = pull.Downloader(args)
        requests = []

        def request(host, start, stop, write_at, probe=False):
            if probe:
                write_at(start, payload[:stop])
                return 1 if host == primary else 0.1
            requests.append((host, start, stop))
            if host == primary and start == pull.PROBE:
                write_at(start, b'broken')
                raise pull.DownloadError('timeout')
            write_at(start, payload[start:stop])
            return 1

        with patch.object(downloader, 'request', side_effect=request):
            result = downloader.run(io.BytesIO())
        self.assertEqual([r for r in requests if r[1] == pull.PROBE],
                         [(h, pull.PROBE, pull.PROBE + 10) for h in (primary, alternate)])
        self.assertEqual(len(requests), 5)  # Four ranges, one retry.
        self.assertEqual((result['retries'], result['sha256']), (1, args.sha256))


class ArtifactTransferTest(unittest.TestCase):
    def setUp(self):
        artifacts = ROOT / '.test-artifacts'
        artifacts.mkdir(exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(dir=artifacts)
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.site = self.root / 'site'

        tools = self.root / 'tools'
        tools.mkdir()
        proxy = tools / 'proxy'
        proxy.write_text('''#!/usr/bin/env python3
import os, pathlib, shutil, subprocess, sys
tool = pathlib.Path(sys.argv[0]).name
if tool == 'ssh-keyscan':
    print('fixture known host')
elif tool == 'ssh-keygen':
    pass
elif tool == 'ssh':
    sys.exit(subprocess.run(['bash', '-c', sys.argv[-1]]).returncode)
elif tool == 'rsync':
    assert '--bwlimit=4096' in sys.argv and '--no-whole-file' in sys.argv
    assert '--copy-dest=' + os.environ['BASIS'] in sys.argv
    dest = pathlib.Path(sys.argv[-1].split(':', 1)[1])
    for path in sys.argv[-3:-1]:
        shutil.copyfile(path, dest / pathlib.Path(path).name)
    if os.environ.get('FAIL_DELTA'):
        (dest / 'app.jar').write_bytes(b'partial')
        sys.exit(1)
    if os.environ.get('CORRUPT_DELTA'):
        (dest / os.environ['CORRUPT_DELTA']).write_bytes(b'broken')
elif tool == 'scp':
    if os.environ.get('FAIL_UPLOAD'):
        sys.exit(1)
    destination = sys.argv[-1].split(':', 1)[1]
    shutil.copyfile(sys.argv[-2], destination)
    if os.environ.get('CORRUPT_UPLOAD'):
        with open(destination, 'ab') as stream:
            stream.write(b'corrupt')
''')
        proxy.chmod(0o755)
        for name in ['ssh-keyscan', 'ssh-keygen', 'ssh', 'scp', 'rsync']:
            (tools / name).symlink_to(proxy)
        bundle = self.root / 'bundle'
        bundle.mkdir()
        marker = self.root / 'installed'
        (bundle / 'payload').mkdir()
        (bundle / 'payload/app.jar').write_bytes(b'new jar')
        (bundle / 'deploy.sh').write_text(f'cp "$PREBUILT_JAR" "{marker}"\n')
        summary = self.root / 'summary'
        self.env = dict(os.environ, PATH=str(tools)+os.pathsep+os.environ['PATH'],
                   DEPLOY_HOST='fixture', DEPLOY_USER='fixture', DEPLOY_PORT='22', DEPLOY_KEY='fixture',
                   RELEASE_ROOT=str(self.site), RELEASE_COMMIT=SHA, BUNDLE_DIR=str(bundle),
                   GITHUB_RUN_ID='1', GITHUB_RUN_ATTEMPT='1', GITHUB_STEP_SUMMARY=str(summary),
                   COMPONENT='backend', DEPLOY_PHASE='prepare')
        self.marker, self.summary = marker, summary

    def transfer(self, attempt, **env):
        return subprocess.run(['bash', str(ROOT / 'scripts/deploy/transfer-release.sh')],
                              env=dict(self.env, GITHUB_RUN_ATTEMPT=str(attempt), **env),
                              capture_output=True, text=True, timeout=15)

    def test_config_uses_active_jar_without_upload_or_pull(self):
        deploy = self.root / 'backend/deploy'
        deploy.mkdir(parents=True)
        (deploy / 'blue-green-deploy.sh').write_text(
            'set -eu\n'
            'test "$DEPLOY_PHASE" = config\n'
            'test -z "${PREBUILT_JAR:-}${PULL_KEY:-}"\n'
            'printf "%s %s" "$EXPECTED_JAR_SHA256" "$FEATURE_FINGERPRINT"\n'
        )
        digest, fingerprint = '1' * 64, 'sha256:' + '2' * 64
        for mode in ('push', 'pull'):
            env = dict(self.env, DEPLOY_PHASE='config', BACKEND_ROOT=str(self.site), TRANSFER_MODE=mode,
                       RELEASE_VERSION='v1.0.0', BACKEND_URL='https://example.com', EXPECTED_JAR_SHA256=digest,
                       FEATURE_FINGERPRINT=fingerprint, FAIL_UPLOAD='1')
            env.pop('BUNDLE_DIR', None)
            result = subprocess.run(['bash', str(ROOT / 'scripts/deploy/transfer-release.sh')],
                                    cwd=self.root, env=env, capture_output=True, text=True, timeout=15)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(), f'{digest} {fingerprint}')
            self.assertFalse((self.site / '.incoming').exists())

    def test_transfer_checks_integrity_before_install_and_reports_duration(self):
        for attempt, flag in enumerate(['FAIL_UPLOAD', 'CORRUPT_UPLOAD', ''], 1):
            result = self.transfer(attempt, **({flag: '1'} if flag else {}))
            if flag:
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(self.marker.exists())
            else:
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(self.marker.read_bytes(), b'new jar')
                self.assertIn('Upload:', self.summary.read_text())
                self.assertTrue((self.site / '.incoming/1-3/bundle.tar.gz').is_file())
                self.assertTrue((self.site / '.incoming/1-2/bundle.tar.gz').is_file())

    def test_delta_verifies_both_files_and_falls_back_without_modifying_active_jar(self):
        basis = self.site / 'releases/v1.0.0'
        for directory in (basis, self.site / 'state', self.site / 'slots'):
            directory.mkdir(parents=True)
        jar = basis / 'app.jar'
        jar.write_bytes(b'old jar')
        (self.site / 'state/active-slot').write_text('green\n')
        (self.site / 'slots/green.env').write_text(f'YUANHUB_JAR={jar}\n')
        self.env['BASIS'] = str(basis)
        for attempt, name in enumerate(('app.jar', 'deploy.sh'), 1):
            result = self.transfer(attempt, CORRUPT_DELTA=name)
            self.assertIn('method=rsync', result.stdout)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse(self.marker.exists())
        for attempt, method in ((3, 'rsync'), (4, 'scp')):
            result = self.transfer(attempt, FAIL_DELTA='1' if method == 'scp' else '')
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn('method=' + method, result.stdout)
            self.assertEqual(self.marker.read_bytes(), b'new jar')
            self.assertEqual(jar.read_bytes(), b'old jar')
            self.marker.unlink()


class BlueGreenMemoryTest(unittest.TestCase):
    def setUp(self):
        from scripts.testing.test_server_prebuild import PROXY

        artifacts = ROOT / '.test-artifacts'
        artifacts.mkdir(exist_ok=True)
        temp = tempfile.TemporaryDirectory(dir=artifacts)
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        for name in ('bin', 'slots', 'state', 'shared', 'nginx', 'releases/v1.0.0'):
            (self.root / name).mkdir(parents=True)
        tools = self.root / 'bin'
        for name in ('java', 'curl', 'nginx', 'sudo', 'setsid', 'flock', 'sleep'):
            self.tool(name, '#!' + sys.executable + '\n' + PROXY)
        self.tool('awk', '''#!/bin/sh
test "$2" = /proc/meminfo || exit 1
exec "$REAL_AWK" "$1" "$BACKEND_ROOT/meminfo"
''')
        self.tool('systemctl', '''#!/bin/sh
echo "$*" >> "$BACKEND_ROOT/commands"
case "$1" in
  list-units)
    echo "yuanhub-backend@blue.service loaded active running"
    echo "yuanhub-backend@green.service loaded active running"
    if [ -n "$EXTRA_SLOT" ]; then echo "yuanhub-backend@extra.service loaded active running"; fi ;;
  show) test "$2" = -p && test "$3" = MemoryCurrent && echo 123456 ;;
  stop) test -z "$STOP_FAIL" ;;
  is-active)
    if [ "$2" = --quiet ]; then exit 0; fi
    case "$OLD_STATE" in
      active) echo active ;;
      failed) echo failed; exit 3 ;;
      error) exit 1 ;;
      *) echo inactive; exit 3 ;;
    esac ;;
  restart|reload) exit 0 ;;
  *) exit 1 ;;
esac
''')
        self.state = self.root / 'state'
        self.result = self.state / 'drain-result'
        self.backend_env = self.root / 'shared/backend.env'
        self.backend_env.write_text('YUANHUB_RELEASE_METADATA_TOKEN=fixture-readonly\n')
        (self.root / 'meminfo').write_text('MemFree: 1 kB\nMemAvailable: 524288 kB\n')
        (self.state / 'active-slot').write_text('blue\n')
        (self.root / 'nginx/active.conf').write_text('server 127.0.0.1:8080;\n')
        release = self.root / 'releases/v1.0.0'
        (release / 'app.jar').write_bytes(b'fixture')
        (release / 'deploy-meta.json').write_text(json.dumps(dict(version='v1.0.0', commit=SHA)))
        self.env = dict(PATH=str(tools) + os.pathsep + os.environ['PATH'], REAL_AWK=shutil.which('awk'),
                        SERVER_FIXTURE=str(self.root), BACKEND_ROOT=str(self.root), BACKEND_URL='https://example.com',
                        PREBUILT_JAR=str(release / 'app.jar'), RELEASE_VERSION='v1.0.0', RELEASE_COMMIT=SHA,
                        PRODUCT_VERSION='1', KEEP_RELEASES='0', DRAIN_SECONDS='0',
                        SYSTEMCTL=str(tools / 'systemctl'), NGINX=str(tools / 'nginx'))

    def tool(self, name, script):
        path = self.root / 'bin' / name
        path.write_text(script)
        path.chmod(0o755)

    def deploy(self, **env):
        return subprocess.run(['bash', str(ROOT / 'backend/deploy/blue-green-deploy.sh')],
                              env=dict(self.env, **env), capture_output=True, text=True, timeout=15)

    def test_enforcement_preserves_pending_drain_and_both_slots(self):
        (self.state / 'drain.pid').write_text('99999999 green blue\n')
        (self.root / 'slots/green.env').write_text('original\n')
        with self.backend_env.open('a') as stream:
            stream.write('MEM_ADMISSION_MIN_MB=513\nMEM_ADMISSION_ENFORCE=1\n')
        result = self.deploy()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('MemAvailable=512 MiB below MEM_ADMISSION_MIN_MB=513', result.stderr)
        for slot in ('blue', 'green'):
            self.assertIn(f'yuanhub-backend@{slot}.service MemoryCurrent=123456', result.stderr)
        self.assertNotIn('unexpected active', result.stderr)
        self.assertNotRegex((self.root / 'commands').read_text(), r'stop|restart|reload')
        self.assertEqual((self.state / 'drain.pid').read_text(), '99999999 green blue\n')
        self.assertEqual((self.state / 'active-slot').read_text(), 'blue\n')
        self.assertEqual((self.root / 'slots/green.env').read_text(), 'original\n')
        self.assertEqual((self.root / 'nginx/active.conf').read_text(), 'server 127.0.0.1:8080;\n')
        self.assertFalse(self.result.exists())

    def test_default_logs_memory_and_warns_on_unexpected_slot(self):
        result = self.deploy(EXTRA_SLOT='1')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('MemAvailable=512 MiB MEM_ADMISSION_MIN_MB=unset', result.stdout)
        self.assertIn('yuanhub-backend@blue.service MemoryCurrent=123456', result.stdout)
        self.assertIn('unexpected active service yuanhub-backend@extra.service', result.stderr)
        self.assertNotIn('stop yuanhub-backend@extra', (self.root / 'commands').read_text())
        self.assertRegex(self.result.read_text(), r'^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ slot=blue result=stopped\n$')

    def test_same_version_checks_memory_only_when_activation_is_needed(self):
        (self.root / 'slots/blue.env').write_text('YUANHUB_BACKEND_VERSION=v1.0.0\n')
        env = dict(MEM_ADMISSION_MIN_MB='513', MEM_ADMISSION_ENFORCE='1')
        # The proxy serves the requested version on blue and on the public route.
        retry = self.deploy(TARGET_PORT='8080', **env)
        self.assertEqual(retry.returncode, 0, retry.stderr)
        self.assertFalse((self.root / 'commands').exists())
        # With the old version still serving traffic, the final check must reject.
        activation = self.deploy(**env)
        self.assertNotEqual(activation.returncode, 0)
        self.assertIn('Memory admission refused', activation.stderr)
        self.assertFalse((self.root / 'slots/green.env').exists())
        self.assertNotRegex((self.root / 'commands').read_text(), r'stop|restart|reload')

    def test_low_memory_warns_without_enforcement_and_stop_failure_is_visible(self):
        result = self.deploy(MEM_ADMISSION_MIN_MB='513', STOP_FAIL='1')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('Warning: MemAvailable=512 MiB below', result.stderr)
        self.assertIn('slot=blue result=stop-failed', self.result.read_text())
        self.assertIn('Warning: could not stop', (self.state / 'drain.log').read_text())

    def test_failed_unit_has_exited_even_with_nonzero_is_active_status(self):
        result = self.deploy(OLD_STATE='failed')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('slot=blue result=stopped', self.result.read_text())
        self.assertNotIn('stop-failed', (self.state / 'drain.log').read_text())
        self.assertEqual((self.root / 'commands').read_text().count('is-active yuanhub-backend@blue.service'), 1)

    def test_failed_unit_preserves_stop_command_warning_without_reporting_a_live_jvm(self):
        result = self.deploy(OLD_STATE='failed', STOP_FAIL='1')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('slot=blue result=stopped', self.result.read_text())
        self.assertIn('Warning: stop command failed', (self.state / 'drain.log').read_text())

    def test_threshold_equality_allows_activation_and_polling_is_bounded(self):
        result = self.deploy(MEM_ADMISSION_MIN_MB='512', MEM_ADMISSION_ENFORCE='1', OLD_STATE='active')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('slot=blue result=still-active', self.result.read_text())
        self.assertIn('still-active', (self.state / 'drain.log').read_text())
        commands = (self.root / 'commands').read_text()
        self.assertGreater(commands.count('is-active yuanhub-backend@blue.service'), 1)
        self.assertEqual(commands.count('stop yuanhub-backend@blue.service'), 1)
        self.assertNotIn('kill', commands)

    def test_missing_meminfo_allows_start_and_failed_probe_is_not_stopped(self):
        (self.root / 'meminfo').unlink()
        result = self.deploy(MEM_ADMISSION_MIN_MB='513', MEM_ADMISSION_ENFORCE='1', OLD_STATE='error')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('Warning: cannot read MemAvailable', result.stderr)
        self.assertIn('result=stop-failed', self.result.read_text())

    def test_prepare_skips_admission_and_background_drain_replaces_stale_result(self):
        result = self.deploy(DEPLOY_PHASE='prepare', MEM_ADMISSION_MIN_MB='513', MEM_ADMISSION_ENFORCE='1')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.root / 'commands').exists())
        self.result.write_text('previous result=stopped\n')
        hold = self.root / 'finish'
        try:
            result = self.deploy(DRAIN_SECONDS='45', DRAIN_HOLD_FILE=str(hold))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn('slot=blue result=draining', self.result.read_text())
        finally:
            hold.touch()
            deadline = time.monotonic() + 5
            while (self.state / 'drain.pid').exists() and time.monotonic() < deadline:
                time.sleep(0.01)
        self.assertFalse((self.state / 'drain.pid').exists())
        self.assertIn('slot=blue result=stopped', self.result.read_text())


if __name__ == '__main__':
    unittest.main()
