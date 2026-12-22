"""Install a trusted checkout's frontend receiver as root, outside the web root."""
import argparse
import json
import os
from pathlib import Path
import runpy
import tempfile

source = Path(__file__).resolve().parent
entry = runpy.run_path(str(source / 'frontend_entry.py'))
parser = argparse.ArgumentParser()
parser.add_argument('--tools-dir', type=Path, required=True)
parser.add_argument('--frontend-root', required=True)
parser.add_argument('--api-base', required=True)
parser.add_argument('--keep-releases', default='')
args = parser.parse_args()
if os.geteuid() != 0:
    parser.error('run as root')
policy = dict(FRONTEND_ROOT=args.frontend_root, API_BASE=args.api_base, KEEP_RELEASES=args.keep_releases)
entry['validate_policy'](policy)
target, root = args.tools_dir, Path(args.frontend_root)
if (not target.is_absolute() or target.resolve() != target or target == source
        or root.is_relative_to(target) or target.is_relative_to(root)):
    parser.error('choose a dedicated absolute tools directory separate from the site')
for parent in target.parents:
    entry['trusted'](parent, directory=True)
target.mkdir(mode=0o755, exist_ok=True)
entry['trusted'](target, directory=True)
target.chmod(0o755)
for name in (*entry['FILES'], entry['CONFIG']):
    content = (json.dumps(policy) + '\n').encode() if name == entry['CONFIG'] else (source / name).read_bytes()
    with tempfile.NamedTemporaryFile(dir=target, delete=False) as tmp:
        tmp.write(content)
        os.fchmod(tmp.fileno(), 0o644)
    destination = target / name
    os.replace(tmp.name, destination)
    entry['trusted'](destination)
if entry['tools_digest'](target) != entry['tools_digest'](source):
    raise SystemExit('Installed frontend tools differ from source')
print('Installed frontend tools:', entry['tools_digest'](target))
