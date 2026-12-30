# 测试与轻量 CI

## 日常开发

- 日常改动按[最小充分验证](../../AGENTS.md#最小充分验证)在任务代码全部改完后运行 1 次快速检查，不新增测试。纯文案、文档改动只看 diff。
- 鉴权/账号隔离，以及数据迁移、删除、批量写入改动须在任务收尾时跑相关测试类，例如在 `backend/` 执行 `./gradlew criticalTest --tests '<相关类>' --console=plain`，不跑全量。
- 正常改动导致已有纯文本断言失败时，直接删除该断言，不修补以迎合；保留有效安全断言。
- DSH 仅在鉴权/账号隔离或数据结构/迁移的大改动时由用户按需启动，平时不用。
- 浏览器自动化默认关闭，须当前任务明确授权；真实页面、触控和视口由用户手动验收，不将源码检查当作运行时通过。

## CI

后端 Gradle Wrapper 从 Gradle 官方源下载 8.13，并固定官方 SHA-256；分发包不匹配时应停止构建。

main 推送时，`.github/workflows/backend-push.yml` 按路径直接启动后端单测，`ci.yml` 独立处理前端。PR 和手动检查由 `ci.yml` 统一选择组件。两个工作流分别按 ref 取消旧任务。修改 `ci.yml` 或手动触发 `ci.yml` 时两端都跑，修改 `backend-ci.yml` 或 `backend-push.yml` 触发后端。两端目录顶层的 `README.md` 和 `AGENTS.md` 不单独触发构建。

- 后端（JDK 21）在 `backend/` 执行 `./gradlew test --console=plain`，失败时上传单测报告。格式检查留在手动诊断入口。默认 test 排除 integration、architecture、api-schema、realistic、stress，使用不可连接的数据库占位地址；CI 不启动 Mongo/Redis。
- 前端（Node 22）：在 `frontend/` 执行 `npm ci`、`npm run test:static`、`npm run build`。 仅改 `frontend/test/`、`frontend/behavior/` 或 `frontend/test-support/` 时省去 build。
- CI 失败再修；轻量 CI 不部署、不上传构建产物、不使用 secrets。旧组件、全量回归及差异诊断工作流保留手动入口。

### 后端耗时与复测

- 本地和 CI 共用 Gradle 配置。生产源码保留 kapt，测试源码不生成注解处理桩和 Javadoc 元数据。将来若测试代码依赖生成的映射器等产物，需恢复测试源集的 kapt。
- Kotlin 自动 CI 和手动诊断共用 `backend-ci.yml`。GitHub Actions 直接从 Maven Central 解析后端项目依赖，本地保留原镜像顺序。使用 `setup-gradle@v6` 的 [Enhanced Caching](https://github.com/gradle/actions/blob/v6/docs/setup-gradle.md)，按提交保存 Gradle 构建状态并对依赖分开去重。该提供方使用[单独许可](https://github.com/gradle/actions/blob/v6/DISTRIBUTION.md)，公开仓库免费。
- 仅 main 上构建当前工作流提交的单测任务可写缓存。PR 和手动后端诊断只读。没有精确匹配时尝试恢复近期缓存，Gradle 根据任务输入决定是否复用。切换缓存方案后首次运行可能冷启动，并行任务无法读取尚未保存的缓存。Kotlin 独立构建不参与 Rust 发布。
- main 单测成功后另存 Kotlin 编译输出与 Gradle 任务历史。缓存按平台、JDK 和构建配置隔离，不包含测试结果。PR 不恢复这份工作区。冷启动、切换配置和长时间未构建时耗时会增加。
- 仅 main 推送可缩小测试范围。对比最近恢复的成功提交与当前提交，后端、头像处理脚本和工作流范围内只修改了 [清单](../../backend/scripts/ci-unit-scope.py) 中一个已有的 Kotlin 规则文件时，执行对应服务包的 `test --tests`，保留生产源码注解处理和编译。找不到基线（浅克隆取最近 12 层）、增删或重命名、跨文件、鉴权、共享代码、PR 和手动检查均运行完整单测。
- Gradle 比较运行时类路径时只忽略 `META-INF/build-info.properties` 的 `build.time`，JAR 仍写入真实时间。版本、Git 信息、类路径内容和单测读取的 `docs/inventory-import-example.json` 仍参与判断。`criticalTest` 被选中时始终实际执行。
- `test` 在 JVM 可见处理器数至少为 8 时默认用 3 个进程，其余默认串行。内存紧张或排查顺序问题时可传 `-PunitForks=1`，该参数只接受正整数。`test` 和 `criticalTest` 每进程最大堆为 1 GiB，使用 2 个 JIT 编译线程以减少并发争用。应用和压力测试不受影响。
- 在 `backend/` 执行 `./gradlew test --rerun --profile --console=plain` 可强制重跑单测，同时复用编译结果。去掉 `--rerun` 可测无改动重跑。对照 `build/reports/profile/` 中的任务耗时和执行状态，区分实际执行与缓存命中。

## 发布门禁

`./release.sh --prepare` 对比两端各自的生产基线和冻结 SHA。前端业务、公开开发者文档及公告选前端。Rust 业务、立绘处理输入和 `backend/src/main/resources/` 下的资源选后端，其中 `star/wear-restrictions.json` 同时选前端。`backend/` 其余路径不触发线上发布，Kotlin 独立 CI 和手动诊断保留。部署脚本等工具改动可显式选组件，详见[选择逻辑](../../scripts/release.py)。

- 前端保留本地 `npm run test:static` 与 GitHub 预构建。
- Rust 后端由 `release-check.yml` 调用 `backend-rs-ci.yml`，执行 Clippy、工作区测试、标准 release 构建和日常包校验。发版人必须明确声明数据兼容性，服务器核验后预装。
- 发布基础设施变化时，集中检查另跑发布工具回归。检查 run、attempt、版本、摘要和预装记录必须匹配。证据有效期 7 天，正式发布须另行授权。操作见[发布手册](../monorepo-operations.md)。
- 经授权可在独立 Docker 主机运行 `bash backend-rs/deploy/drill.sh --ssh`，使用真实 systemd、nginx、sshd 和 sudo 验证受限入口与排空失败。完整服务演练见[日常升级](../../backend-rs/deploy/upgrade.md)。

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
