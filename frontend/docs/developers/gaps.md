# 第三方接入限制

可用接口和权限以[API 参考](./api.md)及[协议支持矩阵](./protocols.md)为准。

| 能力 | 当前边界 |
|---|---|
| 正式第三方应用授权 / OAuth | 当前仅用户手动创建并提供账号绑定 Token，没有一键授权或自动换取 Token |
| Token 完整密探 V5 导出 | `/open-api/operator/export` 固定 V2；不能表达完整突破、双命盘和主观数据 |
| Token 完整密探恢复和主观写入 | V3/V4/V5 仅单来源 `scan + listed` 客观记录 |
| Token 星石完整备份与恢复点 | 支持读取和逐颗增删改；完整识别背包可经 inventory-sync 重建。尚无完整备份导出或恢复点接口 |
