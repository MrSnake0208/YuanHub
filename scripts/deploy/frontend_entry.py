"""Forced SSH command. Only the installed tools and local policy are trusted."""
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import stat
import sys
from urllib.parse import urlsplit

TOOLS = Path(__file__).resolve().parent
FILES = ('frontend_entry.py', 'download_artifact.py', 'pull_receiver.py', 'frontend-receiver.py')
CONFIG = 'frontend.json'
MAX_LINE = 8192
POLICY = ('FRONTEND_ROOT', 'API_BASE', 'KEEP_RELEASES')


def tools_digest(directory=TOOLS):
    digest = hashlib.sha256()
    for name in FILES:
        digest.update(name.encode() + b'\0')
        digest.update(hashlib.sha256((directory / name).read_bytes()).digest())
    return digest.hexdigest()


def trusted(path, directory=False):
    info = path.lstat()
    expected = stat.S_ISDIR if directory else stat.S_ISREG
    if not expected(info.st_mode) or info.st_uid != 0 or info.st_mode & 0o022:
        raise ValueError(f'Expected root-owned, non-writable installation: {path}')


def validate_policy(policy):
    root = Path(policy['FRONTEND_ROOT'])
    api = urlsplit(policy['API_BASE'])
    if (not root.is_absolute() or root == Path('/') or str(root.resolve(strict=True)) != policy['FRONTEND_ROOT']
            or not root.is_dir() or (root / 'releases').is_symlink()):
        raise ValueError('Expected a dedicated existing deployment directory without symlinks')
    if api.scheme != 'https' or not api.hostname or api.username is not None or api.query or api.fragment:
        raise ValueError('Invalid frontend API base')


def read_request(stream, policy):
    line = stream.readline(MAX_LINE + 1)
    if len(line) > MAX_LINE or not line.endswith(b'\n'):
        raise ValueError('Missing or oversized frontend request')
    request = json.loads(line)
    if not isinstance(request, dict) or set(request) != {'mode', 'settings', 'source', 'tools'}:
        raise ValueError('Invalid frontend request')
    if request['tools'] != tools_digest():
        raise ValueError('Frontend tools differ; reinstall the server tools from the frozen commit')
    settings = request['settings']
    # pull_receiver passes settings into the child environment. Reject extra keys.
    if (not isinstance(settings, dict)
            or set(settings) != {*POLICY, 'DEPLOY_PHASE', 'RELEASE_TAG', 'REQUESTED_COMMIT', 'FRONTEND_SITE_REVISION'}
            or not all(isinstance(v, str) and '\0' not in v for v in settings.values())
            or any(settings[k] != policy[k] for k in POLICY)):
        raise ValueError('Frontend settings differ from server policy')
    mode, phase, source = request['mode'], settings['DEPLOY_PHASE'], request['source']
    if (not re.fullmatch(r'frontend/v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.]+)?', settings['RELEASE_TAG'])
            or not re.fullmatch('[a-f0-9]{40}', settings['REQUESTED_COMMIT'])
            or not re.fullmatch('(?:[a-f0-9]{64})?', settings['FRONTEND_SITE_REVISION'])):
        raise ValueError('Invalid frontend candidate')
    if mode == 'pull':
        if (phase not in ('prepare', 'release') or not isinstance(source, dict)
                or set(source) != {'run', 'id', 'size', 'digest'}
                or not all(type(source[k]) is int and source[k] > 0 for k in ('run', 'id', 'size'))
                or not isinstance(source['digest'], str)
                or not re.fullmatch('sha256:[a-f0-9]{64}', source['digest'])):
            raise ValueError('Invalid frontend artifact')
    elif (mode != 'push' or phase not in ('probe', 'prepare', 'release') or not isinstance(source, str)
          or not re.fullmatch('[a-f0-9]{64}' if phase == 'prepare' else '', source)):
        raise ValueError('Invalid frontend push')
    return mode, source, settings


def receive(policy):
    mode, source, settings = read_request(sys.stdin.buffer, policy)
    if mode == 'pull':
        receiver = runpy.run_path(str(TOOLS / 'pull_receiver.py'))
        receiver['receive']('frontend', source, settings)
        return
    # Retain the same buffered stdin so read-ahead cannot swallow archive bytes.
    sys.argv = [str(TOOLS / 'frontend-receiver.py'), settings['DEPLOY_PHASE'], policy['FRONTEND_ROOT'],
                settings['RELEASE_TAG'].removeprefix('frontend/v'), settings['REQUESTED_COMMIT'], policy['API_BASE']]
    if source:
        sys.argv.append(source)
    sys.argv.extend([policy['KEEP_RELEASES'], settings['FRONTEND_SITE_REVISION']])
    runpy.run_path(sys.argv[0], run_name='__main__')


if __name__ == '__main__':
    os.environ.clear()
    os.environ['PATH'] = os.defpath
    for directory in (TOOLS, *TOOLS.parents):
        trusted(directory, directory=True)
    for name in (*FILES, CONFIG):
        trusted(TOOLS / name)
    policy = json.loads((TOOLS / CONFIG).read_bytes())
    validate_policy(policy)
    receive(policy)
