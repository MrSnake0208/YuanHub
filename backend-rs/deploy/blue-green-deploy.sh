#!/usr/bin/env bash
# 既有实例或新站的离线切换。外部维护页在整个流程中保持生效。
set -euo pipefail
umask 027
die() { echo "$*" >&2; exit 1; }
: "${BACKEND_ROOT:?}"
[[ $EUID != 0 && $BACKEND_ROOT == "$(realpath "$BACKEND_ROOT")" ]] || die "须用部署账号和规范绝对路径"
cd "$BACKEND_ROOT"
exec 7<state/feature-deploy.lock
flock -nx 7 || die "已有发布操作"
guard() { /usr/bin/python3 -I shared/bin/rust-feature-guard.py "$1" "$BACKEND_ROOT" "${@:2}"; }
phase="${1:-}"
if [[ $phase == provision ]]; then
  guard provision
  echo "已写入离线备用槽。下一步须初始化分享保护，未启动服务。"
  exit 0
fi
host="$(guard check-install)"
selected=state/rust-selected
upstream=nginx/active.conf
[[ -f $upstream && ! -L $upstream && ! -s state/drain.pid ]] || die "检查代理配置和旧排空任务"
kotlin="$(<state/active-slot)"
[[ $kotlin == blue || $kotlin == green ]] || die "仅支持已受管的 Kotlin 蓝绿槽"

# 先核对批准批次及所有文件，服务机不运行 Cargo、不更新依赖。
if [[ $phase == prepare || $phase == release ]]; then
  release="$(guard prepare)"
  "$release/portrait-normalizer/.venv/bin/python" -I -B -c 'import PIL, numpy, onnxruntime'
  if [[ $phase == prepare ]]; then
    echo "交付物已核验，未操作服务"
    exit 0
  fi
fi
[[ $phase == quiesce || $phase == release || $phase == rollback-kotlin || $phase == accept-handoff ]] ||
  die "使用 provision、prepare、accept-handoff、quiesce、release 或 rollback-kotlin"
[[ ${TRAFFIC_FROZEN:-} == yes ]] || die "须先摘流、停写、停领任务并排空在途请求"
: "${BACKEND_URL:?}"
[[ $BACKEND_URL == https://* ]] || die "外部探测须使用受信 HTTPS 入口"
token="$(sed -n 's/^YUANHUB_RELEASE_METADATA_TOKEN=//p' shared/backend.env)"
[[ -n $token ]] || die "缺少发布凭据"
history="$(mktemp -d history/rust.XXXXXXXX)"
chmod 2750 "$history"
cp "$upstream" "$history/active.conf"
ctl="$(command -v systemctl)"
nginx="$(command -v nginx)"
status() { "$ctl" show "$1" -p "$2" --value; }
port() { case "$1" in blue) echo 8080;; green) echo 8081;; *) die "槽位无效";; esac; }
select_slot() {
  local tmp
  tmp="$(mktemp state/.rust-selected.XXXXXXXX)" || return 1
  printf '%s\n' "$1" > "$tmp" && chmod 0440 "$tmp" && mv -f "$tmp" "$selected" || return 1
  printf '%s\n' "$1" >> "$history/steps"
}

# 旧版单元和两套蓝绿单元中，除指定服务外不允许有存活或失败的进程。
exclusive() {
  local unit data
  for unit in yuanhub-backend.service yuanhub-{backend,rust}@{blue,green}.service; do
    [[ $unit != "$1" ]] || continue
    data="$("$ctl" show "$unit" -p ActiveState -p MainPID -p ControlPID -p LoadState)"
    if [[ $unit == yuanhub-backend.service ]] && grep -qx 'LoadState=not-found' <<< "$data"; then
      continue
    fi
    grep -qx 'LoadState=loaded' <<< "$data" && grep -qx 'ActiveState=inactive' <<< "$data" &&
      grep -qx 'MainPID=0' <<< "$data" && grep -qx 'ControlPID=0' <<< "$data" || die "$unit 未确认停机"
  done
}

stop_slot() {
  local unit=$1 slot=$2 pid group rc=0 result before active evidence=yes
  local log="$history/$unit.stop"
  local fields=(-p ActiveState -p SubState -p Result -p ExecMainPID -p ExecMainCode -p ExecMainStatus -p MainPID -p ControlPID -p NRestarts -p Restart -p ControlGroup)
  if [[ ${3:-} == abort ]]; then
    # Never let a failed observation, log write or marker update skip the stop job.
    select_slot "stopping-$slot" || evidence=no
    before="$("$ctl" show "$unit" "${fields[@]}")" || before=""
    printf '%s\n' "$before" > "$log.before" || evidence=no
  else
    exclusive "$unit"
    pid="$(status "$unit" MainPID)"
    group="$(status "$unit" ControlGroup)"
    active="$(status "$unit" ActiveState)"
    [[ $pid =~ ^[1-9][0-9]*$ && $group == /* && $active == active ]] || die "停机前进程身份不明"
    [[ -r /sys/fs/cgroup$group/cgroup.events ]] || die "需要可读的 cgroup v2"
    printf 'unit=%s pid=%s cgroup=%s\n' "$unit" "$pid" "$group" > "$log"
    select_slot "stopping-$slot"
  fi
  sudo -n "$ctl" stop "$unit" || rc=$?
  if [[ ${3:-} == abort ]]; then
    pid=${candidate_pid:-$(sed -n 's/^MainPID=//p' <<< "$before")}
    group=${candidate_group:-$(sed -n 's/^ControlGroup=//p' <<< "$before")}
    active="$(sed -n 's/^ActiveState=//p' <<< "$before")"
    for entry in "MainPID=$pid" "ControlGroup=$group" Result=success Restart=no; do
      grep -Fxq "$entry" <<< "$before" || evidence=no
    done
    printf 'unit=%s pid=%s cgroup=%s\n' "$unit" "$pid" "$group" > "$log"
  fi
  result="$("$ctl" show "$unit" "${fields[@]}")"
  printf 'stop=%s\n%s\n' "$rc" "$result" >> "$log"
  [[ $group == /* && $group != / && -r /sys/fs/cgroup/cgroup.controllers ]] || die "无法核实控制组，维持停写"
  if [[ -e /sys/fs/cgroup$group ]]; then
    cat "/sys/fs/cgroup$group/cgroup.events" >> "$log"
    grep -qx 'populated 0' "$log" || die "控制组仍有进程"
  else
    echo '控制组已移除' >> "$log"
  fi
  [[ $evidence == yes && $active == active && $pid =~ ^[1-9][0-9]*$ && $rc == 0 && ! -d /proc/$pid ]] ||
    die "停止结果异常，维持停写并核对 $log"
  for entry in ActiveState=inactive Result=success "ExecMainPID=$pid" ExecMainCode=1 MainPID=0 ControlPID=0; do
    grep -qx "$entry" "$log" || die "停止结果异常，请核账并检查 $log"
  done
  # CLD_EXITED=1 只表示正常退出，仍须核对进程退出值。Rust 排空超时为 1。
  if [[ $unit == yuanhub-backend@* ]]; then
    grep -Exq 'ExecMainStatus=(0|143)' "$log" || die "Kotlin 停机异常"
  else
    grep -qx 'ExecMainStatus=0' "$log" || die "Rust 排空失败，维持停写并核账"
  fi
  exclusive ""
  select_slot "stopped-$slot"
}

# curl 禁止重定向和本机代理。单次最多四秒，连接拒绝留给下一次轮询。
request() {
  local url=$1 out=$2 limit=$3 code
  code="$(curl -q --noproxy '*' --silent --max-time "$limit" --output "$out" --write-out '%{http_code}' "${@:4}" "$url")" || return 1
  [[ $code == 200 ]]
}
version() {
  local base=$1 action=$2 slot=$3
  printf 'X-Release-Metadata: %s\n' "$token" | request "$base/version" "$history/version.json" 4 -H @- -H 'Cache-Control: no-cache'
  guard "$action" "$slot" < "$history/version.json"
}
wait_ready() {
  local unit=$1 app=$2 until_time=$((SECONDS + 120)) remaining
  local url="http://$host:$((app + 10000))/actuator/health/readiness"
  while (( SECONDS < until_time )); do
    [[ $(status "$unit" ActiveState) == active ]] || die "目标进程意外退出"
    remaining=$((until_time - SECONDS))
    (( remaining > 0 )) || break
    if request "$url" "$history/health" "$((remaining < 4 ? remaining : 4))" &&
       /usr/bin/python3 -I -c 'import json,sys; sys.exit(json.load(sys.stdin).get("status") != "UP")' < "$history/health"; then
      return 0
    fi
    sleep 1
  done
  die "就绪超时，维持停写"
}

if [[ $phase == accept-handoff ]]; then
  [[ ${MIGRATION_SEALED:-} == yes && ${STAGE_READ_CHECKED:-} == yes ]] ||
    die "必须先核对暂存库，只在确认 sealed target 后交接"
  exclusive ""
  guard accept-handoff "$kotlin"
  select_slot "standby-$kotlin"
  echo "新站已交接，两个后端均未启动。"
  exit 0
fi

current="kotlin-$kotlin"
if [[ -f $selected ]]; then read -r current _ < "$selected"; fi
slot="${current#*-}"
[[ $slot == blue || $slot == green ]] || die "槽位状态无效"
case "$current" in
  kotlin-*)
    [[ $phase == quiesce && $slot == "$kotlin" ]] || die "先执行 quiesce"
    unit="yuanhub-backend@$slot.service"
    exclusive "$unit"
    version "http://$host:$(port "$slot")" capture "$slot" > "$history/kotlin.json"
    install -m 0440 "$history/kotlin.json" state/rust-kotlin.json
    stop_slot "$unit" "$slot"
    exit 0
    ;;
  rust-*)
    [[ $phase != release ]] || die "先执行 quiesce"
    unit="yuanhub-rust@$slot.service"
    if [[ $phase == quiesce ]]; then
      version "http://$host:$(port "$slot")" verify "$slot" > /dev/null
      stop_slot "$unit" "$slot"
      exit 0
    fi
    ;;
  standby-*|stopped-*) [[ $phase != quiesce ]] || die "已停机";;
  *) die "上次排空或交接未完成，维持停写并核账";;
esac

guard check-kotlin "$kotlin"
if [[ $phase == rollback-kotlin ]]; then
  [[ ${ROLLBACK_RECONCILED:-} == yes ]] || die "须确认无新写入或已核清提交结果"
  if [[ $current == rust-* ]]; then stop_slot "$unit" "$slot"; fi
  target="$kotlin"
  service="yuanhub-backend@$target.service"
  verify=verify-kotlin
  next="kotlin-$target"
else
  [[ ${RESTORE_POINT_VERIFIED:-} == yes && ${KOTLIN_QUEUE_CHECKED:-} == yes && ${COS_POLICY_CHECKED:-} == yes ]] ||
    die "先核对备份恢复点、邮件队列与切换当天的生命周期"
  target=blue
  if [[ $slot == blue ]]; then target=green; fi
  service="yuanhub-rust@$target.service"
  verify=verify
  next="rust-$target $EXPECTED_MANIFEST_SHA256"
fi
exclusive ""
if [[ $phase == release ]]; then
  guard stage "$target"
  cp "rust-slots/$target.env" "rust-slots/$target.features.env" "$release/build-manifest.json" "$history/"
fi
app="$(port "$target")"
candidate_policy() {
  sudo -n /usr/local/sbin/yuanhub-candidate "$1" "$service"
  [[ $(status "$service" Restart) == "$2" ]] || die "候选重启策略不符，维持停写"
}
candidate_policy hold no
# 从调用 start 起，即使就绪失败也可能已有启动维护写入，绝不自动恢复旧进程。
abort_start() {
  trap - EXIT
  trap '' HUP INT TERM
  echo "目标启动或探测失败，维持停写，核对进程与提交结果" >&2
  stop_slot "$service" "$target" abort
  exit 1
}
trap abort_start EXIT
trap 'exit 1' HUP INT TERM
select_slot "$next"
sudo -n "$ctl" start "$service"
candidate_pid="$(status "$service" MainPID)"
candidate_group="$(status "$service" ControlGroup)"
[[ $candidate_pid =~ ^[1-9][0-9]*$ && $candidate_group == /* && -r /sys/fs/cgroup$candidate_group/cgroup.events ]] ||
  die "无法核实候选进程与控制组"
printf 'pid=%s cgroup=%s\n' "$candidate_pid" "$candidate_group" > "$history/$service.start"
wait_ready "$service" "$app"
version "http://$host:$app" "$verify" "$target"
request "http://$host:$app/v1/beta/status" "$history/beta.json" 4
/usr/bin/python3 -I -c 'import json,sys; sys.exit(json.load(sys.stdin).get("status_code") != 200)' < "$history/beta.json"
exclusive "$service"
[[ $(status "$service" ActiveState) == active ]] || die "目标槽已退出"
tmp="$(mktemp nginx/.rust-upstream.XXXXXXXX)"
printf 'server %s:%s max_fails=1 fail_timeout=3s;\n' "$host" "$app" > "$tmp"
chmod 0644 "$tmp"
mv -f "$tmp" "$upstream"
if ! sudo -n "$nginx" -t || ! sudo -n "$ctl" reload nginx; then
  cp -p "$history/active.conf" "$upstream"
  die "代理更新失败，已还原文件，请维持停写并核对运行中的代理"
fi
version "${BACKEND_URL%/}" "$verify" "$target"
[[ $(status "$service" Restart) == no && $(status "$service" ActiveState) == active &&
   $(status "$service" MainPID) == "$candidate_pid" ]] || die "代理验收时候选发生变化"
candidate_policy resume on-failure
[[ $(status "$service" ActiveState) == active && $(status "$service" MainPID) == "$candidate_pid" ]] ||
  die "恢复重启策略时候选发生变化"
trap - EXIT HUP INT TERM
echo "已切到 $service，代理探测通过。保持维护，核对首写与回读后人工开放。"
