# YuanHub 鸢鸢相抱

前端使用 Vue 3、Vite 和 Vue Router。

## 站内开发者中心

公开入口 `/developers`，包括快速接入、 API 参考、协议支持矩阵与独立协议更新记录。完整密探备份推荐 V5；第三方 Token export 仍是 V2。只有明确白名单的 Markdown、Schema 和示例随前端独立构建自动发布。维护与验证见 [docs/developers/README.md](docs/developers/README.md)。

## 本地开发

在 `frontend/` 执行 `npm ci` 安装依赖，执行 `npm run build` 生成 `dist/`。

从仓库根目录运行 `./dev.sh --print-env` 查看当前工作树的服务地址。使用 `./dev.sh frontend` 启动前端，需要本地后端时使用 `./dev.sh backend`。

在本地 `.env` 中保持 `VITE_API_BASE=` 以使用同源代理。可用 `YUANHUB_DEV_API_TARGET` 指定代理目标。构建时使用 `VITE_API_BASE` 指定独立 API 地址。


完整前后端接口契约见 [`docs/api-contract.md`](docs/api-contract.md)。公共关卡读取使用 `/v1/level/catalog`，
关卡管理页使用 `/v1/admin/level-catalog/**`，后者需要登录 JWT 与 `level_catalog:write`。

### 跨页读取缓存

同一浏览器标签页按登录用户、游戏账号和完整查询参数复用账号列表、密探、库存、星石和日历的指定 GET。30 秒内命中直接返回独立副本。支持后台更新的展示区在 3 分钟内可先显示快照，数据变化后更新。超过 3 分钟或没有快照时等待服务器返回。首次进入今日一览时，道具库存与当前子账号的密探、星石计数摘要并行读取。库存状态确认后即可打开「记一笔」。只有旧后端缺少摘要路由时，才分别读取密探和星石明细。

私人事项与提醒共读今天到第 7 天，提醒只展示今天和明天。公开活动与历练共读昨天到第 7 天，各自筛选展示范围。相关写入、账号事件与通知会使缓存失效。登出或更换登录身份时清空内存。库存盘点、星石恢复和草稿对账直接读取服务器。私人快照仅保存在标签页内存中。

## 独立发布

前端可以独立发布。构建参数、发布顺序与回滚步骤见[部署说明](docs/deployment.md)。

## 开发规范

涉及页面、组件或样式修改时，先阅读：

- [`docs/standards/design-system.md`](docs/standards/design-system.md)：视觉与品牌规范。
- [`docs/standards/responsive-development.md`](docs/standards/responsive-development.md)：手机 / 平板 / 桌面同步开发规范与验收视口选择。
- [`docs/standards/page-header-system.md`](docs/standards/page-header-system.md)：六种 Page Header Pattern、全站迁移表与样板页边界。
- [`docs/standards/page-development.md`](docs/standards/page-development.md)：页面目录、路由、玩家任务与字段分层、状态设计及手动验收流程。

任何 UI 功能都不得只以桌面端正常作为完成标准；响应式适配属于功能本身的一部分。

## 页面

| 路由 | 页面 | 访问说明 |
|---|---|---|
| `/`、`/today` | 今日一览、账号切换、值守密探、活动与订阅提醒 | 个人数据需登录 |
| `/cart` | 广陵账房，支持礼包筛选、预算、累计奖励与导出图片 | — |
| `/tools/battle-images` | 配队与操作图：手动填写或从账号带入密探练度与配装，记录回合动作并生成 PNG；本地草稿恢复及文件导入导出 | 向符合内测准入条件的用户开放 |
| `/changelog` | 更新日志：公开查看已审核发布的富文本与图片内容 | — |
| `/feedback` | 反馈中心 · 我的反馈：登录后提交、补充和跟进私人工单；`?new=1` 直接打开提交表单 | — |
| `/feedback/plaza` | 旧反馈广场地址，跳转 `/feedback` 并丢弃查询参数 | — |
| `/co-creation` | 旧大饼中心链接，跳转 `/changelog` | — |
| `/co-creation/admin` | 旧开发目标管理链接，跳转 `/manage`，由工作台检查登录及管理权限 | — |
| `/manage` | 管理工作台：按权限进入反馈工作区、公共密探图鉴、关卡管理、更新日志、角色管理、反馈授权和审计记录；各管理详情页提供返回工作台入口 | — |
| `/operator/admin` | 公共密探图鉴。列表中的[成长反推](src/components/operator/growth/README.md)由服务端匹配实测值、推荐下一等级和预览面板 | 图鉴需要 `operator_catalog:write`，反推仅限超级管理员，导出另行授权 |
| `/level/admin` | 公共关卡管理：真实 API 列表/筛选、新建编辑、归档恢复、目录树、revision 冲突提示、批量导入预览/提交与 JSON 导出；需要 `level_catalog:write` | — |
| `/admin/changelog` | 更新日志管理：所见即所得编辑、图片上传、提交审核、发布/退回/撤回；需要 `changelog:write` 或 `changelog:review` | — |
| `/demo` | 养成规划演示：示例存档、养成目标、资源缺口、收集速度和密探档案；支持 `?view=overview|targets|materials|operator` 直接打开截图视图 | — |

BOX、演示、宣传、主动安装与权限失败页的使用边界、恢复行为和定向验收见 [公开入口与访问恢复说明](docs/public-entry-experience.md)。

在「密探名册 → 养成规划」可查看每日安排、密探目标和总体需求。还没有养成清单时，可从空卡片新建清单，也可先去储备试算查看库存。已有清单时，点击清单名可切换、新建或管理清单；「改今天」可在原卡片编辑次数，「更多」和「总体」提供排期策略。历史日期保持回顾模式，刷新库存后仍需明确更新已保存日程。

登录用户选定子账号后，从「密探名册 → 养成规划 → 储备试算」查看修为材料可养人数与储备方案。试算默认先从当前库存中扣除进行中及指定日期清单的占用，不写入库存；关闭开关可按全部库存试算。正式清单与储备方案各自保存，切换页签会保留储备草稿。材料备齐不代表已完成养成，已保存的日程也不代表已在游戏里执行。

配队与操作图的编辑、草稿管理和图片导出见[使用说明](docs/design/battle-images/README.md)。

### 首页值守密探

标题与日期在页头左侧，右侧复用 `DataAccountContextBar` 内的 `AccountSwitcher`（游戏 + 当前账号名）；手机空间不足时仍在页头自然换行。桌面 Lobby 含页头约 316px，手机约 216px，长状态按内容增高。问候与真实资料状态在左，立绘向下自然裁切并锚定场景底部；暖白纸色减弱局部大肥鸟纹样，全站背景保留。通过「更换值守」按名字、拼音或首字母搜索并固定一位密探。状态复用已有登录、账号读取、资料读取、未知、尚未建档和全部就绪分支，部分建档不展示缺项提醒，不额外请求或推测活动数量。今日活动仅在账号辅助内容实际显示时使用双栏，否则占满内容区。

选择以 `yh_today_companion:user:<YuanHub 用户 ID>` / `yh_today_companion:guest` 保存到当前浏览器的 localStorage，用户与游客隔离，不随游戏子账号切换，也不跨设备同步。清除浏览器数据会恢复默认阿蝉；无法保存时页面会提示。立绘复用 `public/assets/operator-portraits/` 与现有目录，未提供立绘的密探暂不进入选择名单。问候按设备本地时间更新，活动日程继续按原服务器日期规则处理。

值守区与「开始使用」卡片独立判断数据状态。建档引导的显示、隐藏和重试条件见[首页数据就绪规则](docs/ux/today-data-readiness.md#开始使用与异常)。
