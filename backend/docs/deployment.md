# backend 独立构建与部署

本目录是 Monorepo 的普通跟踪目录；部署仍独立，Git/分支/tag 由根仓管理。当前入口见 [Monorepo 运维手册](../../docs/monorepo-operations.md)。

- CI：根 `.github/workflows/backend-ci.yml`，构建工作目录 `backend/`。
- 根 `.github/workflows/backend-release.yml` 只接受所有者在 main 上手动触发，核对部署开关、确认文本与集中检查，使用独立环境 `backend-production`。正式发布使用不可变标签 `backend/vX.Y.Z`。
- 版本及精确 SHA 分别记录到组件产物元数据。发布预览从根运行 `./release.sh --dry-run --backend NEW_VERSION`。
- CI 构建 JAR，Release 从同 SHA、同 attempt 的成功集中检查 run 下载产物，经 `scripts/deploy/transfer-release.sh` 上传并校验归档摘要。服务器只安装预构建 JAR，产物缺失时直接失败，不执行编译。
- `prepare` 要求 CI 成功，只上传和安装候选目录，不改变槽位或服务。日志与 Actions Summary 记录归档字节数和上传秒数，上传上限 4 MiB/s。
- 保留服务器环境变量、数据库、旧源码缓存及回滚 JAR。常规发布和预装向 `backend/deploy/blue-green-deploy.sh` 传入 `PREBUILT_JAR`。运行仍需 Java 21，蓝绿切换仍需双实例内存余量。独立回滚按根手册执行。

首次安装分享保护或从旧版升级前，单独取得停服授权。按[实例功能配置](../deploy/instance-features.md)封流、停用旧单服务和两个槽位、安装常驻校验并离线初始化。核对兼容 JAR、配置和分享代次后才可接流。跨机先用 `share-handoff` 交接代次。同机已有七项清单时用 `upgrade-tools` 保留原历史。仅缺少依据或曾关闭的视图需要本人重新授权，禁止回退到无法执行既有撤销和关闭记录的版本。

受控实例在封流期间预置[文档发布包](../deploy/document-bundle.md)和 `YUANHUB_DOCUMENTS_SHA256`，核实账号库支持事务及旧站点标识和选择历史一致。两槽的私有版本响应须与批准摘要一致。核实所需工具与分享项显式开启，原令牌、匹配码、授权范围和凭据解密配置均保留。先上线兼容后端再更新前端。开启新注册条件前先核实新版网页已可用，旧缓存页面缺少凭证时须刷新。

后续单独变更功能配置用 `phase=config`，核实活动 JAR 后复用现有产物，跳过传包和历史版本清理。

在仓库根运行 `./release.sh --prepare --backend VERSION`，再用 `./release.sh --status` 核对候选。发布须另行授权，使用 `./release.sh --publish`。推送到 main 和 PR 按组件触发检查，部署由发布流程显式启动。权限与配置见[发布设置](../../docs/release-settings/README.md)。
