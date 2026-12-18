# 同机蓝绿部署的内存预算

## 选择参数

为新旧 JVM 同时运行留出空间。估算时加上两个进程的峰值、数据库、反向代理、操作系统和其他服务的占用。堆上限不包含线程栈、元空间和其他本地内存。用实际启动峰值和 `MemAvailable` 决定准入阈值。

[蓝绿单元模板](yuanhub-backend@.service)使用[内存参数示例](memory.env.example)中的 D 组。显式 `-Xmx` 优先于堆比例，`-Xms` 控制初始堆。G1 周期回收、空闲堆比例及 `MALLOC_ARENA_MAX` 会影响空闲内存与突发吞吐。吞吐优先时可评估 F 组。

## 生效与回退

常规 JAR 发布不会更新现网模板。仓库中只有 [bootstrap-blue-green.sh](./bootstrap-blue-green.sh) 安装该模板并执行 `systemctl daemon-reload`。已有机器需单独取得生产操作授权后重新执行 bootstrap，它也会安装守卫并检查、重载 Nginx。新参数在下一次蓝绿切换启动目标槽时生效，已运行的 JVM 保持原参数。

`shared/backend.env` 通过 `EnvironmentFile` 覆盖模板的 `YUANHUB_JAVA_OPTS` 和 `MALLOC_ARENA_MAX`。按 [memory.env.example](./memory.env.example) 选择一组，每行一个 `名称=值`，不加引号，不重复键。修改时整行替换。`ExecStart` 中单独的 `$YUANHUB_JAVA_OPTS` 按空白拆成多个参数。

回退到 A 时，在 `shared/backend.env` 写入下列两行，下一次蓝绿切换生效。第一行移除显式堆上限和周期回收等覆盖，第二行恢复 glibc 默认策略。

```dotenv
YUANHUB_JAVA_OPTS=-XX:MaxRAMPercentage=25
MALLOC_ARENA_MAX=0
```

当前 [feature-guard.py](./feature-guard.py) 拒绝空值。直接写 `YUANHUB_JAVA_OPTS=` 和 `MALLOC_ARENA_MAX=` 会阻断安装检查、发布或启动。删除这两个覆盖键会恢复模板默认的 D。

## 内存准入

1. 首次评估时只记录各槽位的 `MemoryCurrent`（字节）和系统 `MemAvailable`（MiB），暂不启用强制准入。
2. 根据启动峰值设置 `MEM_ADMISSION_MIN_MB`，先观察告警，确认阈值能覆盖蓝绿重叠期。
3. 确认阈值后设置 `MEM_ADMISSION_ENFORCE=1`，仅在可用内存低于阈值时拒绝启动。等于阈值时放行。读取失败或阈值格式错误时告警并放行。删除两个准入变量恢复只记录。

准入变量优先取部署进程环境。现有发布工作流未透传这两项，可写入 `shared/backend.env`。`prepare` 跳过检查。强制模式下新版本会提前检查一次。同版本重试和配置恢复可先确认是否需要启动。如果 `release` 或 `config` 需要启动目标槽，脚本会在取消旧排空任务前采样。拒绝时保留原排空任务、槽位配置和流量。额外活动实例只告警，不自动停止。

## 核对旧槽退出

在部署根目录执行以下只读命令。发布报告健康只说明新槽已接流。

```sh
cat state/active-slot state/drain-result
tail -n 30 state/drain.log
systemctl list-units --all 'yuanhub-backend@*.service'
```

`state/drain-result` 记录最近一次排空的 UTC 时间、旧槽和状态。结合当前槽和时间判断，文件缺失或过期时不能确认已退出。

- `draining` 表示正在等待排空或核验，后台任务登记在 `state/drain.pid`。
- `stopped` 表示停止成功且旧槽为 `inactive`，或旧槽已异常退出（`failed`）。异常退出时查看日志排查原因。
- `still-active` 表示停止后轮询约 70 秒仍未退出。`stop-failed` 表示无法确认状态，或停止命令报错且服务状态不是 `failed`。两者均写入告警，脚本不追加强杀。
- `abandoned` 表示活动槽已变化，任务放弃停止。`rollback-failed` 表示回滚重载失败，保留进程。先核对 Nginx 实际流量和槽位，再人工处置。
