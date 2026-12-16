# 实例功能配置

功能配置在后端进程启动时读取一次。现有实例不设置实例类型和功能变量时，沿用 `full` 行为。下面七项已有后端执行点。数据同步、第三方连接、诊断上报和任务执行尚未接入这套配置。仅切换 `core` 无法完成整站迁移或关闭所有对外能力。

## 可用开关

| 环境变量 | 公开键 | 关闭后的行为 |
| --- | --- | --- |
| `YUANHUB_FEATURE_ONLINE_SHARE` | `onlineShare` | `full` 允许本人确认的自定义内容，`structured` 只返回结构化内容，`disabled` 关闭全部公开分享读取。仍可缩小范围和撤销 |
| `YUANHUB_FEATURE_SHARE_OPERATOR_BOX` | `shareOperatorBox` | 关闭密探 BOX 分享视图 |
| `YUANHUB_FEATURE_SHARE_STAR_BAG` | `shareStarBag` | 关闭星石背包分享视图 |
| `YUANHUB_FEATURE_CROSS_USER_VISIBILITY` | `crossUserVisibility` | 禁止普通用户搜索、公开查资料、发布反馈及更新公开状态，强制关闭示例帖子。保留本人及获权处理和取消公开，不批量改写历史记录。主动分享独立判定 |
| `YUANHUB_FEATURE_PUBLIC_MEDIA_UPLOAD` | `publicMediaUpload` | 拦截普通用户的通用公开上传。保留有更新日志写权限的编辑上传、反馈私有附件、帮助图片专用接口和已有资源读取 |
| `YUANHUB_FEATURE_SAMPLE_POSTS` | 无 | 关闭示例帖子的创建、详情、个人列表与全站列表 |
| `YUANHUB_FEATURE_EXTERNAL_ANALYSIS` | `externalAnalysis` | 停止签发反馈和 MaaYuan 诊断集成令牌，已有令牌不能调用对应读取或分析接口。本人仍可按原权限列出、撤销令牌 |

七项均为 `STRICT`，除 `onlineShare` 用表中的小写枚举，其余仅接受 `true` 或 `false`。未受控时，`YUANHUB_FEATURE_PRESET=full` 全开，`core` 全关。受控时在 `shared/backend.env` 写入 `YUANHUB_INSTANCE_PROFILE=controlled`，候选文件必须显式声明预设。即使选择 `full`，漏填的项仍关闭，来源为 `controlled-default`。显式值优先于预设。上级关闭时，依赖项被强制关闭，除受控缺省外来源记为 `dependency`。关闭不清理历史数据，也不替用户撤销凭据。启用后仍检查身份、归属与业务权限。

能力由 [Kotlin 注册表](../src/main/kotlin/com/lhs/share/config/feature/Feature.kt)、[JAR 清单](../src/main/resources/yuanhub/feature-settings.tsv)与[常驻校验脚本](./feature-guard.py)共同约束。新增能力要先覆盖执行点和权限边界，再同步这三处。清单必须完整声明七项、依赖顺序及末行 I1–I9 保护。未知环境变量、非法值和不兼容的清单会阻止上线。

## 仅开结构化分享的受控实例

新实例可在 `shared/backend.env` 设置 `YUANHUB_INSTANCE_PROFILE=controlled`。下列 `shared/features.env.next` 示例允许两个视图独立授权，隐藏自定义标签，关闭普通跨用户资料、公开上传、示例帖子和外部分析。全关示例仍见 [features.env.example](./features.env.example)。准备示例文件本身不会切换运行中的服务。

```dotenv
YUANHUB_FEATURE_PRESET=core
YUANHUB_FEATURE_ONLINE_SHARE=structured
YUANHUB_FEATURE_SHARE_OPERATOR_BOX=true
YUANHUB_FEATURE_SHARE_STAR_BAG=true
YUANHUB_FEATURE_CROSS_USER_VISIBILITY=false
YUANHUB_FEATURE_PUBLIC_MEDIA_UPLOAD=false
YUANHUB_FEATURE_SAMPLE_POSTS=false
YUANHUB_FEATURE_EXTERNAL_ANALYSIS=false
```

两视图共用一个码。收紧为结构化展示并保持视图开启时，已获准的结构化数据仍可查看。完全关闭某个视图后，再开需本人确认该视图。参见[授权与回退契约](../docs/account-sharing.md)。

## 首次安装

1. 新装与首次从旧版升级都需要离线初始化。先取得停服授权，在入口封流并排空所有请求，停用旧单服务和两个槽位，确保三者均为 `inactive`，避免未参与锁的旧应用继续访问。旧单服务不能接管新配置。已有实例保持原实例类型。
2. 核对 `shared/backend.env` 中的生产配置和 `YUANHUB_RELEASE_METADATA_TOKEN`。安装脚本以部署和运行账号分别预检。默认使用同一账号。分离账号时先核实两者都能读取已有文件，后续快照和 JAR 通过运行账号的专用组共享读取权限。脚本不修改 `backend.env` 本身的权限。不要将密钥放入功能文件、前端或工作流输入。
3. 用待安装版本的脚本执行只读预检。安装脚本也会在改动文件前执行该检查。所有 env 文件用 UTF-8，每行一个 `NAME=value`。允许空行和整行注释。禁止空值、重复键、引号、反斜杠、行内注释和等号两侧或值末尾的空白。取消变量时删除整行。核实旧值的实际含义后再调整格式。
4. 取得服务器变更授权后，按实际路径执行 [bootstrap-blue-green.sh](./bootstrap-blue-green.sh)。它会安装常驻脚本和 [systemd 模板](./yuanhub-backend@.service)，检查并重载 Nginx，配置部署所需的 sudo 规则。核实两个槽位均引用 `ExecStartPre` 和各自的功能快照后，才使用配置切换。

在部署目录可见的机器上，从仓库根执行只读预检。下列命令中的 `BACKEND_ROOT` 为目标实例的绝对路径。

```sh
python3 -I backend/deploy/feature-guard.py check-install "$BACKEND_ROOT"
```

systemd 依次读取 `shared/backend.env`、`slots/<slot>.env`、`slots/<slot>.features.env`。实例类型只放第一份，功能变量只由第三份注入。第二份由部署脚本维护，包含 JAR 路径、端口及版本。守卫核对 systemd 实际收到的变量、槽位快照、JAR 清单和生效记录，旧槽位带着过期快照无法重新启动。

### 离线初始化或从旧版三项清单升级

1. 预置核验过制品摘要的新 JAR 和对应蓝绿槽位 env，保持槽位端口、Nginx 上游和 `state/active-slot` 一致。旧单服务转蓝绿时使用 `blue` 和 8080。若自定义旧服务名，预检和初始化都要传相同的 `LEGACY_SERVICE`。
2. 已由旧守卫管理的实例，将原生效配置复制为 `shared/features.env.next`，升级只接受原输入，先按原三项清单核验历史。未管理且希望保持默认的实例使用空候选。全新受控实例先设置实例类型，候选可参考[示例](./features.env.example)。按下一节审核候选并计算指纹。
3. 用部署账号执行下方命令。守卫检查离线状态并建立独立保护记录和快照，不启动应用。已有保护记录的实例禁止重新初始化。

```sh
python3 -I "$BACKEND_ROOT/shared/bin/feature-guard.py" initialize "$BACKEND_ROOT" "$APPROVED_FINGERPRINT"
```

4. 初始内容代次固定为 1。缺少历史证据时，两视图均要求本人重新确认。仅在有独立、已审核、覆盖完整历史的证据证明两个视图从未关闭时，才在命令末尾附加该证据文件的路径。文件格式为 `{"never_closed":true,"fingerprint":"empty","reference":"已审核的历史记录编号"}`，指纹替换为实际批准值。守卫核验声明与指纹并归档，历史真实性由审核人确认。此时仅本次仍开启的视图可保留原结构化授权。两种路径均不自动恢复自定义文字。禁止使用密钥、玩家数据或分享码作为证据。
5. 在入口仍封闭的情况下启动新槽位，验证就绪、配置、代次及上游后再接流，随后发布前端。若初始化中断，保留现场并离线核对历史、指针与保护记录，禁止删文件重新初始化。

## 同版本切换

1. 在服务器准备 `shared/features.env.next`。只写预设和表内变量。不要修改 `shared/features.env`、历史文件、槽位快照或 `state/features-managed`。普通代码发布继续使用已生效的配置，忽略候选文件。
2. 审核完整候选文件，再执行下列命令。记录输出的完整 `sha256:…`。无功能变量时输出 `empty`，仅未受控实例可用。指纹按变量名排序，将每条记录编码为 `NAME=value\n` 后计算 SHA-256。修改候选后需要重新核对。

```sh
python3 -I "$BACKEND_ROOT/shared/bin/feature-guard.py" fingerprint "$BACKEND_ROOT/shared/features.env.next"
```

3. 得到本次切换授权后，所有者从 main 手动运行 [Backend release](../../.github/workflows/backend-release.yml)。填写 `phase=config`、仓库当前 `transfer_mode`、活动 `tag`、40 位 `commit`、该次发布的 `check_run` 和上述 `fingerprint`。确认文本为 `config <tag>@<commit> <fingerprint>`，标签含 `backend/v` 前缀。沿用生产部署开关和集中检查。检查须在 7 天内成功，证据、attempt、版本、提交和实际运行版本须匹配。
4. Runner 下载对应 CI JAR 核实版本、提交与 SHA-256。服务器直接核对活动 JAR 和现有元数据中的摘要。缺少有效产物或摘要不符时停止，先按[发布手册](../../docs/monorepo-operations.md)恢复可验证的发布基线。两种传输模式都只传脚本，不上传或替换 JAR，不清理历史版本，不打标签或创建 Release。
5. 部署冻结一份只读候选，仅允许持锁期间的目标槽位使用。先核对本地就绪状态、版本与完整配置，再切换 Nginx 并从公网核对。成功后提升冻结快照，更新生效指针并排空旧槽位。冻结后另写入的候选会保留到下一次。生效值相同但输入改变仍会切换，重复应用相同输入且线上核验一致时跳过。

## 分享切换与中断恢复

- 两槽必须在同一主机、同一后端工作目录，使用支持 POSIX 记录锁和原子替换的本地文件系统。共享目录 `shared/state/` 的 `share-content.lock` 由应用持共享锁、守卫以独占锁排空。锁文件不可替换。外部代理需关闭分享缓存，确保所有请求都经过参与保护的应用。应用锁只覆盖服务端处理及响应写出，外部代理已缓冲的响应须由入口另行排空。
- `share-content-epoch` 是 JSON，`share-content.sha256` 校验原始字节。仅授权的 `/version` 返回 `data.share_state`，含 `epoch`、`operator` 和 `star`（各视图最近关闭代次）、`operator_mode`、`star_mode` 和 `locked`。这些字段独立于功能指纹。禁止手改或随配置回退。
- 任一视图有效模式改变时，候选就绪后才封读和阻断扩大授权。守卫核对两槽已锁，等待读写排空，按 `full → structured → disabled` 判断收紧。一次切换最多递增一次代次，仅新关闭的视图更新关闭记录。放宽不递增，不恢复旧确认。切流、公网核验、提升和再次核验成功后才开放，旧槽模式不符时无法读取。
- 失败时保留 `share-transition.json`、锁及已推进代次。修复故障后用原版本、提交和指纹重跑 `config`，仅使用记录内的批准输入，忽略新的候选。恢复时可补齐同一步中断的代次与摘要写入；提升后中断会先核验当前服务和公网再开放。状态与历史冲突、上游和活动槽位不一致时，保持封流，先核对进程和已批准的记录再恢复，禁止用旧版或手工解锁绕过。

## 核实与恢复

- 匿名 `GET /v1/public/config` 返回 `Cache-Control: no-store`。读取 `data.schema_version=1`、`data.revision` 和六个公开键组成的 `data.features`。公开摘要只受公开值影响。请求被功能开关拦截时返回 HTTP 404 和 `error.code=feature_disabled`，只有公开能力附带 `error.feature`。
- 仅正确的 `X-Release-Metadata` 可在 `/version` 读取 `data.feature_config`。核对 `input_fingerprint`、`full_revision`、`public_revision`、`instance_profile` 及 `items` 的生效值和来源。无功能变量时响应指纹为空字符串。公开摘要应与匿名接口一致。
- 预检或启动失败时保留旧槽位。切流后的公网核验或提升失败时，脚本先确认旧槽位仍匹配生效记录，再尝试恢复。若日志出现 `CRITICAL`，先核对运行进程、Nginx 实际上游、`state/active-slot` 与生效快照，保留服务和历史，禁止盲目重启或删除标记。
- 主动恢复历史配置时，将已审核的 `history/<记录>/features.env` 作为新候选重新确认和切换。代码回退仍要求目标清单兼容当前全部限制。回退前先检查制品和证据，不能依赖老槽位的残留快照。
- [网页配置](../../frontend/docs/standards/feature-flags.md)只在内存中保留五分钟。手动验收时，在手机和桌面分别打开个人页的两种 AI 接入面板。功能可用时按原权限创建，关闭或配置失效时隐藏创建和复制、清除已展示的密钥，仍可查看并撤销自己的令牌。普通工具应可照常使用。
