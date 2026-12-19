# Rust 后端日志与故障排查

先确定故障时间、槽位和最近一次切换。维护期间保持停写，写入结果未知时先查原回执，禁止重放、并跑两端或强改槽位标记。以下命令在部署机只读执行，先设置部署根 `BACKEND_ROOT`，将 `<槽>` 换成 `blue` 或 `green`。

## 从 Kotlin 切到 Rust

| 要查什么 | Kotlin | Rust |
|---|---|---|
| 应用日志 | `$BACKEND_ROOT/logs/<槽>.log`，Spring 文本 | `$BACKEND_ROOT/logs/rust-<槽>.log`，每行一个 JSON，同时写 stdout |
| 历史 | 按日归档，压缩文件用 zgrep | `rust-<槽>.log.YYYY-MM-DD.N`，未压缩，按本地日期或大小滚动 |
| 启动和退出 | Kotlin 槽位单元、Spring 启动日志 | `yuanhub-rust@<槽>.service` 的 journal，含守卫、stderr、退出原因 |
| 异常 | Advice 里的业务码或异常类 | 请求记录的 `fields.error_class`、HTTP 状态、路由模板，另查健康检查 |
| 代理耗时 | nginx 独立计时日志 | 仍查 nginx，应用耗时只到生成响应，不含流式传输 |

[槽位守卫](feature-guard.py) 设置 `LOGGING_FILE_NAME`。自行启动时默认 `./logs/latest.log`，空值仅 stdout。默认 10 MB、历史 30 天，启动和跨日滚动时清理匹配格式的旧文件，按天保留不限制当天总量。systemd 模板沿用系统输出设置，默认从 journal 看 stdout/stderr。日志初始化前的配置错误和 main 返回的错误可能只在 stderr。

## 定位一条请求

```bash
slot='<槽>'
unit="yuanhub-rust@$slot.service"
log="$BACKEND_ROOT/logs/rust-$slot.log"
systemctl show "$unit" -p ActiveState -p Result -p ExecMainStatus -p NRestarts
journalctl -u "$unit" --since '30 minutes ago' --utc -o cat
tail -F "$log"
```

按需单独运行下列筛选。journal 混有普通文本，先容错解析。文件跨日时替换为对应归档，JSON 时间戳按 UTC 读。

```bash
journalctl -u "$unit" --since '30 minutes ago' --utc -o cat |
  jq -Rc 'fromjson? | select(.level == "ERROR" or .fields.slow == true)'
jq -c --arg id '<请求号>' 'select((.fields.request_id // .span.request_id) == $id)' "$log"
jq -c --arg route '/v1/accounts/{accountId}/events' 'select(.fields.route == $route)' "$log"
```

- 业务请求记录 `method`、`route`（模板或 `<unmatched>`）、`status`、`elapsed_ms`、`slow`、`request_id`。≥1000 ms 记 WARN，错误优先记 ERROR。管理探针另记失败。只看见代理记录时也要考虑维护拦截、请求取消和进程中断。
- 沿用 32 位十六进制 `X-Request-ID`，否则生成无连字符 UUID，不回显。只有 nginx 覆盖该头并把同一个 `$request_id` 写进计时日志才能可靠关联。核对实际生效的代理配置和日志格式。无共同编号时按 UTC 时间窗、方法、路由、状态和上游槽位对照。请求号不能证明身份，也不能代替业务幂等号。
- `YUANHUB_LOG_LEVEL` 支持小写 `info`（默认）、`warn`、`error`，其他值回落到 info。无 `RUST_LOG` 或热更新。优先按级别筛选，warn 会隐藏普通请求和启动进度，error 还会隐藏探针告警。需长期修改时在批准的配置变更窗口调整 `shared/backend.env`，重新核对快照和回退基线，随受控启动生效。不要直接改已签核的槽位文件。
- 只转交必要的脱敏字段。不要复制完整环境、请求头、原始 URL、请求体、连接串或驱动报错。

## 启动和就绪

1. **反复退出或文件为空。** 从 journal 找首次失败。出现 `Feature guard:` 时核对 `state/rust-selected`、发布摘要、槽位环境和功能快照、批准的文档包，按[安装与预检](cutover-checklist.md#安装与预检)恢复一致性，禁止绕过守卫。配置错误按提示核对必填项是否存在、签名和邮件配置、存储密钥格式、日志目录写权限、端口占用。候选验收期间禁止自动重启，正常运行期异常退出 5 秒后重试。
2. **卡在 starting。** 对照版本、编译提交、实例配置、功能修订和已开启布尔项数。Mongo 配置错误先查两库配置、可达性、认证和索引权限。Redis 使用延迟连接，配置合法仍可能在首次访问或就绪时失败。核对服务健康和连接资源，恢复依赖后复查。
3. **出现 indexes unavailable。** 只读检查索引定义、重复键、磁盘和建索引权限。旧的子账号名称唯一索引残留可能允许启动，却令跨游戏同名建档返回 409。按[封存前只读核对](cutover-checklist.md#2-封存前只读核对)比对新旧索引，有差异暂停交接，另行安排修复，禁止现场直接删索引。
4. **已 listening 但探针不过。** 绑定端口后可能仍在 `starting beta maintenance`，启动维护可能写库。`serving` 表示已启动服务任务。按[切换顺序](cutover-checklist.md#切换顺序)从对应管理口查 `/actuator/health/readiness`，只接受 HTTP 200 且顶层 status 为 UP。连接拒绝查进程、端口和维护阶段，404 查探针开关与暴露配置。liveness 不检查依赖。
5. **503 DOWN。** 查 `health check failed`，默认检查两库 ping、Redis PING、磁盘。对应 `mongo_ok`、`redis_ok`、`disk_ok` 为 false 时查该依赖，裁剪过检查组时跳过项也显示 true。`health check timed out` 表示整体超过 3 秒，需分别核查。OUT_OF_SERVICE 表示正在停止。运行中就绪失败先撤流，恢复后重查。

## 运行中故障

| 现象 | 检查与处理 |
|---|---|
| 5xx 或慢请求增多 | 按路由和版本聚集错误，比较 nginx 总耗时和上游耗时。查 `http_5xx`、`unexpected panic`，也查 HTTP 200 下公共 ApiError 的 `internal`、`business_5xx` 和 `storage`。结合依赖延迟和最近一次变更定位，影响扩大时摘流。自定义响应中的业务码不保证被识别。 |
| 503 或存储失败 | `storage` 标识明确的认证或限流存储错误，其他模块可能已合并为 internal。`unavailable` 是通用 503，可能来自分享保护或业务守卫。对照 readiness、两库与 Redis 的可达性、连接池和超时，恢复后查原回执再决定是否重试。 |
| SSE 断流 | 200 只表示建流。通知流 300 秒轮换，账号流无历史重放。查 15 秒心跳、429 连接上限、慢消费者、代理缓冲和读超时、槽位停机。确认唯一调度开启，重连后回读列表和当前档案。没有逐帧或断流原因日志。 |
| 内存或 CPU 异常 | 用 `systemctl show "$unit" -p MemoryCurrent -p MemoryPeak -p CPUUsageNSec -p MainPID` 分时采样，CPU 为累计值。对照内核 OOM 记录、重启次数、并发长连接、上传和慢路由。先从入口限制异常负载，保留时间窗后评估摘流。 |
| 磁盘满或日志停止 | 用 `df -h "$BACKEND_ROOT" "$BACKEND_ROOT/logs"`、`df -i "$BACKEND_ROOT" "$BACKEND_ROOT/logs"` 和 `journalctl --disk-usage` 分查容量、inode 和 journal。探针默认只查工作目录可用空间 10 MB。保留故障现场，按批准策略归档或扩容，复核日志续写与探针。 |

## 维护、停机和回退

候选失败后保持维护，先查 `state/rust-selected` 与 `history/rust.*/<单元>.start`、`.stop.before`、`.stop`。对照 journal 和 `systemctl show "$unit" -p Restart -p SubState -p NRestarts -p ControlGroup -p MainPID -p ControlPID`，跨过重启间隔再次确认无新进程、无排队启动任务、原控制组已移除或 `cgroup.events` 为 `populated 0`。若标记仍选中、停止命令失败或证据不完整，维持隔离并由管理员阻断拉起、核实停机。禁止 reset-failed 或手工移除候选配置。代理重载后版本不符时，核对实际路由、受保护版本与历史上游，禁止直接开放或启动旧端。

外层维护页查 nginx 和切换记录。后台串行执行账号与通知心跳、Beta 维护、版本统计及两类清理，正常执行时不逐次记录成功日志。查版本统计、清理重试告警和邮件发送失败。独立维护命令查看各自 stdout/stderr。

收到 TERM 或中断后查 `stopping`，优雅排空成功查 `drained`。默认共用 30 秒，超时看 stderr 的 `shutdown timeout`。蓝绿失败保留 `history/rust.*`，核对实际生效的上游、选中标记、退出状态及控制组。停机未证实或提交未核清时保持维护。首次搬迁见[目标实例回退到 Kotlin](cutover-checklist.md#4-目标实例回退到-kotlin)，常规切换见[失败和一条命令回退](cutover-checklist.md#失败和一条命令回退)。
