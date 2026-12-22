"""Install or remove the dedicated Rust release account without restarting services."""
import argparse
import os
from pathlib import Path
import pwd
import grp
import re
import runpy
import subprocess
import tempfile

SRC = Path(__file__).resolve().parent
HOME = Path('/usr/local/lib/yuanhub-backend-entry')
USER = 'yuanhub-release'
RULE = Path('/etc/sudoers.d') / USER
UPGRADE = Path(runpy.run_path(str(SRC / 'backend_entry.py'))['UPGRADE'])
trusted = runpy.run_path(str(SRC / 'frontend_entry.py'))['trusted']


def run(*args):
    subprocess.run(args, check=True, stdin=subprocess.DEVNULL)


def write(path, content, mode):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        f.write(content)
        os.fchmod(f.fileno(), mode)
    os.replace(f.name, path)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('action', choices=['install', 'restore'])
    parser.add_argument('--public-key', type=Path, required=True)
    args = parser.parse_args()
    if os.getuid() != 0:
        parser.error('root required')
    key = args.public_key.read_text().strip()
    if not re.fullmatch(r'ssh-ed25519 [A-Za-z0-9+/]{68}(?: [^\r\n]+)?', key):
        parser.error('expected one Ed25519 public key')
    run('ssh-keygen', '-l', '-f', args.public_key)
    auth = HOME / '.ssh/authorized_keys'
    files = {HOME / name: (SRC / name).read_bytes() for name in ('backend_entry.py', 'download_artifact.py')}
    files[RULE] = f'{USER} ALL=(root) NOPASSWD: {UPGRADE} _request\n'.encode()
    files[auth] = f'restrict,command="/usr/bin/python3 -I {HOME}/backend_entry.py" {key}\n'.encode()
    for path in (HOME, RULE, UPGRADE):
        for parent in path.parents:
            trusted(parent, directory=True)
    trusted(UPGRADE)
    if args.action == 'restore':
        account = pwd.getpwnam(USER)
        if (account.pw_dir != str(HOME) or account.pw_shell != '/bin/sh'
                or grp.getgrgid(account.pw_gid).gr_name != USER or len(os.getgrouplist(USER, account.pw_gid)) != 1):
            parser.error('unexpected account')
        for directory in (HOME, auth.parent):
            trusted(directory, directory=True)
        for path, expected in files.items():
            trusted(path)
            if path.read_bytes() != expected:
                parser.error('installed files changed')
        if set(HOME.rglob('*')) != (set(files) - {RULE}) | {auth.parent}:
            parser.error('unexpected files')
        run('userdel', USER)
        for path in files:
            path.unlink()
        auth.parent.rmdir()
        HOME.rmdir()
        return
    for lookup in (pwd.getpwnam, grp.getgrnam):
        try:
            lookup(USER)
        except KeyError:
            continue
        parser.error('dedicated user/group already exists')
    if os.path.lexists(HOME) or os.path.lexists(RULE) or UPGRADE.read_bytes() != (
            SRC.parents[1] / 'backend-rs/deploy/upgrade.py').read_bytes():
        parser.error('unexpected installation or upgrade program')
    run('visudo', '-cf', '/etc/sudoers')
    HOME.mkdir(mode=0o755)
    created = False
    try:
        auth.parent.mkdir(mode=0o755)
        run('useradd', '--system', '--user-group', '--no-create-home', '--home-dir', HOME, '--shell', '/bin/sh', USER)
        created = True
        for path, content in files.items():
            if path == auth:
                run('visudo', '-cf', RULE)
                run('visudo', '-cf', '/etc/sudoers')
            write(path, content, 0o440 if path == RULE else 0o644)
    except BaseException:
        for path in files:
            path.unlink(missing_ok=True)
        if created:
            run('userdel', USER)
        auth.parent.rmdir()
        HOME.rmdir()
        raise


if __name__ == '__main__':
    os.umask(0o022)
    main()
