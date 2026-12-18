#!/usr/bin/env bash
set -euo pipefail
umask 077

base=/opt/yuanhub-fast-proxy
site=/etc/nginx/sites-available/yuanhub-api
link=/etc/nginx/sites-enabled/yuanhub-api
drop=/etc/nginx/conf.d/yuanhub-fast-proxy.conf
legacy_drop=/etc/nginx/conf.d/yuanhub-read-canary.conf
unit=yuanhub-fast-proxy
unitfile=/etc/systemd/system/$unit.service
initial=156c49bb276e3dc65fae12759edec9d959125592f15e6464f123f4f4763b7e25

exec 9>/run/lock/yuanhub-fast-proxy.lock
flock -w 10 9

sha() { sha256sum "$1" | cut -d ' ' -f1; }

check_stage() {
  local uid=${SUDO_UID:-$EUID} home
  [[ "$uid" =~ ^[0-9]+$ ]] || return 1
  home=$(getent passwd "$uid" | cut -d: -f6) || return 1
  [[ "$home" == /* && "$home" != / && "$1" =~ ^"$home"/\.cache/yuanhub-fast-proxy\.[a-zA-Z0-9_-]+$ ]]
}

site_check() {
  test "$(readlink "$link")" = "$site"
  test ! -L "$site"
  test "$(stat -c '%u:%g:%a' "$site")" = 0:0:644
}

replace_site() {
  local target
  target=$(mktemp /etc/nginx/sites-available/.yuanhub-api.XXXXXXXX)
  cp -a "$1" "$target"
  mv -T "$target" "$site"
}

set_drop() {
  local target
  target=$(mktemp /etc/nginx/conf.d/.yuanhub-fast-proxy.XXXXXXXX)
  install -m 0644 "$1" "$target"
  mv -T "$target" "$drop"
}

reload_nginx() {
  /usr/sbin/nginx -t &&
  systemctl reload nginx &&
  systemctl is-active nginx
}

build_site_candidate() {
  python3 - "$base" <<'PY'
from pathlib import Path
from sys import argv
base = Path(argv[1])
source = (base / 'site.original').read_text()
start = '    location / {\n'
end = '\n    }\n'
assert source.count(start) == 1
before, rest = source.split(start, 1)
ordinary, after = rest.split(end, 1)
guard = """        recursive_error_pages on;
        error_page 418 = @yuanhub_read_fast;
        error_page 419 = @yuanhub_write_fast;
        if ($yuanhub_read_fast) { return 418; }
        if ($yuanhub_write_fast) { return 419; }
"""
fallback = """    location @yuanhub_read_origin {
        proxy_next_upstream off;
        proxy_set_header X-YuanHub-Read-Canary "";
"""
candidate = before + f'    include {base}/nginx-server.conf;\n\n' + start + guard + ordinary + end + '\n' + fallback + ordinary + end + after
(base / 'site.candidate').write_text(candidate)
PY
  chmod 0644 "$base/site.candidate"
}

render_rollout_drop() {
  local src=$1 dst=$2 pct=$3 priv=$4 writes=$5
  python3 - "$src" "$dst" "$pct" "$priv" "$writes" <<'PY'
from pathlib import Path
from sys import argv
src = Path(argv[1]).read_text()
dst = Path(argv[2])
pct = int(argv[3])
priv = int(argv[4])
writes = int(argv[5])
lines = [l for l in src.splitlines() if 'replace-with-window-marker' not in l]
out = '\n'.join(lines) + '\n'
if pct == 100:
    out = out.replace('    * 0;\n', '    * 1;\n', 1)
elif pct > 0:
    out = out.replace('    * 0;\n', f'    {pct}% 1;\n    * 0;\n', 1)
if priv == 1:
    out = out.replace(
        'map $host $yuanhub_read_private_enabled {\n    default 0;\n}',
        'map $host $yuanhub_read_private_enabled {\n    default 1;\n}',
        1,
    )
if writes == 1:
    out = out.replace(
        'map $host $yuanhub_write_enabled {\n    default 0;\n}',
        'map $host $yuanhub_write_enabled {\n    default 1;\n}',
        1,
    )
dst.write_text(out)
PY
}

render_active_service() {
  local priv=$1 writes=$2
  python3 - "$base/$unit.service" "$base/$unit.service.active" "$priv" "$writes" <<'PY'
from pathlib import Path
from sys import argv
text = Path(argv[1]).read_text()
priv = int(argv[3])
writes = int(argv[4])
if priv == 1:
    text = text.replace('Environment=YUANHUB_PRIVATE_READS=0', 'Environment=YUANHUB_PRIVATE_READS=1', 1)
if writes == 1:
    text = text.replace('Environment=YUANHUB_FAST_WRITES=0', 'Environment=YUANHUB_FAST_WRITES=1', 1)
Path(argv[2]).write_text(text)
PY
}

wait_ready() {
  local i
  for i in $(seq 1 35); do
    if curl -fsS --max-time 1 http://127.0.0.1:18786/health 2>/dev/null | grep -Eq '"ready":([2-9]|[1-9][0-9]+)'; then
      return 0
    fi
    sleep 1
  done
  return 1
}

wait_drain() {
  local i health_json
  for i in $(seq 1 20); do
    if ! health_json=$(curl -sS --max-time 1 http://127.0.0.1:18786/health 2>/dev/null); then
      return 0
    fi
    if python3 -c 'import json,sys; d=json.loads(sys.stdin.read()); sys.exit(0 if d.get("in_flight", -1) == 0 else 1)' <<<"$health_json" 2>/dev/null; then
      return 0
    fi
    sleep 0.5
  done
  return 0
}

rollback() {
  site_check
  local current
  current=$(sha "$site")
  if [[ "$current" != "$initial" || -e "$drop" ]]; then
    if [[ -e "$base/site.original" ]]; then
      test "$(sha "$base/site.original")" = "$initial"
      if [[ -e "$drop" ]]; then
        mv -T "$drop" "$base/drop.removed"
      fi
      replace_site "$base/site.original"
      if ! reload_nginx; then
        [[ -e "$base/site.candidate" ]] && replace_site "$base/site.candidate"
        [[ -e "$base/drop.removed" ]] && mv -T "$base/drop.removed" "$drop"
        /usr/sbin/nginx -t || true
        return 1
      fi
    fi
  fi
  systemctl stop "$unit.service" 2>/dev/null || :
  systemctl disable "$unit.service" 2>/dev/null || :
  rm -f "$unitfile"
  systemctl daemon-reload
  site_check
  test "$(sha "$site")" = "$initial"
  echo "ROLLBACK_OK sha=$(sha "$site")"
}

case "${1:-}" in
  stage)
    stage=$2
    marker=$3
    shift 3
    check_stage "$stage"
    [[ "$marker" =~ ^[a-f0-9]{32}$ ]]
    site_check
    test "$(sha "$site")" = "$initial"
    test ! -e "$drop"
    test ! -e "$legacy_drop"
    /usr/sbin/nginx -t

    install -d -m 0755 "$base"
    for spec in "api-fast-proxy:0755" "nginx-http.conf:0644" "nginx-server.conf:0644" "$unit.service:0644" "deploy.sh:0755"; do
      name=${spec%%:*}
      mode=${spec##*:}
      test "$#" -gt 0
      expected_sha=$1
      shift
      install -m "$mode" "$stage/$name" "$base/$name"
      test "$(sha "$base/$name")" = "$expected_sha"
    done

    cp -a "$site" "$base/site.original"
    build_site_candidate
    sed "s/replace-with-window-marker/$marker/g" "$base/nginx-http.conf" > "$base/drop.candidate"
    sha "$base/drop.candidate" > "$base/drop.hash"

    install -m 0644 "$base/$unit.service" "$unitfile"
    systemctl daemon-reload
    systemctl enable "$unit.service"
    systemctl restart "$unit.service"

    ready_ok=0
    if wait_ready; then
      ready_ok=1
    fi
    echo "=== HEALTH ==="
    curl -sS --max-time 2 http://127.0.0.1:18786/health || true
    echo ""
    if [[ "$ready_ok" != "1" ]]; then
      echo "ERROR: fast proxy did not reach ready>=2; aborting before touching Nginx" >&2
      systemctl stop "$unit.service" || true
      exit 1
    fi

    site_check
    test "$(sha "$site")" = "$initial"
    set_drop "$base/drop.candidate"
    replace_site "$base/site.candidate"
    if ! reload_nginx; then
      rollback
      exit 1
    fi
    echo "STAGE_OK marker=$marker"
    ;;

  rollout)
    pct=$2
    priv=${3:-0}
    writes=${4:-0}
    [[ "$pct" =~ ^(0|5|10|20|30|50|100)$ ]]
    [[ "$priv" =~ ^(0|1)$ ]]
    [[ "$writes" =~ ^(0|1)$ ]]
    site_check
    test -e "$base/nginx-http.conf"
    test -e "$base/site.candidate"

    cp -a "$drop" "$base/drop.previous" 2>/dev/null || true
    if [[ -e "$drop" ]] && grep -q 'yuanhub_write_enabled' "$drop"; then
      python3 - "$drop" "$base/drop.drain" <<'PY'
from pathlib import Path
from sys import argv
text = Path(argv[1]).read_text()
text = text.replace(
    'map $host $yuanhub_write_enabled {\n    default 1;\n}',
    'map $host $yuanhub_write_enabled {\n    default 0;\n}',
    1,
)
Path(argv[2]).write_text(text)
PY
      set_drop "$base/drop.drain"
      if ! reload_nginx; then
        [[ -e "$base/drop.previous" ]] && set_drop "$base/drop.previous"
        reload_nginx || true
        exit 1
      fi
    fi
    wait_drain

    render_rollout_drop "$base/nginx-http.conf" "$base/drop.rollout" "$pct" "$priv" "$writes"
    render_active_service "$priv" "$writes"
    install -m 0644 "$base/$unit.service.active" "$unitfile"
    systemctl daemon-reload
    systemctl restart "$unit.service"
    if ! wait_ready; then
      echo "ERROR: fast proxy did not reach ready>=2 during rollout" >&2
      exit 1
    fi
    set_drop "$base/drop.rollout"
    if ! reload_nginx; then
      [[ -e "$base/drop.previous" ]] && set_drop "$base/drop.previous"
      reload_nginx || true
      exit 1
    fi
    sha "$drop" > "$base/drop.hash"
    echo "ROLLOUT_OK pct=$pct private=$priv writes=$writes"
    ;;

  upgrade)
    stage=$2
    pct=$3
    priv=$4
    shift 4
    writes=0
    if [[ "${1:-}" =~ ^(0|1)$ ]]; then
      writes=$1
      shift
    fi
    check_stage "$stage"
    [[ "$pct" =~ ^(0|5|10|20|30|50|100)$ ]]
    [[ "$priv" =~ ^(0|1)$ ]]
    [[ "$writes" =~ ^(0|1)$ ]]
    site_check
    test -e "$base/site.original"
    test "$(sha "$base/site.original")" = "$initial"
    /usr/sbin/nginx -t

    cp -a "$drop" "$base/drop.previous" 2>/dev/null || true
    cp -a "$site" "$base/site.previous" 2>/dev/null || true
    if [[ -e "$drop" ]] && grep -q 'yuanhub_write_enabled' "$drop"; then
      python3 - "$drop" "$base/drop.drain" <<'PY'
from pathlib import Path
from sys import argv
text = Path(argv[1]).read_text()
text = text.replace(
    'map $host $yuanhub_write_enabled {\n    default 1;\n}',
    'map $host $yuanhub_write_enabled {\n    default 0;\n}',
    1,
)
Path(argv[2]).write_text(text)
PY
      set_drop "$base/drop.drain"
      if ! reload_nginx; then
        [[ -e "$base/drop.previous" ]] && set_drop "$base/drop.previous"
        reload_nginx || true
        exit 1
      fi
    fi
    wait_drain

    for spec in "api-fast-proxy:0755" "nginx-http.conf:0644" "nginx-server.conf:0644" "$unit.service:0644" "deploy.sh:0755"; do
      name=${spec%%:*}
      mode=${spec##*:}
      test "$#" -gt 0
      expected_sha=$1
      shift
      tmp=$(mktemp "$base/.${name}.XXXXXXXX")
      install -m "$mode" "$stage/$name" "$tmp"
      test "$(sha "$tmp")" = "$expected_sha"
      mv -T "$tmp" "$base/$name"
    done

    build_site_candidate
    render_rollout_drop "$base/nginx-http.conf" "$base/drop.rollout" "$pct" "$priv" "$writes"
    render_active_service "$priv" "$writes"
    install -m 0644 "$base/$unit.service.active" "$unitfile"
    systemctl daemon-reload
    systemctl restart "$unit.service"
    if ! wait_ready; then
      echo "ERROR: fast proxy did not reach ready>=2 after upgrade; keeping write channel closed" >&2
      exit 1
    fi

    set_drop "$base/drop.rollout"
    replace_site "$base/site.candidate"
    if ! reload_nginx; then
      [[ -e "$base/site.previous" ]] && replace_site "$base/site.previous"
      [[ -e "$base/drop.previous" ]] && set_drop "$base/drop.previous"
      reload_nginx || true
      exit 1
    fi
    sha "$drop" > "$base/drop.hash"
    echo "UPGRADE_OK pct=$pct private=$priv writes=$writes"
    ;;

  rollback)
    rollback
    ;;

  *)
    echo "Usage: $0 {stage|rollout|upgrade|rollback}" >&2
    exit 2
    ;;
esac
