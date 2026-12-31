# frontend 独立构建与部署

本目录是 Monorepo 的普通跟踪目录；部署仍独立，Git/分支/tag 由根仓管理。当前入口见 [Monorepo 运维手册](../../docs/monorepo-operations.md)。

- CI：根 `.github/workflows/frontend-ci.yml`，构建工作目录 `frontend/`。
- Release：根 `.github/workflows/frontend-release.yml`，仅 main-ref 手动 dispatch，集中检查通过后使用不可变标签 `frontend/vX.Y.Z`，独立环境 `frontend-production` 要求所有者审批。
- 版本及精确 SHA 分别记录到组件产物元数据。发布预览从根运行 `./release.sh --dry-run --frontend auto`。
- 保留原服务器目录、环境变量、数据库及旧版本回滚资产；构建在 GitHub runner 的 `frontend/` 中完成。独立回滚按根手册执行，须先获授权。
- prepare 默认[主动拉取](../../docs/monorepo-operations.md#发布传输方式)当次 Actions 产物，校验 ZIP 后封存候选。手动改用 `push` 时可复用匹配的候选，上传超时 20 分钟。两种方式都先校验摘要、解压并准备候选。publish 补齐旧页面可能请求的带哈希资源链接，再原子切换 `current`。

从根运行 `./release.sh --prepare --frontend VERSION`，再用 `./release.sh --status` 核对候选。推送到 main 和 PR 按组件触发检查。部署须另行授权，使用 `./release.sh --publish`。权限与配置见[发布设置](../../docs/release-settings/README.md)。

## 前端固定 SSH 入口

1. 单独准备无 sudo 权限的部署账号和专用站点目录。部署账号需能在站点根内创建候选、切换链接和清理历史目录，Web 服务需能读取文件。工具目录与站点目录互不包含，工具目录的父目录须预先存在，整条工具路径由 root 持有且组和其他用户不可写。确认站点的 `releases` 是本地目录，Web 根指向 `current`。如有独立公告映射，另核对其实际内容。
2. 暂停发布操作，在服务器上从受信任、部署账号不可修改的冻结提交副本中，以 root 执行以下命令。变量依次对应固定工具目录和仓库变量 `YUANHUB_FRONTEND_DEPLOY_DIR`、`YUANHUB_FRONTEND_API_BASE`、`YUANHUB_KEEP_RELEASES`。保留数未设置时传空串，默认保留 10，`0` 关闭清理。

   ```sh
   python3.11 -I -B scripts/deploy/install_frontend.py \
     --tools-dir "$TOOLS_DIR" --frontend-root "$FRONTEND_ROOT" \
     --api-base "$API_BASE" --keep-releases "${KEEP_RELEASES:-}"
   ```

   安装器可重复执行，写入 `frontend.json` 和四个工具，检查属主、权限和工具摘要。更新 `frontend_entry.py`、`download_artifact.py`、`pull_receiver.py`、`frontend-receiver.py` 或调整本机配置时重新安装。安装器不创建账号，不改密钥或站点内容。
3. 单独配置专用公钥。替换下面的占位符为可信绝对路径和实际公钥，确保部署账号不能改写授权文件。入口忽略客户端命令，只从 stdin 读一行最多 8192 字节的 JSON。仅 push prepare 在其后传压缩包。工具摘要或本机配置不符时停止。

   ```text
   restrict,command="<python3.11> -I -B <tools-dir>/frontend_entry.py" ssh-ed25519 <public-key>
   ```

4. 在 `frontend-production` 设置专用 Secrets。连接目标用 `YUANHUB_FRONTEND_VPS_HOST`、`YUANHUB_FRONTEND_VPS_PORT`、`YUANHUB_FRONTEND_VPS_USER`，私钥用 `YUANHUB_FRONTEND_VPS_SSH_KEY`，经独立渠道核实的完整 OpenSSH known_hosts 行用 `YUANHUB_FRONTEND_VPS_KNOWN_HOSTS`。非标准端口使用 `[<host>]:<port>` 形式。五项都必填，主机换钥须先独立核实再更新。

## 网页缓存与补清

EdgeOne 按 HTTPS 完整 URL 匹配 [purge-html](../../scripts/deploy/purge-html) 列出的 12 个无参入口，边缘缓存 600 秒。只缓存公共静态 HTML，浏览器仍遵循源站 `no-cache`。保留查询串差异，带 `__yh_boot` 的首页须回源。入口不得包含身份相关内容或 Set-Cookie。维护前先旁路入口并清除，维护响应使用 503。

生产环境 Secrets 使用 `EDGEONE_ZONE_ID`、`EDGEONE_PURGE_SECRET_ID`、`EDGEONE_PURGE_SECRET_KEY`，专用身份仅在对应站点授权 `teo:CreatePurgeTask`、`teo:DescribePurgeTasks`。工作流固定安装 `tccli==3.1.222.1`。只在清除步骤将后两项映射到 `TENCENTCLOUD_SECRET_ID`、`TENCENTCLOUD_SECRET_KEY`。本机可用相同环境变量或 macOS 钥匙串。预览时只需设置仓库变量对应的 `YUANHUB_FRONTEND_URL`，其 HTTPS 来源必须与脚本固定摘要匹配，不能传入任意目标。

```sh
python3 scripts/deploy/purge-html
```

正式切换并核对版本、提交、站点配置摘要和 SW 后，工作流使用 `--apply` 仅清 URL。按 JobId 等待全部精确目标成功，先取公开回源首页作为基准，再以最多 4 路并发逐一核对 12 个入口 HTML 的 SHA-256，最后再次回源确认基准未变。单个执行点不能证明所有边缘节点一致。

清除或核对失败时，先查控制台与 JobId，避免重复提交。确认线上版本与 SW 正确，排除配额、凭据和回源异常，再由仓库所有者从 main 手动运行 `frontend-purge.yml`。回滚确认后同样操作。补清与发布共用并发组，不切换版本，也不写 Release 或公告。不要扩大到目录、域名或全站。

固定路径的立绘、背景和安装图标不在上述 12 个入口中。需要立即更新时，用 `git diff --name-only --diff-filter=M <原版本> <目标版本> -- frontend/public/assets/operator-portraits/ frontend/public/maayuan/ frontend/public/pwa/` 核对同名变更图片。切换后先确认源站文件已更新，经授权仅刷新这些图片在前端站点的完整 URL，再核对边缘响应。回滚时按同样范围处理。浏览器里仍有效的本地缓存会按原期限过期。

## 页面资源按需加载

Web 版 Service Worker 安装时预缓存入口、静态依赖和安装图标。访问其他页面时再缓存同源带哈希的 JS/CSS。HTML 继续从网络读取，账号 API 沿用原有读取策略。

首次请求道具目录时，前端提示浏览器预连接默认图片域名。库存清单、数量编辑、奖励录入和心纸消耗的候选图标按可见范围分批加载，与名册等共用 8 个并发名额。图片沿用浏览器 HTTP 缓存，不加入 Service Worker 预缓存。

道具和心纸图标优先使用图鉴直链。直链报错或 3 秒未加载完成时，依次尝试可用的本站图片和内置图标。同一组件内连续 3 次超时后，接下来 30 秒内新加载的图标跳过直链，之后新请求恢复使用直链。已显示的备用图保持不变。

Web 版从入口 HTML 的 `yuanhub-build-info` JSON 数据块同步读取产品版本、前端提交和构建时间。发布时保留该数据块，并让 HTML 与独立的 `build-info.json` 来自同一构建。Android 仍使用构建常量。补字字体按字形和字重加载。

入口保留启动逻辑和路由表。启动时静态加载的应用公共代码与全站组件放入 `app-core`，Vue 运行时与图标渲染逻辑分别缓存。今日一览、密探、库存和账房共用的七个 Lucide 图标合入按需加载的 `shared-icons`，启动组件已使用的图标优先留在 `app-core`。其他页面图标仍按使用位置拆分。调整分块时检查入口和公共分块的导入方向，避免公共代码引用含页面文件名的入口。

正式发布前，接收脚本将当前版本独有的带哈希文件链接到候选的 `assets/` 中。链接直达仍保留的原始 release，已打开的标签页可以继续打开旧版弹窗或切换页面。清除历史 release 后，该版本独有的文件随之失效。跨版本验收时，保留一个旧标签页，切换版本后从中打开一个此前未访问过的页面，再确认新标签页加载新版本。

网页版在挂载和成功切页后检查版本，两次请求至少间隔 60 秒。发现新版本后停止检查，由玩家点击横幅中的「立即刷新」重新读取 HTML，保留原页面路径、查询条件和定位锚点。

启动超过 5 秒时显示当前阶段和「重新加载」，超过 15 秒提示加载较慢，原请求继续进行。同源入口模块、入口样式或首个路由的 JS/CSS 明确下载失败时，在线自动重取一次 HTML。再次失败或离线时可手动重试。

切页时遇到明确的资源下载错误，在线会自动重试一次，仍需确认未保存的修改。重试后仍下载失败时可整页恢复，同一目标 30 秒内最多一次。无法恢复时可在原页点「重试」，离线时请先恢复网络。

## 前端静态缓存与压缩

前端静态文件按响应状态和最终 URI 设置 `Cache-Control`。建议用 `map` 选择策略，在 `server` 层与安全头一起发送，避免在 `location` 单独添加响应头导致其他头不再继承。

| 资源 | 缓存策略 |
| --- | --- |
| `/assets/` 直属文件中以 `-<8 位内容哈希>.<扩展名>` 结尾的 JS、CSS、字体、图片、WASM、JSON 和 Markdown | `public, max-age=31536000, immutable` |
| 不带哈希的公开图片，包括 `/assets/operator-portraits/`、`/inventory-icons/`、`/achievement/`、`/stronghold-icons/`、`/icons/`、`/tutorial/`、`/maayuan/`、`/pwa/` 和 `/yuanstar-embed/` 下的图片 | `public, max-age=604800`，保留 ETag 和 Last-Modified |
| HTML、SPA 回退、`/sw.js` 及其依赖、`/manifest.webmanifest`、`/deploy-meta.json`、`/build-info.json`、`/site-notice.json` 和其他固定名称的运行时 JSON | 默认 `no-cache`，每次复用前向源站确认 |

两种长期策略只用于 200、206 和 304。CDN 按源站策略缓存静态资源，除上述 12 个精确入口外，绕过页面、更新检测、公告和服务状态。独立状态片段的 `no-store`、维护页 503 和 OCR 跳转沿用各自规则。

切换版本前，接收脚本会为相对路径和内容都相同的普通文件沿用线上版本的修改时间，预压缩的 `.gz` 文件也单独比较。这样 Nginx 生成的 ETag 和 Last-Modified 保持不变，浏览器缓存到期后发起条件请求时可收到 304。

刷新横幅比较 HTML 内的当前版本与发布时生成的 `/deploy-meta.json` 中的 `version`。缓存旧元数据会漏报更新，缓存旧 HTML 会让刷新后仍进入旧版。发布时确认该文件与入口属于同一版本，缺失时返回 404，不能用 HTML 或 `/build-info.json` 替代。

启用 gzip 和 `gzip_vary on`，最小长度 512 字节，压缩 HTML、JS、CSS、JSON、SVG、WASM 和纯文本。保留 `Vary: Accept-Encoding`，不重复压缩 WebP、PNG 等已压缩图片。

## 公开目录的 gzip 传输

在 API 网关对公开密探、网页密探和招募目录协商 gzip。保留普通代理对上游的 `proxy_set_header Accept-Encoding ""`，由面向客户端的 Nginx 执行一次压缩。入口若有前置代理，须透传客户端的 `Accept-Encoding`、`If-None-Match` 和响应的 `Content-Encoding`、`ETag`、`Vary`。保持登录接口、事件流和图片的现有规则。

在 `http` 层声明以下映射。Nginx 会把压缩正文的强 ETag 转成弱标签，但无正文的 304 跳过 gzip 过滤器。映射让 304 使用与所选编码一致的标签，保留上游已有的弱标签。

```nginx
map "$status:$upstream_http_etag:$http_accept_encoding" $yh_catalog_etag {
    default $upstream_http_etag;
    '~*^304:"[0-9a-f]+":(?:[^,]*,)*\s*gzip\s*(?:;\s*q=(?:1(?:\.0*)?|0\.0*[1-9][0-9]*)\s*)?(?:,|$)' W/$upstream_http_etag;
}
```

将下面的子位置放入 API 的普通 `location /` 内，将 `api_upstream` 替换为父位置使用的上游组。子位置继承父位置的代理请求头、超时和禁用重试等设置。配置 `add_header` 时需同时保留站点原有的响应头，示例沿用禁止索引和禁止存储策略。

```nginx
location ~ ^/(?:open-api/operator|v1/(?:operator|recruitment))/catalog$ {
    proxy_pass http://api_upstream;
    gzip on;
    gzip_types application/json;
    gzip_min_length 1024;
    gzip_comp_level 5;
    gzip_proxied any;
    gzip_vary off;
    add_header Vary Accept-Encoding always;
    proxy_hide_header ETag;
    add_header ETag $yh_catalog_etag always;
    add_header X-Robots-Tag "noindex" always;
    add_header Cache-Control "no-store" always;
}
```

修改前备份生效配置。运行 `nginx -t` 通过后平滑重载，分别从直连入口和客户端代理入口验证。对同一版目录，gzip 解压后的字节应与原文一致，省略编码或声明 `gzip;q=0` 应返回原文。用各自的 ETag 再请求，确认 304 无正文并保留对应标签和 `Vary: Accept-Encoding`。同时核对浏览器跨域响应头和非目标资源。检查失败时恢复备份，重新检查配置并平滑重载。

## 密探上传图片

密探名册使用图鉴中的头像摘要，库存心纸使用对应的心纸摘要。本站图片有可用摘要时，地址带上前 16 位作为 `v`，换图后随图鉴更新切换地址。缺少摘要时沿用普通缓存，外链不附加本站版本参数。心纸从外链回退到本站图时同样使用版本地址。

发布 Web 版前，在前端站点的静态文件匹配和 SPA 回退之前，将 `/avatar/`、`/portraits/`、`/xinzhi/` 下的图片请求反代到 API 上游，只允许 GET 和 HEAD。`/portrait/` 兼容路径转到 `/portraits/`。Web 默认使用同源路径，开发时由 Vite 代理。Android 继续使用 `VITE_API_BASE`，已有的绝对地址保持不变。

前端站点和 API 站点都隐藏上游图片的 `Cache-Control`，保留站点安全头。仅对 GET 和 HEAD 的 200、206、304 响应设置公开缓存。查询参数 `v` 为 16 或 64 位十六进制内容哈希时使用 `public, max-age=31536000, immutable`，其余使用 `public, max-age=86400`。CDN 缓存键需保留 `v`，更新图片时同步更新哈希。公开的 `/media/` 图片仅在 API 站点使用相同策略。

### 可选的网页头像分流

将仓库变量 `YUANHUB_AVATAR_CDN_ORIGIN` 设为独立 HTTPS 域名（例如 `https://avatar.example.com`，不带路径或末尾斜杠），独立构建使用 `VITE_AVATAR_CDN_ORIGIN`。配置随下一次前端构建发布生效。清空变量并重新构建发布即可停用。

生产 Web 的密探图片组件仅对形如 `/avatar/char_001_example.webp` 的本站头像分流。编号除以 5 余 0、1、2 时优先走 CDN，约占编号的 60%，实际流量取决于访问分布。加载失败后用同源地址重试，再沿用原有外链和占位回退。立绘、心纸、分享图、导出及客户端接口保持原路径。

接入前确认 CDN 允许网页来源和空 Referer，保留缓存键中的 `v` 并遵循上述源站缓存策略。发布后在密探名册检查两组头像。例如编号 001 应走 CDN，003 应走同源。阻止 CDN 请求后重新加载，001 应用相同路径和版本参数回退到同源并正常显示，分享导出应继续使用原图。

## 站内服务慢提示

默认关闭，未启用的站点不会请求 `/service-status.json`。启用后，生产 Web 版从当前站点读取该文件，不走业务 API 或 Service Worker 缓存，也不携带凭据。页面可见时，打开页面和成功切页后按需检查，至少间隔 30 秒。只显示 60 秒内的 `degraded` 状态，状态未知、过期或读取失败不显示。提示可收起，恢复后撤下，不刷新页面或重试业务请求。手机配队与操作图的提示让开底部工具栏，录入面板、养成规划保存提示等活动时让位给原有操作。

先启用状态发布服务，再发布前端。开关在构建时生效，切换开关后使用新构建的候选，避免复用旧产物。生产操作须另行授权。

1. 在代理主机上将 [`publish-service-status.py`](../../tools/api-fast-proxy/publish-service-status.py) 安装到 `/opt/yuanhub-fast-proxy/`，将 [`yuanhub-fast-proxy-status.service`](../../tools/api-fast-proxy/yuanhub-fast-proxy-status.service) 安装到 `/etc/systemd/system/`。执行 `systemctl daemon-reload` 后启用该独立单元，确认 `/run/yuanhub-fast-proxy-status/status.json` 在持续更新。采样及判定见[快池文档](../../tools/api-fast-proxy/README.md#站内服务慢提示)。
2. 将 [`nginx-status.conf`](../../tools/api-fast-proxy/nginx-status.conf) 安装到前端 Nginx 的独立配置路径，在玩家实际使用的**前端 HTTPS 站点**中引入，勿引入后端 API 或快池 location。预留原配置的回退方式，`nginx -t` 通过后平滑 reload。从公网前端域名读取该文件，核对返回 JSON、只有 `status` / `checkedAt`、时间持续更新且 边缘节点不缓存该路径。文件不放进 release 的 `current`，前端切版不会替换它。
3. 确认状态文件可用后，将仓库变量 `YUANHUB_SERVICE_SLOW_NOTICE` 设为 `true`（独立构建使用 `VITE_SERVICE_SLOW_NOTICE=true`），按根发布流程重新准备并发布前端。桌面和 390px 手机在正常状态下无提示，波动时可展开或收起，恢复后撤下。确认底栏和保存操作仍可用。用隔离入口切换状态，不主动清空生产快池。
4. 关闭时清除该变量，重新构建并发布，确认新版打开与切页均不再发起状态请求，再停用独立发布单元并撤回前端 Nginx 的状态 include。旧版读取失败时会隐藏提示，无需改回源配置或重启快池。

## 站点公告横幅

`frontend/public/site-notice.json` 随发版上线，改动需要重新发版；删除该文件即撤下公告。若要不发版直接改文案和时间，在前端 HTTPS 站点为 `/site-notice.json` 单独配置一个放在**每次发版都不会覆盖的独立目录**的文件，Nginx 精确匹配优先于构建产物。例如在 Nginx 的 `server` 中加入以下配置，并让 CDN 对该路径禁用缓存。

```nginx
location = /site-notice.json {
    alias /srv/yuanhub/notices/site-notice.json;
    default_type application/json;
    # 继承前端 server 的 Cache-Control: no-cache 和安全头
    expires off;
    open_file_cache off;
    etag off;
    if_modified_since off;
}
```

文件不存在时应直接返回 404，不能回退到首页。配置生效后，只需替换这个 JSON 文件即可改文案和时间，无需重新发版。

```json
{
  "id": "maintenance-preview",
  "tone": "warning",
  "text": "网站维护期间暂时无法访问，请提前保存修改。",
  "shortText": "维护期间暂停访问。",
  "link": { "label": "查看详情", "href": "https://example.com/notice" },
  "dismissible": true
}
```

| 字段 | 填写方式 |
| --- | --- |
| `id` | 必填，非空字符串。收起后浏览器会记住这个编号。换阶段时改用新的编号，让收起过旧公告的玩家也能看到。 |
| `tone` | 可省略。普通提示用 `info`（默认），警示用 `warning`。 |
| `text` | 必填，非空纯文本，不解析 HTML。 |
| `shortText` | 可省略。屏幕宽度不超过 767px 时显示这段非空短文案，省略时沿用 `text`。 |
| `link` | 可省略。提供时填写非空的按钮文字 `label` 和地址 `href`。以单个 `/` 开头的站内路径在当前页跳转，`https://` 地址在新标签页打开，其他地址只隐藏链接。 |
| `dismissible` | 可省略，默认 `true`。设为 `false` 时不显示收起按钮。 |
| `startsAt` | 可省略。ISO 8601 日期时间，建议写明时区。到点开始显示，省略时立即显示。 |
| `endsAt` | 可省略。ISO 8601 日期时间，须晚于开始时间。到点撤下，省略时不限结束时间。 |

网页版启动时请求公告，不等待请求完成就显示页面。浏览器有上次确认的配置时，先按起止时间和收起记录决定是否显示。之后只在成功切换路由时检查，60 秒内复用上次结果，无定时轮询。已读取的起止时间在当前页面直接生效，刷新提示优先显示。返回 404、非 JSON 或无效配置时撤下公告并清除缓存。网络错误、读取超过 5 秒或服务临时不可用时沿用上次配置。

撤下公告可删除文件或设置 `endsAt`。已打开的页面会在下次读取时获知文件变更，需要准时撤下时请提前写好结束时间。

## 迁移停机维护页

将 [`frontend/maintenance/index.html`](../maintenance/index.html) 复制到服务器独立目录，例如 `/srv/yuanhub/maintenance/index.html`。它是自包含的 HTML 单文件，不参与构建，也不放进前端发布目录。启用前填写 `MAINT` 里的恢复时间、更新时间和 QQ 群号；恢复时间未知时保留「待定」。

停机时，保留前端 HTTPS 站点的监听和证书设置，临时用下面的规则**替换**原有的站点路由和跳转。启用前先运行 `nginx -t`，通过后再 reload。有 CDN 时，让前端请求绕过缓存并保留源站 503 响应。示例中的 `Retry-After` 为 300 秒。

```nginx
# example.com 的前端 HTTPS server 块内
error_page 404 503 =503 /index.html;
recursive_error_pages off;
add_header Retry-After 300 always;
add_header Cache-Control "no-store" always;

location / {
    return 503;
}

location = /index.html {
    internal;
    root /srv/yuanhub/maintenance;
    open_file_cache off;
    expires off;
}
```

`/index.html` 只由 Nginx 在内部读取。即使用户直接请求这个路径，也会通过 404 处理返回同一个维护页和 HTTP 503。

迁移期间，由执行迁移的 AI 随进度更新 `MAINT.stage` 和 `updatedAt`，需要延长时更新 `eta`、`extended`、`extendNote`，每次更新后重新复制文件：

1. **暂停使用 · 备份数据**：停止写入，执行 `migration.sh capture`。
2. **搬到新服务器**：执行 `migration.sh restore`。
3. **核对与检查**：执行 `verify` / `select`，试用新站登录、保存和工具连接。完成后停在第 3 步，等待站长。

第 4 步「恢复访问」只能由站长本人手动设置。开放访问和启用旧地址跳转也由站长本人操作：恢复原站点配置以撤下维护页，`nginx -t` 通过后 reload。

本页只覆盖前端站点；维护期间后端 API 与工具接口如何处理，以[迁移手册](../../backend/deploy/offline-migration.md)为准。

## OCR CDN 首次切换

前端构建产出 `nginx/ocr-model-cdn.conf`，其中三个 ONNX 地址跳转到 ModelScope，WASM 地址跳转到 npmmirror。字典、ORT 加载器和 Worker 仍由本站提供。开发与 preview 由 Vite 提供相同跳转。

1. 完成前端 prepare 后，从该候选 release 目录取得 `nginx/ocr-model-cdn.conf`。旧版本此时仍在服务。
2. 经运维授权，将候选片段安装到独立于 `current` 的固定 Nginx 配置路径，在前端 `server` 中用该路径替换原 OCR include，避免重复 location。验证 `nginx -t` 成功后 reload。已有 CSP 如限制 `connect-src`，应同时允许这两个下载来源。
3. publish 在切换 `current` 前核对四个公网入口的 302 状态和准确目标。版本目录切换不会让 Nginx 自动重载。后续 CDN 地址不变时，直接沿用规则。
4. 回退本地分发时，先恢复带原文件的旧 release 或对应静态资源，再撤回相关跳转并 reload。已缓存的跳转最长可继续生效 300 秒。

资源清单、压缩范围见 [OCR 静态资源分发与压缩](./ocr-transport-compression.md)。

## 主站旧静态图片地址

主站 `public/` 内的图片与 PWA 清单图标均使用 WebP。5 张 SVG 的矢量源稿保存在 `frontend/design-assets/vector-originals/`，发布目录使用按两倍设计尺寸栅格化的无损 WebP。发布前可在主站 Nginx 的 `server` 加入以下兼容规则，让缓存旧页面的客户端和旧分享链接继续取图。规则只处理此次迁移的主站图片目录；回滚到仍包含旧文件的版本时优先返回原文件。

```nginx
location ~ ^/(?:assets/(?:bond-weather|prof-icons|quality-bg|star-discs|operator-box)/[^/]+|inventory-icons/(?:agents|items)/[^/]+|achievement/(?:rewards/[^/]+|archive-landscape)|tutorial/star/[^/]+|(?:brand|icons|pwa|roadmap)/[^/]+|longtimenosee)\.(?:png|jpg|svg)$ {
    try_files $uri @legacy_webp;
}
location @legacy_webp {
    rewrite ^(.+)\.(?:png|jpg|svg)$ $1.webp redirect;
}
```
