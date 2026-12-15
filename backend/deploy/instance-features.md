# 实例功能配置

功能配置在后端进程启动时读取一次。现有实例不设置实例类型和功能变量时，沿用 `full` 行为。下面三项已有后端执行点。普通工具、账号与数据始终使用原有规则。在线分享、跨用户可见性、数据同步、第三方连接、诊断上报和任务执行尚未接入这套配置。仅切换 `core` 无法完成整站迁移或关闭所有对外能力。

## 可用开关

| 环境变量 | 公开键 | 关闭后的行为 |
| --- | --- | --- |
| `YUANHUB_FEATURE_PUBLIC_MEDIA_UPLOAD` | `publicMediaUpload` | 拦截普通用户的通用公开上传。保留有更新日志写权限的编辑上传、反馈私有附件、帮助图片专用接口和已有资源读取 |
| `YUANHUB_FEATURE_SAMPLE_POSTS` | 无 | 关闭示例帖子的创建、详情、个人列表与全站列表 |
| `YUANHUB_FEATURE_EXTERNAL_ANALYSIS` | `externalAnalysis` | 停止签发反馈和 MaaYuan 诊断集成令牌，已有令牌不能调用对应读取或分析接口。本人仍可按原权限列出、撤销令牌 |

三个开关均为 `STRICT` 布尔值。未受控时，`YUANHUB_FEATURE_PRESET=full` 全开，`core` 全关。受控时在 `shared/backend.env` 写入 `YUANHUB_INSTANCE_PROFILE=controlled`，候选文件必须显式声明预设。即使选择 `full`，漏填的三项仍关闭。显式 `true` 或 `false` 优先。关闭不清理历史数据，也不替用户撤销凭据。启用后仍检查身份、归属与业务权限。

能力由 [Kotlin 注册表](../src/main/kotlin/com/lhs/share/config/feature/Feature.kt)、[JAR 清单](../src/main/resources/yuanhub/feature-settings.tsv)与[常驻校验脚本](./feature-guard.py)共同约束。新增能力要先覆盖执行点和权限边界，再同步这三处。当前脚本只接受表中的三个独立布尔项。未知环境变量、非法值和不兼容的清单会阻止上线。

## 首次安装

1. 先在现有实例保持无功能变量，发布支持清单和元数据的后端，再发布前端。旧单服务模式需要先过渡到蓝绿槽位。已经运行的服务不要直接切换实例类型。全新受控实例按下方离线初始化。
2. 核对 `shared/backend.env` 中的生产配置和 `YUANHUB_RELEASE_METADATA_TOKEN`。安装脚本以部署和运行账号分别预检。默认使用同一账号。分离账号时先核实两者都能读取已有文件，后续快照和 JAR 通过运行账号的专用组共享读取权限。脚本不修改 `backend.env` 本身的权限。不要将密钥放入功能文件、前端或工作流输入。
3. 用待安装版本的脚本执行只读预检。安装脚本也会在改动文件前执行该检查。所有 env 文件用 UTF-8，每行一个 `NAME=value`。允许空行和整行注释。禁止空值、重复键、引号、反斜杠、行内注释和等号两侧或值末尾的空白。取消变量时删除整行。核实旧值的实际含义后再调整格式。
4. 取得服务器变更授权后，按实际路径执行 [bootstrap-blue-green.sh](./bootstrap-blue-green.sh)。它会安装常驻脚本和 [systemd 模板](./yuanhub-backend@.service)，检查并重载 Nginx，配置部署所需的 sudo 规则。核实两个槽位均引用 `ExecStartPre` 和各自的功能快照后，才使用配置切换。

在部署目录可见的机器上，从仓库根执行只读预检。下列命令中的 `BACKEND_ROOT` 为目标实例的绝对路径。

```sh
python3 -I backend/deploy/feature-guard.py check-install "$BACKEND_ROOT"
```

systemd 依次读取 `shared/backend.env`、`slots/<slot>.env`、`slots/<slot>.features.env`。实例类型只放第一份，功能变量只由第三份注入。第二份由部署脚本维护，包含 JAR 路径、端口及版本。守卫核对 systemd 实际收到的变量、槽位快照、JAR 清单和生效记录，旧槽位带着过期快照无法重新启动。

### 全新受控实例

仅在未接流、无历史配置、旧服务和两个槽位都处于 `inactive` 的新环境使用。先准备已核验过的兼容 JAR 及槽位文件，将 `state/active-slot` 指向对应的 `blue` 或 `green`。设置受控实例类型并安装守卫。把[候选示例](./features.env.example)放到 `shared/features.env.next`，按下一节计算和确认指纹。若自定义了旧服务名，预检和初始化都要传入相同的 `LEGACY_SERVICE`。

```sh
python3 -I "$BACKEND_ROOT/shared/bin/feature-guard.py" initialize "$BACKEND_ROOT" "$APPROVED_FINGERPRINT"
```

初始化仅建立首份配置、历史记录和槽位快照。启动、验证与接流需单独安排。已有实例不得用初始化覆盖生效记录。

## 同版本切换

1. 在服务器准备 `shared/features.env.next`。只写预设和表内变量。不要修改 `shared/features.env`、历史文件、槽位快照或 `state/features-managed`。普通代码发布继续使用已生效的配置，忽略候选文件。
2. 审核完整候选文件，再执行下列命令。记录输出的完整 `sha256:…`。无功能变量时输出 `empty`，仅未受控实例可用。指纹按变量名排序，将每条记录编码为 `NAME=value\n` 后计算 SHA-256。修改候选后需要重新核对。

```sh
python3 -I "$BACKEND_ROOT/shared/bin/feature-guard.py" fingerprint "$BACKEND_ROOT/shared/features.env.next"
```

3. 得到本次切换授权后，所有者从 main 手动运行 [Backend release](../../.github/workflows/backend-release.yml)。填写 `phase=config`、仓库当前 `transfer_mode`、活动 `tag`、40 位 `commit`、该次发布的 `check_run` 和上述 `fingerprint`。确认文本为 `config <tag>@<commit> <fingerprint>`，标签含 `backend/v` 前缀。沿用生产部署开关和集中检查。检查须在 7 天内成功，证据、attempt、版本、提交和实际运行版本须匹配。
4. Runner 下载对应 CI JAR 核实版本、提交与 SHA-256。服务器直接核对活动 JAR 和现有元数据中的摘要。缺少有效产物或摘要不符时停止，先按[发布手册](../../docs/monorepo-operations.md)恢复可验证的发布基线。两种传输模式都只传脚本，不上传或替换 JAR，不清理历史版本，不打标签或创建 Release。
5. 部署冻结一份只读候选，仅允许持锁期间的目标槽位使用。先核对本地就绪状态、版本与完整配置，再切换 Nginx 并从公网核对。成功后提升冻结快照，更新生效指针并排空旧槽位。冻结后另写入的候选会保留到下一次。生效值相同但输入改变仍会切换，重复应用相同输入且线上核验一致时跳过。

## 核实与恢复

- 匿名 `GET /v1/public/config` 返回 `Cache-Control: no-store`。读取 `data.schema_version=1`、`data.revision` 和两个公开布尔键组成的 `data.features`。公开摘要只受公开值影响。请求被功能开关拦截时返回 HTTP 404 和 `error.code=feature_disabled`，只有公开能力附带 `error.feature`。
- 仅正确的 `X-Release-Metadata` 可在 `/version` 读取 `data.feature_config`。核对 `input_fingerprint`、`full_revision`、`public_revision`、`instance_profile` 及 `items` 的生效值和来源。无功能变量时响应指纹为空字符串。公开摘要应与匿名接口一致。
- 预检或启动失败时保留旧槽位。切流后的公网核验或提升失败时，脚本先确认旧槽位仍匹配生效记录，再尝试恢复。若日志出现 `CRITICAL`，先核对运行进程、Nginx 实际上游、`state/active-slot` 与生效快照，保留服务和历史，禁止盲目重启或删除标记。
- 主动恢复历史配置时，将已审核的 `history/<记录>/features.env` 作为新候选重新确认和切换。代码回退仍要求目标清单兼容当前全部限制。回退前先检查制品和证据，不能依赖老槽位的残留快照。
- [网页配置](../../frontend/docs/standards/feature-flags.md)只在内存中保留五分钟。手动验收时，在手机和桌面分别打开个人页的两种 AI 接入面板。功能可用时按原权限创建，关闭或配置失效时隐藏创建和复制、清除已展示的密钥，仍可查看并撤销自己的令牌。普通工具应可照常使用。
