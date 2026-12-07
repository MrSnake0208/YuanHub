# YuanHub 单边零依赖 Go 优选快连接转发层（`api-fast-proxy`）

`api-fast-proxy` 是一个纯 Go 1.22 标准库、零第三方依赖、单二进制部署的 L7 HTTPS 优选连接池代理，运行在国内 Nginx 所在节点的回环地址 `127.0.0.1:18786`。它通过 ECMP 源端口抽签筛选低延迟 TLS/HTTP/2 长连接，仅代理严格白名单内的只读 GET 请求，零响应缓存；遇到响应头超时、连接断开、空池、饱和或非白名单请求时，通过 `X-Accel-Redirect: @yuanhub_read_origin` 原子回退至既有回源链路。

## 核心机制

1. **单次拨号与 HTTP/2 多路复用（`pool.go`）**
   - 每个 `slot` 独立持有一个 `*http.Transport`（`ForceAttemptHTTP2: true`、`MaxConnsPerHost: 1`、`MaxIdleConnsPerHost: 1`、`DisableCompression: true`）。
   - 严格校验服务端证书（`ServerName: api-hub.maayuan.top`、`InsecureSkipVerify: false`、`NextProtos: ["h2", "http/1.1"]`），拨号地址由部署配置指定。
   - 自定义 `DialTLSContext` 通过 `atomic.Bool` 保证每个 `slot` 最多只拨号 1 次；断开或收到 HTTP/2 `GOAWAY` 后禁止底层静默重连到未筛选慢路径，直接返回 `errSlotClosed` 并排空移除。
   - 串行候选探测（全局并发 1、间隔 ≥ 2s、60s 滑动窗口硬上限 10 次）：同一候选 `slot` 连续发两次 `GET /version`，第 1 次建连+握手（1200ms 超时），第 2 次校验 HTTP 200 且复用 TTFB ≤ `-probe-max-ms`（默认 90ms）且 `dialCount == 1`。HTTP/2 单槽并发上限 `6`，HTTP/1.1 为 `1`。
   - 熔断冷却：连续 10 次探测未达标进入冷却。有可用槽时按配置等候（默认 `90s`，冷却后复探失败默认 `120s`）；空池时可在上次探测结束 15 秒后提前复探，仍遵守串行、频率上限和入池门槛。空池请求不等待探测，直接回退原回源链路。`/health` 显示实际生效的探测冷却时间。
   - 错峰轮换与防黑洞：每槽寿命 `30m + rand(0..30m)`；到期或连续失败 ≥ 2 次立即标记 `draining` 移出调度，在途归零后释放；后台每 15s 巡检清理并对空闲 > 25s 的健康槽发送轻量 `GET /version` 保活。
   - 抗队头阻塞调度：在健康、未 `draining`、未满载的槽中按轮询游标 + 最小 `inFlight` 选择，并支持排除指定槽 ID 以配合对冲。

2. **严格只读白名单与零缓存（`routes.go`）**
   - 与 `tools/api-read-canary/pool.mjs` 完全对齐：仅允许 `GET`，拒绝 `Range`、`Upgrade`、`Transfer-Encoding`、非 `0` `Content-Length`、`Accept: text/event-stream` 与非 `close`/`keep-alive` 的 `Connection`。
   - 匿名白名单：`/v1/recruitment/catalog?game=...`（必须无 `Authorization` 和 `Cookie`）。
   - 登录只读白名单（默认关闭，需 `-private-reads` 或 `YUANHUB_PRIVATE_READS=1` 开启）：覆盖七模块只读路径并校验唯一 `Bearer` 头，原样转发白名单请求头，不做任何共享缓存。

3. **响应头短超时 + 正文流式透传 + 可选限流对冲（`proxy.go`）**
   - 使用独立 `context.WithCancel(r.Context())` 发起 `RoundTrip`，仅在等待响应头阶段执行 `headerTimeout`（默认 `220ms`）；收到响应头后不取消请求上下文，拦截上游异常 `X-Accel-Redirect` 并过滤 hop-by-hop 头，直接流式透传正文（辅以默认 `5s` 的 `bodyIdleTimeout` 读空闲看门狗，既防死链又不误杀正常大响应）。
   - 可选限流对冲默认关闭（`-hedge-enabled=false`）；开启后由并发安全令牌桶把对冲触发率硬限制在 `<= 10%`（`-hedge-max-ratio=0.10`，桶上限 `5.0`），仅当桶足够且存在第二条不同健康槽时在 `hedgeDelay`（`180ms`）后补发，赢家先到先流式透传，输家立刻取消并安全关闭可能晚到的 `resp.Body`。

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

1. **备份现状**：在目标机确认当前 API Nginx vhost 的 symlink、文件哈希、属主和权限，并制作 root 所有的只读备份。
2. **配置源站并安装服务**：先创建仅 root 可读的 `/etc/yuanhub-fast-proxy.env`，写入 `YUANHUB_ORIGIN_ADDR=<源站地址>:<端口>`（替换占位符）。手动启动时也可用 `-origin-addr` 覆盖；未配置时服务拒绝启动。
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

发布器原子写入 `/run/yuanhub-fast-proxy-status/status.json`，只包含 `status` 和 Unix 毫秒时间戳 `checkedAt`。它不触发新连接探测、不向东京请求，也不公开 `/health`。发布器与快池独立启停，不必重启快池或重跑代理的灰度部署。Nginx 与前端上线顺序见[站内服务慢提示部署](../../frontend/docs/deployment.md#站内服务慢提示)。

## 主要命令行参数

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-listen` | `127.0.0.1:18786` | 仅允许回环地址监听 |
| `-origin-addr` | `$YUANHUB_ORIGIN_ADDR` | 固定直连源站 IP:端口 |
| `-origin-host` | `api-hub.maayuan.top` | TLS SNI 与 HTTP `Host` |
| `-pool-size` | `4` | 目标健康连接槽数（建议 4–6） |
| `-max-streams-per-conn` | `6` | HTTP/2 单连接最大并发流数（HTTP/1.1 恒为 1） |
| `-probe-interval` | `2s` | 串行探测最小间隔 |
| `-max-probes-per-min` | `10` | 60 秒滑动窗口探测上限 |
| `-probe-max-ms` | `90` | 复用探测 TTFB 准入门槛（ms） |
| `-breaker-threshold` | `10` | 连续探测失败触发熔断次数 |
| `-breaker-cooldown` | `90s` | 首次熔断冷却时长，空池时最多 15 秒 |
| `-breaker-repeat-cooldown` | `120s` | 复探失败后的冷却时长，空池时最多 15 秒 |
| `-header-timeout` | `220ms` | 仅限响应头的超时阈值 |
| `-body-idle-timeout` | `5s` | 流式正文读空闲看门狗超时 |
| `-private-reads` | `false` | 是否开启登录只读白名单（亦支持 `YUANHUB_PRIVATE_READS=1`） |
| `-hedge-enabled` | `false` | 是否开启限流对冲 |
| `-hedge-delay` | `180ms` | 主请求未回响应头后触发对冲的延迟 |
| `-hedge-header-timeout` | `320ms` | 对冲场景下总响应头超时 |
| `-hedge-max-ratio` | `0.10` | 令牌桶允许的最大对冲触发比例（上限 5.0 令牌） |
