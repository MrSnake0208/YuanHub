"""Exercise artifact installation in owned directories; never connect to a server."""
import argparse
import hashlib
import io
import os
from pathlib import Path
import subprocess
import tempfile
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


if __name__ == '__main__':
    unittest.main()
