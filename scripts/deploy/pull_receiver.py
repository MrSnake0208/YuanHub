"""Run on the deployment host from a trusted SSH stream, never from a mirror."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

TOOLS = Path(__file__).resolve().parent


def download(source, component, folder):
    archive = folder / 'artifact.zip'
    subprocess.run([sys.executable, '-I', '-B', str(TOOLS / 'download_artifact.py'),
                    '--run-id', str(source['run']), '--artifact-id', str(source['id']),
                    '--size', str(source['size']), '--sha256', source['digest'],
                    '--ordered-mirrors', '--workers', '4', '--part-mib', '4', '--output', str(archive)], check=True)
    # The outer Actions ZIP is verified before parsing. Only copy the expected
    # file into a fixed path, never extract archive-supplied paths or scripts.
    payload = folder / ('frontend-dist.tar.gz' if component == 'frontend' else 'app.jar')
    with zipfile.ZipFile(archive) as bundle:
        entries = bundle.infolist()
        if len(entries) != 1:
            raise ValueError('Expected one release file')
        entry = entries[0]
        if component == 'frontend':
            valid = entry.filename == payload.name
        else:
            valid = (Path(entry.filename).name == entry.filename and entry.filename.endswith('.jar')
                     and not entry.filename.endswith('-plain.jar'))
        if not valid or not 0 < entry.file_size <= 1024**3:
            raise ValueError('Unexpected release payload')
        with bundle.open(entry) as stream, payload.open('xb') as output:
            shutil.copyfileobj(stream, output)
    return payload


def checksum(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def receive(component, source, settings):
    phase, commit = settings['DEPLOY_PHASE'], settings['REQUESTED_COMMIT']
    tag = settings['RELEASE_TAG']
    if (component not in ('frontend', 'backend') or phase not in ('prepare', 'release')
            or not re.fullmatch('[a-f0-9]{40}', commit)
            or not re.fullmatch(component + r'/v\d+\.\d+\.\d+(?:-[A-Za-z0-9.]+)?', tag)):
        raise ValueError('Invalid pull candidate')
    version = tag.split('/v')[1]
    root = Path(settings[component.upper() + '_ROOT'])
    if not root.is_absolute() or root == Path('/'):
        raise ValueError('Invalid release root')
    key = hashlib.sha256(json.dumps([source, tag, commit], sort_keys=True).encode()).hexdigest()
    env = dict(os.environ, **settings, PULL_KEY=key)
    with tempfile.TemporaryDirectory() as tmp:
        payload = download(source, component, Path(tmp)) if phase == 'prepare' else None
        if component == 'frontend':
            cmd = [sys.executable, '-I', '-B', str(TOOLS / 'frontend-receiver.py'),
                   phase, str(root), version, commit, settings['API_BASE']]
            if payload:
                cmd.append(checksum(payload))
            cmd.append(settings['KEEP_RELEASES'])
            cmd.append(settings.get('FRONTEND_SITE_REVISION', ''))
            with (payload or Path(os.devnull)).open('rb') as stream:
                subprocess.run(cmd, env=env, stdin=stream, check=True)
            return

        directory = root / 'releases' / f'v{version}-p{key}'
        jar = payload or directory / 'app.jar'
        if directory.is_symlink() or jar.is_symlink() or not jar.is_file():
            raise ValueError('Missing or invalid prepared JAR')
        digest = checksum(jar)
        if phase == 'release':
            meta = json.loads((directory / 'deploy-meta.json').read_bytes())
            if (meta.get('jarSha256') != digest or meta.get('commit') != commit
                    or meta.get('version') != 'v' + version):
                raise ValueError('Prepared JAR changed; prepare again')
        with zipfile.ZipFile(jar) as bundle:
            git = bundle.read('BOOT-INF/classes/git.properties').decode().splitlines()
            build = bundle.read('META-INF/build-info.properties').decode().splitlines()
        if 'git.commit.id=' + commit not in git or 'build.version=' + version not in build:
            raise ValueError('JAR does not match the frozen commit and version')
        env.update(PREBUILT_JAR=str(jar), RELEASE_COMMIT=commit, RELEASE_VERSION='v' + version,
                   PULL_JAR_SHA256=digest)
        subprocess.run(['bash', str(TOOLS / 'blue-green-deploy.sh')], env=env, check=True)


if __name__ == '__main__':
    receive(**json.loads(sys.argv[1]))
