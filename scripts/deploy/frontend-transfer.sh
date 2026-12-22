#!/usr/bin/env bash
set -euo pipefail

export DEPLOY_PHASE=${1:?expected probe, prepare or release}
: "${DEPLOY_HOST:?missing YUANHUB_FRONTEND_VPS_HOST}"
: "${DEPLOY_PORT:?missing YUANHUB_FRONTEND_VPS_PORT}"
: "${DEPLOY_USER:?missing YUANHUB_FRONTEND_VPS_USER}"
: "${DEPLOY_KEY:?missing YUANHUB_FRONTEND_VPS_SSH_KEY}"
: "${DEPLOY_KNOWN_HOSTS:?missing YUANHUB_FRONTEND_VPS_KNOWN_HOSTS}"
[[ "$DEPLOY_PORT" =~ ^[0-9]+$ && "$DEPLOY_USER" != -* && "$DEPLOY_HOST" != -* ]] || exit 1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
umask 077
printf '%s\n' "$DEPLOY_KEY" > "$work/key"
printf '%s\n' "$DEPLOY_KNOWN_HOSTS" > "$work/known_hosts"
unset DEPLOY_KEY DEPLOY_KNOWN_HOSTS
ssh-keygen -y -f "$work/key" </dev/null >/dev/null
opts=(-F /dev/null -T -p "$DEPLOY_PORT" -i "$work/key" -o BatchMode=yes -o IdentitiesOnly=yes
      -o ConnectTimeout=15 -o ServerAliveInterval=10 -o ServerAliveCountMax=3
      -o StrictHostKeyChecking=yes -o GlobalKnownHostsFile=/dev/null -o "UserKnownHostsFile=$work/known_hosts")
input=/dev/null
if [[ "$TRANSFER_MODE" == push && "$DEPLOY_PHASE" == prepare ]]; then
  input="$RUNNER_TEMP/frontend-dist.tar.gz"
fi
request=$(python3 "$(dirname "$0")/pull_release.py" frontend)
unset GH_TOKEN
start=$SECONDS
{ printf '%s\n' "$request"; cat "$input"; } |
  timeout -k 5s 20m ssh "${opts[@]}" "$DEPLOY_USER@$DEPLOY_HOST" frontend-deploy
if [[ "$input" != /dev/null ]]; then
  echo "Frontend upload and install: $(wc -c < "$input") bytes in $((SECONDS - start)) seconds" | tee -a "$GITHUB_STEP_SUMMARY"
fi
