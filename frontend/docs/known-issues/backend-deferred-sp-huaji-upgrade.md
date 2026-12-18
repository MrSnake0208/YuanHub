# SP 密探化极升级限制

`POST /v1/operator/upgrades/preview` 与新执行的 `execute` 在公共计算入口识别 `spOf != null && dimension=huaji`，返回 HTTP 422 `sp_huaji_upgrade_not_supported`。execute 重新验证目录，旧 token 不能绕过限制；失败不扣库存、不改变成长和 revision、不写升级事务/消耗流水、不发布升级事件。相同 key 的成功历史交易重试按原幂等结果返回。

手动校正星级不扣库存。界面根据图鉴能力区分觉醒记录和快捷扣料，不能用普通密探的节点成本估算 SP 材料。等级和修为按本体与 SP 共享计算。

可记录的阶段、普通密探快捷觉醒和 SP 的允许范围见[化极兼容规则](../../../backend/docs/operator-huaji-compatibility.md)。
