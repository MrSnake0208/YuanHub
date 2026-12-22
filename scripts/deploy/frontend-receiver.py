"""Receive the runner archive on stdin, or activate an already prepared frontend."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import sys
import tarfile
import tempfile


def check_site(site):
    if not (site / 'index.html').is_file() or not any((site / 'assets').iterdir()):
        raise ValueError(f'Incomplete frontend: {site}')
    return hashlib.sha256((site / 'sw.js').read_bytes()).hexdigest()


def site_digest(site):
    # Only pulled candidates are sealed. Older tab links are added after verification.
    digest = hashlib.sha256()
    for path in sorted(site.rglob('*')):
        if path.is_symlink():
            raise ValueError('Unexpected link in prepared frontend')
        if path.is_file() and path != site / 'deploy-meta.json':
            digest.update(os.fsencode(path.relative_to(site)) + b'\0')
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def install(site, version, commit, api_base, digest, site_revision=''):
    with tempfile.TemporaryDirectory(dir=site.parent, prefix='.incoming-') as incoming:
        archive = Path(incoming) / 'dist.tar.gz'
        received = hashlib.sha256()
        with archive.open('wb') as stream:
            for chunk in iter(lambda: sys.stdin.buffer.read(1024 * 1024), b''):
                stream.write(chunk)
                received.update(chunk)
        if received.hexdigest() != digest:
            raise ValueError('Frontend archive SHA-256 mismatch')
        stage = Path(incoming) / 'site'
        stage.mkdir(mode=0o755)
        with tarfile.open(archive, 'r:gz') as tar:
            for member in tar:
                path = Path(member.name)
                if path.is_absolute() or '..' in path.parts:
                    raise ValueError(f'Invalid archive path: {path}')
                target = stage / path
                if member.isdir():
                    target.mkdir(parents=True, exist_ok=True)
                elif member.isfile():
                    target.parent.mkdir(parents=True, exist_ok=True)
                    with tar.extractfile(member) as source, target.open('xb') as dest:
                        shutil.copyfileobj(source, dest)
                else:
                    raise ValueError(f'Unexpected archive entry: {path}')
        info = json.loads((stage / 'build-info.json').read_bytes())
        if (info['frontendCommit'] != commit or info['productVersion'] != version or
                info.get('siteRevision', '') != site_revision):
            raise ValueError('Frontend build-info differs from the frozen candidate')
        meta = dict(version=version, tag='frontend/v' + version, commit=commit,
                    apiBase=api_base, swSha256=check_site(stage), archiveSha256=digest)
        if site_revision:
            meta['siteRevision'] = site_revision
        if os.environ.get('PULL_KEY'):
            meta.update(pullKey=os.environ['PULL_KEY'], siteSha256=site_digest(stage))
        (stage / 'deploy-meta.json').write_text(json.dumps(meta, separators=(',', ':')) + '\n')
        stage.rename(site)


def keep_unchanged_mtimes(current, site, releases):
    # Nginx derives ETag and Last-Modified from the file's mtime and size.
    try:
        previous = current.resolve()
        if previous.parent != releases.resolve():
            return
        pending = [(site, previous)]
        while pending:
            directory, old_directory = pending.pop()
            for path in directory.iterdir():
                old = old_directory / path.name
                try:
                    before = old.lstat()
                except FileNotFoundError:
                    continue
                after = path.lstat()
                if stat.S_ISDIR(after.st_mode) and stat.S_ISDIR(before.st_mode):
                    pending.append((path, old))
                elif (stat.S_ISREG(after.st_mode) and stat.S_ISREG(before.st_mode)
                      and after.st_size == before.st_size and path.read_bytes() == old.read_bytes()):
                    os.utime(path, ns=(after.st_atime_ns, before.st_mtime_ns), follow_symlinks=False)
    except OSError as error:
        print(f'Warning: could not preserve frontend mtimes: {error}', file=sys.stderr)


def keep_open_tab_assets(current, site, releases):
    # Older tabs request Vite's original hashed URLs until the user refreshes.
    releases = releases.resolve()
    previous = current.resolve()
    if previous.parent != releases or not (previous / 'assets').is_dir():
        return
    for asset in (previous / 'assets').iterdir():
        if not re.fullmatch(r'.+-[\w-]{8}\.(?:js|css|woff2?|json|md|svg|webp|png)', asset.name):
            continue
        source = asset.resolve()
        target = site / 'assets' / asset.name
        if (source.parent.name != 'assets' or source.parent.parent.parent != releases
                or source.name != asset.name or not source.is_file() or target.exists()):
            continue
        if target.is_symlink():
            target.unlink()
        target.symlink_to(os.path.relpath(source, target.parent))


def keep_releases_limit(raw):
    # Empty uses the frontend default; 0 disables cleanup; invalid values keep everything.
    value = (raw or '').strip()
    if not value:
        return 10
    if not re.fullmatch(r'[0-9]+', value):
        print(f'Warning: invalid KEEP_RELEASES {value!r}; keeping every release', file=sys.stderr)
        return 0
    return int(value)


def link_target(root, value):
    return Path(value) if os.path.isabs(value) else root / value


def cleanup_releases(root, releases, switch, keep):
    # Best effort after a successful switch: prune old release directories and
    # expired rollback markers. Only the active release and the previous one
    # (the pre-switch current, kept in this switch's marker) always stay.
    if keep <= 0:
        return
    try:
        current = root / 'current'
        protected = set()
        if current.is_symlink():
            protected.add(link_target(root, os.readlink(current)))
        marker = switch / 'previous'
        if marker.is_symlink():
            protected.add(link_target(root, os.readlink(marker)))
        candidates = []
        for entry in releases.iterdir():
            if entry.is_symlink() or not entry.is_dir() or not (entry / 'deploy-meta.json').is_file():
                continue
            # Only real release directories; unknown content is never touched.
            if re.fullmatch(r'\d+\.\d+\.\d+(?:-[A-Za-z0-9.]+)?(?:-[a-f0-9]{40})?(?:-p[a-f0-9]{64})?', entry.name) and entry not in protected:
                candidates.append(entry)
        candidates.sort(key=lambda entry: entry.stat().st_mtime, reverse=True)
        for stale in candidates[keep:]:
            try:
                shutil.rmtree(stale)
                print(f'Cleaned old release: {stale.name}')
            except OSError as error:
                print(f'Warning: could not clean {stale.name}: {error}', file=sys.stderr)
        # Drop rollback markers whose release is gone; the marker of this
        # switch always stays, and ones still pointing at kept releases remain.
        for old in root.glob('.switch.*'):
            if old == switch or not old.is_dir():
                continue
            marker = old / 'previous'
            if marker.is_symlink() and not link_target(root, os.readlink(marker)).exists():
                try:
                    shutil.rmtree(old)
                except OSError as error:
                    print(f'Warning: could not clean {old.name}: {error}', file=sys.stderr)
    except OSError as error:
        print(f'Warning: release cleanup failed: {error}', file=sys.stderr)


def run():
    mode, directory, version, commit, api_base, *args = sys.argv[1:]
    root = Path(directory)
    if mode not in ('probe', 'prepare', 'release') or not root.is_absolute() or root == Path('/'):
        raise ValueError('Invalid deployment mode or root')
    if not re.fullmatch(r'\d+\.\d+\.\d+(?:-[a-zA-Z0-9.]+)?', version) or not re.fullmatch('[a-f0-9]{40}', commit):
        raise ValueError('Invalid release version or SHA')
    # Existing sites have no revision. The digest precedes the optional settings in prepare mode.
    options = args[1:] if mode == 'prepare' else args
    keep = keep_releases_limit(options[0] if options else '')
    site_revision = options[1] if len(options) > 1 else ''
    if site_revision and not re.fullmatch('[a-f0-9]{64}', site_revision):
        raise ValueError('Invalid frontend site revision')
    releases = root / 'releases'
    releases.mkdir(parents=True, exist_ok=True)
    pull_key = os.environ.get('PULL_KEY')
    if pull_key and not re.fullmatch('[a-f0-9]{64}', pull_key):
        raise ValueError('Invalid pull identity')
    site = releases / f'{version}-{commit}'
    if pull_key:
        site = releases / f'{site.name}-p{pull_key}'
    legacy = releases / version
    current = root / 'current'
    if not pull_key and not site.exists() and (legacy / 'deploy-meta.json').is_file():
        old = json.loads((legacy / 'deploy-meta.json').read_bytes())
        if old.get('commit') == commit and old.get('version') == version:
            site = legacy

    if site.is_symlink():
        raise ValueError('Unexpected symlink at release directory')
    if site.exists():
        meta = json.loads((site / 'deploy-meta.json').read_bytes())
        sw = check_site(site)
        if pull_key and (meta.get('pullKey') != pull_key or
                         (current.resolve() != site.resolve() and meta.get('siteSha256') != site_digest(site))):
            raise ValueError('Prepared frontend changed; prepare again')
        if (meta.get('commit') != commit or meta.get('version') != version or
                meta.get('siteRevision', '') != site_revision or
                meta.get('apiBase', api_base if current.resolve() == site.resolve() else None) != api_base or
                meta.get('swSha256', sw if site == legacy else None) != sw):
            raise ValueError('Refusing to replace a mismatched frontend release')
        if mode == 'probe':
            print('ready')
    elif mode == 'probe':
        print('missing')
    elif mode == 'prepare':
        if current.is_symlink() and current.resolve() == site.resolve():
            raise ValueError('Refusing to install into the active release path')
        digest, = args[:1]
        install(site, version, commit, api_base, digest, site_revision)
    else:
        raise ValueError('Prepared frontend missing; rerun --prepare')

    if mode == 'release':
        if os.path.lexists(current) and not current.is_symlink():
            raise ValueError('Refusing to replace non-symlink current')
        if current.is_symlink() and current.resolve() == site.resolve():
            return
        # Keep the previous symlink for the existing rollback procedure.
        switch = Path(tempfile.mkdtemp(prefix='.switch.', dir=root))
        if current.is_symlink():
            keep_unchanged_mtimes(current, site, releases)
            keep_open_tab_assets(current, site, releases)
            (switch / 'previous').symlink_to(os.readlink(current))
        (switch / 'current').symlink_to(site.relative_to(root))
        (switch / 'current').replace(current)
        # Cleanup runs only after the switch has succeeded; failures only warn.
        cleanup_releases(root, releases, switch, keep)


if __name__ == '__main__':
    os.umask(0o022)
    run()
