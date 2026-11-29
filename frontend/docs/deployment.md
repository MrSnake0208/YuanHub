# frontend 独立构建与部署

本目录是 Monorepo 的普通跟踪目录；部署仍独立，Git/分支/tag 由根仓管理。当前入口见 [Monorepo 运维手册](../../docs/monorepo-operations.md)。

- CI：根 `.github/workflows/frontend-ci.yml`，构建工作目录 `frontend/`。
- Release：根 `.github/workflows/frontend-release.yml`，仅 main-ref 手动 dispatch，集中检查通过后使用不可变标签 `frontend/vX.Y.Z`，独立环境 `frontend-production` 要求所有者审批。
- 版本及精确 SHA 分别记录到组件产物元数据。发布预览从根运行 `./release.sh --dry-run --frontend auto`。
- 保留原服务器目录、环境变量、数据库及旧版本回滚资产；构建在 GitHub runner 的 `frontend/` 中完成。独立回滚按根手册执行，须先获授权。
- prepare 将 `dist.tar.gz` 经 SSH 传到腾讯云，服务器使用 Python 3 标准库验证摘要、解包并准备候选。重复 prepare 会复用匹配的候选，publish 补齐旧页仍可能请求的带哈希资源链接，再原子切换 `current`。传输的字节数和耗时记录在 Actions 摘要。

原生产拓扑、变量表和历史多仓发布步骤完整保留在 [原部署资料](archive/deployment-polyrepo.md)，其中旧仓名、v* 触发与 .source 路径仅用于历史恢复，不是新版本入口。

从根运行 `./release.sh --prepare --frontend VERSION` → `./release.sh --status`，检查成功后另行授权 `./release.sh --publish`。Push/PR/tag 都不自动测试或部署。前端正式版本来自构建参数，后端 JAR 内置版本与完整 SHA；两端可以分别发布。2026-11-07 经所有者授权启用部署开关、配置前后端生产审批与不可变标签保护；后续发布仍逐次授权，实际状态见 [发布设置](../../docs/release-settings/README.md)。

## 页面资源按需加载

Web 版 Service Worker 安装时预缓存入口、静态依赖和安装图标。访问其他页面时再缓存同源带哈希的 JS/CSS。HTML 继续从网络读取，账号 API 沿用原有读取策略。

正式发布前，接收脚本将当前版本独有的带哈希文件链接到候选的 `assets/` 中。链接直达仍保留的原始 release，已打开的标签页可以继续打开旧版弹窗或切换页面。清除历史 release 后，该版本独有的文件随之失效。跨版本验收时，保留一个旧标签页，切换版本后从中打开一个此前未访问过的页面，再确认新标签页加载新版本。

点击版本提示中的「立即刷新」会用新的请求地址读取 HTML，并保留原页面路径、查询条件和定位锚点。首次启动时，如果同源入口模块或首个路由的 JS/CSS 下载失败，在线时自动重取一次 HTML。再次失败或离线时，启动页会显示「重新加载」。慢网超过 15 秒也会显示该按钮，原请求继续进行。首个页面挂载后即结束启动恢复，已打开的表单不会因此自动刷新。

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
