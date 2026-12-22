"""Owner-dispatched Rust releases. No deployment shell or server paths on the wire."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from scripts.deploy.backend_entry import ARCHIVE, SHA, arguments, unique
from scripts.deploy.pull_release import pull_source
from scripts.release_gate import REPO, command, deployed, verify, version


def check_request(env):
    phase, tag, sha = env['DEPLOY_PHASE'], env['RELEASE_TAG'], env['REQUESTED_COMMIT']
    fp = env.get('FEATURE_FINGERPRINT', '')
    changes = env.get('CHANGES', '')
    flag = env.get('DATA_COMPATIBLE', '')
    mode = env['TRANSFER_MODE']
    if (env['GITHUB_REF'] != 'refs/heads/main' or mode not in ('pull', 'push') or env['REQUESTED_MODE'] != mode
            or not re.fullmatch('[0-9a-f]{32}', env['PREPARE_REQUEST'])):
        raise ValueError('Invalid main dispatch or transfer mode')
    if fp and not re.fullmatch('sha256:' + SHA, fp):
        raise ValueError('Invalid feature fingerprint')
    if phase != 'status':
        if tag != 'backend/v' + version(tag.removeprefix('backend/v')) or not re.fullmatch('[0-9a-f]{40}', sha):
            raise ValueError('Invalid tag or commit')
    if phase in ('prepare', 'release'):
        if flag not in ('true', 'false') or changes or not re.fullmatch('[1-9][0-9]*-[1-9][0-9]*', env['CHECK_RUN']):
            raise ValueError('Expected exact check run, attempt and data compatibility')
        verb = 'offline' if flag == 'false' and phase == 'release' else 'deploy'
        expected = f'{verb} {tag}@{sha} {flag}' + (f' {fp}' if fp else '')
    elif flag or env['CHECK_RUN']:
        raise ValueError('Unexpected build inputs')
    elif phase == 'status' and not (fp or changes or tag or sha):
        expected = 'status'
    elif phase == 'config' and changes and not fp:
        arguments(dict(command='config', changes=json.loads(changes, object_pairs_hook=unique)))
        expected = f'preview {tag}@{sha}'
    elif phase in ('config', 'rollback') and fp and not changes:
        expected = f'{phase} {tag}@{sha} {fp}'
    else:
        raise ValueError('Unexpected operation')
    if env['CONFIRMATION'] != expected:
        raise ValueError('Explicit deployment confirmation required')


def ssh(env, folder):
    key, known = folder / 'key', folder / 'known_hosts'
    host, user, port = env['DEPLOY_HOST'], env['DEPLOY_USER'], env['DEPLOY_PORT']
    if (not re.fullmatch('[a-zA-Z0-9][a-zA-Z0-9.:-]*', host) or not re.fullmatch('[a-z_][a-z0-9_-]*', user)
            or not port.isdecimal() or not 0 < int(port) <= 65535):
        raise ValueError('Invalid SSH settings')
    key.write_text(env['DEPLOY_KEY'].strip() + '\n')
    key.chmod(0o600)
    known.write_text(env['DEPLOY_KNOWN_HOSTS'].strip() + '\n')
    args = ['ssh', '-T', '-F', '/dev/null', '-i', str(key), '-p', port, '-o', 'BatchMode=yes',
            '-o', 'IdentitiesOnly=yes', '-o', 'ConnectTimeout=15', '-o', 'ServerAliveInterval=10',
            '-o', 'ServerAliveCountMax=3', '-o', 'StrictHostKeyChecking=yes', '-o', 'GlobalKnownHostsFile=/dev/null',
            '-o', f'UserKnownHostsFile={known}', user + '@' + host, 'backend-deploy']

    def send(cmd, payload=b'', **fields):
        req = dict(command=cmd, **fields)
        arguments(req)
        output = subprocess.check_output(args, input=json.dumps(req).encode() + b'\n' + payload, timeout=1200,
                                         env={'PATH': os.environ['PATH']})
        return json.loads(output) if output else None
    return send


def report(result):
    if isinstance(result, dict) and 'transaction' in result:
        tx = result['transaction']
        step = tx.get('step')
        outcome = {'complete': '已完成，选中的版本已通过服务器验收', 'rolled-back': '已回退到原版本与配置',
                   'data-recovery-required': '保持停机，等待管理员核查数据', 'rollback-failed': '回退失败，须现场处理'}
        print('最近一次切换', outcome.get(step, step or '暂无记录'), tx.get('warning', ''), flush=True)
        # Do not expose local paths, upstream addresses or process details in Actions logs.
        result = {k: result[k] for k in ('worker', 'lastOperation', 'transaction', 'selected', 'services', 'stalePermit')}
    print('Backend result ' + json.dumps(result, ensure_ascii=False), flush=True)


def public(env, expected):
    observed = deployed({'YUANHUB_BACKEND_URL': env['BACKEND_URL']}, 'backend', fingerprint=True)
    if observed != dict(version=version(expected['version']), commit=expected['commit'], fingerprint=expected['fingerprint']):
        raise ValueError('Public version, commit or feature fingerprint mismatch')


def deliver(env, send, folder):
    phase, sha, tag = env['DEPLOY_PHASE'], env['REQUESTED_COMMIT'], env['RELEASE_TAG']
    if phase == 'status':
        report(send('status'))
        return
    ver, fp = tag.split('/')[1], env['FEATURE_FINGERPRINT']
    # A migrated installation can predate its first Rust tag. Preview never switches traffic.
    preview = phase == 'config' and env['CHANGES']
    if phase != 'prepare' and not preview and command('git', 'rev-parse', f'refs/tags/{tag}^{{commit}}') != sha:
        raise ValueError('Tag differs from requested commit')
    if phase in ('prepare', 'release'):
        command('git', 'merge-base', '--is-ancestor', sha, 'HEAD')
        if phase == 'prepare' and command('git', 'tag', '--list', tag):
            raise ValueError('Prepare cannot overwrite an existing tag')
        run, attempt = env['CHECK_RUN'].split('-')
        evidence = verify(run, sha, 'backend', version(ver), env['API_BASE'])
        rust = evidence['rust']
        if (str(evidence['attempt']) != attempt or rust['dataCompatible'] != (env['DATA_COMPATIBLE'] == 'true')
                or evidence.get('fingerprint', '') != fp):
            raise ValueError('Frozen attempt, compatibility or approved fingerprint changed')
        expected = evidence['baselines']['backend']
    else:
        expected = dict(version=version(ver), commit=sha)
    current = send('probe')
    if expected != dict(version=version(current['version']), commit=current['commit']):
        raise ValueError('Production changed')
    public(env, current)
    if phase == 'prepare':
        fields = dict(rust, version=ver, commit=sha, run=run, attempt=attempt)
        payload = b''
        if env['TRANSFER_MODE'] == 'pull':
            source = pull_source('backend', dict(env, CHECK_RUN=run, CI_ARTIFACT_SUFFIX=f'{sha}-{attempt}'))
            source.pop('run')
            fields['source'] = source
        else:
            dest = folder / 'package'
            command('gh', 'run', 'download', run, '--repo', REPO, '--name', f'yuanhub-backend-rust-{sha}-{attempt}',
                    '--dir', str(dest))
            if list(dest.iterdir()) != [dest / ARCHIVE]:
                raise ValueError('Expected one Rust archive')
            payload = (dest / ARCHIVE).read_bytes()
            if hashlib.sha256(payload).hexdigest() != rust['archive']:
                raise ValueError('Rust archive checksum mismatch')
        report(send('prepare', payload, **fields))
        return
    if preview:
        report(send('config', changes=json.loads(env['CHANGES'], object_pairs_hook=unique)))
        return
    fields = dict(base=current['manifest'], current=current['fingerprint'])
    target = dict(version=ver, commit=sha, fingerprint=fp or current['fingerprint'])
    if phase == 'rollback':
        tx = send('status')['transaction']
        if fp != current['fingerprint'] or tx['new'] != current or tx['step'] != 'complete' or not tx['compatible']:
            raise ValueError('Rollback requires the current completed compatible transaction')
        target = tx['old']
    elif fp:
        fields['fingerprint'] = fp
    if phase == 'release':
        fields.update(version=ver, manifest=rust['manifest'], dataCompatible=rust['dataCompatible'])
        if not rust['dataCompatible']:
            fields['offline'] = f"offline {ver}@{rust['manifest']}"
    try:
        send('rollback' if phase == 'rollback' else 'activate', **fields)
        public(env, target)
    finally:
        # The runner may lose SSH after systemd accepts the request. Never repeat a mutation.
        try:
            report(send('status'))
        except (OSError, subprocess.SubprocessError, ValueError):
            print('无法查询切换或回退结果，请使用 --backend-status 核实，勿重发', flush=True)
            raise


if __name__ == '__main__':
    check_request(os.environ)
    with tempfile.TemporaryDirectory() as temp:
        directory = Path(temp)
        deliver(os.environ, ssh(os.environ, directory), directory)
