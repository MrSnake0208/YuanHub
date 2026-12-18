# 独立站停写搬迁与写前回退

根目录 `migration.sh` 处理账号已独立之后的第二阶段。适用于已停写的两套独立 MongoDB 库、一个私有附件目录和两份已准备好的部署配置。脚本输出部署候选的路径，不会改线上服务、权限、DNS、Nginx 或 systemd。既有蓝绿发布脚本不会自动读取此路径。

## 前提

1. 完成账号独立，另行核准每个来源。不得用共享身份库代替独立身份。禁止在真实线上环境直接照抄演练步骤。停止入口、任务、外发、自动清理和其他写入，排空在途事务。单独核对 TTL、队列、Redis、登录态和工具任务。不能证明停写时保持维护。
2. 在一台受控机器上使用 Python 3.11+、PyMongo 4.9 至 4.x、MongoDB Database Tools。两个附件目录须可从这里访问，源只读，目标使用尚不存在的新目录。准备独立只读导出身份和仅能装载空目标库的身份，走受控加密连接。使用支持文件锁、原子替换和 fsync 的加密本地卷。批次文件含未加密的 gzip 数据、清单、配置和临时凭据，禁止入库或放进静态目录。按批准的保管期另行处置。
3. 每批使用独立的 0700 目录。目录名作为批次号。创建 0600 的 `plan.json`，下例中 URI 仅示意。每条 URI 必须带库名，使用凭据时明确指定 authSource。四个库名互不相同，目标库名以 `yuanhub_stage_` 开头。`yuanhub_test_` 仅供 TestMongo 夹具使用。脚本拒绝 MaaBackend 和系统库，无法仅凭名字识别其他共享库。确认未授予额外访问权限。
4. 两份 profile 均须是事先复核的普通文件，包含对应站点的配置或配置清单。核对部署产物、库名、附件根、独立密钥和功能开关。脚本固定文件摘要，不解析内容，也不复制源端密钥。把源码目录、批次目录、附件和配置分开。目标库仅供本批使用，装载期间禁止其他进程连接写入。

```json
{
  "source": {
    "identity": "mongodb://source.invalid/YuanIdentity",
    "business": "mongodb://source.invalid/HubBackend",
    "media": "/mnt/source/private",
    "profile": "/secure/source.env"
  },
  "target": {
    "identity": "mongodb://target.invalid/yuanhub_stage_identity_001",
    "business": "mongodb://target.invalid/yuanhub_stage_business_001",
    "media": "/mnt/target/private-001",
    "profile": "/secure/target.env"
  }
}
```

## 分步操作

每次只执行一行，查验结果再进入下一步。`B` 表示同一个批次的绝对路径，`MIGRATION_PYTHON` 可指定装有 PyMongo 的解释器。命令行确认仅记录操作意图，不能证明外部已停写。

| 命令 | 成功结果 |
| --- | --- |
| `./migration.sh status "$B"` | 查看上次落盘的阶段和候选侧，初始为 new source |
| `./migration.sh capture "$B" --confirm offline-independent` | 两库独立归档，记录 SHA-256 并前后核对源数据，附件须保持可读且冻结 |
| `./migration.sh restore "$B" --confirm offline-independent` | 先检查源、归档、空库和附件目标，再映射库名装载并复制附件，不覆盖旧库 |
| `./migration.sh verify "$B" --confirm offline-independent` | 按 _id 顺序比对原始 BSON、数量、索引、集合选项以及每个附件路径和 SHA-256 |
| `./migration.sh select "$B" --confirm offline-independent` | 复查双方并记录目标候选。用 `./migration.sh profile "$B"` 取配置路径供人工核对，此时不得启动写入或外发 |

只支持普通集合和有 _id 索引的文档。视图、系统集合和不兼容索引须单独处理。附件不跟随符号链接，目标使用私有权限，交接前核对运行身份的读取权限。全量核对需要多次读取两端数据，演练小样本耗时不能用于估算停机窗口。

### 选择一个终点

- **写前回退**。仅在持续证明目标没有运行写入、外发和未决事务时执行 `./migration.sh rollback "$B" --confirm no-writes`。核验源端，若已选中目标还会核验目标。成功后 profile 指回原配置，状态为 rolled-back。隔离目标并另行确认恢复源端权限和入口。脚本不会反向同步、删库或删除附件。
- **交给目标**。确认装载已结束、旧端完全隔离、撤销临时写权并保留复核所需只读权限。在给目标任何运行写权或外发能力**之前**执行 `./migration.sh seal "$B" --confirm before-first-write`。返回 sealed target 并复核后，另行授权目标运行。封存后脚本永久拒绝本批回退。出现首写、外发或状态不明时，只能在新权威侧修复，不允许重置批次绕过限制。

失败时先查看 status。修复可逆原因后从上次确认步骤续办。restore 只复用本批已开始且完全一致的库或附件。部分导入、数据差异或写入归属不明时保留现场，隔离残留并经确认后换新目标和新批次。不可手改 state.json。状态文件不是跨主机写锁，外部写入授权、网络切换、验收和开放入口仍需独立执行。

已选中目标后，若复核发现数据差异，状态会锁定为 blocked。即使后来内容恢复一致，也不可继续封存或回退。保持维护，人工查清写入归属。

## 本地演练

在仓库根目录设置 `MIGRATION_PYTHON` 为装有 PyMongo 的解释器绝对路径并导出，再进入 backend 执行：

```sh
./gradlew integrationTest --tests 'com.lhs.share.testinfra.MigrationRehearsalMongoTest' --console=plain
```

仅使用 TestMongo 随机库和 build 下的模拟附件、配置。覆盖写前回退、封存后写入和提前出现目标写入三条路径。此演练不启动真实应用，不测试生产流量、账号拆分、跨机容量和第三方服务。
