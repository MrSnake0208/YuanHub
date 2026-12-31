# 测试与轻量 CI

## 日常开发

- 日常改动按[最小充分验证](../../AGENTS.md#最小充分验证)在任务代码全部改完后运行 1 次快速检查，不新增测试。纯文案、文档改动只看 diff。
- 鉴权/账号隔离，以及数据迁移、删除、批量写入改动须在任务收尾时跑相关测试类，例如在 `backend/` 执行 `./gradlew criticalTest --tests '<相关类>' --console=plain`，不跑全量。
- 正常改动导致已有纯文本断言失败时，直接删除该断言，不修补以迎合；保留有效安全断言。
- DSH 仅在鉴权/账号隔离或数据结构/迁移的大改动时由用户按需启动，平时不用。
- 浏览器自动化默认关闭，须当前任务明确授权；真实页面、触控和视口由用户手动验收，不将源码检查当作运行时通过。

## CI

推送到 main 和提交 PR 时，前端与 Rust 后端分别按路径运行检查，各自取消同一 ref 的旧任务。自动 CI 不部署。

- `backend-rs-ci.yml` 对 Rust 工作区运行 Clippy 和单测。触发范围包括 `backend-rs/`、`backend/src/main/resources/`、规划器测试资源、库存导入示例和该工作流文件。三个 Rust job 仅检出当前提交的 `backend-rs/`、`backend/` 和打包所需的 `frontend/scripts/portraits/` 及其上层目录中的文件。新增跨目录依赖时同步更新 `rust_sources`。
- `ci.yml` 对前端使用 Node 22，执行 `npm ci`、`npm run test:static` 和 `npm run build`。仅改前端测试目录时省去 build。星石佩戴限制文件 `backend/src/main/resources/star/wear-restrictions.json` 同时触发前端和 Rust 检查。
- Kotlin 备用后端不随推送或 PR 自动检查。需要时手动运行 `backend-ci.yml`，或使用 `pr-ci.yml` 诊断指定差异。

### Kotlin 手动诊断与复测

- 手动诊断使用 JDK 21 和 Gradle Wrapper 8.13，校验 Gradle 分发包的固定 SHA-256。执行 `./gradlew ktlintCheck test assemble`，默认 test 排除 integration、architecture、api-schema、realistic 和 stress。
- 本地和 CI 共用 Gradle 配置。生产源码保留 kapt，测试源码不生成注解处理桩和 Javadoc 元数据。将来若测试代码依赖生成的映射器等产物，需恢复测试源集的 kapt。
- GitHub Actions 直接从 Maven Central 解析项目依赖，本地保留原镜像顺序。手动诊断只读 Gradle 缓存，不参与 Rust 发布。
- Gradle 比较运行时类路径时只忽略 `META-INF/build-info.properties` 的 `build.time`，JAR 仍写入真实时间。版本、Git 信息、类路径内容和单测读取的 `docs/inventory-import-example.json` 仍参与判断。`criticalTest` 被选中时始终实际执行。
- `test` 在 JVM 可见处理器数至少为 8 时默认用 3 个进程，其余默认串行。内存紧张或排查顺序问题时可传 `-PunitForks=1`，该参数只接受正整数。`test` 和 `criticalTest` 每进程最大堆为 1 GiB，使用 2 个 JIT 编译线程以减少并发争用。应用和压力测试不受影响。
- 在 `backend/` 执行 `./gradlew test --rerun --profile --console=plain` 可强制重跑单测，同时复用编译结果。去掉 `--rerun` 可测无改动重跑。对照 `build/reports/profile/` 中的任务耗时和执行状态，区分实际执行与缓存命中。

## 发布门禁

`./release.sh --prepare` 对比两端各自的生产基线和冻结 SHA。前端业务、公开开发者文档及公告选前端。Rust 业务、立绘处理输入和 `backend/src/main/resources/` 下的资源选后端，其中 `star/wear-restrictions.json` 同时选前端。`backend/` 其余路径不触发线上发布，Kotlin 仅保留手动诊断。部署脚本等工具改动可显式选组件，详见[选择逻辑](../../scripts/release.py)。

- 前端保留本地 `npm run test:static` 与 GitHub 预构建。
- Rust 后端由 `release-check.yml` 调用 `backend-rs-ci.yml`，执行 Clippy、工作区测试、标准 release 构建和日常包校验。发版人必须明确声明数据兼容性，服务器核验后预装。
- 集中检查先校验冻结提交和生产基线，再按发布基础设施差异决定是否运行发布工具回归。仅发前端时回归在 `candidate` 内执行。包含后端且需要回归时，`regressions` 与 Rust 并行检出同一提交。回归判定缺失或非法、必要回归失败、取消、跳过或缺少成功结果时，`gate` 不生成候选凭据。检查 run、attempt、版本、摘要和预装记录必须匹配。证据有效期 7 天，正式发布须另行授权。操作见[发布手册](../monorepo-operations.md)。
- 经授权可在独立 Docker 主机运行 `bash backend-rs/deploy/drill.sh --ssh`，使用真实 systemd、nginx、sshd 和 sudo 验证受限入口与排空失败。完整服务演练见[日常升级](../../backend-rs/deploy/upgrade.md)。

### Rust 发布构建计时

Rust 测试和标准发布构建保留第三方依赖缓存，另用固定版本、校验 SHA-256 的 sccache 缓存工作区库。两种构建各用独立缓存键，PR 只读，main 和手动运行的成功任务可写入各自分支的缓存。每次仍执行完整工作区测试，Clippy 不变。

只将编译器对象目录交给新增的 Actions 缓存，限制本地容量为 128 MiB。工具链和 Cargo.lock 相同时可恢复上次的对象集合，由 sccache 按各库源码、编译参数、依赖和嵌入资源判定是否复用。新源码和资源生成新快照。下载或校验失败时使用原编译器。最终二进制必须包含本次完整提交 SHA，发布归档仍按 run 和 attempt 独立校验。

手动运行 Backend Rust CI 和集中发布复用同一次标准构建的 `cargo build --timings`。无需为诊断执行预装。构建后从 Actions 摘要查看 CPU 型号、可用逻辑核数、wall（实际经过时间）、user 和 sys（累计 CPU 秒）。并行编译的 CPU 秒可能大于 wall。另计 runner 排队、缓存恢复、打包和上传，不能把各并行单元耗时相加当成墙钟时间。

诊断产物 `rust-timings-<SHA>-<run_id>-<attempt>` 保留 3 天。按同一批次下载，例如：

```sh
gh run download "$RUN_ID" --repo "$REPO" --name "rust-timings-$SHA-$RUN_ID-$ATTEMPT" --dir ".dev/rust-timings/$RUN_ID-$ATTEMPT"
```

- `summary.txt` 的 fresh 表示 Cargo 直接复用，rebuilt 表示 Cargo 请求编译，后者可能由 sccache 命中。用 Cache hits 和 Cache misses 核对实际复用，不能仅凭 Actions 恢复快照判断。编译器服务的 CPU 时间可能未计入 Bash 的 user 和 sys。比较时固定源码、工具链、目标、特性和缓存恢复范围，再按 CPU 和核数分组；用 `cargo-timing.html` 查看各单元的时间线和可见的 codegen 区间。
- 直接手动运行时，`linker-samples.txt` 首行为采样起点，之后约每 250 毫秒记录匹配服务二进制输出路径的链接器时间戳（Unix 秒）和进程号。按同一进程首末样本估算可见区间。短进程、响应文件或未识别的链接器可能漏采，空白或单点样本无法定量。集中发布不采样进程。
- 稳定版 Cargo 可能不显示二进制代码生成起点，无法精确拆分代码生成和链接。从最后一行 Compiling 到完成的间隔还可能包含其他并行工作。构建失败时记录可能不全，取消时可能没有报告。诊断上传失败不改变构建结论，诊断文件不参与打包、验签或重试授权。

## criticalTest 覆盖

criticalTest 由 `backend/build.gradle.kts` 中的 `criticalTestClasses` 清单决定，新增关键类时加入该清单；默认 4 个进程，可传 `-PcriticalForks=N` 调整。以下各类保留 `@Tag("integration")`，在分配 fork 前按类文件过滤，默认 test 不运行它们，tasks.check 及其它套件不变。RecruitmentMongoTest 保持默认串行，每类共用 TestMongo 随机库和 client，集合及索引仅创建一次；每个用例开始前清空所有集合文档，服务与 mock 仍按用例新建。

| 测试类 | 保留理由 |
| --- | --- |
| CatalogGameLinkMongoTest | 密探版本联动、草稿去重与跨目录事务回滚。 |
| AccountIndexMongoTest | 账号唯一索引与隔离约束。 |
| LoginSessionMongoTest | 登录会话的持久化与隔离。 |
| CalendarPrivateItemMongoTest | 私有日历事项的账号隔离与写入安全。 |
| OperatorShareMongoTest | 分享写入不得复活已删除账号或覆盖生命周期隔离。 |
| OperatorTrainingRunMongoTest | [自动刷历练](../../backend/docs/operator-training-run.md)的管理员预览、撤权、账号隔离和批次幂等。 |
| StarInventorySyncMongoTest | 星石与库存同步的事务和账号隔离。 |
| RecruitmentMongoTest | 招募持久化、事务与账号隔离。 |
| ActivityCalendarSubscriptionMongoTest | 日历订阅的账号隔离与并发写入安全。 |
| RedeemCodeServiceTest | 兑换码的账号隔离、可用性、级联清理与重复标记幂等。 |
| InventoryRestoreMongoTest | 库存恢复的数据一致性与账号隔离。 |
| DrawResourceMongoTest | 抽卡使用与兑换的补录时间边界、幂等和双资源原子写入。 |
| OperatorResetMongoTest | 密探重置的批量数据安全。 |

两个一次性修复脚本测试已移出 criticalTest，仅保留 integration 标签；只在再次执行对应迁移脚本时，从 `backend/` 手动运行 `./gradlew integrationTest --tests 'com.lhs.share.hub.service.recruitment.RecruitmentDuplicateRepairMongoTest'` 或 `./gradlew integrationTest --tests 'com.lhs.share.hub.service.recruitment.RecruitmentRemainderRepairMongoTest'`，需要 mongosh。

## 手动诊断入口

`integrationTest`、`apiSchemaTest`、`architectureTest`、`realisticTest`、`stressTest`、mutation（PIT）、前端 `test:repo`/`test:contract`/`test:behavior`/`test:all`、根 `./scripts/test.sh quick/smart/all/stress/plan/doctor` 均保留为手动诊断工具，不是日常或默认发布门禁。现有 check 任务依赖不变。全量回归由用户按需执行，不构成浏览器授权。

## Safety for database suites

- 本地开发与调试可在授权任务内使用共享 MaaBackend/HubBackend 和 Redis DB 0；破坏性操作仍须确认。自动测试不得将开发数据当作夹具或清理对象。
- 数据库套件使用合成、确定性、可丢弃数据，连接现有本机 MongoDB 副本集（127.0.0.1:27017）和 Redis（127.0.0.1:6379），无需 Docker/Testcontainers；缺少基础设施应失败，不得 skip。
- TestMongo 仅允许访问本 JVM 随机分配并注册的测试库；自动测试不得访问 MaaBackend/HubBackend、生产库或外部传入的数据库 URI。
- TestRedis 使用 DB 15 与每 JVM 专属键序列化器，隔离普通键、Lua KEYS 和通配符清理；Spring StringRedisTemplate 使用同一序列化器，直接创建模板须用 `TestRedis.template(factory)`。不得绕过夹具或 flush Redis。
- JVM 退出只清理自己注册的数据库与命名空间键；强制终止可能留下可丢弃数据，不得批量清理其他会话。普通单元测试仍使用不可连接的占位地址，不能改为开发数据库连接。
- 兑换码唯一索引由非 `test` 应用在启动时创建；兑换码 Mongo 测试在分配到的隔离库中显式创建同一组索引。
