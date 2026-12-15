#!/usr/bin/env bash
# Runs on the GitHub runner. Servers only receive and install the finished bundle.
set -euo pipefail

: "${DEPLOY_HOST:?}" "${DEPLOY_USER:?}" "${DEPLOY_PORT:?}" "${DEPLOY_KEY:?}"
: "${RELEASE_ROOT:?}" "${RELEASE_COMMIT:?}"
if [[ "${DEPLOY_PHASE:-}" != config ]]; then : "${BUNDLE_DIR:?}"; fi
[[ "$DEPLOY_PORT" =~ ^[0-9]+$ ]] || exit 1
[[ "$RELEASE_COMMIT" =~ ^[0-9a-f]{40}$ ]] || exit 1
[[ "$RELEASE_ROOT" =~ ^/[A-Za-z0-9_./-]+$ && "$RELEASE_ROOT" != / ]] || exit 1

work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
chmod 700 "$work"
printf '%s\n' "$DEPLOY_KEY" > "$work/key"
chmod 600 "$work/key"
ssh-keygen -y -f "$work/key" >/dev/null
ssh-keyscan -T 10 -p "$DEPLOY_PORT" "$DEPLOY_HOST" > "$work/known_hosts" 2>/dev/null
test -s "$work/known_hosts"
ssh_opts=(-i "$work/key" -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=10
  -o ServerAliveInterval=10 -o ServerAliveCountMax=3 -o StrictHostKeyChecking=yes
  -o "UserKnownHostsFile=$work/known_hosts")
target="$DEPLOY_USER@$DEPLOY_HOST"
if [[ "${DEPLOY_PHASE:-}" == config ]]; then
  # Both transfer modes run the tagged script over SSH against the existing artifact.
  [[ "$COMPONENT" == backend && "$BACKEND_ROOT" == "$RELEASE_ROOT" ]] || exit 1
  [[ "$EXPECTED_JAR_SHA256" =~ ^[a-f0-9]{64}$ && "$FEATURE_FINGERPRINT" =~ ^(sha256:[a-f0-9]{64}|empty)$ ]] || exit 1
  command='env DEPLOY_PHASE=config '
  for name in BACKEND_ROOT RELEASE_VERSION RELEASE_COMMIT BACKEND_URL DRAIN_SECONDS LEGACY_SERVICE \
    EXPECTED_JAR_SHA256 FEATURE_FINGERPRINT; do
    printf -v assignment '%s=%q ' "$name" "${!name:-}"
    command+="$assignment"
  done
  ssh "${ssh_opts[@]}" -p "$DEPLOY_PORT" "$target" "${command}bash -s" < backend/deploy/blue-green-deploy.sh
  exit 0
fi
incoming="$RELEASE_ROOT/.incoming/${GITHUB_RUN_ID:?}-${GITHUB_RUN_ATTEMPT:?}"
printf -v command 'bash -s -- %q %q' "$RELEASE_ROOT" "$incoming"
basis=$(ssh "${ssh_opts[@]}" -p "$DEPLOY_PORT" "$target" "$command" <<'PROBE'
set -euo pipefail
umask 077
mkdir -p "$1/.incoming"
mkdir "$2"
command -v rsync >/dev/null || exit 0
[[ -f "$1/state/active-slot" ]] || exit 0
slot=$(cat "$1/state/active-slot")
[[ "$slot" == blue || "$slot" == green ]] || exit 0
[[ -f "$1/slots/$slot.env" ]] || exit 0
jar=$(sed -n 's/^YUANHUB_JAR=//p' "$1/slots/$slot.env" | tail -n 1)
version=${jar%/app.jar}
version=${version##*/}
if [[ "$version" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ &&
      "$jar" == "$1/releases/$version/app.jar" && -f "$jar" ]]; then
  printf '%s' "$version"
fi
PROBE
)

mode=scp
deploy_digest=''
if [[ "$basis" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] && command -v rsync >/dev/null; then
  # Use the uncompressed JAR as a read-only basis. Never patch a live slot.
  printf -v transport '%q ' ssh "${ssh_opts[@]}" -p "$DEPLOY_PORT"
  digest=$(sha256sum "$BUNDLE_DIR/payload/app.jar" | awk '{print $1}')
  deploy_digest=$(sha256sum "$BUNDLE_DIR/deploy.sh" | awk '{print $1}')
  started="$(date +%s)"
  if rsync --no-whole-file --checksum --stats --bwlimit=4096 -e "$transport" \
      --copy-dest="$RELEASE_ROOT/releases/$basis" \
      "$BUNDLE_DIR/payload/app.jar" "$BUNDLE_DIR/deploy.sh" "$target:$incoming/"; then
    mode=rsync
    bytes=$(wc -c < "$BUNDLE_DIR/payload/app.jar")
  else
    echo "Delta transfer failed, retrying with a full archive" >&2
  fi
fi
if [[ "$mode" == scp ]]; then
  tar -czf "$work/bundle.tar.gz" -C "$BUNDLE_DIR" .
  digest="$(sha256sum "$work/bundle.tar.gz" | awk '{print $1}')"
  bytes="$(wc -c < "$work/bundle.tar.gz")"
  started="$(date +%s)"
  scp "${ssh_opts[@]}" -P "$DEPLOY_PORT" -l 32768 "$work/bundle.tar.gz" "$target:$incoming/bundle.tar.gz"
fi
elapsed=$(( $(date +%s) - started ))
printf 'CI transfer: method=%s payload_bytes=%s seconds=%s limit=4MiB/s\n' "$mode" "$bytes" "$elapsed"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  printf '### %s transfer (%s)\n\n- Payload: %s bytes\n- Upload: %s seconds (4 MiB/s limit)\n- Commit: `%s`\n' \
    "${COMPONENT:?}" "$mode" "$bytes" "$elapsed" "$RELEASE_COMMIT" >> "$GITHUB_STEP_SUMMARY"
fi

printf -v command 'env INCOMING=%q TRANSFER=%q DIGEST=%q DEPLOY_DIGEST=%q ' "$incoming" "$mode" "$digest" "$deploy_digest"
for name in BACKEND_ROOT RELEASE_VERSION RELEASE_COMMIT PRODUCT_VERSION BACKEND_URL \
  DEPLOY_PHASE KEEP_RELEASES DRAIN_SECONDS LEGACY_SERVICE; do
  printf -v assignment '%s=%q ' "$name" "${!name:-}"
  command+="$assignment"
done
command+='bash -s'
ssh "${ssh_opts[@]}" -p "$DEPLOY_PORT" "$target" "$command" <<'REMOTE'
set -euo pipefail
cd "$INCOMING"
if [[ "$TRANSFER" == rsync ]]; then
  printf '%s  app.jar\n%s  deploy.sh\n' "$DIGEST" "$DEPLOY_DIGEST" | sha256sum -c -
  export PREBUILT_JAR="$INCOMING/app.jar"
  exec bash "$INCOMING/deploy.sh"
fi
printf '%s  bundle.tar.gz\n' "$DIGEST" | sha256sum -c -
mkdir content
tar -xzf bundle.tar.gz -C content
export PREBUILT_JAR="$INCOMING/content/payload/app.jar"
bash "$INCOMING/content/deploy.sh"
REMOTE
