"""Offline microbenchmark for a trusted checkout. Run python3 -m scripts.testing.profile_release."""
import json
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from textwrap import dedent
from time import perf_counter_ns
from unittest.mock import patch

from scripts import release, release_gate as gate
from scripts.testing.test_monorepo_release import SHA, manifest, successful_run


def measure(name, operation):
    for _ in range(5):
        operation()
    samples = []
    for _ in range(100):
        start = perf_counter_ns()
        operation()
        samples.append((perf_counter_ns() - start) / 1000)
    samples.sort()
    print(f'{name:24} {median(samples):9.3f} {samples[94]:9.3f} {samples[-1]:9.3f}')


def selection(folder):
    workflow = (release.ROOT / '.github/workflows/ci.yml').read_text()
    source = workflow.split('- name: Select components', 1)[1].split('run: |\n', 1)[1]
    script = compile(dedent(source.split('\n  frontend:', 1)[0]), 'ci.yml', 'exec')
    for event in ('push', 'pull_request'):
        for count in (1, 1000):
            paths = b''.join(f'frontend/src/{i}.js\0'.encode() for i in range(count))
            output = folder / f'{event}-{count}'
            with patch.dict(os.environ, EVENT_NAME=event, BASE_SHA='b'*40, HEAD_SHA=SHA,
                            GITHUB_OUTPUT=str(output)), patch.object(subprocess, 'check_output', lambda *_: paths):
                measure(output.name, lambda: exec(script, {}))
            assert output.read_text() == 'frontend=true\nfrontend_build=true\n' * 105


def dispatch():
    url = f'https://github.com/{gate.REPO}/actions/runs/12'
    page = [dict(databaseId=100+i, displayTitle=str(i)) for i in range(100)]
    miss = json.dumps(page)
    page[-1] = dict(databaseId=12, displayTitle='candidate')
    hit = json.dumps(page)
    for misses in (-1, 0, 3, 30):
        responses = [url] if misses < 0 else [''] + [miss] * misses + [hit]
        pauses = []

        def replay():
            replies = iter(responses)
            with patch.object(release, 'command', lambda *_: next(replies)):
                try:
                    result = release.dispatch('release-check.yml', dict(commit=SHA), 'candidate')
                except ValueError as error:
                    if misses != 30 or 'run not located' not in str(error):
                        raise
                else:
                    assert result == 12 and misses != 30

        with patch.object(release.time, 'sleep', pauses.append):
            measure('dispatch URL' if misses < 0 else f'dispatch misses={misses}', replay)
        print('  virtual sleep seconds/call', sum(pauses) / 105)


def evidence():
    run = json.dumps(successful_run())
    candidate = json.dumps(manifest())
    inventory = json.dumps([dict(artifacts=[
        dict(id=43, name='release-candidate-12-1', expired=False),
        dict(id=44, name=f'yuanhub-backend-rust-{SHA}-1', expired=False)])])

    def respond(*args):
        if args[:3] == ('gh', 'run', 'download'):
            Path(args[-1], 'candidate.json').write_text(candidate)
            return ''
        assert args[:2] == ('gh', 'api')
        return inventory if '--slurp' in args else run

    with patch.object(gate, 'command', respond):
        cache = {}
        measure('verify empty', lambda: gate.verify(12, SHA, manifest_cache={}))
        gate.verify(12, SHA, manifest_cache=cache)
        measure('verify populated', lambda: gate.verify(12, SHA, manifest_cache=cache))


def main():
    print(platform.system(), platform.machine(), platform.python_version(), 'us p50 p95 max')
    root = release.ROOT / '.test-artifacts'
    root.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=root) as directory:
        folder = Path(directory)
        with patch.object(release, 'STATE', folder / 'candidate.json'), patch.object(release, 'TRACE', None):
            measure('empty', lambda: None)
            selection(folder)
            dispatch()
            evidence()
            status = json.dumps(dict(status='completed', conclusion='success', headSha=SHA, attempt=1))
            with patch.object(release, 'command', lambda *_: status):
                for trace in (None, 'a'*32):
                    release.TRACE = trace
                    measure(f'watch+view log={bool(trace)}', lambda: release.wait_run(12))
            events = (folder / 'timing.jsonl').read_text().splitlines()
            assert len(events) == 105 * 4


if __name__ == '__main__':
    main()
