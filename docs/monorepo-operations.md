# Monorepo 开发与独立部署

## 一个任务一个 Worktree

所有者可在 main 直接开发，无需 PR；需要隔离时可选 Worktree。在 Orca 添加正式 clone 的 Git 根目录，基础分支选择 main；根 AGENTS.md 要求自动核对 Git 根、当前分支、状态，再同时读取两端规则。frontend/backend 是普通目录，不创建第二套仓库或跨树符号链接。

纯 Git 示例：在主 clone 运行 `git worktree add -b feature/example ../yuanhub-example main`。新树自动具有 frontend/、backend/ 和 AGENTS.md。依赖和环境在新树分别准备，不复制其它任务的 .dev。

## 本地服务与数据

使用当前树的 `./dev.sh --print-env` 生成私有 .dev 配置（目录0700、实例文件0600），查看本树地址。前端使用 Node22，后端使用 JDK21 和 backend/gradlew。`./dev.sh frontend`、`./dev.sh backend` 或 `./dev.sh` 按需启动；不重启或停止别人的服务。

新工作树首次配置时从 `12000–24999` 选择可用的应用和容器端口，避开 macOS 默认的 TCP 临时端口范围。后续启动沿用 `.dev/instance.json`，不会自动换端口。启动和预览遇到绑定失败时会显示地址、端口和系统错误。

在 macOS 上，如果提示端口已占用但 `lsof` 没有输出，可用 `netstat -an -p tcp | awk '$4 ~ /[.]61198$/'` 查看本地 TCP 连接（将 `61198` 替换为报错端口）。连接可能仍在关闭中。若旧工作树反复遇到临时端口冲突，待本树服务停止后，只把 `ports.frontend` 和 `ports.backend` 改成上述范围内两个不同的空闲端口，保留其他配置。更换前端端口后，浏览器会按新地址单独存储登录状态和本地数据。

每树分配独立应用端口、媒体和构建输出；普通开发前端监听所有网卡，后端仅监听 127.0.0.1，API 由 Vite 代理转发。MongoDB 共用 127.0.0.1:27017 的 MaaBackend/HubBackend，Redis 共用 127.0.0.1:6379（默认 DB 0）。启动器清除继承的生产连接配置。共享开发数据意味着不同工作树的写入互相可见；不要用开发库运行破坏性测试。端口被占用时 fail-fast，不能杀掉占用者。

局域网访问：运行 `./dev.sh` 后，在同一网络的设备打开 `http://<电脑局域网 IP>:<前端端口>`；端口可通过 `./dev.sh --print-env` 查看，将输出中的 127.0.0.1 替换为电脑局域网 IP。若无法连接，检查系统防火墙及 Wi-Fi 客户端隔离。开发前端及其 API 代理会向可达该端口的设备开放，仅在可信网络使用；Tunnel 和 Agent 测试模式仍仅监听本机。

本机需要 JDK21、MongoDB 副本集、Redis、mongosh 和 redis-cli。默认启动器只检查现有数据库服务，不安装、启动或重配它们，不执行 Compose；`./dev.sh containers` 显式通过本树的 Compose 项目启动私有 MongoDB/Redis，并等待副本集和服务就绪。后端先执行 bootJar，再复制至本树 .dev/backend-running.jar 并 java -jar 启动；源码变化后重建，构建失败保留当前进程。build/libs 中必须只有一个非 plain JAR；若存在旧版本产物，先人工确认清理。

集成测试不依赖 Docker/Testcontainers。TestMongo 仅访问自己注册的随机 yuanhub_test_ 数据库；TestRedis 使用本机 Redis DB 15，并给所有键及清理模式加进程专属前缀。退出时尽力清理自有数据；强制终止 JVM 可能留下测试数据，不得因此清空共享 Redis 或批量删除其他会话测试库。普通单元测试仍使用不可连接的占位地址。详见 [测试说明](development/testing.md)。

生产 env 不进入源码树；前端私有 env 由用户自行准备。共享 Cloudflare Tunnel 不支持多树自动复用，本启动器拒绝 tunnel 子命令。

### 本机国内站预览

在工作树根目录运行 `./dev.sh domestic`。它单独启动一个开发前端，默认只监听 `127.0.0.1`，端口为本树普通前端端口加 13000。以终端打印的 Local 地址为准。原前端可以同时运行，端口占用时不自动换端口。关闭这个预览终端只停止预览。需要登录或使用云功能时复用本树的后端，尚未启动时另开终端运行 `./dev.sh backend`。

| 入口 | 可查看的内容 |
| --- | --- |
| `/login`、`/beta`、`/` | 国内站标题、备案页脚和两份标有“审阅稿未生效”的链接。首页仍按原资格判断 |
| `/_domestic/terms` | 本地用户服务协议 |
| `/_domestic/privacy` | 本地隐私政策 |

预览不向浏览器注入正式 API 地址。应用通过同源代理到当前树的本机后端，保留原登录和资格检查。不同端口的浏览器存储相互隔离，实际保存仍写入后端使用的开发库。两份草稿只用于阅读，不替换后端文档、注册和账号选择接口，不写入同意记录。刷新阅读页可看到草稿修改。普通网页的外部字体、资源和手动外链沿用原设置。

本树私有配置文件为 `.dev/domestic-preview.json`。新工作树需自行提供以下三个文件的相对路径，放在本树内的非公开目录。示例路径仅供说明。

```json
{
  "site": ".dev/domestic/frontend.env",
  "terms": ".dev/domestic/terms.md",
  "privacy": ".dev/domestic/privacy.md"
}
```

如需跨设备预览，在同一份私有 JSON 中增加 `tailscaleIp` 字段，值填本机的单个 Tailscale IPv4 地址（`100.64.0.0/10` 范围内）。重启国内站预览后，原本机地址仍可用，其他获准访问该地址的设备可打开终端打印的 Tailscale 链接、阅读审阅稿并使用本机开发接口。预览不会监听其他网卡，也不会修改 Tailscale Serve 或 Funnel。移除该字段并重启预览即可恢复仅本机访问。

前端候选文件用单行 dotenv 格式提供 `YUANHUB_FRONTEND_URL`、`YUANHUB_FRONTEND_API_BASE`、`YUANHUB_SITE_CONFIG`，字段见[站点配置](../frontend/docs/standards/feature-flags.md#website-identity-and-filings)。预览仅读取这些字段进行核对和展示，不执行候选文件。修改站点配置后只需重新启动预览。普通开发、局域网预览和生产构建均不加载此清单。不要将草稿放在 `frontend/public`。

## MongoDB 异机备份

[备份脚本](../backend/deploy/backup-mongodb-cos.py) 默认分别导出业务库与共享账号库，使用 OpenSSL 3 的 CMS AES-256-GCM 加密，再打包上传到私有对象存储。在线逻辑备份不能保证跨集合的同一时点快照。另行保管恢复服务所需的配置及 `YUANHUB_OPENAPI_STORAGE_KEY`。

为备份任务创建权限为 `0700` 的独立目录，放置脚本、`backup-recipient.pem` 公钥证书和含 `bucket`、`region` 的 `target.json`。在该目录用 `python3 -m venv venv` 创建虚拟环境，安装 `cos-python-sdk-v5==1.9.46`。在交互终端运行 `venv/bin/python backup-mongodb-cos.py --set-upload-key`，输入只具备目标前缀 `cos:PutObject` 权限的专用凭据。

获授权后运行 `venv/bin/python backup-mongodb-cos.py`，用 `last-success.json` 核对上传时间、对象路径及大小。按恢复目标设置调度、回执告警和过期策略。生命周期规则仅作用于备份前缀，启用版本控制时单独配置历史版本清理。

### 独立站备份与隔离演练

独立站另建权限为 0700 的工作目录，独立保管脚本、公钥证书、上传凭据和目标配置。不要覆盖旧站目录或改动旧定时任务。原站无参数命令只接受原有的 `bucket`、`region` 两项配置，且目录中不能有 `mongo.yml`。独立站的 `target.json` 示例：

```json
{"bucket":"example-backup-1234567890","region":"ap-shanghai","enabled":false,"databases":["HubBackend"]}
```

1. 使用 `--drill-stdin < synthetic.archive.gz` 演练，输入为独立测试实例生成的压缩归档，最大 16 MiB。即使 `enabled` 为 false，也会上传加密样本并写入 `last-drill.json`，不会连接业务库或更新正式回执。
2. 正式启用前复核独立账号所在库、媒体和单独保管的必要配置。只在此目录准备权限 0600 的 MongoDB Database Tools 配置 `mongo.yml`。连接、账号和密码不放入命令行或版本库。确认 PATH 中可找到 `mongodump`。库名须显式列出，不可重复或包含系统库及共享的 `MaaBackend`。
3. 经授权再设置 `enabled: true`，使用 `--run` 执行首次备份。仅成功取得上传回执后更新 `last-success.json`。还原验证通过后再单独启用定时任务，并监控回执新鲜度。脚本入库本身不安装任务。
4. 恢复时使用独立读取身份下载 `.tar`，对照对应回执的 `sha256`（旧回执可能没有此字段）。检查包内成员，逐个取出 `.archive.gz.cms`，用 `openssl cms -decrypt -binary -inform DER -inkey backup-private.pem -in "$CMS_FILE" -out recovered.archive.gz` 完整解密并核验退出码。先确认 `RESTORE_URI` 指向隔离空实例，再用 `mongorestore --uri "$RESTORE_URI" --gzip --archive=recovered.archive.gz --stopOnError` 导入。核对文档和索引。加密私钥和恢复口令独立于生产机保管。

## 独立站离线迁移

YuanHub 停写并排空事务后，使用根目录 `migration.sh` 分阶段交接两库、附件和部署配置。首次独立时配置 `source.sharedIdentity`（源库启用认证时用专用只读身份），仅复制 `MaaBackend` 的 `maa_user`、`yuanhub_choices`、`yuanhub_choice_events`、`yuanhub_registration` 到空的 `target.identity`。MAA 作业站可继续写账号，全部账号以一次快照为准，后三表保持冻结。已有独立账号库时改用 `source.identity` 停写整库搬迁。

原站从未使用协议集合或需要在目标端重建空会话表时，先核对[旧版首次迁入与重新登录](../backend/deploy/offline-migration.md#旧版首次迁入与重新登录)的适用条件。核对归档、索引、集合选项和业务 UID 归属后才能选中目标。写前回退保留共享库原数据，封存后不可回退。两站此后各自维护账号，不再同步，切换时另行隔离旧会话并要求用户在新站重新登录。详见[隔离演练与写前回退](../backend/deploy/offline-migration.md)。此入口不运行线上发布或恢复流量。

## Orca 自动预览（Mac 执行、Windows 访问）

允许执行共享 YAML 命令时，根目录 `orca.yaml` 在新工作树的「开发预览」终端运行 `./dev.sh preview`。现有工作树可以在独立终端中手动启动预览。

预览会在缺少 node_modules 时安装本树前端依赖，通过 `dev.sh` 启动前后端。前端监听 `0.0.0.0`，后端和数据库仍只监听 loopback；Windows 可直接打开 `http://<本机 Tailscale IPv4>:<本树前端端口>/inventory`，API 由 Vite 同源代理至本树后端。启动器不执行 Tailscale 命令，也不修改 Serve/Funnel 配置。监听所有网卡也允许同一局域网访问该预览，使用共享开发数据时，预览中的保存和删除会影响这些数据。

启动过程分别报告「前端已就绪」和「前后端均已就绪」。首次后端启动需要下载依赖并编译；失败时保留前端，登录和保存不可用，查看同一终端错误。重复运行预览由本树文件锁阻止；已有非预览服务占用端口时提示复用，不接管或重启。关闭预览终端或 Ctrl+C 停止它创建的前后端服务，不停止共享 MongoDB/Redis，也不删除数据。每个运行中的工作树仍需要自己的 Vite 和 JVM 进程；用完后关闭对应预览终端释放资源。

预览的 Gradle 缓存保存在本树 `.gradle-user-home`；启动器使用 Kotlin in-process 编译，避免 Kotlin 2.2 daemon 参数文件破坏中文工作树路径。定向启动配置检查：`python3 scripts/testing/test_worktree_env.py`、`python3 scripts/testing/test_dev_preview.py`。这些检查使用临时 fixture，不对共享本机数据库进行语义测试。

## 日常开发与外部贡献

所有者完成根 `AGENTS.md` 要求的最小自检后，可以直接 commit/push main，不强制 PR。Agent 仍须分别获得 commit、push 的明确授权。其他贡献者通过分支/PR，由所有者人工审核。Worktree 是可选的开发隔离方式，不是强制 PR 流程。

main 推送由 `backend-push.yml` 直接触发后端单测，`ci.yml` 负责前端推送、PR 与手动检查。后端复用 `backend-ci.yml`，部分单文件规则改动按包运行单测，前端运行 `npm ci`、`npm run test:static` 和 `npm run build`，仅改前端测试目录时免构建。格式检查在手动后端诊断时执行。CI 不部署，详细选择规则见[测试说明](development/testing.md)。

可疑 PR 可手动诊断完整差异，例如 `gh workflow run pr-ci.yml --repo MrSnake0208/YuanHub --ref main -f commit=HEAD_SHA -f base=BASE_SHA`，或分别运行 frontend-ci/backend-ci 并传 `commit`。这里只产生诊断结果，不能替代集中发布准入。

## 发布传输方式

前端仓库变量 `YUANHUB_FRONTEND_TRANSFER_MODE` 默认 `pull`。仅在人工选择备用方式时设为 `push` 并重新 prepare，禁止自动降级。两条路径都走[前端固定 SSH 入口](../frontend/docs/deployment.md#前端固定-ssh-入口)。主分支推送、标签推送和 PR 均不部署，正式发布仍需授权和仓库总开关 `YUANHUB_MONOREPO_DEPLOY_ENABLED=true`。

**Kotlin 发布默认关闭。** 只有另行启用仓库变量 `YUANHUB_KOTLIN_DEPLOY_ENABLED=true` 才允许选择 Kotlin 后端并运行 `backend-release.yml`（含 prepare、release、config）。`YUANHUB_BACKEND_TRANSFER_MODE` 默认 `push`。下文的 JAR、蓝绿发布和回滚只适用于 Kotlin 实例，不能用于 Rust 站点。Rust 暂无日常发布入口，`backend-rs/` 不计入前端或 Kotlin 的发布变更。

- `pull` 仅用于公开仓库且允许公开分发的产物。目标主机需要 Python 3.11 和出站 HTTPS。前端经 SSH 发送候选标识、摘要和受限配置，接收工具由 root 预装。镜像不会收到 GitHub Token、私钥或签名链接。
- 前端在 prepare 阶段把 `frontend-dist.tar.gz` 作为独立 Actions 产物上传。后端等集中检查成功后才调度预装，复用对应批次的 JAR。服务器从镜像完整拉取、校验并安装到带独立标识的候选目录。此时不启动服务、不切流。
- 服务器使用 [下载器](../scripts/deploy/download_artifact.md)，优先 `gh-proxy.org`，出错时切换到 `gh-proxy.com`。默认每组件 4 路、每段最多 4 MiB。完整 ZIP 的大小和 SHA-256 来自 GitHub 官方 API。镜像不可用或摘要不符时停止，不自动换成推送。
- `--status` 和 `--publish` 检查冻结的传输模式和预装结果。正式激活时重新取得产物元数据并核验已准备的目录、后端 JAR 或前端文件。候选丢失、内容变化、批次变化或模式不一致时停止。切回 `push` 也需要重新 prepare，不能沿用旧候选。

## 准备发布：本地测试、GitHub 构建与候选目录

从干净、已 push 且与 origin/main 一致的 main 执行：

```bash
./release.sh --prepare
./release.sh --status
```

prepare 并行读取当前生产前端 deploy-meta.json、后端 /version 的实际版本与完整 SHA，比较各自已部署提交至当前 main 的差异，选择需要发布的组件。默认在各组件实际已部署版本上递增 patch；不修改 VERSION、不创建正式标签。前端公告归档会单独提交并推送。计划和候选保存于本树忽略的 `.dev/release/candidate.json`，包含完整 SHA、两端版本、线上基线、变更文件、request/run ID、本地测试结果及前端预构建 run。后续 main 的 Push 不改变这个候选。前端使用 `push` 时，GitHub runner 使用 Node 22 从冻结 SHA 构建并压缩 dist，经 SSH 发送到目标主机。目标服务器校验 SHA-256、内置版本和提交，再将解压目录原子移入 releases；传输中断可重试。prepare 保持 current 指向线上旧版本。`--status` 显示本地测试结果、release-check 与前端预构建状态及 Actions 链接，只有完整成功且证据有效才报告可继续发布。

历史重写后，prepare 和 release-check 仅在本库缺少线上报告的 SHA 时，使用 `scripts/release-baseline-map.json` 中的对应提交做 Git 比较；候选凭据和发布复查仍使用线上报告的真实 SHA。前后端都发布新版本且线上均报告新历史中的 SHA 后，可移除映射及对应换算逻辑。

关闭 Kotlin 发布时仍读取两端基线。Rust 的 `/version` 与现有读取器共用 `data.backend_version` 和 `data.git.commit_id`。本地与工作流使用对应实例的 `YUANHUB_RELEASE_METADATA_TOKEN`，缺少完整 SHA 时停止。自动选择会跳过 Kotlin，显式 `--prepare --backend` 和含 Kotlin 的旧候选也会被拒绝。以下带后端的准备命令仅供启用 Kotlin 的实例使用。

```bash
./release.sh --prepare --frontend 0.1.15
./release.sh --prepare --backend 0.1.42
./release.sh --prepare --frontend 0.1.15 --backend 0.1.42
./release.sh --prepare --stress
./release.sh --prepare --dry-run
```

显式选择一个组件不会顺带部署另一个，也不运行另一个组件的本地测试。`--frontend` / `--backend` 不带版本（或 `auto`）在 prepare 中从该组件线上版本递增。正式发版前需要人工判断接口兼容性；有相互依赖时选两端，先发布兼容后端。显式前端单发不能自动证明它与线上旧后端兼容。Git 历史缺失、生产元数据不可读、分支/远端不一致会停止，不猜测上次部署。离线旧式预览 `./release.sh --dry-run --frontend auto` 仍读取 VERSION 默认值；`--dry-run --frontend VERSION --backend VERSION` 只读本地 HEAD，不访问网络。`--prepare --dry-run` 会读取远端和生产元数据，但不跑测试、不触发 Actions。

选中后端组件时，仅 `--status` 会调用 `/version/clients` 打印最近 1 天和 7 天各前端版本的请求占比（读取失败只打印提示，不影响结果，不构成门禁）。删除或改名接口字段前，先看这份客户端版本分布，确认旧版本基本归零再收缩（先兼容、再收缩）。

prepare 并发运行本地检查、GitHub release-check 和前端预构建。仅改 CI、部署脚本、测试或已列出的开发工具时不自动选择组件。需要应用部署脚本变更时，可显式指定组件。前端本地只跑 `npm run test:static`，后端跑单测，并按生产基线到候选 SHA 的差异选择关键集成、迁移和 beta 测试。范围及 `--stress` 见[测试说明](development/testing.md)。GitHub 在发布基础设施变化时运行其回归，选中后端时只执行 `bootJar` 并校验、保存可执行 JAR。前端取得 check run ID 即可并行构建和上传。发布仍须等全部所需检查完成。

本地各命令结果、SHA、组件及起止时间写入 state，日志位于 `.dev/release/logs/<sha>/`；全部结束后复核 HEAD 未变且工作区干净，失败不记录为通过。candidate 必须成功；选中后端时 backend 必须成功，否则必须 skipped。最终 candidate artifact 标记 `checks=artifact-only`，绑定 SHA、run ID、attempt、两个版本、stress 和 API 配置，最多有效 7 天；测试通过由本地记录证明。重跑必须有同 attempt 的最终凭据及 JAR，不能继承旧批次结果。后端 artifact 自带完整 SHA 和构建版本；缺失/过期时停止。前端检查正式 build-info、资源与 SW；相同版本、SHA 和 API 地址的完整候选可复用。release 只激活已准备产物，候选丢失时需重新 prepare。

## 失败修复与正式发布

密探立绘处理脚本、配置和参考图随后端 JAR 打包。服务器需有 Python 3.11+、`venv`、`flock` 和首次下载能力。部署在 `state/portrait-runtime/` 按解释器、平台、ABI 和依赖文件复用虚拟环境。首次创建和复用均检查关键包能否导入。创建过程持锁，检查通过后更新索引，每个版本直接引用当时选定的环境。模型按 SHA-256 缓存并校验，复制到各版本独立目录。损坏时重新下载，校验失败则停止。回滚仍使用旧版本绑定的环境。清理缓存前必须确认保留版本和两个槽位均不再引用对应目录。

先按日志判断是真实缺陷、过时断言、环境还是基础设施问题；按最终业务行为修复，禁止删除有效测试或无理由 skip。修复必须另行 commit/push，再执行 prepare 得到新候选；不自动提交。prepare 每次创建新检查，publish 复用冻结候选的成功结果。旧 SHA 的绿色结果不能放行新 SHA。已经存在的标签只有指向同一 SHA 才可复用；如果修复改变 SHA，需要选择尚未使用的新版本。调度找不到 run 时先检查 Actions，避免盲目重复调度。

前端发版说明写在根 `CHANGELOG.md` 的 `[Unreleased]`：prepare 先检查 tag，再归档；确认归档提交到达 `origin/main` 后冻结候选。待发布区和目标版本区块都没有条目时，需要先补日志，或在 prepare 时用 `--no-changelog` 跳过归档与整条公告链路。格式、恢复步骤与所需 Secrets 见 [发布公告与更新日志](release-notes.md)。

前端切换并通过健康检查后，GitHub Actions [清除并核对 12 个网页入口](../frontend/docs/deployment.md#网页缓存与补清)，成功后才写 GitHub Release 并处理[公告](release-notes.md)。失败时可能已经切流，重跑 publish 会跳过同版本同 SHA。先核对线上版本、SW 和清除任务，再由所有者从 main 手动运行 `frontend-purge.yml`。补清不会生成 Release 或公告，须另行核对缺项。

用户要求发版后，Agent 运行 `./release.sh --prepare` 并等待本地测试、GitHub 构建、传输及所需预装全部完成；通过后汇报候选 SHA、组件版本和变更内容，只询问一次是否部署到生产，取得用户明确确认后执行：

```bash
./release.sh --publish --dry-run
./release.sh --publish --yes
```

publish 首先要求本地测试记录 SHA 匹配、覆盖所选组件且各命令全部通过，选中前端时还须预构建成功；缺失或不符必须重新 prepare。随后重新核对 main、冻结 SHA、成功 run/attempt、版本、产物、证据有效期、API 配置、线上基线与部署开关；交互输入 `publish` 才创建/推送不可变 `frontend/vX.Y.Z` / `backend/vX.Y.Z` 标签并手动 dispatch。`--yes` 代表调用者明确授予正式发布授权，不是 prepare 的默认选项。发布工作流还要求所有者、main、准确提交及 `deploy TAG@SHA` 确认值；Tag Push 自身不部署。

两端同发时等待后端蓝绿、readiness、公开 /version 健康检查完成，并核对实际后端版本/SHA 后，再激活前端；手动绕过 CLI 运行前端工作流也检查所选后端是否就绪。失败立即停止，显示具体 Actions 链接；不继续前端，不移动标签。相同版本/SHA 已在线则安全跳过；未完成的步骤可重试，线上基线变化则要求重新准备候选。部署前须取得明确授权。

同一次 `--publish` 只复用已校验的候选清单内容。每个组件发布前重新核对生产基线、远端运行状态、有效期、attempt 和产物标识。凭据或 JAR 被替换时停止。清单不跨进程复用。标签检查可以并行，写入和部署仍按后端、前端的顺序执行。

后端使用 `push` 时，Runner 从对应 release-check 下载 JAR 并校验内置版本和 SHA。两端均有 rsync 且当前槽位有可用 JAR 时，使用 `--copy-dest` 读取该版本的差异基准，在本次独立上传目录生成完整 JAR。未命中基准、工具不可用或 rsync 失败时改为 SCP 全量压缩包。两条路径限速 4 MiB/s。增量路径分别校验 JAR 和部署脚本的 SHA-256，全量路径校验压缩包摘要。校验失败立即停止，不切流。Actions 输出传输方式和耗时，rsync 的 `Literal data` 记录实际发送的文件内容量。

服务器不编译；后端 prepare phase 仅安装不切流，release 仍需完整门禁及授权。切流并记录 active slot 后，排空任务通过 Linux 的 nohup/setsid 脱离 SSH，以 flock 协调取消与停止，等待 DRAIN_SECONDS，日志和 PID 写入 state/drain.log、state/drain.pid；停止前再次核对 active slot。下一次 release 在启动新 slot 前取消待排空任务并同步停止旧 slot，prepare 不触碰排空或运行服务；DRAIN_SECONDS=0 仍同步停止，回滚路径不变。前端在 GitHub 通过 YUANHUB_VERSION 注入版本并构建，目标服务器接收或主动拉取压缩包，release 复用服务器上已准备的产物；current 原子切换、SW 摘要、历史 releases、旧 slot 失败恢复及 GitHub Release 都保留。前后端版本不绑定。VERSION 只是日常本地构建默认值，不要求版本 PR。

切换成功后自动清理历史发布目录，避免磁盘无限增长：GitHub 仓库变量 `YUANHUB_KEEP_RELEASES` 表示除正在使用的版本外按新旧保留的发布目录数，未设置或为空时前端默认 10、后端默认 5，`0` 表示不清理，非法值视为不清理并打印警告。前端清理只在 release 模式切换成功后执行，永远保留 current 指向的目录和本次切换前的上一版目录，其余按目录修改时间从新到旧保留 N 个，随后删除 `previous` 已指向不存在目录的旧 `.switch.*`（本次切换的标记保留，指向仍保留目录的可继续留存）；后端清理只在公开验证确认新槽位接管流量后执行，永远保留 blue、green 两个槽位 env 仍引用的版本目录（含正在排空的旧槽），并清理滞留超过 1 天的临时 stage 目录。两端清理失败都只打印警告，不影响发布结果。

首次发布不含 WASM 和三个 ONNX 模型的前端包时，在 prepare 完成后启用候选的四条 OCR 重定向。publish 会在切换前核对公网入口，操作及回退顺序见[前端部署说明](../frontend/docs/deployment.md#ocr-cdn-首次切换)。

## 后端实例功能配置

首次接入分享授权保护，包括旧版升级，需单独安排并授权停服。先封流排空，确认单服务和两槽均已停止，按[实例功能配置](../backend/deploy/instance-features.md)安装守卫并离线初始化，再部署兼容后端和前端。未受控且未设功能变量时取 full 预设。受控实例须显式配置要保留的工具和分享视图，并固定[文档包摘要](../backend/deploy/document-bundle.md)。原站已受守卫管理时交接分享代次，否则按视图核实原有开放历史。仅无依据或关停后重开的视图需重新授权。后续同版本切换可走 `phase=config`。代码和配置回退都必须保留关闭代次、档案修订和作废证据。功能开关只覆盖文档中已登记的业务。

换域后使用原账号重新登录，新站建立自己的会话。验收时核对原内测资格、云端档案、[旧分享入口](../backend/docs/account-sharing.md#上线与回退)及旧工具 API 反代。本机数据另核。保持原站点标识和选择历史，迁站不补写用户决定。构建变量 `YUANHUB_LEGACY_SHARE_ORIGIN` 只用于粘贴旧链接。域名解析、证书、跳转和代理均需独立配置并核验。

## 站点与备案配置

正式前端使用新站配置。变更 `YUANHUB_FRONTEND_API_BASE` 前核对宣传站发布凭据校验和测速构建，它们也读取该变量。不要将前端 SSH 密钥复用于宣传站或测速。新站后端地址仅用于读取基线和调用已授权接口，保持 Kotlin 发布关闭。

1. 国内正式站用[独立站点配置](../frontend/docs/standards/feature-flags.md#website-identity-and-filings)设定核准站名、产品名、网站 ICP 编号和域名。公安备案待批时完全省略 `police`。编号、查询地址和图标均取得后再纳入新候选。独立轻量站、宣传站和 YuanHub 是不同的发布目标，须分别核对实际对外页面。
2. 对照 `YUANHUB_FRONTEND_URL`、`YUANHUB_FRONTEND_API_BASE`、`YUANHUB_BACKEND_URL`、部署主机与目录。后端 `SHARE_PUBLIC_BASE_URL` 对应 API 公开地址，`SHARE_CORS_ALLOWED_ORIGIN_PATTERNS` 只列允许的网页来源。主域和 API 使用独立 HTTPS 入口，www 在网关保留路径跳到主域。确认 CSP 允许正式网页所需请求。地址配置不会写入 DNS 或更改网关。
3. 仅在切换获授权后更新对应目标的变量。不要让生产 Environment 覆盖同名仓库变量。已配置时，准备记录、集中检查、构建和部署使用同一份配置摘要。改域名、备案信息或 JSON 字节后重新准备，已有同版本候选不覆盖。回退时必须核对站点、API 与备案信息，不能把原站产物直接挂到新域名。
4. 人工验收桌面和手机的初始标题、切页标题、PWA 名称、今日一览、内测页和登录页底部。确认备案编号与查询页面一致，手机窄屏能换行。原账号在新域登录后直接返回目标页，原分享和工具按旧有有效权限继续。核查旧站不出现新站标识，旧版网页缓存不能把玩家带到错误的 API。

## 远端切换边界

变更前按[发布设置](release-settings/README.md)核对目标仓库、分支与标签规则、环境策略和工作流引用。先验证替代保护生效，再调整重叠规则。配置变更、标签创建、发布和回滚分别授权。核验失败时停止操作并保留原保护。

## 独立回滚

前端选择已有完整 release 目录，核对 deploy-meta.json、index.html、sw.js。按 `keep_open_tab_assets` 的规则从当前新版向回退目录补齐缺失的哈希资源链接，保留两版。经授权在实际 FRONTEND_ROOT 以临时 symlink + 原子替换切回 current，遵循原 Nginx 配置兼容要求。确认公开元数据和 SW 已回退，再按[网页缓存与补清](../frontend/docs/deployment.md#网页缓存与补清)执行。已清理的版本不能回滚，其旧标签页可能需要整页刷新。

后端使用保留的旧 JAR 与精确 SHA/metadata，启动非活动 slot，通过 readiness、公共 /version 和 HubBackend 链路后再切流；失败恢复旧 slot。自动发布需要对应集中检查 artifact（当前保留 7 天）；过期时先在 GitHub Runner 重建并验证，不能在生产服务器补编译。旧多仓版本继续从保留产物恢复，不重打旧标签、不回滚数据库。

生产回滚前须在隔离环境演练恢复路径，并核对目标版本能否读取现有数据。


### 认证和连接码版本的上线准备

本机 `./dev.sh` 首次运行会为开发库生成专用随机密钥，保存在 `${XDG_CONFIG_HOME:-~/.config}/yuanhub/openapi-local.key`（0600），同一用户的工作树共用。备份本机开发库时分开保管该文件。

1. 后端所有运行实例的 `shared/backend.env` 配置 `YUANHUB_OPENAPI_STORAGE_KEY`，取密码学随机的 32 字节并以标准 Base64 编码。与数据库分开保存并备份，同一部署的所有实例使用同一值。现有连接码的再次复制依赖此密钥，请勿直接覆盖轮换。生产 JWT 继续使用当前生效的强密钥。启动会拒绝缺失、仓库示例或少于 48 字符的 JWT 配置，也会拒绝验证码日志调试开关。若现网密钥不合格，新槽应保持离线；更换签名密钥会影响旧登录，须单独安排。
2. 另配一个仅用于读取发布元数据的随机凭据 `YUANHUB_RELEASE_METADATA_TOKEN`（建议 32 字节转十六进制）。后端 `shared/backend.env` 使用不带引号的 `名称=值` 单行，同时配置本地发布进程和两个 GitHub production Environment 的同名 secret。公开 `/version` 保留版本号；发布工具使用 HTTPS 请求头核对实际实例的完整提交。切流前先验证新槽能读取完整 SHA。
3. 先发布兼容后端再发布前端；在旧后端停止接流前不要开始转换历史凭据。新后端兼容历史明文记录，新建连接码只写摘要和 AES-GCM 密文。切回只懂明文的旧二进制会影响新建或已转换连接；需要回退时使用包含凭据兼容读取与会话吊销校验的版本。
4. 获得生产数据操作授权并备份后，在有受控数据库连接的环境注入同一 `YUANHUB_OPENAPI_STORAGE_KEY`。用 `mongosh HubBackend --file backend/scripts/migrations/20261121-openapi-credentials.js` 预览。使用自定义 Hub 库名时，同时指定目标数据库和同名环境变量 `YUANHUB_CREDENTIAL_DATABASE`。确认后附加环境变量 `YUANHUB_APPLY_CREDENTIAL_MIGRATION=yes` 执行，再次预览应显示 `legacy: 0`。迁移仅条件更新本行凭据字段；撤销的行不会重建，用户已配置的连接码继续使用原值。
5. 新版鉴权只读 Mongo。确认目标 Redis 实例和 DB、旧服务已全部退出且 `open-api-token:*` 专属于该应用后，单独授权清除旧的永久明文键。用下方脚本分批扫描，只输出游标，不输出凭据。先从游标 0 开始，再传回上一轮结果，直到返回 0。历史备份按现有保留策略管理。

```sh
redis-cli --raw EVAL "local r=redis.call('SCAN',ARGV[1],'MATCH','open-api-token:*','COUNT',200); for _,k in ipairs(r[2]) do redis.call('UNLINK',k) end; return r[1]" 0 0
```

示例 Mongo API 仅在 local 且非 prod 环境注册。生产默认关闭 Swagger UI 和 API Docs，本地与测试配置显式开启。认证入口按 Tomcat 确认的来源限流；默认信任回环代理。使用其他网关拓扑时配置受信代理并在最外层覆盖客户端传入的转发头。
