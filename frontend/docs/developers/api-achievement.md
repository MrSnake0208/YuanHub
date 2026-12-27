# 成就同步

使用 `POST /open-api/achievements/sync` 将已核对的成就写入连接码绑定的游戏账号。MaaYuan 每扫完一个板块即可提交一次。未提交的成就保持原样，部分扫描也不会清空其他记录。

## 公开扫描目录

`GET /open-api/achievements/scan-catalog?game=如鸢` 无需连接码。必填参数 `game` 可选 `代号鸢` 或 `如鸢`。每个 IP 每分钟最多请求 5 次。超限时返回 429，客户端应继续使用已缓存的目录。响应只包含已发布且当前可用的扫描字段，不含奖励、个人档案和草稿。

```json
{
  "game": "如鸢",
  "catalog_version": "example_version",
  "categories": [{"category_id": "example_category", "name": "金兰之义"}],
  "entries": [
    {"achievement_id": "example_1", "category_id": "example_category", "name": "示例成就", "condition": "收集10件物品", "target": 10}
  ]
}
```

直接读取顶层 JSON。没有数值目标时 `target` 可为空或省略。按游戏分别保存响应与 `ETag`，下次请求用 `If-None-Match` 原样传回。收到 304 时复用对应目录，无有效缓存时应重新请求完整响应。目录更新与账号同步相互独立。

## 同步授权

请求头使用 `Authorization: Bearer <OpenAPI Token>` 和 `Content-Type: application/json`。连接码须有 `achievement:sync:write`（60001）权限。已有连接码需要本人在账号页确认授权。请先用同一连接码调用 `GET /open-api/inventory/account` 核对绑定账号，绑定发生变化时停止提交。

[已发布成就目录](./api.md#已发布成就目录)使用单独的只读 Key。该 Key 不能写入个人记录。同步权限也不授予读取完整个人档案的能力。

## 请求

以下 ID 仅作示例。请使用目标游戏图鉴中的稳定 ID，同名成就不能用名称代替 ID。

```json
{
  "account_id": "example_account",
  "game": "如鸢",
  "records": [
    {"achievement_id": "example_1", "status": "completed"},
    {"achievement_id": "example_2", "status": "incomplete", "progress": 3},
    {"achievement_id": "example_3", "status": "incomplete"}
  ]
}
```

- `account_id` 必须与当前连接码绑定一致，`game` 必须与该账号的游戏一致，取值为「代号鸢」或「如鸢」。
- `records` 每批 1 至 5000 条，批内 ID 唯一。只提交确定匹配的条目，不上传截图、原始识别文字或疑似记录。
- 每条必填 `achievement_id` 和 `status`。已领取用 `completed`，普通未完成用 `incomplete`。不允许提交已放弃状态。
- MaaYuan 识别金框未领取成就后，不写入导入文件，也不提交这类记录。为兼容旧版，接口收到 `pending` 时计入未变化，忽略状态和进度。
- 可选的 `progress` 是 0 至 9007199254740991 的整数。无法确认进度时省略该字段，不传 `null`。禁止传入收藏、备注、完成日期及其他额外字段。

## 合并规则

1. 对参与同步的记录，当前图鉴中没有该 ID 时，返回 `unknown`，跳过该条。
2. 提交 `completed` 表示已领取，可以更新已放弃等原有状态。收藏、备注和已有完成日期保留。若进度低于已保存值、超过目标或图鉴没有数值目标，仅忽略进度。
3. 普通未完成按下表从上到下判断，首次冲突即保留整条原记录。没有冲突时更新状态和提供的进度。默认未核对且没有个人数据的条目可以没有独立记录。

| 冲突值 | 原因 |
|---|---|
| `invalid_progress` | 提供了进度，但目标不存在或进度超过目标 |
| `completed`、`incomplete`、`abandoned`、`pending` | 已有明确状态与提交状态不同，返回原状态。没有状态来源的默认未核对允许补录 |
| `progress_regression` | 进度低于已保存值 |

## 回执

HTTP 200 时检查 `data.account_id` 及各项计数。以下示例中第一条发生更新，第二条与原记录相同，第三条保留了用户的已放弃状态。

```json
{
  "status_code": 200,
  "data": {
    "account_id": "example_account",
    "updated": 1,
    "unchanged": 1,
    "conflicts": {"example_3": "abandoned"},
    "review_revisions": {"example_3": 7}
  }
}
```

`updated + unchanged + conflicts 的键数` 应等于提交条数。冲突不影响同一批中的其他有效记录，客户端可按 ID 汇总待核对项。档案没有其他变化时，重复提交不会重复更新。

遇到 401 请核对连接码，403 请核对授权及站点功能是否开放。账号或游戏不匹配、重复 ID、非法字段等会导致整批拒绝（422）。遇到版本冲突（409）或请求超时，请保留本地结果，核对账号和最新状态后再提交。

## 扫描结束后核对

游戏显示未完成、档案为已完成或已放弃时，客户端按成就 ID 收集 `conflicts` 中的原状态及 `review_revisions` 中的单条记录版本。没有版本的条目只提示。扫描结束后统一展示，默认不勾选。取消或关闭不发送请求。

用户确认后，只将勾选的条目提交到同一接口，沿用绑定账号和游戏。每条记录使用以下格式。

```json
{"achievement_id":"example_3","status":"incomplete","review_status":"abandoned","review_revision":7}
```

`review_status` 仅接受 `completed` 或 `abandoned`，必须与非负整数 `review_revision` 同时提供，不可带进度。原状态及版本均匹配才改为未完成并清除完成日期，保留进度、收藏和备注。记录已变化时返回冲突 `review_changed`，跳过该条，不自动重试。
