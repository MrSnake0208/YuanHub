"""Offline deployment checks. No service, network or production data access."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest
from zipfile import ZipFile

HERE = Path(__file__).resolve().parents[2] / 'backend/deploy'
GUARD = runpy.run_path(str(HERE / "feature-guard.py"))
MANIFEST = (HERE.parent / "src/main/resources/yuanhub/feature-settings.tsv").read_text()
PRESET = "YUANHUB_FEATURE_PRESET=full\n"
PROXY = r"""
import fcntl, json, os, pathlib, runpy, subprocess, sys
root = pathlib.Path(os.environ["BACKEND_ROOT"])
tool = pathlib.Path(sys.argv[0]).name
args = sys.argv[1:]
guard = root / 'shared/bin/feature-guard.py'
if tool == 'flock':
    fcntl.flock(int(args[-1]), fcntl.LOCK_EX | fcntl.LOCK_NB)
elif tool == 'java':
    print('openjdk version "21.0.1"')
elif tool == 'sudo':
    assert pathlib.Path(args[1]).parent == root / "bin"
    sys.exit(subprocess.call(args[1:]))
elif tool == 'systemctl':
    slot = 'green' if 'green' in args[-1] else 'blue'
    if args[0] == 'show':
        print('inactive' if 'ActiveState' in args else f'{guard} start {root} {slot} {root}/slots/{slot}.features.env')
    elif args[0] == 'restart':
        env = dict(os.environ)
        for path in ['shared/backend.env', f'slots/{slot}.env', f'slots/{slot}.features.env']:
            env.update(line.split('=', 1) for line in (root/path).read_text().splitlines() if line)
        subprocess.run([sys.executable, '-I', guard, 'start', root, slot], env=env, check=True, close_fds=True)
        if os.environ.get('BREAK_PROMOTION'):
            candidate = next((root / 'history').glob('2*/candidate.env'))
            candidate.unlink()
            candidate.write_text('YUANHUB_FEATURE_PRESET=core\n')
        if os.environ.get('SWAP_NEXT'):
            (root/'shared/features.env.next').write_text('YUANHUB_FEATURE_PRESET=core\n')
elif tool == 'curl':
    url = args[-1]
    if 'readiness' in url:
        print('{"status":"UP"}')
    elif 'beta/status' in url:
        print('{}')
    else:
        assert sys.stdin.readline().strip() == 'X-Release-Metadata: fixture'
        if url.startswith('https:'):
            url = (root/'nginx/active.conf').read_text() if not os.environ.get('FAIL_PUBLIC') else ':8080'
        slot = 'green' if ':8081' in url else 'blue'
        module = {} if os.environ.get('LEGACY') else runpy.run_path(str(guard))
        config = None
        if module:
            profile = module['read_env'](root/'shared/backend.env', 'backend').get('YUANHUB_INSTANCE_PROFILE')
            config = module['resolve'](profile, module['read_env'](root/f'slots/{slot}.features.env', 'features', optional=True))
        print(json.dumps(dict(data=dict(backend_version='v0.1.100', backend_commit='b'*40, feature_config=config))))
elif tool not in ('nginx', 'sleep'):
    raise AssertionError(tool)
"""


class FeatureGuardTest(unittest.TestCase):
    def setUp(self):
        artifacts = HERE.parents[1] / ".test-artifacts"
        artifacts.mkdir(exist_ok=True)
        tmp = tempfile.TemporaryDirectory(dir=artifacts)
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for name in ("shared/bin", "state", "nginx", "slots", "bin", "history", "releases/v0.1.100"):
            (self.root / name).mkdir(parents=True)
        for name in ("flock", "java", "sudo", "systemctl", "nginx", "curl", "sleep"):
            proxy = self.root / "bin" / name
            proxy.write_text("#!" + sys.executable + "\n" + PROXY)
            proxy.chmod(0o755)
        self.guard = Path(shutil.copy(HERE / "feature-guard.py", self.root / "shared/bin"))
        self.jar = self.root / "releases/v0.1.100/app.jar"
        with ZipFile(self.jar, "w") as jar:
            jar.writestr(GUARD["MANIFEST"], MANIFEST)
        self.env = dict(PATH=str(self.root / "bin") + os.pathsep + os.defpath,
                        BACKEND_ROOT=str(self.root), RELEASE_VERSION="v0.1.100", RELEASE_COMMIT="b"*40,
                        DRAIN_SECONDS="0", BACKEND_URL="https://example.invalid", DEPLOY_PHASE="config",
                        EXPECTED_JAR_SHA256=hashlib.sha256(self.jar.read_bytes()).hexdigest())
        (self.root / "slots/blue.env").write_text(f"YUANHUB_JAR={self.jar}\nYUANHUB_PRODUCT_VERSION=1\n")
        (self.root / "shared/backend.env").write_text("YUANHUB_INSTANCE_PROFILE=controlled\nYUANHUB_RELEASE_METADATA_TOKEN=fixture\n")
        (self.root / "nginx/active.conf").write_text("server 127.0.0.1:8080;\n")
        self.active = self.root / "state/active-slot"
        self.active.write_text("blue\n")
        self.current = self.root / "shared/features.env"
        self.next = self.root / "shared/features.env.next"
        self.next.write_text(PRESET)
        self.run_command([sys.executable, "-I", self.guard, "initialize", self.root, self.fingerprint()])

    def run_command(self, command, ok=True, **env):
        result = subprocess.run(command, env=dict(self.env, **env), capture_output=True, text=True, timeout=30)
        self.assertEqual(ok, result.returncode == 0, result.stdout + result.stderr)
        return result

    def fingerprint(self):
        return "sha256:" + hashlib.sha256(b"".join(sorted(self.next.read_bytes().splitlines(True)))).hexdigest()

    def deploy(self, ok=True, **env):
        if "FEATURE_FINGERPRINT" not in env:
            env["FEATURE_FINGERPRINT"] = self.fingerprint()
        return self.run_command(["bash", HERE / "blue-green-deploy.sh"], ok, **env)

    def test_config_freeze_promotion_and_old_slot_refusal(self):
        self.next.write_text(PRESET + "YUANHUB_FEATURE_SAMPLE_POSTS=true\n")
        approved = self.next.read_text()
        for name in ("v0.0.1", "v0.0.2"):
            (self.root / "releases" / name).mkdir()
        result = self.deploy(SWAP_NEXT="1", KEEP_RELEASES="1")
        self.assertEqual(sorted(p.name for p in (self.root / "releases").iterdir()),
                         ["v0.0.1", "v0.0.2", "v0.1.100"])
        self.assertIn("changed after approval", result.stderr)
        self.assertEqual(self.current.read_text(), approved)
        self.assertEqual(self.active.read_text(), "green\n")
        self.assertFalse((self.root / "shared/features.env.applying").exists())
        self.run_command([sys.executable, "-I", self.guard, "active", self.root, "blue"], False)
        self.next.write_text(approved)
        self.assertIn("already active", self.deploy().stdout)

    def test_bad_digest_or_candidate_does_not_write_slot(self):
        self.deploy(False, EXPECTED_JAR_SHA256="0"*64)
        self.deploy(False, FEATURE_FINGERPRINT="empty")
        metadata = self.jar.with_name("deploy-meta.json")
        metadata.write_text(json.dumps(dict(jarSha256="0"*64)))
        self.deploy(False)
        metadata.unlink()
        for bad in ("", PRESET*2, PRESET.replace("full", '"full"'), PRESET+"YUANHUB_FEATURE_X=true\n",
                    PRESET+"YUANHUB_FEATURE_SAMPLE_POSTS=\n", PRESET+"YUANHUB_INSTANCE_PROFILE=controlled\n"):
            self.next.write_text(bad)
            self.deploy(False)
        self.assertFalse((self.root / "slots/green.env").exists())
        self.assertEqual(self.current.read_text(), PRESET)

    def test_install_preflight_rejects_ambiguous_and_misplaced_env_without_disclosing_values(self):
        command = [sys.executable, "-I", self.guard, "check-install", self.root]
        self.run_command(command)
        # Bootstrap can stream the installer even when the user cannot read the checkout.
        streamed = subprocess.run([sys.executable, "-I", "-", "check-install", self.root],
                                  env=self.env, input=self.guard.read_bytes(), capture_output=True, timeout=10)
        self.assertEqual(streamed.returncode, 0, streamed.stderr)
        backend = self.root / "shared/backend.env"
        base = backend.read_text()
        for bad in ('API_KEY="sensitive"', 'API_KEY= sensitive', 'API_KEY=',
                    'API_KEY=sensitive\nAPI_KEY=duplicate', 'YUANHUB_FEATURE_PRESET=core'):
            backend.write_text(base + bad + "\n")
            result = self.run_command(command, False)
            self.assertNotIn("sensitive", result.stderr + result.stdout)
        backend.write_text(base)
        (self.root / "slots/green.env").write_text("YUANHUB_INSTANCE_PROFILE=controlled\n")
        self.run_command(command, False)
        self.assertEqual(self.active.read_text(), "blue\n")
        self.assertEqual(self.current.read_text(), PRESET)

    def test_unlocked_applying_file_cannot_authorize_an_old_slot(self):
        snapshot = self.root / "slots/blue.features.env"
        self.next.write_text(PRESET + "YUANHUB_FEATURE_SAMPLE_POSTS=true\n")
        marker = self.root / "shared/features.env.applying"
        marker.write_text(f"# blue {self.jar} {self.fingerprint()}\n" + self.next.read_text())
        self.next.replace(snapshot)
        result = self.run_command([sys.executable, "-I", self.guard, "start", self.root, "blue"], False,
                                  YUANHUB_JAR=str(self.jar), YUANHUB_INSTANCE_PROFILE="controlled",
                                  YUANHUB_FEATURE_PRESET="full", YUANHUB_FEATURE_SAMPLE_POSTS="true")
        self.assertIn("abandoned candidate", result.stderr)

    def test_public_failure_preserves_active_snapshot(self):
        self.next.write_text(PRESET+"YUANHUB_FEATURE_EXTERNAL_ANALYSIS=true\n")
        self.deploy(False, FAIL_PUBLIC="1")
        self.assertEqual(self.active.read_text(), "blue\n")
        self.assertEqual(self.current.read_text(), PRESET)
        self.assertIn(":8080", (self.root / "nginx/active.conf").read_text())
        self.assertFalse((self.root / "shared/features.env.applying").exists())

    def test_post_verification_promotion_failure_rolls_back(self):
        self.next.write_text(PRESET+"YUANHUB_FEATURE_EXTERNAL_ANALYSIS=true\n")
        result = self.deploy(False, BREAK_PROMOTION="1")
        self.assertIn("Public cutover verified", result.stdout)
        self.assertIn("approved fingerprint changed", result.stderr)
        self.assertEqual(self.active.read_text(), "blue\n")
        self.assertEqual(self.current.read_text(), PRESET)
        self.assertIn(":8080", (self.root / "nginx/active.conf").read_text())
        self.assertFalse((self.root / "shared/features.env.applying").exists())

    def test_missing_history_or_marker_is_not_unmanaged(self):
        (self.root / "state/features-managed").unlink()
        self.deploy(False)
        self.current.unlink()
        with self.assertRaises(SystemExit):
            GUARD["current"](self.root, None)

    def use_unconfigured_instance(self):
        self.current.unlink()
        (self.root / "state/features-managed").unlink()
        (self.root / "slots/blue.features.env").unlink()
        (self.root / "history").rename(self.root / "unused-test-history")
        (self.root / "history").mkdir()
        (self.root / "shared/backend.env").write_text("YUANHUB_RELEASE_METADATA_TOKEN=fixture\n")

    def test_uncontrolled_first_configuration_and_return_to_defaults(self):
        self.use_unconfigured_instance()
        (self.root / "history").chmod(0o2750)
        self.next.write_text("YUANHUB_FEATURE_EXTERNAL_ANALYSIS=false\n")
        self.deploy()
        self.assertEqual(self.current.read_text(), self.next.read_text())
        self.assertEqual(self.current.resolve().parent.stat().st_mode & 0o077, 0o050)
        self.assertEqual(self.current.stat().st_mode & 0o777, 0o440)
        self.assertEqual(self.active.read_text(), "green\n")
        self.next.write_text("")
        self.deploy(FEATURE_FINGERPRINT="empty")
        self.assertEqual(self.active.read_text(), "blue\n")
        self.assertEqual(self.current.read_text(), "")
        self.assertFalse(GUARD["current"](self.root, None)[0])
        self.assertTrue((self.root / "state/features-managed").is_symlink())
        self.run_command([sys.executable, "-I", self.guard, "active", self.root, "green"], False)

    def test_ordinary_release_and_unconfigured_legacy_compatibility(self):
        release = dict(DEPLOY_PHASE="release", PREBUILT_JAR=str(self.jar), PRODUCT_VERSION="1")
        self.assertIn("already active", self.deploy(**release).stdout)
        self.guard.unlink()
        self.deploy(False, **release)
        self.use_unconfigured_instance()
        self.next.unlink()
        backend = self.root / "shared/backend.env"
        backend.write_text('YUANHUB_RELEASE_METADATA_TOKEN=fixture\nEMPTY=\nQUOTED="a#b"\n')
        self.assertIn("already active", self.deploy(LEGACY="1", FEATURE_FINGERPRINT="", **release).stdout)
        backend.write_text(PRESET)
        self.deploy(False, LEGACY="1", FEATURE_FINGERPRINT="", **release)

    def test_guarded_prepare_reuses_pull_artifact_without_contacting_services(self):
        key = "a" * 64
        directory = self.root / ("releases/v0.1.100-p" + key)
        directory.mkdir()
        jar = directory / "app.jar"
        shutil.copy(self.jar, jar)
        metadata = dict(commit="b"*40, version="v0.1.100", jarSha256=self.env["EXPECTED_JAR_SHA256"])
        (directory / "deploy-meta.json").write_text(json.dumps(metadata))
        result = self.deploy(DEPLOY_PHASE="prepare", PULL_KEY=key, PREBUILT_JAR=str(jar),
                             PULL_JAR_SHA256=metadata["jarSha256"])
        self.assertIn("Reusing CI release", result.stdout)
        self.assertFalse((self.root / "slots/green.env").exists())

    def test_partial_or_old_jar_and_profile_drift(self):
        for manifest in ("", "\n".join(MANIFEST.splitlines()[:-1])):
            with ZipFile(self.jar, "w") as jar:
                if manifest:
                    jar.writestr(GUARD["MANIFEST"], manifest)
            with self.assertRaises(SystemExit):
                GUARD["check_slot"](self.root, "blue", "controlled", {"YUANHUB_FEATURE_PRESET": "full"})
        with self.assertRaises(SystemExit):
            GUARD["current"](self.root, None)


if __name__ == "__main__":
    unittest.main()
