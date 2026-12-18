# YuanHub 单边零依赖 Go 优选快连接转发层（`api-fast-proxy`）

`api-fast-proxy` 是一个纯 Go 1.22 标准库、零第三方依赖、单二进制部署的 L7 HTTPS 优选连接池代理，运行在Nginx 所在节点的回环地址 `127.0.0.1:18786`。它通过 ECMP 源端口抽签筛选低延迟 TLS/HTTP/2 长连接，默认加速白名单内的 GET 和符合条件的 OPTIONS 预检，不缓存响应。不符合条件的读请求，以及因空池、饱和、断连或超时而未收到响应头的读请求，通过 `X-Accel-Redirect: @yuanhub_read_origin` 原子回退至既有回源链路。

## 核心机制

1. **单次拨号与 HTTP/2 多路复用（`pool.go`）**
   - 每个 `slot` 独立持有一个 `*http.Transport`（`ForceAttemptHTTP2: true`、`MaxConnsPerHost: 1`、`MaxIdleConnsPerHost: 1`、`DisableCompression: true`）。
   - 拨号地址由部署配置指定。按 `-origin-host` 校验服务端证书，保持 `InsecureSkipVerify: false`，协商 `h2` 或 `http/1.1`。
   - 自定义 `DialTLSContext` 通过 `atomic.Bool` 保证每个 `slot` 最多只拨号 1 次；断开或收到 HTTP/2 `GOAWAY` 后禁止底层静默重连到未筛选慢路径，直接返回 `errSlotClosed` 并排空移除。
   - **两档准入**：每个候选只拨号一次。第一次 `GET /version` 完成建连、TLS 握手和预热；第二次复用同一连接测响应头耗时（TTFB）。按 systemd 配置，≤ 105ms 直接进 `fast`。若耗时超过 105ms 但不超过 300ms，只有在 fast 为空、fallback 不足 2 条时才复测。第三次仍在同一连接上，耗时也不超过 300ms 才进 `fallback`，记录两次复测的较慢值。每步均要求 HTTP 200、连接存活且未重拨。
   - **探测预算**：全池一次只筛一条候选，探测结束后至少间隔 2s，60s 滑动窗口最多 10 条候选。额外的复测不新建连接。连续失败 10 次进入熔断；只要任一档有健康槽，就走正常冷却（systemd 首次 45s、再次 60s）。两档都空才把冷却缩短至最多 15s；请求不等待探测。
   - **先补后退**：systemd 目标仍是 6 条 fast 连接。每槽 TTL 为 30–60 分钟，fast 槽到期前 2 分钟开始筛替补，旧槽继续接流量。新 fast 合格时先替下最早到期的健康 fallback；没有 fallback 时才替下最早到期的临期或超期 fast。旧槽排空在途请求后关闭。缺少替补时，无连续失败且未断连的 fast 可超期留用；fallback 正常到期退出。
   - **调度与保活**：优先选有空闲容量的 fast，其次选 fallback；同档选在途最少的槽，平局时轮询。两档都满和两档都空分别计数。每 15s 巡检，对空闲至少 25s 的槽保活。fast 保活阈值为准入阈值的两倍、最低 200ms；fallback 同理、最低 600ms。断连或连续失败达到配置次数（systemd 为 4）即摘流。

2. **严格只读白名单与零缓存（`routes.go`）**
   - 只读通道接受白名单内的 `GET` 和符合条件的 CORS 预检 `OPTIONS`。拒绝 `Range`、`Upgrade`、`Transfer-Encoding`、非 `0` `Content-Length`、`Accept: text/event-stream` 与非 `close`/`keep-alive` 的 `Connection`。
   - 匿名白名单：`/v1/recruitment/catalog?game=...`（必须无 `Authorization` 和 `Cookie`）。
   - 登录只读白名单（默认关闭，需 `-private-reads` 或 `YUANHUB_PRIVATE_READS=1` 开启）：覆盖七模块只读路径并校验唯一 `Bearer` 头，原样转发白名单请求头，不做任何共享缓存。

3. **响应头短超时 + 正文流式透传 + 可选限流对冲（`proxy.go`）**
   - 使用独立 `context.WithCancel(r.Context())` 发起 `RoundTrip`，仅在等待响应头阶段执行 `headerTimeout`（fast 默认 `450ms`；fallback 默认 `950ms` 且不对冲）；收到响应头后不取消请求上下文，拦截上游异常 `X-Accel-Redirect` 并过滤 hop-by-hop 头，直接流式透传正文（辅以默认 `5s` 的 `bodyIdleTimeout` 读空闲看门狗，既防死链又不误杀正常大响应）。
   - 可选限流对冲默认关闭（`-hedge-enabled=false`）；开启后由并发安全令牌桶把对冲触发率硬限制在 `<= 10%`（`-hedge-max-ratio=0.10`，桶上限 `5.0`），仅当主槽是 fast、令牌足够且存在另一条可用 fast 槽时在 `hedgeDelay`（`180ms`）后补发，赢家先到先流式透传，输家立刻取消并安全关闭可能晚到的 `resp.Body`。

4. **写请求仍只发送一次**：启用 Fast-Once 后，符合条件的写请求优先复用 fast，其次复用已验稳的 fallback；取不到槽则通过禁用 keepalive 的独立连接转发。写请求沿用 20s 总超时，不对冲、不重试，也不通过 `X-Accel-Redirect` 回退。

## 分享和账号安全请求

`/v1/{accounts,operator,star}/share` 及其子路径、`/user/share-revocation` 及其子路径、`/v1/accounts/{id}/game-check` 和 `/v1/accounts/{id}/game` 全部留在原服务，包含 OPTIONS。同步更新 Nginx 映射和 Go 路由，禁止缓存、对冲或重放。透传 `If-Match`、`Cache-Control: no-store`、`Referrer-Policy: no-referrer` 及 `X-Robots-Tag`。

代理和 CDN 需屏蔽含分享码的旧页面、旧 GET 路径及查询参数，禁止记录请求体、身份凭据或确认版本。页面和 API 均不得进入共享缓存。实例关闭跨用户可见性后，资料和反馈仍由当前后端逐次判定，不能使用绕过当前配置的备用源站。

## 如何判断是快槽耗尽，还是整个池不可用？

`/health` 的 `ready = fast_ready + fallback_ready`。只剩 fallback 时仍返回 200，两档都空才返回 503。查看 `slots[].tier` 可区分两档；`overdue: true` 表示该 fast 槽已过 TTL，但仍健康且在服务。

- `empty_pool.fast` 记录没有 fast 的时段，`empty_pool.total` 记录两档都空的时段。两组各自在首次有连接后才开始统计。当前时段看 `active`、`started_at` 和 `current_duration_ms`；`count`、`total_duration_ms` 只累计已结束的时段，`recent` 保留最近 20 段的起止时间、时长和触发原因。
- `counters.fast` 仍统计所有经池成功返回的读请求，`fallback_served` 是其中由 fallback 返回的部分；`fallback_header_timeouts` 是 `header_timeouts` 的子集。
- `diagnostics.slot_retire_reasons` 和 `diagnostics.probe_fail_reasons` 分别按退池、探测失败原因计数。用 `journalctl -u yuanhub-fast-proxy.service` 对照 `slot_retire`、`probe_fail`、`breaker_trip`、`breaker_reset`、`empty_pool_start` 和 `empty_pool_end` 事件，无逐请求日志。

## 编译与单测

### 方式 A：本机已安装 Go 1.22+

```bash
cd tools/api-fast-proxy

# 运行单元测试（含竞态检测）
go test -race -v ./...

# 交叉编译 linux/amd64 静态单二进制
CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
  go build -trimpath -ldflags="-s -w" -o dist/api-fast-proxy .
```

### 方式 B：使用 Docker `golang:1.22-alpine`

```bash
cd tools/api-fast-proxy

# 运行单元测试
docker run --rm -v "$PWD:/src" -w /src golang:1.22-alpine \
  go test -v ./...

# 构建 linux/amd64 静态单二进制
docker run --rm -v "$PWD:/src" -w /src \
  -e CGO_ENABLED=0 -e GOOS=linux -e GOARCH=amd64 \
  golang:1.22-alpine \
  go build -trimpath -ldflags="-s -w" -o dist/api-fast-proxy .
```

## 部署步骤（与现有灰度体系兼容）

使用 `deploy.sh stage` 或 `deploy.sh upgrade` 时，暂存目录必须是调用账号主目录下的 `.cache/yuanhub-fast-proxy.<标识>`。标识仅允许英文字母、数字、下划线和连字符，至少一位。通过 `sudo` 调用时按原账号的 UID 查询主目录，直接执行时按有效 UID 查询。系统须提供 `getent`，账号查询失败时停止部署。

1. **备份现状**：在目标机确认当前 API Nginx vhost 的 symlink、文件哈希、属主和权限，并制作 root 所有的只读备份。
2. **配置源站并安装服务**：使用版本匹配的二进制与服务单元。先创建仅 root 可读的 `/etc/yuanhub-fast-proxy.env`，写入 `YUANHUB_ORIGIN_ADDR=<源站地址>:<端口>`（替换占位符）。手动启动时也可用 `-origin-addr` 覆盖；未配置时服务拒绝启动。
   ```bash
   sudo install -d -m 0755 /opt/yuanhub-fast-proxy
   sudo install -m 0755 dist/api-fast-proxy /opt/yuanhub-fast-proxy/api-fast-proxy
   sudo install -m 0644 yuanhub-fast-proxy.service /etc/systemd/system/yuanhub-fast-proxy.service
   sudo systemctl daemon-reload
   sudo systemctl enable --now yuanhub-fast-proxy.service
   ```
   > 若此前运行了旧的 `yuanhub-read-canary.service`（同样监听 `127.0.0.1:18786`），请先停止旧单元再启动 `yuanhub-fast-proxy.service`，避免端口冲突。
3. **检查本机健康接口**：
   ```bash
   curl -sS http://127.0.0.1:18786/health | python3 -m json.tool
   ```
   确认 `ready >= 1`、各槽 `proto` 为 `HTTP/2.0`、`breaker.in_cooldown` 为 `false`。无健康槽时停在本步，不切 Nginx 流量。
4. **接入 Nginx 配置**：
   - 在 Nginx `http` 上下文引入 `nginx-http.conf`（先保持 `split_clients` 为 `0%` 抽样）。
   - 在 API HTTPS `server` 块引入 `nginx-server.conf`（其中 `proxy_read_timeout` 为 `3s`，与 Go 流式正文看门狗配合）。
   - 确保已定义 `location @yuanhub_read_origin`（与普通 `location /` 同配置，额外设 `proxy_next_upstream off;` 与 `proxy_set_header X-YuanHub-Read-Canary "";`），并在原 `location /` 加入：
     ```nginx
     recursive_error_pages on;
     error_page 418 = @yuanhub_read_fast;
     if ($yuanhub_read_fast) { return 418; }
     ```
   - 执行 `sudo nginx -t && sudo nginx -s reload`。
5. **窗口标记对照与灰度放量**：
   - 将 `nginx-http.conf` 中 `replace-with-window-marker` 替换为随机窗口标记，分别发送 `标记-control`、`标记` 与 `标记-fault` 验证原路、优选和故障回退（比对状态码、JSON、ETag、Cache-Control、gzip 与 304）。
   - 确认收益稳定后移除窗口标记并在 `split_clients` 中按梯度放量（如 `5% 1;`）。
   - 如需开启登录只读加速，需**同步**将 systemd 单元中的 `YUANHUB_PRIVATE_READS=1` 与 Nginx `$yuanhub_read_private_enabled` 置为 `1`。

## 原子回滚

1. **零中断退回原路（Nginx 层）**：
   - 若仅需立即摘除快路径流量：将 `split_clients` 改回 `* 0;`（或使用备份文件原子替换恢复原 API vhost 并移出 `nginx-http.conf` include），执行：
     ```bash
     sudo nginx -t && sudo nginx -s reload
     ```
   - 即使 `api-fast-proxy` 进程立即停止，Nginx `location @yuanhub_read_fast` 的 `error_page 502 504 = @yuanhub_read_origin` 也会自动兜底将请求转回原路。
2. **停用服务单元**：
   ```bash
   sudo systemctl disable --now yuanhub-fast-proxy.service
   ```
3. **验证恢复**：确认普通与带凭据 API 请求均直接命中原回源 upstream，核对恢复后的 Nginx 配置哈希、symlink、属主及权限。

## 站内服务慢提示

独立的 `yuanhub-fast-proxy-status.service` 每 10 秒读取一次本机 `/health`。仅当连续观测到 `503` 且 `ready: 0` 满 30 秒时发布 `degraded`；恢复有可用连接满 60 秒才转回 `normal`。健康接口不可达、响应不匹配或读取失败时发布 `unknown`，不把采样故障当成空池。

发布器原子写入 `/run/yuanhub-fast-proxy-status/status.json`，只包含 `status` 和 Unix 毫秒时间戳 `checkedAt`。它不触发新连接探测、不向上游发起请求，也不公开 `/health`。发布器与快池独立启停，不必重启快池或重跑代理的灰度部署。Nginx 与前端上线顺序见[站内服务慢提示部署](../../frontend/docs/deployment.md#站内服务慢提示)。

## 主要命令行参数

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-listen` | `127.0.0.1:18786` | 仅允许回环地址监听 |
| `-origin-addr` | `$YUANHUB_ORIGIN_ADDR` | 固定直连源站 IP:端口 |
| `-origin-host` | 部署时核对 | 使用与证书匹配的主机名作为 TLS SNI 和 HTTP `Host`，例如 `api.example.com` |
| `-pool-size` | `4` | 目标 fast 槽数；systemd 配置为 6 |
| `-max-streams-per-conn` | `6` | HTTP/2 单连接最大并发流数（HTTP/1.1 恒为 1） |
| `-probe-interval` | `2s` | 串行探测最小间隔 |
| `-max-probes-per-min` | `10` | 60 秒滑动窗口探测上限 |
| `-probe-max-ms` | `90` | 复用探测 TTFB 准入门槛（ms）；systemd 配置为 105 |
| `-fallback-probe-max-ms` | `300` | 两次复测均须满足的 fallback TTFB 上限（ms）；不大于 fast 门槛即关闭 |
| `-fallback-pool-size` | `2` | 无 fast 时允许收下的健康 fallback 槽数，最多为 `-pool-size` |
| `-prewarm-before-retire` | `2m` | fast 槽提前补位窗口；0 关闭，窗口不小于最短 TTL 时取最短 TTL 的一半 |
| `-max-extra-slots` | `1` | 提前补位时允许临时超出目标的 fast 槽数 |
| `-breaker-threshold` | `10` | 连续探测失败触发熔断次数 |
| `-breaker-cooldown` | `90s` | 首次熔断冷却时长，空池时最多 15 秒 |
| `-breaker-repeat-cooldown` | `120s` | 复探失败后的冷却时长，空池时最多 15 秒 |
| `-header-timeout` | `450ms` | fast 读请求等待响应头的时限 |
| `-fallback-header-timeout` | `950ms` | fallback 读请求等待响应头的时限，不用于写请求 |
| `-body-idle-timeout` | `5s` | 流式正文读空闲看门狗超时 |
| `-private-reads` | `false` | 是否开启登录只读白名单（亦支持 `YUANHUB_PRIVATE_READS=1`） |
| `-hedge-enabled` | `false` | 是否开启限流对冲 |
| `-hedge-delay` | `180ms` | 主请求未回响应头后触发对冲的延迟 |
| `-hedge-header-timeout` | `320ms` | 对冲场景下总响应头超时 |
| `-hedge-max-ratio` | `0.10` | 令牌桶允许的最大对冲触发比例（上限 5.0 令牌） |
