# 同机蓝绿内存预算

## 推荐参数

4 核 4 GiB 同机蓝绿推荐 **D**。优先给新槽启动和数据库留出内存。新版[蓝绿模板](./yuanhub-backend@.service)默认使用下列设置。

| 参数 | 作用 |
| --- | --- |
| `-Xms64m` | 初始堆为 64 MiB，降低启动时的堆占用。 |
| `-Xmx768m` | 最大堆为 768 MiB，优先于模板保留的 `-XX:MaxRAMPercentage=25`。 |
| `-XX:G1PeriodicGCInterval=120000` | G1 在满足条件时按 120 秒间隔尝试周期回收，帮助空闲期归还内存。 |
| `-XX:MinHeapFreeRatio=20` | GC 后空闲堆比例低于 20% 时，JVM 可扩堆。 |
| `-XX:MaxHeapFreeRatio=40` | GC 后空闲堆比例高于 40% 时，JVM 可收缩堆。 |
| `MALLOC_ARENA_MAX=2` | 将 glibc 每个进程的分配区上限设为 2，减少本地内存滞留。 |

### 基准对比

隔离 Colima 环境、aarch64、合成负载，每组单次运行，仅作相对比较，生产需复核。回落 RSS 取负载结束 15 分钟时末 30 秒的中位数。突发吞吐按 50 并发闭环运行 120 秒的成功请求数计。

| 配置 | 回落 RSS（MiB） | 突发吞吐（请求/120 秒） | 突发 P99（ms） | 蓝绿双实例 RSS 合计峰值（MiB） |
| --- | ---: | ---: | ---: | ---: |
| A · 原 25% 堆比例 | 1204.4 | 101,100 | 324.5 | 1826.6 |
| D · 推荐 | 674.9 | 89,233 | 370.6 | 1124.9 |
| F · 吞吐优先 | 1000.0 | 99,068 | 331.1 | 未测 |

正常负载 25 QPS 下，D 和 A 的 P99 分别为 101.7 和 104.7 ms。D 的回落 RSS 低 529.5 MiB，CPU 饱和突发时完成量少 11.7%，P99 高 46.1 ms。若经常出现 CPU 饱和突发且吞吐优先，可选 **F**，去掉两项空闲堆比例设置，恢复默认 40/70。代价是回落 RSS 比 D 高约 325 MiB。

蓝绿测试中 D 的绿槽 5.93 秒就绪。A 的蓝槽已跑完整轮负载，D 的蓝槽为新进程，两组峰值差异也受进程初始状态影响。

## 4 核 4 GiB 预算估算

| 蓝绿重叠期项目 | 估计占用 |
| --- | ---: |
| 两个 JVM，旧槽突发约 955 MiB 加新槽启动预留 585 MiB | 1.50 GiB |
| MongoDB | 0.65 GiB |
| Redis 和 Nginx | 0.04 GiB |
| 系统及其他 | 0.40 GiB |
| 合计 | 2.59 GiB |

**估计剩余约 1.41 GiB**。D 的绿槽启动峰实测为 526.6 MiB，预算保守取 585 MiB，并假设两槽峰值同时出现。同机若还有其他 Java 服务，需另行扣除。旧槽退出失败会延长重叠期。堆上限不含线程栈、元空间和其他本地内存，实际准入看当时的 `MemAvailable`。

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

1. 迁移机首次发版保持 `MEM_ADMISSION_ENFORCE` 关闭，不设阈值。观察发布日志中的 `MemAvailable`（MiB）和 `report_slot_memory` 输出的各活动槽 `MemoryCurrent`（字节）。
2. 运行稳定后设置 `MEM_ADMISSION_MIN_MB=1024`，先只告警。1024 MiB 是估计值，需结合实际启动峰值复核。
3. 确认阈值后设置 `MEM_ADMISSION_ENFORCE=1`，仅在可用内存低于阈值时拒绝启动。等于阈值时放行。读取失败或阈值格式错误时告警并放行。删除两个准入变量恢复只记录。

准入变量优先取部署进程环境。现有发布工作流未透传这两项，可写入 `shared/backend.env`。`prepare` 跳过检查。强制模式下新版本会提前检查一次。同版本重试和配置恢复可先确认是否需要启动。如果 `release` 或 `config` 需要启动目标槽，脚本会在取消旧排空任务前采样。拒绝时保留原排空任务、槽位配置和流量。额外活动实例只告警，不自动停止。

## 核对旧槽退出

在部署根目录执行以下只读命令。发布报告健康只说明新槽已接流。

```sh
cat state/active-slot state/drain-result
tail -n 30 state/drain.log
systemctl list-units --all 'yuanhub-backend@*.service'
```

`state/drain-result` 记录最近一次排空的 UTC 时间、旧槽和状态，例如 `2026-12-16T08:00:00Z slot=blue result=stopped`。结合当前槽和时间判断，文件缺失或过期时不能确认已退出。

- `draining` 表示正在等待排空或核验，后台任务登记在 `state/drain.pid`。
- `stopped` 表示停止成功且旧槽为 `inactive`，或旧槽已异常退出（`failed`）。异常退出时查看日志排查原因。
- `still-active` 表示停止后轮询约 70 秒仍未退出。`stop-failed` 表示无法确认状态，或停止命令报错且服务状态不是 `failed`。两者均写入告警，脚本不追加强杀。
- `abandoned` 表示活动槽已变化，任务放弃停止。`rollback-failed` 表示回滚重载失败，保留进程。先核对 Nginx 实际流量和槽位，再人工处置。
