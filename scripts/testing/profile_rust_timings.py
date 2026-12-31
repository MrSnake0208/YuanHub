"""Offline dev builds only. Run python3 -B -m scripts.testing.profile_rust_timings in a trusted checkout."""
from collections import defaultdict
import os
from pathlib import Path
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from textwrap import dedent
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = (ROOT / '.github/workflows/backend-rs-ci.yml').read_text()
PACKAGES = ('domain', 'application', 'api', 'server')


def step(name):
    body = WORKFLOW.split(f'- name: {name}\n', 1)[1].split('run: |\n', 1)[1]
    return dedent(body.split('\n      - ', 1)[0])


def fixture(folder):
    (folder / 'Cargo.toml').write_text(f'[workspace]\nresolver="3"\nmembers={list(PACKAGES)}\n')
    previous = None
    for name in PACKAGES:
        path = folder / name
        (path / 'src').mkdir(parents=True)
        manifest = f'[package]\nname="yuanhub-{name}"\nversion="0.1.0"\nedition="2024"\n'
        expr = '1'
        if previous:
            manifest += f'[dependencies]\nyuanhub-{previous}={{path="../{previous}"}}\n'
            expr = f'yuanhub_{previous}::value()+1'
        (path / 'Cargo.toml').write_text(manifest)
        if name == 'server':
            (path / 'src/main.rs').write_text(f'fn main() {{ println!("{{}}", {expr}); }}')
        else:
            (path / 'src/lib.rs').write_text(f'pub fn value()->u32 {{ {expr} }}')
        previous = name


def main():
    target = subprocess.check_output(['rustc', '-vV'], text=True).split('host: ')[1].splitlines()[0]
    print(target, subprocess.check_output(['cargo', '-V'], text=True).strip())
    build = step('Build standard release').replace('cargo build --release', 'cargo build --offline')
    assert '--release' not in build and '--timings' in build
    summary = step('Summarize Rust build')
    if not Path('/proc/cpuinfo').exists():
        summary = "nproc() { echo 1; }\n" + summary.replace('/proc/cpuinfo', '/dev/null')
    samples = defaultdict(list)
    scratch = ROOT / '.ai'
    scratch.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=scratch) as tmp:
        folder = Path(tmp)
        fixture(folder)
        env = dict(os.environ, RUNNER_TEMP=tmp, GITHUB_STEP_SUMMARY=os.devnull,
                   TARGET=target, CARGO_TARGET_DIR=tmp+'/target', CARGO_BUILD_JOBS='1',
                   SAMPLE_LINKER='false', TMPDIR=tmp)
        subprocess.run(['cargo', 'generate-lockfile', '--offline'], cwd=tmp, env=env, check=True)

        def run(label, script, code=0):
            start = perf_counter_ns()
            result = subprocess.run(['bash', '-eo', 'pipefail', '-c', script], cwd=tmp, env=env,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            samples[label].append((perf_counter_ns() - start) / 1e6)
            assert result.returncode == code, result.stderr

        report = folder / 'cargo-timing.html'
        for i in range(9):
            for timed in ((True, False) if i % 2 else (False, True)):
                # Separate target trees for each pair, retaining the OS file cache.
                target_dir = folder / 'target'
                if target_dir.exists():
                    target_dir.rename(folder / f'previous-{i}-{timed}')
                run('empty bash', ':')
                for phase, rebuilt in [('cold', 4), ('fresh', 0), ('api', 2)]:
                    if phase == 'api':
                        (folder / 'api/src/lib.rs').write_text(
                            f'pub fn value()->u32 {{ yuanhub_application::value()+{2*i+int(timed)+2} }}')
                    run(phase + (' timings' if timed else ' control'),
                        build if timed else build.replace('--timings', ''))
                    assert 'wall=' in (folder / 'build-time.txt').read_text()
                    if timed:
                        run(phase + ' summary', summary)
                        lines = (folder / 'summary.txt').read_text()
                        assert lines.count('rebuilt') == rebuilt and lines.count('fresh') == 4-rebuilt, lines
                        assert report.stat().st_size > 0
                        if phase == 'cold':
                            html = report.read_text()
                            assert all('yuanhub-' + name in html for name in PACKAGES)
        # Model a visible linker. Bash sleep, loop, output and EXIT trap run unchanged.
        env['SAMPLE_LINKER'] = 'true'
        sample = folder / 'linker-samples.txt'
        for code in (0, 101):
            for _ in range(3):
                run(f'sampler {code}', 'pgrep() { echo 123; }\ngrep() { return 0; }\n'
                    + f'cargo() {{ sleep 0.60; return {code}; }}\n' + build, code)
                rows = sample.read_text().splitlines()
                assert rows[0].endswith(' start') and len(rows) >= 2
                assert all(row.endswith(' 123') for row in rows[1:])
                assert 'wall=' in (folder / 'build-time.txt').read_text()
                assert not (folder / 'target/cargo-timings/cargo-timing.html').exists()
        before = sample.read_bytes()
        run('observe stop', 'sleep 0.35')
        assert sample.read_bytes() == before
        print('last HTML bytes', report.stat().st_size)
    print('milliseconds              n    min    p50    max')
    for label, values in samples.items():
        if len(values) in (9, 18):
            values = values[1:]
        print(f'{label:24} {len(values)} {min(values):6.2f} {median(values):6.2f} {max(values):6.2f}')


if __name__ == '__main__':
    main()
