# backend



逐模块审阅顺序、进度清单与报告模板见 [后端 Review 计划](docs/backend-review-plan.md)。

外部开发者的正式入口为已部署 YuanHub 前端的 `/developers`；公开文档随前端构建发布。当前认证/版本边界与文档维护责任见[开放能力核对说明](docs/developer-api-status.md)。`backend-openapi.json` 是历史快照，不代表全部当前接口，不作为开发者中心的发布白名单。

## 独立发布

Git 统一在 Monorepo 根，仍可只发布本组件。从根执行 `./release.sh --dry-run --backend NEW_VERSION` 预览，正式发布须授权与独立 CI 门禁。详见 [部署说明](docs/deployment.md)。

### 成就目录只读 Key

部署时自行生成至少 32 字节随机值的十六进制 Key，例如运行 `openssl rand -hex 32`。将它作为 `YUANHUB_CATALOG_READ_KEY` 写入服务器的 `shared/backend.env`，由 Spring 配置 `openapi.catalog-read-key` 读取。真实 Key 仅保存在部署环境及获授权工具的配置中。轮换时更新环境变量并重启后端。

`GET /open-api/achievements/catalog?game=如鸢` 接受 `Authorization: Bearer <KEY>`，只读取全站已发布成就目录。未配置 Key 时返回 HTTP 503。详见[开发者 API 参考](../frontend/docs/developers/api.md#已发布成就目录)。

## 技术栈

- Kotlin 2.2 (JDK 21)
- Spring Boot 3.5
  - spring-security (JWT 无状态认证)
  - springdoc-openapi
- MongoDB (Spring Data)
- Redis
- Gradle (Kotlin DSL) + ktlint + MockK

## 本地开发指南

从 Monorepo 根目录使用 `./dev.sh backend`，先 bootJar 构建，再由 java -jar 启动。无需 Docker，不运行 Compose 或 bootRun。`./dev.sh --print-env` 显示当前树的实际 API/前端端口。

开发复用本机 MongoDB 127.0.0.1:27017（MaaBackend、HubBackend）和 Redis 127.0.0.1:6379。需要 JDK21、mongosh、redis-cli，以及已运行的 MongoDB 副本集和 Redis；`python3 scripts/check_local_services.py` 仅执行只读就绪检查，不启动服务或初始化副本集。事务功能不支持 standalone MongoDB。

主库和 Hub URI 相同或 Hub URI 留空时共用一个 MongoClient，库名按各自配置选择。默认协商 zlib 压缩，连接池默认保留 5 个连接，空闲上限 5 分钟，URI 中的连接池参数可覆盖默认值。

`share.perf` 下的 `auth-cache-ttl-seconds` 和 `beta-cache-ttl-seconds` 默认 30 秒，`permission-cache-ttl-seconds` 和 `catalog-cache-ttl-seconds` 默认 60 秒。每项设为 0 可单独关闭。本实例的服务写入使对应条目失效，事务内直读数据库。其他进程写入或直接改库时，旧快照最多保留至相应 TTL 到期。

集成测试同样不依赖 Docker：TestMongo 创建随机自有测试库；TestRedis 使用 DB 15 和进程专属键前缀，禁止清空共享服务。详见 [开发与测试说明](../docs/development/testing.md)。

公开配图放在 `SHARE_MEDIA_DIR`，经 `/media/**` 访问。反馈图片和文件统一通过
`POST /v1/media/upload?feedback=true` 上传到 `SHARE_PRIVATE_MEDIA_DIR`，不返回公开链接。
新附件限上传者在 24 小时内绑定一次，不能用公开配图、共建材料、诊断材料或用途不明的历史件代替。
两个目录必须分开挂载，不得相互包含或通过软链接指向同一目录。本地默认目录为
`./data/media` 与 `./data/private-media`。详见[私有材料留存与盘点](private-retention.md)。

停止当前开发进程不会停止共享 MongoDB/Redis，也不会删除数据。不要用 Compose down -v 或 FLUSHDB 清理共享开发环境。

### 创建本地账号和 API Token

项目根目录 工作区的 Agent 真实浏览器验证另有隔离入口：根目录
`python3 scripts/agent-test/agent.py setup`，操作说明见工作区 `scripts/agent-test/README.md`。
它使用共享本机服务上的独立数据库和 Redis 键命名空间、`local,agent-test` profile、受保护 manifest 和真实账号/JWT，
默认普通身份无管理/招募授权，管理身份仅有活动日历编辑角色。
不要在下述普通开发数据库上运行 Agent 种子或清理操作。

下列简化注册示例仅适用于未启用文档的实例。受控实例需先配置[审核通过的文档包](deploy/document-bundle.md)，按[注册与选择契约](../frontend/docs/api-contract.md#文档与注册)操作。迁入的账号保留原有授权范围，不通过注册流程补写选择。

local profile 默认禁发邮件，终端和日志都不显示验证码。已有账号可直接登录。
需要验证注册流程时，先确认已接入获准使用的测试邮箱和 SMTP 服务，关闭禁发选项后再申请验证码。

```bash
export API_BASE_URL=http://127.0.0.1:8080
export LOCAL_EMAIL=developer@example.test
export LOCAL_PASSWORD='replace-with-a-local-password'

curl --fail-with-body -X POST "$API_BASE_URL/user/sendRegistrationToken" \
  -H 'Content-Type: application/json' \
  -d "{\"email\":\"$LOCAL_EMAIL\"}" | jq
```

从测试邮箱读取验证码，仅放在当前终端中完成注册。

```bash
export REGISTRATION_CODE='replace-with-code-from-test-mailbox'

curl --fail-with-body -X POST "$API_BASE_URL/user/register" \
  -H 'Content-Type: application/json' \
  -d "{\"email\":\"$LOCAL_EMAIL\",\"user_name\":\"localdev\",\"password\":\"$LOCAL_PASSWORD\",\"registration_token\":\"$REGISTRATION_CODE\"}" \
  | jq

export JWT_TOKEN="$(curl --fail-with-body -sS -X POST "$API_BASE_URL/user/login" \
  -H 'Content-Type: application/json' \
  -d "{\"email\":\"$LOCAL_EMAIL\",\"password\":\"$LOCAL_PASSWORD\"}" \
  | jq -er '.data.token')"
```

先创建**统一子账号**（库存 × 密探共用一张 `sub_accounts` 表），再使用 JWT 为该账号
生成只含库存权限的本地 API Token。同一子账号也可在密探侧直接使用（如把 scopes 换成
`operator:read`，或同时包含 `inventory:*` 与 `operator:*`）：

```bash
export INVENTORY_ACCOUNT_ID="$(curl --fail-with-body -sS -X POST "$API_BASE_URL/v1/accounts" \
  -H "Authorization: Bearer $JWT_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"name":"本地烟测账号","game":"代号鸢"}' \
  | jq -er '.data.id')"

export INVENTORY_API_TOKEN="$(curl --fail-with-body -sS -X POST "$API_BASE_URL/user/open-api/token" \
  -H "Authorization: Bearer $JWT_TOKEN" \
  -H 'Content-Type: application/json' \
  -d "{\"account_id\":\"$INVENTORY_ACCOUNT_ID\",\"scopes\":[\"inventory:read\",\"inventory:write\",\"inventory:export\"],\"remark\":\"local inventory smoke\"}" \
  | jq -er '.data.token')"
```

JWT 和完整 API Token 只保存在当前终端环境变量中，不要写入文件或命令日志。可用以下命令确认 scope：

```bash
curl --fail-with-body "$API_BASE_URL/user/open-api/tokens" \
  -H "Authorization: Bearer $JWT_TOKEN" | jq '.data[] | {token_id, account_id, account_name, scopes, remark}'
```

已生成 Token 的权限可通过登录 JWT 完整替换；请求中的 `scopes` 是更新后的完整集合，因此既可新增也可
移除权限：

```bash
curl --fail-with-body -X PATCH "$API_BASE_URL/user/open-api/tokens/$TOKEN_ID/scopes" \
  -H "Authorization: Bearer $JWT_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"scopes":["operator:scan:write","inventory:write","inventory:read"]}' | jq
```

鉴权读取 MongoDB 中的当前权限，新增权限立即可用、移除权限立即失效；Token 明文不会
改变，也无需在 MaaYuan 中重新填写。创建返回 Token 明文；后续本人 JWT 可按需通过 secret 接口复制，禁止缓存。列表和权限更新响应均不返回明文。
当前 Token 仍不会自动过期。新记录保存 SHA-256 摘要和用于本人复制的 AES-GCM 密文，旧连接无需重新填写。密钥配置和历史凭据迁移见[操作手册](../docs/monorepo-operations.md#认证和连接码版本的上线准备)。

> **统一子账号说明（2026-08）**：`/v1/inventory/accounts` 与 `/v1/operator/accounts` 已合并为
> **`/v1/accounts`**（POST 创建 / GET 列表 / PATCH 修改 / DELETE 删除）。子账号对库存、密探、
> 特别关注全局可用；token 绑定的账号为共享账号，**可访问的域由 scopes 声明**（`inventory:*` 走
> `/open-api/inventory/**`，`operator:*` 走 `/open-api/operator/**`，可混合）。删除子账号 =
> 整账号级联删除该子账号的库存、密探、特别关注数据及全部绑定 token。

每个统一子账号都持久化非空 `game`，且只允许 `代号鸢` / `如鸢`。创建缺省为 `代号鸢`；
`POST /v1/accounts`、`GET /v1/accounts`、`PATCH /v1/accounts/{accountId}` 都稳定返回该字段。
普通 PATCH 可局部改名或修改面板偏好。实际更换所属游戏前，先以目标名称和游戏调用
`POST /v1/accounts/{accountId}/game-check`。先处理已有业务记录、重名、未结批次与普通连接。
若仍有分享，须单独确认全部撤销成功，再重新预判。使用最新 `version` 作为 `If-Match`，
另行提交 `PATCH /v1/accounts/{accountId}/game`。改游戏不会搬迁或删除既有库存和密探 current/record。密探新写入携带的 `game` 必须与账号一致，否则返回
`422 account_game_mismatch`。部署前先 dry-run，再按说明 APPLY
[`scripts/migrations/20260821-sub-account-game.js`](scripts/migrations/20260821-sub-account-game.js)。

### MaaYuan 首次库存同步验证

`GET /user/open-api/tokens/{tokenId}/first-sync` 使用本人 JWT，只读且 `Cache-Control: no-store`。先验证连接归属，再查询相同 user/account/connection 的真实已生效库存记录；返回 `connection_id / account_id / synced / record_id / received_at / data_type=inventory`，没有连接码明文。没有证据时 `synced=false`；未知、他人或已撤销连接返回404。

Open API 库存写入仍要求原有 `inventory:write` 权限，并在现有事务内将认证连接编号保存为 `inventory_records.sourceConnectionId`。普通 JWT/手工导入不标记来源；历史记录及幂等重传不会被追认为新连接成果。教程不依赖 producer 自报平台、普通更新时间、revision 或 SSE toast；站外 MaaYuan 设置不可直接观察。网页刷新/跨页后可重新查询已有成果。

前后端需要同时提供此契约。旧后端不支持该接口时，教程保留未验证状态。运行客户端任务以实际游戏库存为准，不为教程造测试数据。该接口证明指定连接实际写入库存，Bearer 凭证不能证明运行客户端的进程身份；其他工具持同一连接上传真实库存也会产生相同有效证据。

### 库存联调 Smoke Test

另开一个已进入 `nix develop path:.` 的终端，将刚生成的完整 API Token 放入环境变量后运行：

```bash
export INVENTORY_API_TOKEN='replace-with-local-api-token'
./scripts/inventory-smoke.sh
```

脚本默认访问 `http://127.0.0.1:8080`，也可通过 `API_BASE_URL` 覆盖。它从 Token 自动查询绑定的
子账号（`GET /open-api/inventory/account`），不要求另外配置 `account_id`。脚本从真实目录选择 item，使用唯一
`record_id` 验证首次导入、幂等重传、409 冲突、当前库存、原始交换文档导出和直接回传导入；脚本不会打印 Token。

### 密探心纸库存与特别关注

密探心纸盘点沿用库存交换协议 v2。使用 `POST /v1/inventory/import` 导入
`record_type=stock_snapshot`、`entity_type=agent` 的记录，再通过
`GET /v1/inventory/current?account_id=...&entity_type=agent` 查询。`full` 快照替换该子账号的完整密探库存，
`listed` 只覆盖列出的密探。条目中的 `name` 仅作为流水展示值，库存写入不会修改公共目录。

本人可用 JWT 在 `/v1/inventory/records/{recordId}/entries/{entryId}?account_id=...` 修正已有心纸快照：PATCH 提交 `{count, expected_count}`，DELETE 附加查询参数 `expected_count` 撤销。修正后重放库存，原始扫描重传仍视为重复。

特别关注只支持普通登录 JWT，不属于 OpenAPI Token scope，也不进入库存流水或交换档案 v2：

```text
GET    /v1/inventory/agent-favorites?account_id=acc_xxx
PUT    /v1/inventory/agent-favorites/{agentId}?account_id=acc_xxx
DELETE /v1/inventory/agent-favorites/{agentId}?account_id=acc_xxx
```

GET 返回按 ID 升序排列的 `agent_ids`。PUT 与 DELETE 均幂等，所有操作先按 JWT 当前用户校验库存子账号归属。
部署前运行 [密探关注迁移](docs/inventory-agent-favorites-migration.md)。

### YuanStar 星石当前状态

YuanStar `/star` 页面使用 JWT 读写账号级 StarState（背包、计划、经验星曜、容量）和恢复点：

```text
GET   /v1/star-state/current?account_id=acc_xxx
PATCH /v1/star-state/current?account_id=acc_xxx
POST  /v1/star-state/rebuild?account_id=acc_xxx
GET   /v1/star-state/recovery-points?account_id=acc_xxx
POST  /v1/star-state/recovery-points/{pointId}/restore?account_id=acc_xxx
```

PATCH 带 `expected_generation` 与 `expected_revision`，仅编辑当前代。OCR 重建通过 rebuild 创建下一代和恢复点，并为匹配的新实例继承旧佩戴；历史恢复仍依据原记录。

`PUT /v1/star-loadout/current` 使用 generation 与 revision 整体保存当前背包的六槽实例引用。新戴、换戴、移位，以及背包 PATCH 改变已戴实例的名称，均按目标密探自己的图鉴资料核对佩戴规则。不合规时返回 HTTP 422 `star_loadout_operator_restriction`，`error.entry_id` 为密探 ID，`error.details` 含 `slot`、`star_name` 和 `reason`。原样保留的旧槽位不会因此拒绝保存。删除后撤销可恢复原佩戴，服务端核对原密探、槽位、实例及星石名称，不允许借撤销新戴不合规星石。详见[星石 API](../frontend/docs/developers/api-star.md#密探佩戴)。

### 密探公共图鉴与管理员管理

密探公共 API = 公共图鉴 `GET /v1/operator/catalog`（无需登录，全局只读密探目录：有哪些密探、长什么样），
与个人密探数据严格分离——`/v1/operator/**`（除 catalog）与 `/open-api/operator/**` 只能访问自己的养成档案。

### 公共关卡目录与管理员维护

关卡基础数据以 `HubBackend.level_catalog` 为权威存储，历史审计写入 `HubBackend.level_catalog_revisions`。
公共读取无需登录：

```text
GET /v1/level/catalog
GET /v1/level/catalog/{levelKey}
```

列表支持 `game`、`cat_one`、`cat_two`、`q`、`include_archived`、`open_only`；默认隐藏 `ARCHIVED`。
响应中的 `catalog_version` 用于客户端缓存失效。每条关卡使用稳定的 `lvl_...` 业务 ID（`levelKey`），修改
`stageId` / `levelId` 不改变关卡身份；同一 game 内 `stageId`、`levelId` 分别有唯一索引。

管理员维护入口为 `/v1/admin/level-catalog/**`，必须使用登录 JWT 且具有 `level_catalog:write`；当前
`PLATFORM_ADMIN` 与 `SUPER_ADMIN` 获得该权限。写入采用 revision 乐观锁，过期 `expected_revision` 返回
HTTP 409 `level_revision_conflict`。归档/恢复必须走专用端点，所有 create/update/archive/restore/import
都与对应 history 在同一 Hub Mongo transaction 中提交，因此本地开发仍要求 HubBackend 使用 replica set。
完整请求、响应、错误和导入导出契约见父工作区 `YuanHub/docs/api-contract.md` 的“公共关卡目录与管理员管理”章节；
运行中的 Swagger 以 `/swagger-ui/index.html` 和 `/v3/api-docs` 为最终接口参考。

初始历史数据迁移脚本：

```text
scripts/migrations/20260907-level-catalog.js
scripts/migrations/level-catalog-normalizer.js
```


初始迁移为 143 条（代号鸢 35、如鸢 5、通用 103），并包含 2027 白鹄 `stageId` 修正。执行前必须先 dry-run：

```bash

node --test backend/scripts/migrations/20260907-level-catalog.test.js
node backend/scripts/migrations/20260907-level-catalog.js --dry-run

# 如需验证另一份源文件
node backend/scripts/migrations/20260907-level-catalog.js --dry-run --source /path/to/levels.json
```

`--apply` **不能通过 Node runner 执行**，只能在明确连接目标 MongoDB 的 `mongosh` 环境中运行；执行者必须先确认目标
是预期的 `HubBackend`，并先审阅 dry-run 报告。apply 会拒绝对“不属于本迁移且已非空”的目录做盲目覆盖，创建/验证
`levelKey`、`(game,stageId)`、`(game,levelId)` 三组唯一索引，并支持对本迁移结果幂等复跑。

当前仍保留旧 MaaYuan 的 GitHub JSON / webhook / `ManualArkLevels` 兼容链路；它们只有在生产稳定确认并正式进入
关卡计划“阶段 6：清理历史链路”后才能下线。本节新增 YuanHub 权威目录说明，不代表提前删除旧兼容配置。

### 可视化更新日志

公开读取 `GET /v1/changelog` 无需登录，只返回审核通过且未撤回的当前快照。管理接口位于
`/v1/admin/changelog/**`：`CHANGELOG_EDITOR` 具有 `changelog:write`，可保存草稿和提交审核；
`CHANGELOG_REVIEWER` 具有 `changelog:review`，可审核发布、退回和撤回；`SUPER_ADMIN` 继承两项权限，
`PLATFORM_ADMIN` 不自动获得权限。作者不能审核自己的修订。

正文存储为服务端白名单校验的 Tiptap JSON；图片复用 `/v1/media/upload`，只接受当前可用的 JPG、PNG、WebP
资产。条目使用 Mongo `@Version` 乐观锁；已发布条目的新修订获批前，公开快照保持不变。

### 帮助中心

`HELP_CENTER_EDITOR`、`PLATFORM_ADMIN` 和 `SUPER_ADMIN` 具有 `help_center:write`，
可以通过 `/v1/admin/help/articles` 创建、保存草稿、发布和撤下帮助文章。
Hub 库的 `help_articles` 集合按文章 ID 保存 Markdown 草稿和独立的公开快照。编辑、发布和撤下使用 Mongo
`@Version` 乐观锁。公开接口 `/v1/help/articles` 只读取已发布版，撤下后原链接返回 404，草稿保留并可再次发布。
字段与错误码见 [API 接口契约](../frontend/docs/api-contract.md)。

### 密探当前养成资料底座

`GET /v1/operator/current?account_id=acc_xxx&game=代号鸢` 的每个 entry 在既有 `level / elite /
star_level / discs / star_stones` 上继续返回：

- `disc_loadouts`：最多两套、每套最多三个命盘，不存在 active 或“当前盘”；`discs` 始终是第一套兼容镜像；
- `combat_stats`：`attack / hp / special` 三项奇闻、扫描攻生、手动校正、观测输入与有效状态；
- `combat_stats.display_mode`：攻击力和生命力分别记忆 `auto`（公式计算）/ `manual`（手填或采集值）显示偏好；
- `revision / updated_at`：entry 级并发版本和更新时间。

旧 Mongo 行只有 `discs` 时会读取为第一套“命盘一”；旧 `main / assist` 星石槽读取为
`main1 / assist1`。`star_level` 仍是唯一化极标量，`star_stones` 仍是六槽当前装备，未增加同义字段。
读取具体游戏时，通用 `game="universal"`（兼容历史 `game="*"`）entry 可作为回退；首次 PATCH 编辑若具体游戏文档没有该 entry，
会以通用 entry 为基线写入请求的具体游戏文档，不回写通用文档。

JWT 用户可用局部校正接口（不扣库存、不写库存流水）：

```http
PATCH /v1/operator/current/{operatorId}?account_id=acc_xxx&game=代号鸢
Content-Type: application/json

{
  "level": 90,
  "star_level": 27,
  "disc_loadouts": [
    {"id": "disc_1", "name": "命盘一", "discs": [{"ot_name": "技能增伤"}]},
    {"id": "disc_2", "name": "命盘二", "discs": []}
  ],
  "star_stones": [
    {"type": "main1", "name": "攻击力", "level": 60},
    {"type": "assist1", "name": "生命值", "level": 50}
  ],
  "combat_stats": {
    "manual_attack": null,
    "display_mode": {"attack": "auto", "hp": "manual"},
    "oddities": {
      "attack": {"current": 500},
      "hp": {"current": 2600},
      "special": {"current": 15}
    }
  },
  "expected_revision": 7,
  "reason": "manual_correction"
}
```

只合并出现的顶层和 `combat_stats` 内部字段；`disc_loadouts=[]` 清空两套，
`star_stones` 出现时完整替换六槽当前装备，`star_stones=[]` 清空全部星石，缺失则保留，
槽位仅允许 `main1..main3`、`assist1..assist3` 且不可重复；
`combat_stats=null` 清除战斗资料，`manual_attack=null / manual_hp=null` 只清除对应手动校正。
`display_mode` 也按内部字段出现性合并，`attack: null` 或 `hp: null` 清除对应偏好，
显示偏好变化不会使已有观测变为 stale。若账号尚无 current 文档或 entry，`expected_revision=0`
的首次 PATCH 会创建指定游戏 entry；非零 revision 的缺失 entry 返回 `409 operator_revision_conflict`。
普通密探 `star_level` 允许 `0..31`，SP 依据公共图鉴
`sp_of` 只允许直接星级 `0..5`。奇闻上限按 rarity 固定为 3 星 `300/1560/9`、4 星
`350/1820/11`、5 星 `500/2600/15`；第三项展示名不写入用户数据。

v2 listed/full 导入继续只更新旧字段：`discs` 更新第一套并保留第二套，新增战斗资料不会因 DTO 缺字段被清空；
删除 v2 record 时会把独立的 `operator_correction_records` 校正审计与剩余 v2 record 按接收顺序重放。
v2 export 仍只输出第一套镜像 `discs`、既有 `starLevel` 和 `starStones`。

### 密探与星石只读分享

同一档案共用一个长期码，BOX 和背包独立授权。本人管理使用 JWT、内测资格和
`/v1/accounts/share/v2?account_id=...`。先 GET 读取可见范围与版本，再按 `If-Match` 提交变更。
旧管理接口可查询、缩小范围和撤销。失去内测资格时可从账号安全入口重验密码后单独全撤。

访客向 `POST /v1/operator/share/view` 或 `POST /v1/star/share/view` 提交 `{"code":"<code>"}`。
兼容旧 GET，但不在新地址路径或日志中写入分享码。实例可分别关闭两个视图，或只展示结构化内容。
标签须先预览、再授权。见[分享契约](docs/account-sharing.md)与[首次安装和切换](deploy/instance-features.md)。

### 密探养成交换协议 v3

浏览器 JWT 使用以下接口导入客观养成快照：

```http
POST /v1/operator/import/preview
POST /v1/operator/import
Authorization: Bearer <JWT>
Content-Type: application/json
```

来源账号不是后端账号 ID 时，请求使用包装体；`account_mapping` 的 value 必须是当前 JWT 用户拥有的子账号：

```json
{
  "document": {"format": "myshare-operator-exchange", "version": 3},
  "account_mapping": {"local_default": "acc_xxx"},
  "confirm_review": false
}
```

来源 ID 已经是本人真实 `account_id` 时也可直接提交 v3 文档。preview 只返回逐 entry 的
`accepted / partial / review / rejected / unchanged`、字段差异、warning、blocking error、stale 和目标 revision，
不写 current 或库存。commit 复用同一 Schema validator 和 current 局部合并规则，写入
`operator_v3_import_records` 审计/幂等记录；相同 `record_id` 和内容重复提交返回 unchanged，内容不同返回
`idempotency_conflict`。`listed` 不删除报告外密探；`full` 删除文档外客观 entry，但文档内 entry 未出现的
第二套命盘、combat_stats 和 display_mode 保持不变。

自动采集使用账号绑定 token 和专用最小权限：

```http
POST /open-api/operator/scan-import/preview
POST /open-api/operator/scan-import/commit
Authorization: Bearer <account-bound-token>
Content-Type: application/json
```

token 必须包含 `operator:scan:write`。OpenAPI 只接受一个来源账号和
`operator_snapshot + source_kind=scan + snapshot_scope=listed`，并始终把来源账号映射到 token 绑定账号；
请求中的 `account_id` 不能选择其他目标账号。自动采集不能提交 annotation、manual 攻生校正或
`display_mode`，服务端将写入的 `combat_stats.source` 固定为 `scan`。v3 的
`equipped_star_stones` 写入现有 current `star_stones`，不会创建库存实例、扣库存或写库存流水。
服务端会把本次非空的 `observed_attack / observed_hp` 同步为对应的 `manual_attack / manual_hp`，
并把对应 `display_mode` 设为 `manual`；前端因此可继续使用既有 `auto / manual` 开关在公式值和采集值之间切换。

浏览器需要即时提示最近一次自动上报或库存更新时，可在页面打开期间订阅账号级 SSE：

```http
GET /v1/accounts/acc_xxx/events
Authorization: Bearer <JWT>
Accept: text/event-stream
```

OpenAPI scan 处理 entry 后发送 `operator_scan_import` 事件，数据包含
`account_id / operator_id / record_id / status / revision / stale / observed_status / warnings / blocking_errors / occurred_at`。
每个 OpenAPI 库存导入事务成功后发送一个 `inventory_import` 事件，数据包含导入结果和本次
`record_id / record_type / entity_type / entries[{id,count}]`。前端可以只根据事件名和时间显示“最近流水已更新”或“库存已更新”，忽略条目明细；采集端可以批量提交，不要求一个 entry 一个请求。
它不维护扫描总量或开始/结束状态，也不补发断线期间的历史动画事件；`operator_current` 和
`inventory_current` 仍是持久事实源。`review/rejected` 的密探采集条目另存为待复核结果，按用户、子账号、`record_id`、`operator_id` 隔离：

```http
GET /v1/operator/scan-reviews?account_id=acc_xxx
DELETE /v1/operator/scan-reviews?account_id=acc_xxx&record_id=scan:xxx&operator_id=char_xxx
Authorization: Bearer <JWT>
```

GET 返回原始 v3 单密探文档及 warning/error。用户修正后用新 `record_id` 走现有浏览器 v3 preview/commit；确认写入成功后才关闭待复核项。部分可靠分区可能在原扫描提交时已写入。
服务端每 15 秒发送 SSE comment 心跳并关闭 Nginx 响应缓冲。由于原生 `EventSource` 不能设置 Bearer header，
当前 JWT 前端应使用带 `Authorization` 的流式 `fetch` 或支持自定义 header 的 SSE 客户端。

生产校验使用内置 `schema/operator-growth-exchange-v3.schema.json`，并再次以公共图鉴校验 operator/game、
普通与 SP `star_level`、命盘、六个星石槽位和按 rarity 派生的奇闻上限。稳定错误码包括
`schema_validation_failed`、`account_mapping_required`、`account_scope_mismatch`、`account_game_mismatch`、
`unknown_operator`、`invalid_star_level`、`invalid_combat_stats`、`invalid_disc_loadout`、
`invalid_equipped_star_stones`、`scan_scope_not_allowed`、`idempotency_conflict` 和
`operator_revision_conflict`。

**平台管理员和超级管理员管理公共图鉴的数据面**，即在 `/v1/admin/operator-catalog/**` 上增删改查
`operator_catalog` 字典，改动即时反映到公共图鉴与导入校验：

```text
GET    /v1/admin/operator-catalog                 # 管理端全量（含 starStones / catalogVersion / createdAt）
POST   /v1/admin/operator-catalog                 # 新增密探（Body 见 OperatorCatalogWriteRequest）
PUT    /v1/admin/operator-catalog/{operatorId}    # 更新（path/body id 必须一致）
DELETE /v1/admin/operator-catalog/{operatorId}    # 删除
```

新增密探和目录改名会在同一事务中同步到库存对象目录；YuanHub 心纸页从公共密探目录动态生成清单，
因此不需要重新生成前端静态目录。新密探首次显示为 0 张，不会为任何用户补写库存或历史流水。

以上端点需要 JWT 登录和 `operator_catalog:write` 权限，否则 403；失败统一返回 `OperatorErrorResponse`
（`operator_conflict` / `operator_not_found` / `schema_validation_failed` 等）。
设计见 [docs/operator-subaccounts-implementation-plan.md](docs/operator-subaccounts-implementation-plan.md) §6.5。

公共与管理员目录的每位密探都返回 `special_oddity_name`、`oddity_schema` 和 `incomplete_fields`。
奇闻值的稳定键固定为 `attack / hp / special`；管理员只维护第三项显示名称，三个上限由服务端按
rarity 派生：3 星 `300/1560/9`、4 星 `350/1820/11`、5 星 `500/2600/15`。新建目录条目必须提供
`special_oddity_name`；更新缺失或传 null 时保留旧值。存量缺名时返回 null，
`oddity_schema.special.name` 降级为“第三属性（图鉴待维护）”，且
`incomplete_fields=["special_oddity_name"]`。目录改名只更新公共展示和 `catalog_version`，不会写入
任何子账号、库存或个人密探养成数据。




**密探头像**：头像以 webp 文件存放在 `share.avatar.dir`（默认 `./data/avatar`，可用环境变量
`SHARE_AVATAR_DIR` 覆盖，Docker 部署请挂持久卷），文件名为 `{operatorId}.webp`，对外以
`/avatar/{operatorId}.webp` 公开读（图鉴本就无需登录）。管理员可经
`PUT /v1/admin/operator-catalog/{operatorId}/avatar` 上传（webp、≤500KB）、
`DELETE /v1/admin/operator-catalog/{operatorId}/avatar` 删除。也支持把成品
`{operatorId}.webp` 直接放进头像目录——后端初始化时会按目录回填 `avatar` 字段（只补空值、
不覆盖已上传头像），重启后端即可批量生效。详见
[docs/operator-catalog-avatar-design.md](docs/operator-catalog-avatar-design.md)。

**密探心纸**：原始 PNG 存放在 `share.xinzhi.dir`（默认 `./data/xinzhi`，生产可用
`SHARE_XINZHI_DIR` 覆盖并挂持久卷），文件名固定为 `{operatorId}.png`。管理员使用
`PUT /v1/admin/operator-catalog/{operatorId}/xinzhi`（multipart 字段 `file`）上传，或用同路径
`DELETE` 删除，权限复用 `OPERATOR_CATALOG_WRITE`。上传按魔数校验 PNG，要求 140×140、
带 alpha 通道且 ≤200KB；不符返回 422 `schema_validation_failed`。原图不合成、不转码，
先写 `.png.tmp` 再原子替换；`GET /xinzhi/**` 公开访问、缓存 300 秒。
首次初始化目录时会将磁盘上已有 PNG 的路径与 SHA-256 回填到对应条目（只补空路径或
摘要变化，不重插已删除条目）。普通编辑保留心纸字段，删除密探会清理文件；心纸上传、
删除及回填不改变 `catalogVersion`。
管理及 v1 公开目录附带 `xinzhi`、`xinzhiSha256` 和可选的 `xinzhiLink`。MaaYuan 的公开
`/open-api/operator/catalog` 仅对已上传心纸的条目输出 `xinzhi_url` 与 `xinzhi_sha256`，
URL 为 `/xinzhi/{operatorId}.png?v={sha256前16位}`，ETag 仍由响应字节计算。
前端管理编辑器在保存密探后可直接更换或删除心纸文件，上传立即生效。
只有透明上传文件使用 `assets/quality-bg/q{rarity}.webp` 按稀有度垫底，5 为金色、4 为紫色、3 为蓝色。
优先使用当前目录品质，只有 ID 的展示回退本地目录。未知品质不套金底。

**目录图片链接**可与上传文件并存。管理端随密探资料保存 `xinzhiLink`、`portraitLink` 和 `avatarLink`，随道具资料保存 `icon_link`。
更新时省略或传 `null` 保留原链接，传空字符串清除。前端依次尝试链接、上传文件、内置静态图。
心纸链接应指向已带品质底框的成品。分享图要求图片服务器支持匿名跨域读取。
仅接受 HTTPS，`share.catalog.image-hosts` 配置允许的完整主机名，多个用逗号分隔，默认仅 `patchwiki.biligame.com`。
`GET /v1/admin/item-catalog/image-hosts` 供两个编辑器预览前读取白名单，要求 `operator_catalog:write` 权限。
首次使用相应目录时读取 `catalog-image-links.json`，新记录随种子写入，已有记录按 ID 仅补缺失或为 `null` 的链接。
主动清除的空字符串不会再补回。修改白名单后，不在名单内的链接不再通过公共目录下发。

管理端和 v1 公开图鉴同时提供 `portraitCrop`、`avatarCrop`。裁切框以原图左上为起点，
`x`、`y`、`w`、`h` 按原图宽高归一化，宽高为正，越界处透明。立绘的 `left`、`right`、
`clipTop`、`clipBottom` 为四边留白比例，`feather` 为两侧各自的渐变宽度比例，默认 0.18。
头像的 `mask` 选择 `228x366` 或 `192x192`，`custom` 仅在有对应尺寸专属遮罩时生效。
更新时省略裁切对象或传 `null` 保留原参数，清除链接不删除参数或上传文件。旧库只为链接为空值的
已有密探配对补齐链接与缺失的裁切参数，包括初始目录之外的密探。空字符串保持清除状态。

**密探立绘**：已生效的透明 PNG 存放在 `share.portrait.dir`（默认 `./data/portraits`，生产可用
`SHARE_PORTRAIT_DIR` 覆盖并挂持久卷），文件名固定为 `{operatorId}.png`。服务账号须可读写该
目录；代理需将 `/portraits/**` 转发到后端。以下接口均校验 `OPERATOR_CATALOG_WRITE`。

- `POST /v1/admin/operator-catalog/portrait/preview` 接收 multipart 字段 `file`，按批量立绘
  的规则处理人物位置、等比缩放、透明留白和左右淡出，返回透明 PNG（`image/png`、
  `Cache-Control: no-store`）。预览只使用临时文件。无法识别单张人脸时返回 422
  `portrait_face_unrecognized`，处理服务忙或不可用时返回 503 `portrait_processing_unavailable`。
- `PUT /v1/admin/operator-catalog/{operatorId}/portrait` 接收 multipart 字段 `file`，将收到的
  PNG 原子替换为生效文件。同路径 `DELETE` 删除，两者均返回 `AdminOperatorCatalogResponse`。

预览和保存均按魔数、尺寸和解码结果校验 PNG，要求带 alpha 通道、≤2MB（2×1024×1024 字节），
宽和高均在 300–2048px（含边界）。不符返回 422 `schema_validation_failed`。
`GET /portraits/**` 公开访问、缓存 300 秒。
首次初始化目录时将存量 PNG 的路径和 SHA-256 关联到现有密探，不重插已删除条目；普通编辑
保留立绘字段，删除密探级联清理文件，上传、删除和回填不改变 `catalogVersion`。
管理及 v1 公开目录返回 `portrait`、`portraitSha256`，URL 为
`/portraits/{operatorId}.png?v={sha256前16位}`；不向 MaaYuan 的 `/open-api/operator/catalog`
增加立绘字段。建议先发布后端，再发布前端。
前端管理编辑器分别预览链接裁切效果与本地立绘。选图后先生成预览，确认上传才生效。
无人脸、识别置信度不足或有多张人脸时，管理员可以重新选图或显式上传原图。
删除上传文件需确认。名册等页面优先显示裁切后的链接图，失败后使用上传文件，再回退到
`operatorPortraits.json` 与 `public/assets/operator-portraits/`。分享图、战斗图和画布合成
继续通过本地地址读取立绘与头像。

本地预览复用[批量立绘的 Python 环境与模型](../frontend/scripts/portraits/README.md#安装与运行)。
蓝绿发布从 JAR 取出脚本、配置和参考图，为候选发行目录安装 Python 依赖并下载校验模型。
自定义启动可用 `SHARE_PORTRAIT_NORMALIZER_DIR` 指向包含脚本、`.venv` 和模型的目录。

**管理员角色与权限**：平台角色保存在 HubBackend 的 `admin_role_bindings`，不再使用
`maa_user.status >= 2` 做长期授权。超级管理员可以通过以下端点查询和覆盖角色、配置反馈权限并查看审计：

```text
GET /v1/admin/access/me
GET /v1/admin/roles/users
PUT /v1/admin/roles/users/{userId}
GET /v1/admin/feedback-access
PUT /v1/admin/feedback-access/{userId}
GET /v1/admin/audit-logs
```

首次切换使用 `scripts/migrations/20260830-admin-role-bindings.js`：填写超级管理员与平台管理员用户 ID，
先保持 `APPLY = false` 核对 dry-run 输出，再明确改为 `true` 执行。角色回收按数据库当前绑定即时生效，
不依赖 JWT 里的旧 authority。

**反馈工单与广场状态**：`PATCH /v1/reports/{id}/status` 的请求支持
`complete_public_feedback`（默认 `true`）。仅当 `actor_mode=ADMIN`、目标为 `RESOLVED`
且反馈已公开时，同时保存 `publicStatus=COMPLETED`、`completedAt` 与 `publicUpdatedAt`；
传 `false` 保留原公开进度，提交人自行结案不改变广场状态。工单和公开完成使用单次 Mongo
条件更新，期间公开状态或可见性发生变化则返回业务 `409`，不结案、不发送成功通知。
公开发布面板保存完成状态也维护完成时间，离开完成状态时清空；取消公开保留已有完成时间。
已公开的历史反馈即使缺少公开授权，也可通过现有 `public-status` 或 `unpublish` 接口维护状态或撤下，
但 `publish` 仍强制要求用户授权。权限仍以当前运营负责人或超级管理员为准，公开接口不返回内部字段。

## 项目结构

沿用 MaaYuan-Share-Backend 的分层:

```
src/main/kotlin/com/lhs/share/
├── ShareApplication.kt        # 应用入口
├── common/                    # 共享的逻辑
│   ├── controller/            #   PagedDTO、Page 转 PagedDTO 扩展
│   └── utils/                 #   IpUtil 等通用工具
├── config/                    # Spring 配置
│   ├── accesslimit/           #   @AccessLimit 接口限流(注解+拦截器)
│   ├── doc/                   #   OpenAPI 文档配置、@RequireJwt 文档注解
│   ├── external/              #   @ConfigurationProperties 配置类(share.*)
│   └── security/              #   Spring Security + JWT 过滤器链
├── controller/                # 交互层
│   ├── request/               #   入参类型
│   └── response/              #   响应类型(ApiResult 统一返回)
├── handler/                   # 全局异常处理
├── repository/                # 数据仓库层,用于和数据库交互
│   └── entity/                #   与数据库字段对应的类型
└── service/                   # 业务处理层,复杂或者公用逻辑放在这里
    └── jwt/                   #   JWT 签发/解析
```

## 如何新增一个接口

参照已有的 `Demo` 示例(controller → service → repository → entity),
按以下步骤编写:

1. 在 `repository/entity` 下新建实体类(标注 `@Document` 对应 MongoDB 集合);
2. 在 `repository` 下新建仓储接口,继承 `MongoRepository<实体, 主键类型>`;
3. 在 `service` 下新建服务类,注入仓储,实现业务逻辑;
4. 在 `controller/request` 下新建入参 DTO(可用 Bean Validation 注解校验);
5. 在 `controller/response` 下新建响应 DTO;
6. 在 `controller` 下新建 Controller,方法返回 `ApiResult<T>`。

接口权限:

- 公开接口:加入 `SecurityConfig` 的 `URL_PERMIT_ALL` 白名单;
- 需要登录的接口:默认即为 authenticated,无需额外配置,
  可加 `@RequireJwt` 注解让 Swagger 文档展示认证要求;
- 精细权限:参考原项目在 `SecurityConfig` 中按 authority 放行,
  权限写入 JWT 的 authorities claim(`JwtService.issueAuthToken` 的第三个参数)。

其他约定:

- 接口需要限流时,在方法上加 `@AccessLimit(times = 5, second = 10)`;
- 需要缓存时,用 `@Cacheable` / `@CacheEvict`(Caffeine 进程内缓存)或注入 RedisCache;
- 定时任务放在 `task` 包,标注 `@Scheduled`(已开启 `@EnableScheduling`);
- 异步任务标注 `@Async`(已开启 `@EnableAsync`)。

## 账号模块

当前养成的主观标注、云端目标、v3 完整备份与原子升级扣库存接口见
[`docs/operator-growth-persistence-upgrades-api.md`](docs/operator-growth-persistence-upgrades-api.md)。


注册/登录/改密/邮箱验证码/JWT 全部在本服务内实现,直接读写 `maa_user` 集合,
业务语义与原项目保持一致(字段结构、密码 BCrypt、status 状态、权限 authority 均对齐)。

### 接口清单

| 接口 | 说明 | 认证 |
|---|---|---|
| GET /v1/public/documents | 生效、预告、历史版本及联系信息 | 匿名 |
| GET /documents/{S,P} | 独立阅读页，追加 /versions/{id} 查询指定版本 | 匿名 |
| POST /user/registration/{start,display,cancel,result} | 申请、展示回执、取消和结果查询 | 匿名 |
| GET /user/choices | 本人当前选择及需核对的用途 | 需登录 |
| POST /user/notice/{start,display}、/user/choices/decisions | 展示、选择和撤回 | 需登录 |
| POST /user/register | 用户注册(邮箱验证码) | 匿名 |
| POST /user/sendRegistrationToken | 发送注册验证码 | 匿名 |
| POST /user/login | 登录,返回 access+refresh token | 匿名 |
| POST /user/logout | 撤销本设备登录 | 持有效 refresh token |
| POST /user/refresh | 刷新 token | 持有效 refresh token |
| POST /user/update/password | 修改密码(原密码,10 分钟频率限制) | 需登录 |
| POST /user/update/info | 修改用户名 | 需登录 |
| POST /user/password/reset_request | 发送重置密码验证码 | 公开 |
| POST /user/password/reset | 邮箱验证码重置密码 | 公开 |
| GET /user/info?userId= | 查询用户公开信息(404 语义) | 公开 |
| GET /user/search?userName=&page=&size= | 用户搜索（至少 2 字，size 上限 50） | JWT |

### 字段命名约定

全局 SNAKE_CASE(与原项目一致):请求体与响应体字段均为 `user_name`、`refresh_token`、`registration_token` 等。

### 验证码机制

- 使用安全随机源均匀生成 6 位大写字母数字码。Redis 按用途和邮箱隔离，启用文档时再按申请与发码代次隔离。默认有效期 600 秒。
- 正确码最多使用一次；同一码累计输错 5 次立即失效。注册与找回提交另共享每邮箱 16 次/120 秒预算，重发不能清除预算。
- 同用途发码间隔 60 秒。启用文档后，同一注册请求重复提交只受理一次，冷却期内其他注册发码请求返回 429。改密保留账号启用状态。
- `debug.email.no-send: true` 时仍签发验证码，但不初始化投递客户端，也不发送邮件。禁发、成功和异常分支均不记录邮箱、验证码或上游异常原文。

### 邮件配置

通过 `SHARE_EMAIL_PROVIDER` 在启动时选择验证码投递服务。默认值为 `smtp`，旧站无需调整。注册和找回密码继续使用同一套限流、验证码存储与校验逻辑。登录不触发邮件。

#### SMTP

沿用 `share.mails` 列表、原邮件标题和 FreeMarker 模板。可配置多个账号轮询发送。例如在本机私有的 `application-dev.yml` 中配置：

```yaml
share:
  mails:
    - host: smtp.qq.com
      port: 465
      from: sender@example.com
      user: xxx
      pass: 授权码
      ssl: true
      starttls: false
```

#### 腾讯云邮件推送

目标实例将以下配置合入 `shared/backend.env`，不要替换整个文件。示例中的地址和模板 ID 需换成对应地域已审核的值。

```dotenv
SHARE_EMAIL_PROVIDER=tencent-ses
SHARE_SES_REGION=ap-guangzhou
SHARE_SES_FROM_ADDRESS=noreply@notice.example.com
SHARE_SES_FROM_NAME=YuanHub
SHARE_SES_REGISTER_TEMPLATE_ID=101
SHARE_SES_RESET_PASSWORD_TEMPLATE_ID=202
```

- 通过服务端私有环境注入专用的 `SHARE_SES_SECRET_ID` 和 `SHARE_SES_SECRET_KEY`。仅授予 [ses:SendEmail](https://cloud.tencent.com/document/product/598/70009)，按部署环境限制来源 IP。不要复用 COS、备份或个人管理凭据。
- 地域默认为广州，也支持 `ap-hongkong`。发件人别名可省略。启用真实投递时，凭据、发件地址和两个不同的正整数模板 ID 必填。启动时检查本地配置，不向腾讯云发送探测邮件。
- 两个模板只传 `{{code}}`，主题分别为「YuanHub 注册验证码」和「YuanHub 找回密码验证码」。有效期文案要与 `share.vcode.expire` 一致，默认 600 秒。每次[触发式发信](https://cloud.tencent.com/document/api/1288/51034)仅有一个收件人。
- 成功表示上游已受理。拒发、超时或缺少消息 ID 时返回通用错误，保留原发码冷却时间，不自动切换到另一服务重发。切回 SMTP 时确保原账号仍有效，设 `SHARE_EMAIL_PROVIDER=smtp` 并按原部署流程启动新进程。

### JWT 与安全

- AccessToken 默认 6 小时(`share.jwt.expire`),RefreshToken 默认 7 天(`share.jwt.refresh-expire`);
- 需登录接口默认受 Spring Security 保护,请求头携带 `Authorization: Bearer <token>`;
- 权限模型与原项目一致:status 为几即拥有 0..status 的 authority;
- 改密/重置密码后,旧的 access 与 refresh token 均失效。

### 硬性约定(与原项目共享数据)

- userId 由 MongoDB 生成(ObjectId),禁止自造;
- 实体 `MaaUser` 字段与索引注解与原项目一字不差(email 唯一索引是数据根基);

- 不要新建自己的用户集合;字段演进需与原项目协调。
