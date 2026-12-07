# 玩家只读 API 回源灰度

匿名候选为 `GET /v1/recruitment/catalog`，查询为前端编码的如鸢或代号鸢，可带前端目录缓存的 `_rev`。该路径带鉴权或 Cookie 时走原路。有请求体、Range、SSE 或 Upgrade 的请求，以及写请求、导入、导出、刷新令牌和长连接均走现有 location。

| 模块 | 登录只读候选 |
| --- | --- |
| 密探名册 | `/v1/operator/organization?account_id=…`、`/v1/operator/reserve-workspace?account_id=…`。目录及当前养成会触发惰性播种，批量面板使用 POST。 |
| 招募档案 | `/v1/recruitment/archive?account_id=…`。流水和批次保留原路。 |
| 库存追踪 | `/v1/inventory/current?account_id=…`，可带 `&entity_type=item\|agent`。目录会惰性播种。 |
| 活动日历 | `/v1/activity-calendar?game=…&from=YYYY-MM-DD&to=YYYY-MM-DD&category=…`。`game`、`category` 可省略，日期必填，后端仍检查内测资格。 |
| 成就档案 | `/v1/achievements/catalog?game=…`、`/v1/achievements/archive?account_id=…`。 |
| 羁绊图鉴 | `/v1/bonds/catalog?game=…`、`/v1/bonds/archive?account_id=…`。 |
| 今日一览 | `/v1/today/preferences/desktop`、`/v1/today/preferences/mobile`，以及上表中复用的日历、库存和养成工坊读取。 |

登录候选默认关闭。Node 需显式设置 `YUANHUB_PRIVATE_READS=1`，Nginx 需显式启用 `$yuanhub_read_private_enabled`，两者均校验 GET、URI 和 Bearer 头。前端以 `Authorization` 传身份，以 URI 中的 `account_id` 传子账号。代理原样转发这些字段和存在的 Cookie，由东京原服务判断身份、内测资格与账号归属，无共享响应缓存。两个白名单需同步修改。

用短时访问凭据通过安全输入交付。可先经正式域名调用 `GET /v1/accounts`，发现该登录身份自己的子账号，原路验证只需这一份凭据。对照日志只保留状态、结构和归属匹配等汇总。

正式原路已用同一登录身份的两个子账号完成七模块正向对照。生产异主拒绝仍需经授权的异主夹具，生产优选及故障回退仍需就绪的带身份验证路径。启用玩家分流前，比对原路、优选、故障回退的状态、可读取内容和缓存头，并确认 ESA 对带凭据请求不共享缓存。鉴权失败或权限拒绝应透传，超时等传输故障只回原路一次。

### 本机隔离验证

- 本机 Unix socket 隔离实例直连东京，强制校验证书。100 ms 筛选阈值下未获得就绪连接。仅将本机筛选阈值放宽到 650 ms 后获得 1 条保留连接。匿名招募目录读请求随后在原有 230 ms 响应头预算内超时，未取得优选响应。
- 单独启动空池模拟快池不可用。空池计数增加 1，本机适配器按原 GET 和 URI 向正式域名补发 1 次匿名请求。回退和正式原路均为 HTTP 200，解码 JSON 一致，Cache-Control、ETag、Vary、Last-Modified、Expires 的值或缺失状态一致。本次回退使用本机适配器。两处 Unix socket 均已关闭并清理。
- 本轮发出 0 次带凭据请求。认证过滤器可能在 GET 时确认会话轮换，内测拦截器也可能更新管理员名额。带身份保留连接命中、双账号交替读取、带身份回退、生产 Nginx 和 ESA 分流均未验证。已有原路和隔离桩记录继续适用。

## 部署与回退

1. 检查当前生产 vhost 的 symlink、文件哈希、属主及模式，确认原回源和 ESA 普通请求正常。以当前文件制作 root 所有的备份。将 `pool.mjs` 放入 `/opt/yuanhub-read-canary/`，在仅 root 可读的 `/etc/yuanhub-read-canary.env` 写入 `YUANHUB_ORIGIN_IP=<源站 IP>`（只填 IP，不含端口），再安装并启动 systemd 单元。只访问回环的 `/health` 记录就绪连接和计数。没有健康连接时先停在本步。
2. 在 HTTP 上下文引入 `nginx-http.conf`，在 API HTTPS server 引入 `nginx-server.conf`。将该 server 的现有 `location /` 复制为 `location @yuanhub_read_origin`，只在此灰度回退 location 增设 `proxy_next_upstream off;` 和 `proxy_set_header X-YuanHub-Read-Canary "";`。在原 `location /` 增设下列三行。替换配置前再次确认当前哈希，保留 symlink 和目标的元数据，原子替换目标。`nginx -t` 成功才平滑 reload。

   ```nginx
   recursive_error_pages on;
   error_page 418 = @yuanhub_read_fast;
   if ($yuanhub_read_fast) { return 418; }
   ```

3. 将配置中的占位标记替换为窗口随机标记，保持抽样为 0%。从正式域名交替发送 `标记-control` 和 `标记` 的真实 GET，以响应探针 ID 和国内机日志确认实际命中路径。对比 HTTP 和业务状态、解压后的 JSON、ETag、Cache-Control 和 304。只有 `标记-fault` 走事先确认无人监听的回环端口 18789，用于验证 Nginx 拒连回退。
4. 对照通过、回退有效且包含回退的尾延迟有稳定收益后，删除包含窗口标记的 map 项。在 `split_clients` 的 `* 0;` 前加入 `5% 1;`，只抽样合格的招募目录 GET。同一窗口对比控制和灰度的完整耗时 P95、最终错误率和样本数。样本不足或尾延迟恶化时，维持或撤回当前分流。
5. 完整撤回时，核对当前配置和部署记录，使用此前备份原子恢复原 API vhost，移出 HTTP 灰度 include，通过 `nginx -t` 后平滑 reload。检查原路的普通和探针请求已正常，再停用本灰度单元。验证恢复后的哈希、symlink 及文件属主和模式。

## 连接上限与观测

代理固定访问配置的东京源站（443 端口），验证 `api-hub.maayuan.top` 的证书及 SNI。每个候选用同一条 TLS socket 完成两次只读筛选，第二次的完整响应须在 100 ms 内。代理最多保留 4 条连接，同时筛选至多 1 条，每 1.5 秒检查空位。候选预算为响应头 230 ms、正文空闲 230 ms、总耗时 420 ms。代理使用 HTTP 标准库，完整收齐最多 512 KiB 才向 Nginx 返回，源站正常状态和缓存头透传。无健康连接或饱和时立即原路，优选传输失败时走一次原 upstream。代理拒连或无响应由 Nginx 本地处理器兜底。

专用日志按请求 ID 记录分流选择、最终状态和耗时。只有回环 upstream 表示优选响应，有回环和东京两项表示回退，只有东京表示原路。代理健康端点另计响应头超时、正文空闲超时、正文达到总预算、传输错误和客户端取消。隔离采样可通过 `observe` 记录响应头、首段正文、正文空闲和总耗时，数据不含 URI、身份或正文。正式窗口后轮转专用日志。

## 隔离验证

将本目录复制到独立临时目录，再在该目录执行 `bash isolated.sh`。脚本使用本机回环 18786–18788 和单独的 Nginx 进程，先确认端口未被使用。测试的认证信息和写入只进入隔离桩。隔离测试不能证明真实账号的生产授权结果。
