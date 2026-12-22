"""Run only inside the isolated systemd container from drill.sh --ssh."""
import json
import re
from pathlib import Path
import runpy
import subprocess
import sys
import time
from types import SimpleNamespace
from zipfile import ZipFile

D = Path('/drill')
assert Path(__file__) == D / 'drill-ssh.py' and Path('/.dockerenv').exists()
sys.path.insert(0, str(D))
from scripts.deploy.backend_release import ssh

d = SimpleNamespace(**runpy.run_path(str(D / 'drill.py')))
u, run = d.u, d.run
tools = D / 'scripts/deploy'
user = 'yuanhub-release'
run('ssh-keygen', '-A')
run('systemctl', 'start', 'ssh')
run('ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', D / 'key')
known = '127.0.0.1 ' + Path('/etc/ssh/ssh_host_ed25519_key.pub').read_text()
(D / 'hosts').write_text(known)
args = ['ssh', '-T', '-F', '/dev/null', '-i', str(D / 'key'), '-o', 'BatchMode=yes',
        '-o', 'StrictHostKeyChecking=yes', '-o', 'UserKnownHostsFile=/drill/hosts', user + '@127.0.0.1']
send = ssh(dict(DEPLOY_HOST='127.0.0.1', DEPLOY_PORT='22', DEPLOY_USER=user,
                DEPLOY_KEY=(D / 'key').read_text(), DEPLOY_KNOWN_HOSTS=known), D)

# Only substitute the mirror hostname in the disposable installer source.
downloader = tools / 'download_artifact.py'
downloader.write_text(re.sub(r'^MIRRORS = .*$', "MIRRORS = ('example.com',)", downloader.read_text(), flags=re.M))
with Path('/etc/hosts').open('a') as hosts:
    hosts.write('127.0.0.1 example.com\n')
cert = Path('/usr/local/share/ca-certificates/mirror.crt')
run('openssl', 'req', '-x509', '-nodes', '-newkey', 'rsa:2048', '-days', '1', '-subj', '/CN=example.com',
    '-addext', 'subjectAltName=DNS:example.com', '-keyout', '/drill/mirror.key', '-out', cert, stderr=subprocess.DEVNULL)
run('update-ca-certificates')
d.save(Path('/etc/nginx/conf.d/mirror.conf'), f'''server {{
    listen 443 ssl;
    server_name example.com;
    ssl_certificate {cert};
    ssl_certificate_key /drill/mirror.key;
    location / {{ root /drill; try_files /artifact.zip =404; }}
}}''')
run('systemctl', 'reload', 'nginx')
d.migrate('install')
installer = ['/usr/bin/python3', '-I', tools / 'install_backend.py', '--public-key', D / 'key.pub']
pid = u.running(u.unit('blue'))
run(*installer, 'install')
assert u.running(u.unit('blue')) == pid
before = send('probe')
assert before['version'] == d.old
print('install, pinned SSH and probe OK')


def reject(command, data=b''):
    result = subprocess.run(command, input=data, capture_output=True, timeout=15)
    assert result.returncode != 0, command[-1]


for cmd in ('id', 'sudo -n id', '/bin/sh', 'backend-deploy status'):
    reject([*args, cmd], b'{"command":"status"}\n')
for data in (b'{"command":"status","path":"/"}\n', b'{"command":"probe","command":"status"}\n',
             b'{"command":"_worker"}\n', b'{"command":"rollback","data_restored":true}\n',
             b'{"command":"prepare","source":{"url":"https://example.com"}}\n', b'{"command":"status"}\nx',
             b'{"command":"config","changes":{"PATH":true}}\n', b'{"command":"activate","offline":true}\n'):
    reject([*args, 'backend-deploy'], data)
for cmd in (['/usr/bin/id'], [d.entry, 'rollback', '--data-restored'], [d.entry, '_request', 'status']):
    reject(['runuser', '-u', user, '--', 'sudo', '-n', *cmd])
reject(['runuser', '-u', user, '--', 'sudo', '-n', d.entry, '_request'], b'{"command":"_boot"}\n')
print('4 shell/command, 8 JSON and 4 privilege checks rejected')


def prepare(number, mode, pull=False):
    version = f'v0.1.{number}'
    flags = d.package(version, mode)
    fields = {k[2:]: v for k, v in zip(flags[::2], flags[1::2])}
    archive = (D / version / 'package.tar.gz').read_bytes()
    if pull:
        z = D / 'artifact.zip'
        with ZipFile(z, 'w') as file:
            file.writestr('yuanhub-rust.tar.gz', archive)
        source = dict(id=1, size=z.stat().st_size, digest='sha256:' + d.sha(z))
        for wrong in (dict(source=dict(source, digest='sha256:' + '0'*64)), dict(dataCompatible=False),
                      dict(manifest='0'*64), dict(archive='0'*64)):
            bad = dict(fields, source=source, dataCompatible=True, command='prepare') | wrong
            reject([*args, 'backend-deploy'], json.dumps(bad).encode() + b'\n')
        result = send('prepare', source=source, dataCompatible=True, **fields)
    else:
        result = send('prepare', archive, dataCompatible=True, **fields)
    assert result == dict(version=version, manifest=fields['manifest'], dataCompatible=True)
    return result


def baseline():
    live = send('probe')
    return dict(base=live['manifest'], current=live['fingerprint'])


def preview(value):
    return send('config', changes=dict(YUANHUB_FEATURE_EXTERNAL_ANALYSIS=value))['fingerprint']


monitor = d.Monitor()
try:
    first = prepare(100, 'normal', pull=True)
    send('activate', **baseline(), **first)
    assert send('probe')['version'] == first['version']
    fp = preview(True)
    send('activate', **baseline(), fingerprint=fp)
    assert send('probe')['fingerprint'] == fp
    send('rollback', **baseline())
    assert send('probe')['fingerprint'] == before['fingerprint']
    print('pull, 4 integrity rejections, activate, config and rollback OK')
    changes = dict(command='activate', fingerprint=preview(True), **baseline(), **prepare(101, 'delay'))
    child = subprocess.Popen([*args, 'backend-deploy'], stdin=subprocess.PIPE)
    child.stdin.write(json.dumps(changes).encode() + b'\n')
    child.stdin.close()
    u.wait_for(lambda: d.transaction()['step'] == 'ready', 10, 'worker not running')
    child.kill()
    child.wait()
    u.wait_for(lambda: d.transaction()['step'] == 'complete', 15, 'lost activation')
    assert send('status')['lastOperation']['result'] == 'success'
    assert send('probe')['fingerprint'] == changes['fingerprint']
    print('push, combined activation and disconnect OK')
    send('activate', **baseline(), **prepare(102, 'bad-drain'))
finally:
    monitor.finish('SSH normal')
for n, mode in ((103, 'hang'), (104, 'normal')):
    old = send('probe')
    if n == 104:
        d.save(d.runtime / (u.unit(old['slot']) + '.d/98-timeout.conf'), '[Service]\nTimeoutStopSec=1s\n')
        run('systemctl', 'daemon-reload')
    new = prepare(n, mode)
    monitor = d.Monitor()
    try:
        send('activate', **baseline(), **new)
        status = send('status')
        tx = status['transaction']
        assert tx['step'] == 'complete' and tx['warning'] and not tx.get('residual')
        assert status['lastOperation']['result'] == 'success' and send('probe')['version'] == new['version']
        timings = dict(tx['steps'])
        print('kept', new['version'], tx['warning'], 'drain', round(timings['complete'] - timings['drain'], 3))
    finally:
        monitor.finish('nonzero' if n == 103 else 'forced termination')
pid = u.running(u.unit(send('probe')['slot']))
time.sleep(0.5)
run(*installer, 'restore')
reject([*args, 'backend-deploy'], b'{"command":"status"}\n')
assert u.running(u.unit(d.transaction()['new']['slot'])) == pid
assert not Path('/etc/sudoers.d/yuanhub-release').exists()
print('restore, access revoked, PID unchanged')
