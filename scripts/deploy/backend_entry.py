"""Fixed Rust SSH protocol. The sudo target independently parses the same request."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from zipfile import ZipFile

UPGRADE = '/usr/local/lib/yuanhub-upgrade/upgrade.py'
ARCHIVE = 'yuanhub-rust.tar.gz'
LIMIT = 512 * 1024**2
SHA = '[0-9a-f]{64}'
NUMBER = '[1-9][0-9]{0,19}'
FIELDS = dict(version=r'v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.]+)?', manifest=SHA, archive=SHA,
              run=NUMBER, attempt=NUMBER, product='[a-zA-Z0-9._+][a-zA-Z0-9._+-]*', commit='[a-f0-9]{40}',
              fingerprint='sha256:' + SHA, base=SHA, current='sha256:' + SHA)


def unique(pairs):
    result = dict(pairs)
    if len(pairs) != len(result):
        raise ValueError('Duplicate key')
    return result


def arguments(req):
    cmd = req['command']
    args = [cmd]
    keys = {'command'}
    if cmd == 'prepare':
        keys.update(('version', 'manifest', 'archive', 'run', 'attempt', 'commit', 'product', 'dataCompatible'))
        if 'source' in req:
            source = req['source']
            if (set(source) != {'id', 'size', 'digest'} or type(source['id']) != int or source['id'] <= 0
                    or type(source['size']) != int or not 0 < source['size'] <= LIMIT
                    or not re.fullmatch('sha256:' + SHA, source['digest'])):
                raise ValueError('Invalid artifact')
            keys.add('source')
    elif cmd == 'config':
        changes = req['changes']
        if not isinstance(changes, dict) or not changes or not all(
                re.fullmatch('YUANHUB_FEATURE_[A-Z_]+', key) and type(value) is bool for key, value in changes.items()):
            raise ValueError('Expected boolean feature overrides')
        keys.add('changes')
        args.extend(['--changes', json.dumps(changes)])
    elif cmd in ('activate', 'rollback'):
        keys.update(('base', 'current'))
        if cmd == 'activate':
            if 'version' in req:
                keys.update(('version', 'manifest', 'dataCompatible'))
                if req['dataCompatible'] is False:
                    keys.add('offline')
                    if req['offline'] != 'offline ' + req['version'] + '@' + req['manifest']:
                        raise ValueError('Incompatible release requires explicit offline approval')
                    args.append('--confirm-incompatible')
            if 'fingerprint' in req or 'version' not in req:
                keys.add('fingerprint')
    elif cmd not in ('probe', 'status'):
        raise ValueError('Unknown operation')
    if set(req) != keys:
        raise ValueError('Unexpected request fields')
    if 'dataCompatible' in keys:
        if type(req['dataCompatible']) is not bool:
            raise ValueError('Explicit data compatibility required')
        args.extend(['--data-compatible', str(req['dataCompatible']).lower()])
    for key in keys & FIELDS.keys():
        value = req[key]
        if not isinstance(value, str) or len(value) > 128 or not re.fullmatch(FIELDS[key], value):
            raise ValueError('Invalid ' + key)
        args.extend(['--' + key, value])
    return args


def read_request(stream):
    line = stream.readline(8193)
    if len(line) > 8192 or not line.endswith(b'\n'):
        raise ValueError('Invalid request line')
    req = json.loads(line, object_pairs_hook=unique)
    args = arguments(req)
    if (req['command'] != 'prepare' or 'source' in req) and stream.read(1):
        raise ValueError('Unexpected trailing input')
    return req, args


def forward(request, payload=None):
    with subprocess.Popen(['/usr/bin/sudo', '-n', '--', UPGRADE, '_request'], stdin=subprocess.PIPE) as proc:
        with proc.stdin as out:
            out.write(json.dumps(request).encode() + b'\n')
            total = 0
            while payload and (chunk := payload.read(1024**2)):
                total += len(chunk)
                if total > LIMIT:
                    raise ValueError('Archive too large')
                out.write(chunk)
        return proc.wait()


def receive():
    if os.environ.get('SSH_ORIGINAL_COMMAND') != 'backend-deploy' or len(sys.argv) != 1:
        raise ValueError('Only backend-deploy is allowed')
    req, _ = read_request(sys.stdin.buffer)
    if 'source' not in req:
        return forward(req, sys.stdin.buffer if req['command'] == 'prepare' else None)
    source = req.pop('source')
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / 'artifact.zip'
        subprocess.run(['/usr/bin/python3', '-I', Path(__file__).with_name('download_artifact.py'),
                        '--ordered-mirrors', '--run-id', req['run'], '--artifact-id', str(source['id']),
                        '--size', str(source['size']), '--sha256', source['digest'], '--output', path],
                       stdout=sys.stderr, check=True)
        with ZipFile(path) as bundle:
            if bundle.namelist() != [ARCHIVE] or not 0 < bundle.getinfo(ARCHIVE).file_size <= LIMIT:
                raise ValueError('Unexpected archive layout')
            with bundle.open(ARCHIVE) as payload:
                return forward(req, payload)


if __name__ == '__main__':
    try:
        sys.exit(receive())
    except (ValueError, TypeError, KeyError, OSError, subprocess.CalledProcessError):
        sys.exit('Backend request rejected')
