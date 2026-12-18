#!/usr/bin/env bash
# 只给已有 Kotlin 蓝绿实例增加独立的 Rust 单元，不改原单元、代理、权限策略或活动槽。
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
[[ -f nginx/active.conf && -f state/active-slot && -f state/feature-deploy.lock ]] || exit 1
exec 7<state/feature-deploy.lock
flock -n -x 7
for user in "$DEPLOY_USER" "$RUN_USER"; do
  sudo -n -u "$user" -- /usr/bin/python3 -I - check-install "$BACKEND_ROOT" < "$src/feature-guard.py"
done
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
sed -e "s#__BACKEND_PATH__#$BACKEND_ROOT#g" -e "s#__RUN_USER__#$RUN_USER#g" \
    -e "s#__RUN_GROUP__#$RUN_GROUP#g" -e 's#__PYTHON_EXECUTABLE__#/usr/bin/python3#g' \
    -e 's#__ENV_EXECUTABLE__#/usr/bin/env#g' "$src/yuanhub-backend@.service" > "$unit"
install -m 0644 "$src/feature-guard.py" shared/bin/rust-feature-guard.py
install -m 0644 "$unit" /etc/systemd/system/yuanhub-rust@.service
systemctl daemon-reload
echo "已安装 Rust 槽位模板与守卫，未启动服务。"
