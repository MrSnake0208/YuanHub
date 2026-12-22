# Rust 后端日常升级

默认使用重叠蓝绿。旧槽继续服务，候选槽按独立快照启动，通过就绪和本机版本检查后切换 nginx。公网版本、配置和分享状态核对成功后，才提升配置、更新选中槽并排空旧槽。原有 SSE 连接随旧进程排空而关闭，客户端重连到新槽。

发版期间不要上传密探图片，批量导入预览如跨过切换需重新预览。

## 一次性安装

需要 Linux、systemd、cgroup v2、Python 3.11 和 nginx。由管理员从受信、仅管理员可写的工具目录执行。设置部署根、部署账号、运行账号和受信的 HTTPS API 根地址。确保 nginx 加载标准 conf.d 目录，上游包含部署根的 `nginx/active.conf`，回环端口 18089 空闲。

```sh
export BACKEND_ROOT DEPLOY_USER RUN_USER BACKEND_URL
python3 -I backend-rs/deploy/install-upgrade.py install
UPGRADE=/usr/local/lib/yuanhub-upgrade/upgrade.py
"$UPGRADE" probe
```

安装程序检查搬迁后的双槽、旧规则和版本，备份现场，更新守卫及启动条件。两个 Rust 槽都启用，开机只启动已选中槽。切换期间额外许可绑定升级进程、清单摘要和配置指纹。Kotlin 仍须单独选中，功能配置变化后其冻结记录会拒绝启动。

旧槽规则可以仅含清单检查，也可以重置启动条件后检查选中状态文件。持久 blue 规则中的后一种形式须同时声明两项相同的 `After`、`Wants` 服务依赖，以及部署根和另一规范绝对目录的 `RequiresMountsFor`。安装器将这些依赖迁入两个 Rust 槽共用的 `40-dependencies.conf`，重载后逐槽核对。没有依赖时不生成此文件。遇到未知指令或依赖不完整时停止安装。

仅在仍为原始双槽和快照时，可用同一份工具执行 `python3 -I backend-rs/deploy/install-upgrade.py restore` 还原规则、守卫及自启状态。安装和还原都不重启后端。

### 受限 SSH 入口

管理员使用同一受信提交、独立 Ed25519 发布公钥和已启用的 OpenSSH、sudo。确认主机允许受限账号使用公钥登录，主机公钥通过独立渠道核对。保持公钥、工具和 sudoers 文件由 root 管理。

```sh
python3 -I scripts/deploy/install_backend.py install --public-key "$DEPLOY_PUBLIC_KEY"
```

安装器新建固定专用账号，拒绝复用已有账号或目录。唯一 SSH 命令为 `backend-deploy`，禁用终端和转发。每次只接收一行 JSON，操作限于 `probe`、`prepare`、`config`、`activate`、`rollback`、`status`。仅推送预装时追加归档。拉取在普通账号下进行，下载地址由预装工具生成。sudo 只允许固定的 `upgrade.py _request`，提权后重新校验输入。数据恢复确认仅可由现场管理员执行。

停用发布并等待任务结束后，使用同一提交和原公钥执行 `python3 -I scripts/deploy/install_backend.py restore --public-key "$DEPLOY_PUBLIC_KEY"`，撤销账号、密钥和 sudo 规则。入口安装和还原均不重启服务。如需还原升级程序，先撤下 SSH 入口。

## 发布

默认从[发版命令](../../docs/monorepo-operations.md#发布传输方式)准备并审批。两种传输都经过预装和摘要核验。远程配置预览接受布尔覆盖项，保留未提供的现有设置。单独应用配置须为当前已打标签的 Rust 版本。首次从旧版迁入时，可预览后随新版一起启用。

### 管理员本地命令

1. 确认数据恢复点和新旧版本可并发读写，暂停其他部署与配置操作。使用独立批准的批次信息及两份摘要准备[日常包](build-manifest.md#日常升级包)。同批次可重复准备。
2. 改配置时提交完整功能环境文件，检查输入、实际生效值的差异和指纹。保留分享三个设置的原始写法。预览会替换上一次待批准的配置。
3. 只发版本时去掉指纹，只改配置时去掉版本、清单摘要和数据兼容参数。仅当清单声明 `dataCompatible=false` 时，先确认恢复方案再加 `--confirm-incompatible`。此时离线停旧再起新，期间 API 返回 503 和 `Retry-After: 3`。

```sh
"$UPGRADE" prepare --version "$VERSION" --manifest "$MANIFEST_SHA256" \
  --commit "$COMMIT" --product "$PRODUCT" --run "$RUN_ID" --attempt "$ATTEMPT" \
  --archive "$ARCHIVE_SHA256" --data-compatible "$DATA_COMPATIBLE" < "$ARCHIVE"
"$UPGRADE" config < "$CANDIDATE_ENV"
"$UPGRADE" activate --version "$VERSION" --manifest "$MANIFEST_SHA256" --data-compatible "$DATA_COMPATIBLE" --fingerprint "$APPROVED_FINGERPRINT"
"$UPGRADE" status
journalctl -u yuanhub-upgrade.service -n 60
```

激活和回退由独立的 systemd 服务执行。断线后先查 `worker` 和 `transaction.step`，不要重复启动。就绪等待上限 120 秒。成功后保留当前和上一槽，另保留最近三个已识别的历史包。未登记目录、搬迁备用包及分享历史不参与清理。

## 失败恢复

- `complete` 表示新版本通过验收。旧槽超时被强杀或非零退出时，保留新版并输出 `warning`。若另有 `residual`，先查旧槽日志与控制组，下一次变更会先尝试停止残留，无法确认停机时拒绝变更。离线模式仍要求旧进程正常排空。手动撤销本次发布用 `"$UPGRADE" rollback`。
- 重叠切换前失败只停候选槽。公网检查失败时，先把 nginx 切回旧槽，再停候选槽。`rolled-back` 表示旧版本和配置已恢复，激活仍返回失败。查看 `failedAt`、`lastOperation` 和日志定位原因。
- 如果升级进程被杀，先查 `status`。临时许可随进程退出失效，`stalePermit` 表示文件尚未清理。执行 `"$UPGRADE" rollback` 恢复旧槽，或由下一次准备、预览或激活先按 `state/rust-selected` 收尾。若 nginx 已改向但选择尚未写入，仍以旧槽为准。机器重启时先按选中槽修复配置指针和 nginx 上游，再启动服务。
- `rollback-failed` 时按 `rollbackFailedAt` 检查槽位日志、资源、配置与代理，修复后再回退。离线发布出现 `data-recovery-required` 时保持停写，恢复数据并核对旧版兼容性后执行 `"$UPGRADE" rollback --data-restored`。命令本身不恢复数据库。

本机可运行 `bash backend-rs/deploy/drill.sh --ssh` 演练 SSH 权限、传输、断线和排空失败。完整服务演练使用 `bash backend-rs/deploy/drill.sh`。需要 Docker、私有 cgroup 命名空间和脚本指定的缓存数据库镜像。脚本创建临时特权 systemd 容器、内部网络和合成数据，结束时回收。不要在共享或生产 Docker 主机运行。

仅复测部署工具时，可将 `DRILL_BINARY` 和 `DRILL_COMMIT` 分别设为受信的同架构 Linux 服务二进制路径及其构建提交。演练跳过 Rust 构建，仍核对服务报告的提交。
