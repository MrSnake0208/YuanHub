"""Private application ports and shared local databases for the current Git worktree."""
import base64
from contextlib import ExitStack
import errno
import hashlib
import fcntl
import json
import os
from pathlib import Path
import random
import secrets
import shlex
import socket
import subprocess


def check_port(host, port):
    with socket.socket() as sock:
        try:
            sock.bind((host, port))
        except OSError as error:
            if error.errno == errno.EADDRINUSE:
                raise RuntimeError(
                    f'端口 {host}:{port} 已占用（{error}）。请复用已有服务或检查 TCP 连接，不会终止占用者。'
                ) from error
            raise RuntimeError(f'无法绑定 {host}:{port}（{error}）') from error


def local_storage_key(directory):
    # All local worktrees use the same HubBackend, so their credential key is shared per OS user.
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    fd = os.open(directory / 'openapi-local.key', os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, 'r+') as stream:
        fcntl.flock(stream, fcntl.LOCK_EX)
        if os.fstat(stream.fileno()).st_mode & 0o077:
            raise ValueError('OpenAPI local storage key must be private (chmod 600)')
        key = stream.read().strip()
        if not key:
            key = base64.b64encode(secrets.token_bytes(32)).decode('ascii')
            stream.write(key + '\n')
            stream.flush()
            os.fsync(stream.fileno())
        if len(base64.b64decode(key, validate=True)) != 32:
            raise ValueError('Invalid existing OpenAPI local storage key')
        return key


def configuration(root):
    root = root.resolve()
    state = root / '.dev'
    state.mkdir(mode=0o700, exist_ok=True)
    with (state / 'instance.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        return create_configuration(root, state / 'instance.json')


def create_configuration(root, file):
    if file.exists():
        data = json.loads(file.read_text())
        if data['root'] != str(root):
            raise ValueError('Worktree moved: keep the old data and generate a new .dev/instance.json explicitly')
        return data
    # Keep saved ports below the default macOS and Linux ephemeral ranges.
    with ExitStack() as sockets:
        ports = {}
        for name in ('frontend', 'backend', 'mongo', 'redis'):
            host = '0.0.0.0' if name == 'frontend' else '127.0.0.1'
            sock = sockets.enter_context(socket.socket())
            for port in random.sample(range(12000, 25000), 64):
                try:
                    sock.bind((host, port))
                except OSError as error:
                    if error.errno == errno.EADDRINUSE:
                        continue
                    raise
                ports[name] = port
                break
            else:
                raise RuntimeError(f'{name} 在 12000–24999 中尝试了 64 个端口，均已占用')
        data = dict(root=str(root), project='yuanhub-' + hashlib.sha256(str(root).encode()).hexdigest()[:12],
                    ports=ports, jwt=secrets.token_urlsafe(48))
        with file.open('x') as stream:
            os.chmod(file, 0o600)
            json.dump(data, stream)
        return data


def exports(data, mode='local'):
    if mode not in ('local', 'containers'):
        raise ValueError('Database mode must be local or containers')
    root = Path(data['root'])
    ports = data['ports']
    isolated_containers = mode == 'containers'
    if isolated_containers and not {'mongo', 'redis'} <= ports.keys():
        raise ValueError('Existing worktree configuration has no container ports; use local mode')
    mongo = f"mongodb://127.0.0.1:{ports['mongo'] if isolated_containers else 27017}"
    maa_database = 'yuanhub_local_maa' if isolated_containers else 'MaaBackend'
    hub_database = 'yuanhub_local_hub' if isolated_containers else 'HubBackend'
    query = '?replicaSet=rs0&directConnection=true'
    return {
        'COMPOSE_PROJECT_NAME': data['project'],
        'YUANHUB_FRONTEND_PORT': str(ports['frontend']),
        'SERVER_PORT': str(ports['backend']),
        'MANAGEMENT_SERVER_PORT': str(ports['backend']),
        'SERVER_ADDRESS': '127.0.0.1',
        'YUANHUB_MONGO_PORT': str(ports.get('mongo', 27017)),
        'YUANHUB_REDIS_PORT': str(ports.get('redis', 6379)),
        'YUANHUB_DEV_API_TARGET': f"http://127.0.0.1:{ports['backend']}",
        'SPRING_PROFILES_ACTIVE': 'local',
        'SPRING_DATA_MONGODB_URI': mongo + f'/{maa_database}' + query,
        'SHARE_MONGO_HUB_URI': mongo + f'/{hub_database}' + query,
        'SPRING_DATA_REDIS_HOST': '127.0.0.1',
        'SPRING_DATA_REDIS_PORT': str(ports['redis'] if isolated_containers else 6379),
        'SPRING_DATA_REDIS_DATABASE': '0',
        'SHARE_PUBLIC_BASE_URL': f"http://127.0.0.1:{ports['backend']}",
        'SHARE_CORS_ALLOWED_ORIGIN_PATTERNS': f"http://127.0.0.1:{ports['frontend']},http://localhost:{ports['frontend']}",
        'SHARE_JWT_SECRET': data['jwt'],
        'SHARE_AVATAR_DIR': str(root / 'backend/data/avatar'),
        'SHARE_MEDIA_DIR': str(root / '.dev/media'),
        'SHARE_PRIVATE_MEDIA_DIR': str(root / '.dev/private-media'),
        'DEBUG_EMAIL_NO_SEND': 'true',
        'VITE_API_BASE': '',
    }


if __name__ == '__main__':
    import sys
    root = Path(subprocess.check_output(['git','rev-parse','--show-toplevel'], text=True).strip())
    os.umask(0o077)
    values = exports(configuration(root), sys.argv[1] if len(sys.argv) > 1 else 'local')
    config_home = Path(os.environ.get('XDG_CONFIG_HOME') or Path.home() / '.config')
    values['YUANHUB_OPENAPI_STORAGE_KEY'] = local_storage_key(config_home / 'yuanhub')
    for key, value in values.items():
        print('export ' + key + '=' + shlex.quote(value))
