#!/usr/bin/env bash
# 默认只增加 Rust 单元。new-site 仅用于空目录和未安装过单元的新机。
set -euo pipefail
umask 027
: "${BACKEND_ROOT:?}" "${DEPLOY_USER:?}" "${RUN_USER:?}" "${RUN_GROUP:?}"
[[ $EUID == 0 && $RUN_USER != "$DEPLOY_USER" ]] || exit 1
[[ $BACKEND_ROOT =~ ^/[a-zA-Z0-9_./-]+$ && $(realpath "$BACKEND_ROOT") == "$BACKEND_ROOT" ]] || exit 1
for name in "$RUN_USER" "$RUN_GROUP" "$DEPLOY_USER"; do
  [[ $name =~ ^[a-z_][a-z0-9_-]*$ ]] || exit 1
done
[[ $(id -u "$RUN_USER") != 0 && $(id -u "$DEPLOY_USER") != 0 ]] || exit 1
[[ $(id -gn "$RUN_USER") == "$RUN_GROUP" ]] || exit 1
src="$(dirname "$(realpath "${BASH_SOURCE[0]}")")"
cd "$BACKEND_ROOT"
if [[ ${1:-} == new-site ]]; then
  : "${KOTLIN_DEPLOY_DIR:?}"
  [[ $# == 1 && $KOTLIN_DEPLOY_DIR == /* && -f "$KOTLIN_DEPLOY_DIR/feature-guard.py" &&
     -f "$KOTLIN_DEPLOY_DIR/yuanhub-backend@.service" ]] || exit 1
  entry="$(find . -mindepth 1 -maxdepth 1 -print -quit)"
  [[ -z $entry ]] || exit 1
  for service in yuanhub-backend.service yuanhub-{backend,rust}@{blue,green}.service; do
    [[ $(systemctl show "$service" -p LoadState --value) == not-found ]] || exit 1
  done
  for template in yuanhub-backend.service yuanhub-{backend,rust}@.service; do
    [[ ! -e /etc/systemd/system/$template && ! -L /etc/systemd/system/$template ]] || exit 1
  done
  install -d -m 2750 -o "$DEPLOY_USER" -g "$RUN_GROUP" . shared shared/state state history releases slots nginx
  install -d -m 0755 shared/bin
  install -d -m 0750 -o "$RUN_USER" -g "$RUN_GROUP" logs data
  install -m 0640 -o "$DEPLOY_USER" -g "$RUN_GROUP" /dev/null state/feature-deploy.lock
  install -m 0644 "$KOTLIN_DEPLOY_DIR/feature-guard.py" shared/bin/feature-guard.py
elif [[ $# != 0 ]]; then
  exit 1
else
  [[ -f nginx/active.conf && -f state/active-slot && -f state/feature-deploy.lock ]] || exit 1
fi
exec 7<state/feature-deploy.lock
flock -n -x 7
if [[ $# == 0 ]]; then
  for user in "$DEPLOY_USER" "$RUN_USER"; do
    sudo -n -u "$user" -- /usr/bin/python3 -I - check-install "$BACKEND_ROOT" < "$src/feature-guard.py"
  done
fi
for dir in rust-releases rust-slots; do
  [[ ! -L $dir ]] || exit 1
  install -d -m 2750 -o "$DEPLOY_USER" -g "$RUN_GROUP" "$dir"
done
for dir in . shared shared/bin state rust-releases rust-slots; do
  if sudo -n -u "$RUN_USER" -- test -w "$dir"; then
    echo "运行用户不能有部署目录写权限" >&2
    exit 1
  fi
done
unit="$(mktemp)"
trap 'rm -f "$unit"' EXIT
if [[ ${1:-} == new-site ]]; then
  sed -e "/^ExecStartPre=/i ExecStartPre=/usr/bin/python3 -I $BACKEND_ROOT/shared/bin/rust-feature-guard.py start-kotlin $BACKEND_ROOT %i" \
      -e "s#__BACKEND_PATH__#$BACKEND_ROOT#g" -e "s#Group=__RUN_USER__#Group=$RUN_GROUP#g" \
      -e "s#__RUN_USER__#$RUN_USER#g" "$KOTLIN_DEPLOY_DIR/yuanhub-backend@.service" > "$unit"
  install -m 0644 "$unit" /etc/systemd/system/yuanhub-backend@.service
fi
sed -e "s#__BACKEND_PATH__#$BACKEND_ROOT#g" -e "s#__RUN_USER__#$RUN_USER#g" \
    -e "s#__RUN_GROUP__#$RUN_GROUP#g" -e 's#__PYTHON_EXECUTABLE__#/usr/bin/python3#g' \
    -e 's#__ENV_EXECUTABLE__#/usr/bin/env#g' "$src/yuanhub-backend@.service" > "$unit"
install -m 0644 "$src/feature-guard.py" shared/bin/rust-feature-guard.py
install -D -o root -g root -m 0755 "$src/yuanhub-candidate" /usr/local/sbin/yuanhub-candidate
install -m 0644 "$unit" /etc/systemd/system/yuanhub-rust@.service
systemctl daemon-reload
echo "已安装 Rust 槽位模板与守卫，未启动服务。"
