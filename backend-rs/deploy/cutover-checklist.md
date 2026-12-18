# Rust 离线蓝绿切换清单

**当前禁止上线。** 2026-12-18 用户已确认 D71–D84。61 个本地提交暂不推送。目录先按 main 已提交的 Kotlin 比对，目录图片改动待用户提交后追平。已授权准备脚本、本机 nginx 代理测试和本机测试库切换回退演练，第 48 轮已做本机代理比对，切换回退演练待办。实际部署、代理变更及 COS 操作另行授权。

## 安装与预检

1. 适用于已有受管 Kotlin 蓝绿实例。冻结其他发布、配置任务和自动拉起入口，核对两个槽及旧服务名、旧排空任务、持久卷、磁盘和内存预算。确认 systemd 可提供本次退出状态、可读 cgroup v2、nginx 已包含部署根下的 `nginx/active.conf`。保留旧守卫、原单元、包、功能历史及锁文件，不在本轮接入现有发布链。
2. 在已批准的主机上，管理员设定绝对路径 `BACKEND_ROOT`、独立的非特权 `DEPLOY_USER`、`RUN_USER` 和运行主组 `RUN_GROUP` 后执行 [bootstrap-blue-green.sh](bootstrap-blue-green.sh)。安装[模板](yuanhub-backend@.service)为 `yuanhub-rust@.service`，守卫为 `shared/bin/rust-feature-guard.py`。脚本不授予 sudo 权限。部署账号需预先获准无交互启停两套指定槽位、检查 nginx 配置及重载 nginx。运行账号只能读取批准快照、槽位和交付物，允许写入原日志及业务卷。共享 state、history 等目录须继承运行组。
3. 部署账号按[构建清单](build-manifest.md)导出本批变量，设置 `BACKEND_ROOT` 与受信 HTTPS 代理入口 `BACKEND_URL`。执行 `./blue-green-deploy.sh prepare`，校验清单、二进制、TSV、资源、模型与离线环境，不操作服务。仅在切换当天进入下一节。

## 切换前核对代理和私有配置

1. 只在本机使用 [nginx 比对配置](../parity/proxy.conf)。参考两个快速代理的 HTTP/1.1、转发头、关闭响应缓冲与缓存、写入先收全请求且不重试。快速读取的短超时不适用于长连接。核实两路事件路径绕开短超时、禁用压缩与缓冲，读超时覆盖 15 秒心跳和 TERM 排空（本机取 75 秒）。重连后重新读取账号与通知。
2. 核实入口的 `client_max_body_size` 与允许的最大业务正文。本机以 50 MiB multipart 封套为界，另有 12 MiB 单文件和 10 MiB 媒体限制。若需要保留后端 JSON 错误，应让代理允许更大封套，或单独配置代理 413 响应，同时核对其他大请求路径和客户端错误处理。转发 Range、条件请求和 ETag，避免错误页拦截。
3. 就绪探针直连目标槽位的独立管理端口，必须同时检查 HTTP 200 和顶层 status 为 UP。应用口或反代同路径可能返回 HTTP 200、业务 404。代理只用于切流后带发布头复核版本。
4. 确认私有 Hub 已安装目标成长版本并校验活动指针。导出名单默认为空，只保留获准的用户。切换包不附带模型或导出文件。

## 切换顺序

1. 先在外层开启维护，只保留受控探测。停止接收新写入、停止外部任务领取、排空在途上传。撤销开放令牌只影响后续请求，第 44、45 轮已验证在途上传仍能提交。确认后执行 `TRAFFIC_FROZEN=yes ./blue-green-deploy.sh quiesce`。脚本核对旧槽受保护的 `/version`，记录 Kotlin 包摘要、环境、功能、文档与分享状态，同步停机。Kotlin 退出 143 仍须另查邮件队列。
2. 确认无旧进程和在途任务，备份并验证恢复点。**X3 只在切换当天**将诊断图片与日志两个前缀的 COS 生命周期从 15 天改为 30 天，不提前改。核对已有对象可用性，清单和事件保留 90 天。脚本不接触 COS 或数据库。以下变量是人工核对结果，不能替代实际操作。
3. 执行 `TRAFFIC_FROZEN=yes RESTORE_POINT_VERIFIED=yes KOTLIN_QUEUE_CHECKED=yes COS_POLICY_CHECKED=yes ./blue-green-deploy.sh release`。只启动另一颜色的 Rust 槽位。蓝槽应用口与管理口为 8080、18080，绿槽为 8081、18081，均绑定本机回环。依次读取共享环境、独立的 `rust-slots/<颜色>.env` 和同槽功能快照。仅此实例启动调度，启动维护也可能写库。
4. 按 D83 轮询管理口 `/actuator/health/readiness`，单次最多 4 秒，总限 120 秒。服务进程正常时连接拒绝继续等待，只有 HTTP 200 且 JSON 顶层 status 为 UP 才通过。核对发布凭据保护的版本、完整提交、功能、分享及文档，检查 `/v1/beta/status` 后才更新上游、检查配置、重载并通过代理复核版本。代理须允许受控探测穿过维护页并转发发布头。
5. 保持维护，检查调度唯一性、媒体、入战能力、SSE 重连回读及受控首写回读。liveness 和规则文件存在性不能代替这些检查。确认后再人工开放。运行中就绪变为 503 或不可达时撤流。保留 `history/rust.*` 记录及两个槽引用的发布目录。本脚本不自动回收历史。

## 失败和一条命令回退

**前提**是已摘流停写、排空外部请求，确认无新增写入或已核清全部提交结果，Kotlin 原槽、归档、配置及批准状态保持不变。第 45 轮 D84 已验证 Kotlin 可回读并保留 Rust 新增的注册 `submission` 和诊断 `requestHash`。旧端注册重试仍按原逻辑返回 409，诊断回执按事件号判重。该证据不覆盖其他数据迁移。提交未知时保持停写并查回执，重试保持原账户、请求号和正文。

```bash
TRAFFIC_FROZEN=yes ROLLBACK_RECONCILED=yes ./blue-green-deploy.sh rollback-kotlin
```

[切换脚本](blue-green-deploy.sh)先核对停机前保存的 Kotlin 快照。若 Rust 在运行，同步排空并停止它，重新核对各槽停机后启动原 Kotlin 槽，按相同就绪、受保护版本、Beta 与代理探测切回。回退后仍需回读并人工解除维护。脚本不还原数据库，不自动切回。代理检查或重载失败时还原上游文件，另核实际生效状态。

**D82 停机判定。** TERM 发给整个控制组。Rust 默认 30 秒供 HTTP、SSE、当前维护和邮件共用，外层 TimeoutStopSec 为 65 秒，改动须共同核对。记录原主进程、控制组、停止命令结果、ActiveState、Result、ExecMainPID、ExecMainCode、ExecMainStatus、MainPID 和 ControlPID。只有本次进程正常退出 0、inactive、success 且控制组排空才记作 Rust 已停止。退出 1、failed、信号终止、状态缺失或残留进程均阻断。启动或探测失败时尝试同步停下仍存活的新槽，保留失败状态，禁止强行标为已停止。服务模板对异常退出 5 秒后自动重启，脚本经 systemctl stop 停机不触发重启。出现未完成停机标记时先核账、查日志和进程，禁止跳过失败检查。

## 功能和分享保护

[feature-guard.py](feature-guard.py)按 Rust 编译内置的 TSV 核验所有键、类型、顺序依赖、策略、可见性和保护声明，重新计算受控预设、输入指纹与完整及公开修订。验证批准文档、分享代次、关闭视图、摘要和历史下限。启动时核对选中槽、清单摘要、可执行文件、功能快照与进程环境。原 `state/active-slot` 保留 Kotlin 回退槽，切换期以 `state/rust-selected` 和实际进程、代理三者核对，选中标记本身不证明就绪。

每条命令在同一把 `state/feature-deploy.lock` 上持非阻塞排他 flock。命令间的备份窗口由运维冻结其他发布。切换只接受已初始化且未过渡的批准状态，拒绝 applying 或分享过渡日志，不做初始化、功能升级或配置发布。原有配置变更须独立走冻结输入、seal、核验、advance 排空 POSIX 读租约、再核验、promote、unseal 协议。只允许匹配批准指纹的 resume，摘要异常保持封锁，禁止清日志、替换锁或回写旧代次。独立配置发布、历史回收和自动恢复仍待另行适配与演练。

## Mongo 前提

第 50 轮起密探现状 GET 使用 Mongo 快照会话（`snapshot(true)`），要求 MongoDB 5.0 及以上的副本集。切换前只读核对生产 Mongo 版本与拓扑；若为多成员副本集，另核写入默认 writeConcern 为 majority，避免用户写后立即读不到自己的修改。不满足时阻断切换，改回只读事务后再比对。
