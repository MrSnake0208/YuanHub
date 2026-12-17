#!/usr/bin/env bash
set -euo pipefail

: "${BACKEND_ROOT:?BACKEND_ROOT is required}"
: "${RELEASE_VERSION:?RELEASE_VERSION is required}"
: "${RELEASE_COMMIT:?RELEASE_COMMIT is required}"
DEPLOY_PHASE="${DEPLOY_PHASE:-release}"
case "$DEPLOY_PHASE" in
  config)
    : "${FEATURE_FINGERPRINT:?FEATURE_FINGERPRINT is required}"
    [[ "${EXPECTED_JAR_SHA256:-}" =~ ^[a-f0-9]{64}$ ]] || { echo "Expected CI jar digest required" >&2; exit 1; }
    ;;
  prepare|release)
    : "${PREBUILT_JAR:?PREBUILT_JAR from successful CI is required}"
    [ -s "$PREBUILT_JAR" ] || { echo "CI jar is missing; server builds are disabled" >&2; exit 1; }
    ;;
  *) echo "Invalid DEPLOY_PHASE" >&2; exit 1 ;;
esac
if [ "$DEPLOY_PHASE" != prepare ]; then
  : "${BACKEND_URL:?BACKEND_URL is required}"
fi
if [ "$DEPLOY_PHASE" = release ]; then
  : "${PRODUCT_VERSION:?PRODUCT_VERSION is required}"
fi
[[ "$RELEASE_COMMIT" =~ ^[0-9a-f]{40}$ ]] || { echo "RELEASE_COMMIT must be a full SHA" >&2; exit 1; }

DRAIN_SECONDS="${DRAIN_SECONDS:-45}"
LEGACY_SERVICE="${LEGACY_SERVICE:-yuanhub-backend}"
LEGACY_CAPTURE_DRAIN_SECONDS="${LEGACY_CAPTURE_DRAIN_SECONDS:-2100}"
SYSTEMCTL="${SYSTEMCTL:-$(command -v systemctl 2>/dev/null || true)}"
NGINX="${NGINX:-$(command -v nginx 2>/dev/null || true)}"
SYSTEMCTL="${SYSTEMCTL:-/usr/bin/systemctl}"
NGINX="${NGINX:-/usr/sbin/nginx}"

[[ "$RELEASE_VERSION" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?$ ]] || {
  echo "RELEASE_VERSION must be a v-prefixed semantic version" >&2; exit 1;
}
case "$DRAIN_SECONDS" in ''|*[!0-9]*) DRAIN_SECONDS=45 ;; esac
case "$LEGACY_CAPTURE_DRAIN_SECONDS" in ''|*[!0-9]*) LEGACY_CAPTURE_DRAIN_SECONDS=2100 ;; esac

# KEEP_RELEASES: 除两个槽位仍引用的版本外,按新旧保留的发布目录数。
# 未设置或为空时默认 5;0 表示不清理;非法值视为不清理并打印警告。
KEEP_RELEASES="${KEEP_RELEASES:-5}"
case "$KEEP_RELEASES" in
  *[!0-9]*) echo "Warning: invalid KEEP_RELEASES '$KEEP_RELEASES'; keeping every release" >&2; KEEP_RELEASES=0 ;;
esac

RELEASES_DIR="$BACKEND_ROOT/releases"
RELEASE_DIR="$RELEASES_DIR/$RELEASE_VERSION"
if [ -n "${PULL_KEY:-}" ]; then
  [[ "$PULL_KEY" =~ ^[a-f0-9]{64}$ && "${PULL_JAR_SHA256:-}" =~ ^[a-f0-9]{64}$ ]] || exit 1
  RELEASE_DIR="$RELEASE_DIR-p$PULL_KEY"
fi
SLOTS_DIR="$BACKEND_ROOT/slots"
STATE_DIR="$BACKEND_ROOT/state"
ACTIVE_SLOT_FILE="$STATE_DIR/active-slot"
DRAIN_PID_FILE="$STATE_DIR/drain.pid"
DRAIN_LOG_FILE="$STATE_DIR/drain.log"
NGINX_ACTIVE_FILE="$BACKEND_ROOT/nginx/active.conf"

report_slot_memory() {
  local low="$1" units service current unexpected legacy="${LEGACY_SERVICE%.service}.service"
  local active_service="yuanhub-backend@$active_slot.service"
  if [ "$active_slot" = legacy ]; then active_service="$legacy"; fi
  if ! units="$("$SYSTEMCTL" list-units --state=active --plain --full --no-legend --no-pager \
      'yuanhub-backend@*.service' "$legacy")"; then
    echo "Warning: could not list active backend services" >&2
    return 0
  fi
  while read -r service _; do
    case "$service" in
      yuanhub-backend@*.service|"$legacy") ;;
      *) continue ;;
    esac
    unexpected=0
    if [ "$service" != "$active_service" ] && [ "$service" != "yuanhub-backend@$target_slot.service" ]; then
      unexpected=1
      echo "Warning: unexpected active service $service (active=$active_slot target=$target_slot)" >&2
    fi
    current="$("$SYSTEMCTL" show -p MemoryCurrent --value "$service" 2>/dev/null || true)"
    if [ "$low" = 1 ] || [ "$unexpected" = 1 ]; then
      echo "Warning: $service MemoryCurrent=${current:-unknown}" >&2
    else
      echo "$service MemoryCurrent=${current:-unknown}"
    fi
  done <<< "$units"
}

check_memory_admission() {
  local available low=0
  available="$(awk '$1 == "MemAvailable:" && $2 ~ /^[0-9]+$/ && $3 == "kB" {print int($2 / 1024); exit}' \
    /proc/meminfo 2>/dev/null || true)"
  if [ -z "$available" ]; then
    echo "Warning: cannot read MemAvailable from /proc/meminfo; skipping memory admission" >&2
  elif [ -n "$MEM_ADMISSION_MIN_MB" ] && [ "$available" -lt "$MEM_ADMISSION_MIN_MB" ]; then
    low=1
    echo "Warning: MemAvailable=${available} MiB below MEM_ADMISSION_MIN_MB=${MEM_ADMISSION_MIN_MB} MiB" >&2
  elif [ "$1" = start ]; then
    echo "MemAvailable=${available} MiB MEM_ADMISSION_MIN_MB=${MEM_ADMISSION_MIN_MB:-unset}"
  fi
  if [ "$1" = start ] || [ "$low" = 1 ]; then
    report_slot_memory "$low"
  fi
  if [ "$low" = 1 ] && [ "$MEM_ADMISSION_ENFORCE" = 1 ]; then
    echo "Memory admission refused before starting $target_slot (MEM_ADMISSION_ENFORCE=1)" >&2
    exit 1
  fi
}

record_drain_result() {
  local tmp
  tmp="$(mktemp "$STATE_DIR/.drain-result.XXXXXXXX")" &&
    printf '%s slot=%s result=%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$1" "$2" > "$tmp" &&
    mv -f "$tmp" "$STATE_DIR/drain-result" && return 0
  echo "Warning: could not record drain result for $1: $2" >&2
}

stop_old_slot() {
  local old_service state result=stop-failed deadline attempt stop_ok=1
  case "$1" in
    blue|green) old_service="yuanhub-backend@$1.service" ;;
    legacy) old_service="$LEGACY_SERVICE" ;;
    *) return 1 ;;
  esac
  sudo -n "$SYSTEMCTL" stop "$old_service" || stop_ok=0
  # is-active exits nonzero for both terminated units and probes that failed.
  deadline=$((SECONDS + 70))
  for ((attempt=0; attempt<=35; attempt++)); do
    state="$("$SYSTEMCTL" is-active "$old_service" || true)"
    case "$state" in
      failed)
        if [ "$stop_ok" = 0 ]; then echo "Warning: stop command failed for $old_service" >&2; fi
        echo "$old_service exited with state=failed; check the unit journal"
        result=stopped
        break ;;
      inactive)
        if [ "$stop_ok" = 1 ]; then result=stopped; fi
        break ;;
      active|activating|reloading|deactivating|refreshing)
        if [ "$stop_ok" = 0 ]; then break; fi
        if (( SECONDS >= deadline || attempt == 35 )); then result=still-active; break; fi
        sleep 2 ;;
      *) break ;;
    esac
  done
  if [ "$result" != stopped ]; then
    echo "Warning: could not stop $old_service: $result (state=${state:-unknown})" >&2
  fi
  record_drain_result "$1" "$result"
}

cleanup_old_releases() {
  # 在公开验证确认新槽位接管后调用;两个槽位 env 仍引用的版本(含正在排空的旧槽)永远保留。
  # 只删 releases/ 下形如 v*.*.* 的版本目录,未知文件不碰;清理失败只打印警告。
  [ "$KEEP_RELEASES" -gt 0 ] || return 0
  local protected_blue="" protected_green="" slot jar name entry kept=0
  for slot in blue green; do
    jar=""
    if [ -f "$SLOTS_DIR/$slot.env" ]; then
      jar="$(sed -n 's/^YUANHUB_JAR=//p' "$SLOTS_DIR/$slot.env" | tail -n 1)"
    fi
    if [ -n "$jar" ] && [ -f "$jar" ]; then
      case "$slot" in
        blue) protected_blue="$(basename "$(dirname "$jar")")" ;;
        green) protected_green="$(basename "$(dirname "$jar")")" ;;
      esac
    fi
  done
  # ls -1t 按修改时间从新到旧列出;版本目录名不含空白,可以安全按行读取。
  while IFS= read -r name; do
    [ -n "$name" ] || continue
    entry="$RELEASES_DIR/$name"
    [ -d "$entry" ] && [ ! -L "$entry" ] || continue
    [[ "$name" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?(-p[a-f0-9]{64})?$ ]] || continue
    if [ "$name" = "$protected_blue" ] || [ "$name" = "$protected_green" ]; then
      continue
    fi
    if [ "$kept" -lt "$KEEP_RELEASES" ]; then
      kept=$((kept + 1))
      continue
    fi
    rm -rf -- "$entry" || echo "Warning: could not clean old release $name" >&2
  done < <(ls -1t "$RELEASES_DIR" 2>/dev/null)
  # 滞留超过 1 天的临时 stage 目录(.<version>.XXXXXXXX)也可清理;其余未知内容不碰。
  while IFS= read -r entry; do
    rm -rf -- "$entry" || echo "Warning: could not clean stale stage $(basename "$entry")" >&2
  done < <(find "$RELEASES_DIR" -mindepth 1 -maxdepth 1 -type d -name '.v*.*' -mtime +1 2>/dev/null)
}

mkdir -p "$RELEASES_DIR"
for tool in java python3; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required on the deployment server" >&2; exit 1; }
done
java_major="$(java -version 2>&1 | sed -n 's/.*version "\([0-9][0-9]*\).*/\1/p' | head -n 1)"
[ "$java_major" = "21" ] || { echo "Java 21 runtime is required" >&2; exit 1; }

if [ "$DEPLOY_PHASE" = prepare ] && [ -f "$BACKEND_ROOT/shared/bin/feature-guard.py" ]; then
  python3 -I "$BACKEND_ROOT/shared/bin/feature-guard.py" prepare "$BACKEND_ROOT" "$PREBUILT_JAR"
fi

if [ "$DEPLOY_PHASE" != prepare ]; then
  mkdir -p "$SLOTS_DIR" "$STATE_DIR" "$BACKEND_ROOT/nginx" "$BACKEND_ROOT/logs"

  command -v curl >/dev/null 2>&1 || { echo "curl is required on the deployment server" >&2; exit 1; }
  [ -x "$SYSTEMCTL" ] || { echo "systemctl not found at $SYSTEMCTL" >&2; exit 1; }
  [ -x "$NGINX" ] || { echo "nginx not found at $NGINX" >&2; exit 1; }
  [ -f "$BACKEND_ROOT/shared/backend.env" ] || {
    echo "Missing $BACKEND_ROOT/shared/backend.env" >&2
    exit 1
  }
  [ -f "$NGINX_ACTIVE_FILE" ] || {
    echo "Blue/green bootstrap has not created $NGINX_ACTIVE_FILE" >&2
    exit 1
  }

  exec 7>"$STATE_DIR/feature-deploy.lock"
  flock -n 7 || { echo "Another deployment is running" >&2; exit 1; }
  active_slot="$(tr -d '[:space:]' < "$ACTIVE_SLOT_FILE" 2>/dev/null || true)"
  case "$active_slot" in
    blue|green|legacy) ;;
    '') active_slot=legacy ;;
    *) echo "Invalid active slot: $active_slot" >&2; exit 1 ;;
  esac
  # Legacy already occupies 8080, so like blue it stages green on 8081.
  if [ "$active_slot" = green ]; then target_slot=blue; else target_slot=green; fi

  # The transfer scripts do not forward these settings. Never source backend.env.
  MEM_ADMISSION_MIN_MB="${MEM_ADMISSION_MIN_MB-$(sed -n 's/^MEM_ADMISSION_MIN_MB=//p' "$BACKEND_ROOT/shared/backend.env" | tail -n 1)}"
  MEM_ADMISSION_ENFORCE="${MEM_ADMISSION_ENFORCE-$(sed -n 's/^MEM_ADMISSION_ENFORCE=//p' "$BACKEND_ROOT/shared/backend.env" | tail -n 1)}"
  if [[ ! "$MEM_ADMISSION_MIN_MB" =~ ^[0-9]{0,18}$ ]]; then
    echo "Warning: invalid MEM_ADMISSION_MIN_MB; skipping memory admission" >&2
    MEM_ADMISSION_MIN_MB=""
  fi
  # Fail early for a new version. Same-version retries and config recovery may
  # finish without starting a JVM, including unsealing an already verified slot.
  if [ "$MEM_ADMISSION_ENFORCE" = 1 ] && [ -n "$MEM_ADMISSION_MIN_MB" ] &&
     [ "$DEPLOY_PHASE" = release ] &&
     ! grep -Fxq "YUANHUB_BACKEND_VERSION=$RELEASE_VERSION" "$SLOTS_DIR/$active_slot.env" 2>/dev/null; then
    check_memory_admission preflight
  fi

  slot_port() {
    case "$1" in
      blue) echo 8080 ;;
      green) echo 8081 ;;
      *) return 1 ;;
    esac
  }

  slot_management_port() {
    case "$1" in
      blue) echo 18080 ;;
      green) echo 18081 ;;
      *) return 1 ;;
    esac
  }

  metadata_token="$(sed -n 's/^YUANHUB_RELEASE_METADATA_TOKEN=//p' "$BACKEND_ROOT/shared/backend.env" | tail -n 1)"
  version_request() {
    printf 'X-Release-Metadata: %s\n' "$metadata_token" | curl -fsS -H @- "$@"
  }

  version_payload_matches() {
    printf '%s' "$1" | python3 -I -c '
import json, sys
data = json.load(sys.stdin).get("data") or {}
version, commit, expected, share, documents = sys.argv[1:]
if (data.get("documents_sha256") or "") != documents:
    sys.exit(1)
actual = (data.get("git") or {}).get("commit_id") or data.get("backend_commit")
if version and (data.get("backend_version") != version or actual != commit):
    sys.exit(1)
features = data.get("feature_config")
if expected and features != json.loads(expected):
    sys.exit(1)
if share and json.dumps(data.get("share_state"), sort_keys=True) != json.dumps(json.loads(share), sort_keys=True):
    sys.exit(1)
if not expected and features and (features.get("instance_profile") != "uncontrolled" or features.get("input_fingerprint") != ""):
    sys.exit(1)
' "${2-$RELEASE_VERSION}" "${3-$RELEASE_COMMIT}" "${4-$expected_config}" "$expected_share" "$expected_documents"
  }

  shared="$BACKEND_ROOT/shared"
  guard_file="$shared/bin/feature-guard.py"
  guard() { python3 -I "$guard_file" "$1" "$BACKEND_ROOT" "${@:2}"; }
  expected_config=""
  expected_share=""
  expected_documents=""
  pending=""
  sealed=""
  active_config=""
  active_payload=""
  if [ -f "$guard_file" ]; then
    if [ "$DEPLOY_PHASE" = config ]; then pending="$(guard resume "$FEATURE_FINGERPRINT")"; fi
    expected_documents="$(guard documents)"
    expected_share="$(guard share)"
    active_config="$(guard active "$active_slot")"
    [ -n "$metadata_token" ] || { echo "Missing release metadata token" >&2; exit 1; }
    if [ -e "$shared/features.env.applying" ] || [ -L "$shared/features.env.applying" ]; then
      echo "Warning: removing abandoned feature application" >&2
      rm -f "$shared/features.env.applying"
    fi
  else
    # Before bootstrap only the original unconfigured deployment is allowed.
    [ "$DEPLOY_PHASE" != config ] || { echo "Install the resident feature guard first" >&2; exit 1; }
    python3 -I - "$PREBUILT_JAR" <<'PY'
import sys, zipfile
if zipfile.is_zipfile(sys.argv[1]):
    with zipfile.ZipFile(sys.argv[1]) as jar:
        path = "BOOT-INF/classes/yuanhub/feature-settings.tsv"
        if path in jar.namelist() and b"onlineShare\t" in jar.read(path):
            sys.exit("Install the resident guard and initialize share protection offline first")
PY
    for file in "$shared"/features.env* "$shared"/state/share-* "$SLOTS_DIR"/*.features.env "$STATE_DIR/features-managed" "$BACKEND_ROOT"/history/*/feature-config.json; do
      if [ -e "$file" ] || [ -L "$file" ]; then echo "Feature guard required" >&2; exit 1; fi
    done
    for file in "$shared/backend.env" "$shared/version.env" "$SLOTS_DIR"/*.env; do
      if [ -f "$file" ] && grep -Eq '^[[:space:]]*YUANHUB_(FEATURE_|INSTANCE_PROFILE)' "$file"; then
        echo "Misplaced settings or unguarded instance" >&2; exit 1
      fi
    done
  fi

  if [ "$active_slot" != legacy ]; then
    active_port="$(slot_port "$active_slot")"
    if [ -n "$active_config" ] && ! grep -Fq "127.0.0.1:$active_port " "$NGINX_ACTIVE_FILE" &&
       ! grep -Fq "127.0.0.1:$active_port;" "$NGINX_ACTIVE_FILE"; then
      echo "Upstream and active slot disagree. Resolve the interrupted cutover first." >&2; exit 1
    fi
    active_payload="$(version_request --max-time 5 "http://127.0.0.1:$active_port/version" 2>/dev/null || true)"
    if [ -n "$active_config" ] && [ "$active_config" != null ]; then
      version_payload_matches "$active_payload" "" "" "$active_config" || {
        echo "Running configuration differs from the approved snapshot" >&2; exit 1;
      }
    fi
  fi
  if [ "$DEPLOY_PHASE" = config ]; then
    [ "$active_config" != null ] && version_payload_matches "$active_payload" "$RELEASE_VERSION" "$RELEASE_COMMIT" "$active_config" || {
      echo "Config requires the currently running feature-capable release" >&2; exit 1;
    }
    active_env="$SLOTS_DIR/$active_slot.env"
    PREBUILT_JAR="$(sed -n 's/^YUANHUB_JAR=//p' "$active_env")"
    PRODUCT_VERSION="$(sed -n 's/^YUANHUB_PRODUCT_VERSION=//p' "$active_env")"
    : "${PRODUCT_VERSION:?Missing active product version}"
    RELEASE_DIR="$(dirname "$PREBUILT_JAR")"
    [[ "$PREBUILT_JAR" == "$RELEASES_DIR/"*/app.jar ]] || exit 1
    python3 -I - "$PREBUILT_JAR" "$EXPECTED_JAR_SHA256" <<'PY'
import hashlib, json, pathlib, sys
jar = pathlib.Path(sys.argv[1])
actual = hashlib.sha256(jar.read_bytes()).hexdigest()
meta = jar.with_name("deploy-meta.json")
if actual != sys.argv[2] or (meta.exists() and json.loads(meta.read_bytes()).get("jarSha256", actual) != actual):
    sys.exit("Active jar, release metadata and CI artifact must match")
PY
  fi

  target_port="$(slot_port "$target_slot")"
  target_management_port="$(slot_management_port "$target_slot")"
  echo "Active slot: $active_slot"
  echo "Target slot: $target_slot (app=$target_port management=$target_management_port)"
  if [ -f "$guard_file" ]; then
    unit="$("$SYSTEMCTL" show -p ExecStartPre -p EnvironmentFiles "yuanhub-backend@$target_slot.service")"
    [[ "$unit" == *"$guard_file start $BACKEND_ROOT $target_slot"* && "$unit" == *"$SLOTS_DIR/$target_slot.features.env"* ]] || {
      echo "Install the resident unit and reload systemd before deployment" >&2; exit 1;
    }
    history_dir="$(mktemp -d "$BACKEND_ROOT/history/$(date -u +%Y%m%dT%H%M%SZ)-XXXXXXXX")"
    if [ -g "$BACKEND_ROOT/history" ]; then chmod g+rx "$history_dir"; fi
    args=("I1-I9,T1-T4" "$PREBUILT_JAR" "$target_slot" "$history_dir")
    if [ "$DEPLOY_PHASE" = config ]; then args+=("$FEATURE_FINGERPRINT"); fi
    expected_config="$(guard preflight "${args[@]}")"
  else
    history_dir="$(mktemp -d "$BACKEND_ROOT/.deploy-history.XXXXXXXX")"
  fi
  if [ -n "$active_payload" ] && version_payload_matches "$active_payload"; then
    public_payload="$(version_request --max-time 10 -H 'Cache-Control: no-cache' "${BACKEND_URL%/}/version?deploy=$RELEASE_COMMIT" 2>/dev/null || true)"
    if [ -n "$public_payload" ] && version_payload_matches "$public_payload"; then
      if [ -n "$pending" ]; then
        guard unseal "$FEATURE_FINGERPRINT"
        echo "Recovered the verified share configuration."
      fi
      echo "$RELEASE_VERSION and its approved configuration are already active on $active_slot."
      exit 0
    fi
  fi
fi

meta_file="$RELEASE_DIR/deploy-meta.json"
reuse_release=0
if [ "$DEPLOY_PHASE" = config ]; then
  reuse_release=1
elif [ -f "$meta_file" ] && [ -f "$RELEASE_DIR/app.jar" ]; then
  meta_commit="$(python3 -c 'import json,sys; print((json.load(open(sys.argv[1])).get("commit") or ""))' "$meta_file" 2>/dev/null || true)"
  meta_version="$(python3 -c 'import json,sys; print((json.load(open(sys.argv[1])).get("version") or ""))' "$meta_file" 2>/dev/null || true)"
  if [ "$meta_commit" = "$RELEASE_COMMIT" ] && [ "$meta_version" = "$RELEASE_VERSION" ] &&
     cmp -s "$PREBUILT_JAR" "$RELEASE_DIR/app.jar"; then
    reuse_release=1
    echo "Reusing CI release $RELEASE_DIR"
  fi
fi

if [ "$reuse_release" -ne 1 ]; then
  if [ -n "${PULL_KEY:-}" ] && [ "$DEPLOY_PHASE" = release ]; then
    echo "Pull candidate missing or changed; prepare again" >&2
    exit 1
  fi
  # Both slots may reference rollback artifacts, including the stopped slot.
  for slot in blue green; do
    if [ -f "$SLOTS_DIR/$slot.env" ] && grep -qFx "YUANHUB_JAR=$RELEASE_DIR/app.jar" "$SLOTS_DIR/$slot.env"; then
      echo "Refusing to replace release referenced by $slot: $RELEASE_DIR" >&2
      exit 1
    fi
  done
  [ ! -e "$RELEASE_DIR" ] && [ ! -L "$RELEASE_DIR" ] || {
    echo "Refusing to replace existing release: $RELEASE_DIR" >&2; exit 1;
  }
  stage_dir="$(mktemp -d "$RELEASES_DIR/.$RELEASE_VERSION.XXXXXXXX")"
  trap 'rm -rf -- "$stage_dir"' EXIT
  cp "$PREBUILT_JAR" "$stage_dir/app.jar"
  if [ -g "$RELEASES_DIR" ]; then
    chmod g+rx "$stage_dir"
    chmod g+r "$stage_dir/app.jar"
  fi
  portrait_dir="$stage_dir/portrait-normalizer"
  python3 - "$stage_dir/app.jar" "$portrait_dir" <<'PY'
import json
import sys
from pathlib import Path
from zipfile import ZipFile

with ZipFile(sys.argv[1]) as jar:
    prefix = "BOOT-INF/classes/portrait-normalizer/"
    files = ["normalize.py", "config.json", "requirements.txt"]
    files.extend(ref["path"] for ref in json.loads(jar.read(prefix + "config.json"))["references"])
    for name in files:
        target = Path(sys.argv[2]) / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(jar.read(prefix + name))
PY
  # Venv entry points contain absolute paths. Build once at the final path,
  # and keep existing releases pinned to their own interpreter and dependencies.
  cache="$STATE_DIR/portrait-runtime"
  mkdir -p "$cache"
  env_key="$(python3 - "$portrait_dir/requirements.txt" <<'PY'
import hashlib, pathlib, sys, sysconfig
runtime = (sys.executable, sys.version, sysconfig.get_platform(), sysconfig.get_config_var('SOABI'))
print(hashlib.sha256(repr(runtime).encode() + b'\0' + pathlib.Path(sys.argv[1]).read_bytes()).hexdigest())
PY
)"
  (
    flock -x 8
    index="$cache/env-$env_key"
    venv=$(readlink "$index" || true)
    if [[ "$venv" == "$cache"/venv.* ]] &&
       "$venv/bin/python" -I -B -c 'import PIL, numpy, onnxruntime'; then
      echo "Portrait environment reused"
    else
      # Publish the index only after a successful import. Even if interrupted,
      # previously deployed versions point directly at their original path.
      venv=$(mktemp -d "$cache/venv.XXXXXXXX")
      trap 'rm -rf -- "$venv"' EXIT
      python3 -m venv "$venv"
      "$venv/bin/python" -m pip install --disable-pip-version-check --only-binary=:all: -r "$portrait_dir/requirements.txt"
      "$venv/bin/python" -I -B -c 'import PIL, numpy, onnxruntime'
      chmod 0755 "$venv"
      trap - EXIT
      ln -sfn "$venv" "$index"
      echo "Portrait environment created"
    fi
    ln -s "$venv" "$portrait_dir/.venv"
    "$venv/bin/python" -I -B "$portrait_dir/normalize.py" --fetch-model --model-cache "$cache/models"
  ) 8>"$cache/install.lock"
  python3 - "$stage_dir/deploy-meta.json" "$RELEASE_VERSION" "$RELEASE_COMMIT" <<'PY'
import hashlib, json, pathlib, sys
from datetime import datetime, timezone
path, version, commit = sys.argv[1:]
with open(path, "w", encoding="utf-8") as fh:
    json.dump(
        {"version": version, "commit": commit, "builtAt": datetime.now(timezone.utc).isoformat(),
         "jarSha256": hashlib.sha256(pathlib.Path(path).with_name("app.jar").read_bytes()).hexdigest()},
        fh,
        ensure_ascii=False,
        separators=(",", ":"),
    )
    fh.write("\n")
PY
  mv -T -n "$stage_dir" "$RELEASE_DIR"
  [ ! -d "$stage_dir" ] || { echo "Release appeared concurrently: $RELEASE_DIR" >&2; exit 1; }
  trap - EXIT
  echo "Installed CI jar: $RELEASE_DIR"
fi

if [ "$DEPLOY_PHASE" = prepare ]; then
  echo "Prepared $RELEASE_VERSION ($RELEASE_COMMIT); slots and upstream are unchanged."
  exit 0
fi

if [ "$active_slot" = "legacy" ]; then
  legacy_capture_dir="$BACKEND_ROOT/data/star-captures"
  configured_capture_dir="$(sed -n 's/^SHARE_STAR_CAPTURE_DIR=//p' "$BACKEND_ROOT/shared/backend.env" | tail -n 1)"
  if [ -n "$configured_capture_dir" ]; then
    legacy_capture_dir="$configured_capture_dir"
    legacy_capture_dir="${legacy_capture_dir#\"}"
    legacy_capture_dir="${legacy_capture_dir%\"}"
  fi

  if [ -d "$legacy_capture_dir" ]; then
    echo "First blue/green migration: waiting for legacy in-memory star captures to finish before cutover."
    legacy_capture_deadline=$(( $(date +%s) + LEGACY_CAPTURE_DRAIN_SECONDS ))
    while find "$legacy_capture_dir" -mindepth 1 -maxdepth 1 -type d -name 'capture-*' -print -quit | grep -q .; do
      if [ "$(date +%s)" -ge "$legacy_capture_deadline" ]; then
        echo "Legacy star-capture drain timed out after ${LEGACY_CAPTURE_DRAIN_SECONDS}s; keeping legacy online." >&2
        echo "Retry the release after pending captures are consumed/expired, or inspect: $legacy_capture_dir" >&2
        exit 1
      fi
      sleep 10
    done
    echo "Legacy star-capture directory is clear; first cutover can proceed without dropping pre-Redis pending captures."
  fi
fi

# Re-sample after preparing the artifact, before disturbing a previous drain or either slot.
check_memory_admission start

# Serialize cancellation with the delayed stop, so it cannot outlive the next slot start.
(
  flock -x 9
  if [ -s "$DRAIN_PID_FILE" ]; then
    read -r pending_pid pending_slot pending_target < "$DRAIN_PID_FILE"
    if kill -0 "$pending_pid" 2>/dev/null; then
      kill -- "-$pending_pid"
      if [ "$active_slot" = "$pending_target" ]; then
        stop_old_slot "$pending_slot" >> "$DRAIN_LOG_FILE" 2>&1
      fi
    fi
    rm -f "$DRAIN_PID_FILE"
  fi
) 9>"$STATE_DIR/drain.lock"

for path in "$SLOTS_DIR/$target_slot.env" "$ACTIVE_SLOT_FILE" "$NGINX_ACTIVE_FILE"; do
  if [ -f "$path" ]; then cp -p "$path" "$history_dir/$(basename "$path")"; fi
done
slot_env_tmp="$(mktemp "$SLOTS_DIR/.$target_slot.env.XXXXXXXX")"
cat > "$slot_env_tmp" <<EOF
SERVER_PORT=$target_port
MANAGEMENT_SERVER_PORT=$target_management_port
MANAGEMENT_SERVER_ADDRESS=127.0.0.1
YUANHUB_JAR=$RELEASE_DIR/app.jar
SHARE_PORTRAIT_NORMALIZER_DIR=$RELEASE_DIR/portrait-normalizer
YUANHUB_BACKEND_VERSION=$RELEASE_VERSION
YUANHUB_PRODUCT_VERSION=$PRODUCT_VERSION
LOGGING_FILE_NAME=$BACKEND_ROOT/logs/$target_slot.log
EOF
chmod 0640 "$slot_env_tmp"
if [ -n "$expected_config" ]; then
  snapshot="$history_dir/candidate.env"
  if [ "$DEPLOY_PHASE" = config ]; then
    applying="$shared/features.env.applying"
    applying_tmp="$(mktemp "$shared/.features.env.applying.XXXXXXXX")"
    trap 'rm -f "$applying" "$applying_tmp"' EXIT
    { printf '# %s %s/app.jar %s\n' "$target_slot" "$RELEASE_DIR" "$FEATURE_FINGERPRINT"; cat "$snapshot"; } > "$applying_tmp"
    chmod 0440 "$applying_tmp"
    exec 6<"$applying_tmp"
    flock -x 6
    mv -f "$applying_tmp" "$applying"
  fi
  snapshot_tmp="$(mktemp "$SLOTS_DIR/.$target_slot.features.XXXXXXXX")"
  install -m 0440 "$snapshot" "$snapshot_tmp"
  mv -f "$snapshot_tmp" "$SLOTS_DIR/$target_slot.features.env"
fi
mv -f "$slot_env_tmp" "$SLOTS_DIR/$target_slot.env"

target_service="yuanhub-backend@$target_slot.service"
echo "Starting $target_service"
if ! sudo -n "$SYSTEMCTL" restart "$target_service"; then
  sudo -n "$SYSTEMCTL" stop "$target_service" || true
  exit 1
fi

local_ready=0
for attempt in $(seq 1 40); do
  if sudo -n "$SYSTEMCTL" is-active --quiet "$target_service"; then
    health="$(curl -fsS --max-time 4 "http://127.0.0.1:$target_management_port/actuator/health/readiness" 2>/dev/null || true)"
    version="$(version_request --max-time 4 "http://127.0.0.1:$target_port/version" 2>/dev/null || true)"
    beta="$(curl -fsS --max-time 4 "http://127.0.0.1:$target_port/v1/beta/status" 2>/dev/null || true)"
    if printf '%s' "$health" | grep -q '"status":"UP"' &&
       [ -n "$version" ] && version_payload_matches "$version" &&
       [ -n "$beta" ]; then
      local_ready=1
      echo "Target slot passed local readiness on attempt $attempt."
      break
    fi
  fi
  sleep 3
done

if [ "$local_ready" -ne 1 ]; then
  echo "Target slot failed readiness; keeping $active_slot online." >&2
  sudo -n "$SYSTEMCTL" stop "$target_service" || true
  exit 1
fi

if [ "$DEPLOY_PHASE" = config ]; then
  sealed="$(guard seal "$FEATURE_FINGERPRINT" "$history_dir")"
  if [ -n "$sealed" ]; then
    verify_seal() {
      local previous candidate
      expected_share="$(guard share)"
      previous="$(version_request --max-time 5 "http://127.0.0.1:$active_port/version")"
      candidate="$(version_request --max-time 5 "http://127.0.0.1:$target_port/version")"
      version_payload_matches "$previous" "" "" "$active_config"
      version_payload_matches "$candidate"
    }
    echo "Sealing share traffic and draining requests."
    verify_seal
    guard advance "$FEATURE_FINGERPRINT"
    verify_seal
  fi
fi

old_upstream="$(cat "$NGINX_ACTIVE_FILE")"
restore_upstream() {
  local tmp
  if [ -n "$active_config" ]; then
    [ "$(guard active "$active_slot")" = "$active_config" ] || {
      echo "CRITICAL: previous slot no longer compatible. Cannot roll back." >&2; exit 1;
    }
  fi
  if [ -n "$active_config" ] && [ "$active_config" != null ]; then
    local previous
    previous="$(version_request --max-time 5 "http://127.0.0.1:$active_port/version" 2>/dev/null || true)"
    version_payload_matches "$previous" "" "" "$active_config" || {
      echo "CRITICAL: previous process cannot confirm its configuration. Cannot roll back." >&2; exit 1;
    }
  fi
  tmp="$(mktemp "$BACKEND_ROOT/nginx/.active.rollback.XXXXXXXX")"
  printf '%s\n' "$old_upstream" > "$tmp"
  mv -f "$tmp" "$NGINX_ACTIVE_FILE"
}

new_upstream_tmp="$(mktemp "$BACKEND_ROOT/nginx/.active.$target_slot.XXXXXXXX")"
printf 'server 127.0.0.1:%s max_fails=1 fail_timeout=3s;\n' "$target_port" > "$new_upstream_tmp"
mv -f "$new_upstream_tmp" "$NGINX_ACTIVE_FILE"

if ! sudo -n "$NGINX" -t; then
  echo "Nginx validation failed; rolling back upstream file." >&2
  restore_upstream
  sudo -n "$NGINX" -t || true
  sudo -n "$SYSTEMCTL" stop "$target_service" || true
  exit 1
fi

if ! sudo -n "$SYSTEMCTL" reload nginx; then
  echo "Nginx reload failed; restoring previous upstream." >&2
  restore_upstream
  sudo -n "$NGINX" -t || true
  sudo -n "$SYSTEMCTL" reload nginx || true
  sudo -n "$SYSTEMCTL" stop "$target_service" || true
  exit 1
fi

public_ready=0
for attempt in $(seq 1 20); do
  payload="$(version_request --max-time 10 -H 'Cache-Control: no-cache' "${BACKEND_URL%/}/version?deploy=$RELEASE_COMMIT" 2>/dev/null || true)"
  if [ -n "$payload" ] && version_payload_matches "$payload"; then
    public_ready=1
    echo "Public cutover verified on attempt $attempt."
    break
  fi
  sleep 3
done

commit_cutover() {
  if [ "$DEPLOY_PHASE" = config ]; then
    guard promote "$history_dir" "$target_slot" "$FEATURE_FINGERPRINT"
    return $?
  fi
  if [ -n "$expected_config" ]; then
    mv "$history_dir/candidate.env" "$history_dir/features.env" || return 1
  fi
  local state_tmp
  state_tmp="$(mktemp "$STATE_DIR/.active-slot.XXXXXXXX")" || return 1
  printf '%s\n' "$target_slot" > "$state_tmp" && mv -f "$state_tmp" "$ACTIVE_SLOT_FILE"
}

if [ "$public_ready" -ne 1 ] || ! commit_cutover; then
  echo "Public verification or snapshot promotion failed. Switching back to $active_slot." >&2
  restore_upstream
  rollback_ok=0
  if sudo -n "$NGINX" -t && sudo -n "$SYSTEMCTL" reload nginx; then
    rollback_ok=1
  fi
  if [ "$rollback_ok" -eq 1 ]; then
    sudo -n "$SYSTEMCTL" stop "$target_service" || true
  else
    # The live Nginx master may still be serving the target configuration.
    # Keep the target JVM alive and keep the on-disk upstream aligned with that live state.
    live_tmp="$(mktemp "$BACKEND_ROOT/nginx/.active.rollback-failed.XXXXXXXX")"
    printf 'server 127.0.0.1:%s max_fails=1 fail_timeout=3s;\n' "$target_port" > "$live_tmp"
    mv -f "$live_tmp" "$NGINX_ACTIVE_FILE"
    state_tmp="$(mktemp "$STATE_DIR/.active-slot.XXXXXXXX")"
    printf '%s\n' "$target_slot" > "$state_tmp"
    mv -f "$state_tmp" "$ACTIVE_SLOT_FILE"
    record_drain_result "$active_slot" rollback-failed
    echo "CRITICAL: rollback reload failed; target slot was left running. Manual Nginx intervention is required." >&2
  fi
  exit 1
fi

if [ "$DEPLOY_PHASE" = config ]; then
  if [ -n "$sealed" ]; then
    [ "$(guard active "$target_slot")" = "$expected_config" ]
    payload="$(version_request --max-time 10 -H 'Cache-Control: no-cache' "${BACKEND_URL%/}/version?deploy=$RELEASE_COMMIT")"
    version_payload_matches "$payload"
    guard unseal "$FEATURE_FINGERPRINT"
  fi
  exec 6<&-
  rm -f "$applying"
  trap - EXIT
else
  cleanup_old_releases
fi

echo "Traffic is now on $target_slot. Draining old slot for ${DRAIN_SECONDS}s."
record_drain_result "$active_slot" draining
if [ "$DRAIN_SECONDS" -eq 0 ]; then
  stop_old_slot "$active_slot" >> "$DRAIN_LOG_FILE" 2>&1
else
  export -f stop_old_slot record_drain_result
  nohup setsid bash -c '
    set -euo pipefail
    DRAIN_SECONDS=$1 active_slot=$2 target_slot=$3 STATE_DIR=$4
    ACTIVE_SLOT_FILE=$5 SYSTEMCTL=$6 LEGACY_SERVICE=$7
    DRAIN_PID_FILE="$STATE_DIR/drain.pid"
    printf "%s %s %s\n" "$$" "$active_slot" "$target_slot" > "$DRAIN_PID_FILE"
    sleep "$DRAIN_SECONDS"
    (
      flock -x 9
      current_slot="$(tr -d "[:space:]" < "$ACTIVE_SLOT_FILE")"
      if [ "$current_slot" = "$target_slot" ]; then
        stop_old_slot "$active_slot"
      else
        record_drain_result "$active_slot" abandoned
        echo "Drain abandoned: active slot changed from $target_slot to $current_slot"
      fi
      rm -f "$DRAIN_PID_FILE"
    ) 9>"$STATE_DIR/drain.lock"
  ' _ "$DRAIN_SECONDS" "$active_slot" "$target_slot" "$STATE_DIR" \
    "$ACTIVE_SLOT_FILE" "$SYSTEMCTL" "$LEGACY_SERVICE" \
    7>&- </dev/null >>"$DRAIN_LOG_FILE" 2>&1 &
  drain_launcher=$!
  # Wait only for PID registration; the drain itself must not hold the SSH channel open.
  while [ ! -s "$DRAIN_PID_FILE" ]; do
    if ! kill -0 "$drain_launcher" 2>/dev/null; then
      wait "$drain_launcher" || { echo "Drain task failed; see $DRAIN_LOG_FILE" >&2; exit 1; }
      break
    fi
    sleep 0.05
  done
fi

echo "Blue/green release complete: $RELEASE_VERSION -> $target_slot"
