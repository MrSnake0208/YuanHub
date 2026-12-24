# YuanHub 日历卡片

[AstrBot 日历插件](../astrbot_plugin_yuanhub_calendar/README.md)可以通过 Unix 套接字请求本机容器渲染早报、晚报、三次进膳提醒、群内活动和卡池查询。容器使用固定 HTML 模板、站点标志和发布公告的 Playwright 依赖。每次按需启动 Chromium，输出 PNG 后关闭。运行时不联网，不监听 TCP 端口。

群内「活动日历」和「快结束了」图片从 1.3.0 起支持。升级到 1.3.1 时先更新渲染器，再更新插件，避免旧模板显示缺失的查询时间。两种卡片共用 `activities.html`，通过 `/card` 接收日期、页码和各行的游戏、标题及截止信息，保留实际截止时刻，去掉查询时分和分钟倒计时。插件命中当天的成图缓存时不会请求渲染器。旧渲染器不支持这两种卡片时，插件会回退到 QQ 原生 Markdown。

卡池图片需要渲染器和插件均升级到 1.2.0 或更高版本。先更新渲染器，再更新插件。旧版插件仍可使用原有提醒模板。新版插件配旧版渲染器时，卡池查询回退为文字。头像随请求内嵌，缺图时保留密探名字，无需额外挂载素材目录。

三次进膳提醒和预览共用镜像内的体力图标 `stamina.png`。进膳卡按卡片上的北京时间显示领取时段。第一份从 11:00 开始，第二份从 16:00 开始，均可领到 23:59。绿色「现在可领」表示已到领取时间，不代表玩家尚未领取。临近截止时只在顶部强调截止时间。

## 安装

在 Linux 主机上使用 Docker 和 Compose。先确认 AstrBot 的持久化数据目录及运行身份。以下命令从仓库根目录执行，示例按 AstrBot 容器内使用 root 编写。若使用非 root 身份，请让插件与渲染器使用的 UID 都能访问套接字目录，并保持其他用户不可访问。

```sh
export ASTRBOT_DATA=/path/to/astrbot/data
export CALENDAR_SOCKET_DIR="$ASTRBOT_DATA/plugin_data/astrbot_plugin_yuanhub_calendar/renderer"
install -d -m 0700 -o 65532 -g 65532 "$CALENDAR_SOCKET_DIR"
docker build -f tools/calendar-renderer/Dockerfile -t local/yuanhub-calendar-renderer:1.3.1 .
docker compose -f tools/calendar-renderer/compose.yaml up -d --no-build
```

只挂载上面的套接字目录。插件每次渲染都会检查 `renderer/card.sock`，无需修改 AstrBot 全局文字转图设置。`/card` 接收时间、提醒类型、活动行和续页标记。`/pools` 接收日期、卡池行、页脚和内嵌的 WebP 头像。渲染器不需要群标识、接口密钥、QQ 凭据或 SQLite 文件。

## 检查和恢复

1. 运行 `docker compose -f tools/calendar-renderer/compose.yaml ps`，确认容器运行且 AstrBot 数据目录内可见套接字。后续命令沿用安装时的 `CALENDAR_SOCKET_DIR`。
2. 管理员可以私聊发送 `#进膳预览 测试群`，检查该群启用的提醒。早晚报没有符合条件的活动时只回复文字。
3. 预期的卡片变成文字时，检查目录权限和 `docker compose -f tools/calendar-renderer/compose.yaml logs --tail 30`。渲染超时或定时推送的图片上传失败会回退到文字。不要重放发送结果不明的消息。
4. 暂停渲染可执行 `docker compose -f tools/calendar-renderer/compose.yaml down`。如有遗留的 `card.sock`，仅在确认渲染器已停止后清理该套接字。无需删除推送记录或调整群开关。
