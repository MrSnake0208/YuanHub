# Frontend Feature Flags

## Per-instance availability

Deploy the matching backend first. `src/config/instanceFeatures.js` reads
`GET /v1/public/config` without credentials, redirects or persistent caching.
Schema 1 exposes `onlineShare` (`disabled`, `structured`, or `full`) and ten booleans
(`shareOperatorBox`, `shareStarBag`, `crossUserVisibility`, `publicMediaUpload`, `externalAnalysis`, `thirdPartyConnections`, `operatorMatch`, `syncDownload`, `dataSync`, and `taskExecution`). The sample post and diagnostic intake flags stay server-side.
Build flags, account permissions, ownership and Beta checks still apply.

A view needs an explicit, unexpired `true` and a share mode of `structured` or
`full`. Only `full` permits separately previewed and approved custom tags.
Other controlled actions require an explicit, unexpired `true`. The in-memory
snapshot lasts five minutes. Navigation, returning to the foreground and opening
the integration panel request a missing or expired configuration. An invalid or
failed response hides controlled actions and leaves ordinary tools available.
A `feature_disabled` response closes that action immediately and triggers a
fresh read. Older in-flight responses cannot reopen it.

Turning off `crossUserVisibility` blocks ordinary profile lookup, user search
and publication of feedback. Authorized staff can still unpublish feedback.
Explicitly shared views use their own grants. Personal settings allow narrowing
or revoking a grant when sharing is disabled. Account security also offers
password-verified revocation without Beta access. See the [sharing contract](../../../backend/docs/account-sharing.md).

The profile panel still allows authorized owners to list and revoke tokens.
Closing the panel or losing availability clears any displayed secret. See the
[instance configuration guide](../../../backend/deploy/instance-features.md)
for the deployment contract and exceptions for private uploads and editors.

## Site transition

A move alone keeps the existing account, its original scopes and the current choice history. A response with `continuing=true` requires no checkbox or countdown. Never turn that status into an acceptance or an age declaration. Only a new registration starts the two-step age and terms flow. A later change can affect just one purpose. Follow the [registration contract](../api-contract.md#文档与注册) and [document release guide](../../../backend/deploy/document-bundle.md). Same-origin deployments must route `/documents/` to the backend before the SPA fallback.

Optionally set `YUANHUB_LEGACY_SHARE_ORIGIN` in the frontend workflows, or `VITE_LEGACY_SHARE_ORIGIN` for local builds, to one exact lowercase HTTPS origin, e.g. `https://old.example.com`, without a path or trailing slash. Pasting a matching old link only extracts its code. The browser makes no request to that host. Opening an old link directly requires a separate redirect at the old site. A change of origin does not transfer browser storage or establish a session.

## Website identity and filings

Use [the local domestic preview](../../../docs/monorepo-operations.md#本机国内站预览) to read drafts and inspect the filing footer without changing the API destination or enabling a document release. The preview has its own port and cache. It listens on loopback by default and can also bind to one Tailscale IPv4 address specified in the private preview configuration. Its read-only draft routes are available only with `./dev.sh domestic`.

Keep `YUANHUB_SITE_CONFIG` **unset on the existing site**. Its title, installed app name, API address, and footer remain unchanged by this option. The frontend feature profile `controlled` does not select a website. Neither the repository nor the browser infers the site from the current hostname.

For the new site, use one public repository variable named `YUANHUB_SITE_CONFIG`. The following values are examples. Set the variable to one JSON object without shell quotes. Do not include private contact data, tokens, or HTML.

```json
{"origin":"https://www.example.com","apiOrigin":"https://api.example.com","name":"示例个人小站","brand":"示例工具","icp":"苏ICP备00000000号-1"}
```

| Field | Behavior |
| --- | --- |
| `origin` | Exact lowercase HTTPS origin for the main website. It must match `YUANHUB_FRONTEND_URL`, with a single optional trailing slash in the deployment URL. Configure any alternate hostname to redirect to this origin at the gateway. |
| `apiOrigin` | Exact HTTPS API origin, matching `VITE_API_BASE`. The workflows map `YUANHUB_FRONTEND_API_BASE` to that value. Keep both origins free of paths, ports, credentials and query strings. |
| `name`, `brand` | The full registered name and product title. The initial HTML title uses both. Route titles and developer reference titles retain the registered name. Installed app names are fixed and do not depend on this configuration. |
| `icp` | Full website ICP number including the site suffix. The footer links to the [MIIT filing system](https://beian.miit.gov.cn/). |
| `police` | Omit this entire object until approval. After approval set `number` to the exact displayed registration number and `url` to the HTTPS query link from the platform. Put the issued PNG at `frontend/public/icons/police-beian.png`. The build requires a matching 14-digit number in the official link and a local PNG. |

The home page, shared site footer and authentication pages show the filing links. The HTML fallback keeps them readable without JavaScript. Never put the new configuration in a shared `.env` or `.env.production` while the first site is active. An isolated build can supply the same settings through its own process environment.

The app accepts official links of the form `https://beian.mps.gov.cn/#/query/webSearch?code=<digits>` or `https://www.beian.gov.cn/portal/registerSystemInfo?recordcode=<digits>`. If the platform issues a different format, verify the new destination before updating the allowlist. Do not use a substitute image or an unapproved number.

Keep the exact JSON unchanged from preparation through activation. `siteRevision` in build and deployment metadata is the SHA-256 digest of the UTF-8 input, including whitespace. The release checks compare it for both transfer modes. Choose a fresh release candidate for a configuration change. The existing site requires no new variables or revision. See the [operations guide](../../../docs/monorepo-operations.md#站点与备案配置).

## Tool links

`YUANHUB_INSTANCE_PROFILE=controlled` requires an explicit `VITE_TOOL_ENTRIES`. Uncontrolled builds keep the existing links by default. The allowed comma-separated entries are `downloads` and `externalNavigation`. Empty or `none` removes all tool links. Duplicate, mixed `none`, empty list members and unknown entries fail the build. A download needs both entries. The match link only needs external navigation and the instance's match permission. The public share URL must match the reviewed target exactly. Uncontrolled local development also supports the local preview target.

The frontend workflows select the controlled profile. Set `YUANHUB_TOOL_ENTRIES=none` to remove both links. The default workflow declaration includes both entries. This affects navigation only. It never revokes a connection. The build checks emitted assets, updates `toolEntriesRevision` in build metadata and rotates page caches on worker activation. Deploy a new bundle and invalidate old distributed assets. Offline copies and previously saved URLs cannot be recalled.

## Source of truth

All deferred frontend features are registered in `src/config/features.js`.
Each feature has a stable camelCase key. Future deferred features must use an
explicit boolean value and default to `false`. The explicitly requested
`battleImages` development exception is documented below; its production default
remains closed.

`operatorGrowthTracking` opens the growth-planning tab on `/operator` in both development and production. The planning panel displays a persistent notice that it contains many Bugs and results need checking.

Use the exported key and reader in application code:

```js
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'

const enabled = isFeatureEnabled(FEATURE_KEYS.OPERATOR_GROWTH_TRACKING)
```

The registry derives the development-only demo boundary with
`import.meta.env?.DEV === true`; the optional access keeps native Node tests
safe when Vite has not injected `import.meta.env`. Do not duplicate feature
names, boolean values, or comment-out instructions in individual pages and
components. Unknown keys are disabled by default.

## Integration rules

`serviceSlowNotice` defaults to off. Only a production web build with
`VITE_SERVICE_SLOW_NOTICE=true` reads the same-origin status file. The frontend
workflows pass through the `YUANHUB_SERVICE_SLOW_NOTICE` repository variable.
Follow the [status publisher deployment steps](../deployment.md#站内服务慢提示)
before enabling it.

`yearReview` is enabled in development and production. Signed-in players with
Beta access can view the current year's review from December 24 through
December 31 inclusive, in Shanghai time. Both `PLATFORM_ADMIN` and `SUPER_ADMIN`
have year-round access and can view earlier years. The Today entry follows the same access rules
and hides when no eligible game account is available. Players can move the
entry to the bottom of Today. The browser remembers this choice per user and
year. The API enforces the date, year and account restrictions independently.

`recruitmentShareImage` is enabled in development and production. The pool
editor exports one PNG per pool in either view, with only five-star agents in
the details. Manual screenshot mode remains available in the share dialog.

`battleImages` is enabled in development and production. Both navigation entries
lead to `/tools/battle-images`, which uses the shared Beta route gate; guests may
enter when the campaign is open. Losing eligibility closes the workspace without
deleting local drafts. Cloud draft APIs require authentication, Beta eligibility,
and the existing account authorization.

`battlePanel` enables the separate entry-phase calculator only in Vite development.
Production hides its navigation entry and redirects direct visits to `/tools/battle-images`.
Enabling it later requires a compatible backend with its private engine and rules;
its navigation and page route still require `operator_panel:use`. The opt-in backend API
requires JWT, Beta access, and account ownership for cloud drafts.

`achievementArchive` is built in and available to signed-in users with existing
site eligibility; its navigation, player routes and APIs require no admin role or
`archive:access`. The existing Beta gate and account ownership checks remain.
`bondArchive` is built in and available to signed-in users with existing Beta
eligibility, without `archive:access` or an admin role. Navigation and page content
require confirmed Beta access, routing uses `requiresBeta`, and all `/v1/bonds`
APIs (including catalog reads and backups) enforce the same Beta gate. Existing
administrator Beta exemptions and account ownership checks remain. Catalog
management still requires `archive:access`, its write permission and the configured
data-owner identity. Deploy the paired backend before the frontend.
The operator relationship tab, backup,
content mount and persisted-tab restoration allow administrator preview via
`operator_relationship:use` while the `operatorRelationships` public flag defaults
to `false` in development and production. Opening that flag also requires a paired
backend permission-policy change; it never bypasses server authorization.
Ordinary users and Beta enrollment do not grant access to the restricted operator features. Historical ARCHIVE_USER
and OPERATOR_PANEL_USER bindings are preserved but currently grant no feature access.
Catalog management still requires its existing write permission and configured data-owner identity.

Automatic operator panels are available to signed-in users with existing Beta access
and account ownership. Public BOX views omit automatic results for anonymous viewers.
Panel contribution management remains administrator-only. Deploy the paired backend before
the frontend. The separate operator relationship feature continues to enforce its own permission
for catalog reads and record writes.

`operatorReserve` defaults to `true` in all environments. Signed-in users can open
the cultivation reserve workspace for their selected subaccount. The backend
requires authentication and checks subaccount ownership for reads and writes.
The legacy `operator_reserve:use` permission remains defined for compatibility.
Executing a reserve plan with MaaYuan is a separate preview. The workspace
control, connection-code grants, and execution APIs require
`operator_training_run:use` (platform or super administrator); plans and
farming estimates remain available to ordinary eligible users.
The old star scan review flag, route and dedicated permissions have been retired.
Training planning, star backpack, browser screenshot OCR and completion remain
available under their existing access rules.

`starCompletion` is a public feature with the explicit boolean value `true` in
both ordinary Vite development and production builds. The real completion workflow
requires no separate environment variable, user setting, URL parameter or demo.
API routing continues to use `VITE_API_BASE`, `YUANHUB_DEV_API_TARGET` and the
existing tunnel configuration without a completion-specific transport restriction.
For local integration, configure a local Backend target and use Vite's same-origin
proxy; enabling the feature does not select or change the API target.
The existing completion context, command, revision checks and receipt recovery remain authoritative.
The release workflow supplies the official API base through `YUANHUB_FRONTEND_API_BASE`.
Deploy a compatible Backend containing all three completion endpoints and the MongoDB
transaction/receipt implementation before releasing the enabled frontend. Backend
deployment readiness must be confirmed separately; a frontend build does not prove it.

- A standalone feature route declares `meta.feature` and may declare
  `meta.featureFallback`; the router redirects disabled routes to the fallback
  or `/cart` unless the user has preview access. For both `battleImages` and
  `yearReview`, `PLATFORM_ADMIN` and `SUPER_ADMIN` retain preview access when
  the flag is disabled.
- A page-level feature must guard every user entry point, the content panel,
  and the state transition that selects the feature. Guarding only a button is
  not sufficient.
- Keep lazy components lazy. A disabled feature should not render its async
  component or run its initialization code.
- Do not put these flags in `localStorage`, user permissions, or remote
  configuration for an all-user build-time release switch.

## Development and production behavior

Growth planning, recruitment and calendar use explicit `true` values in all builds. The star-completion demo remains DEV-only. Release switches are build-time values; changes require rebuilding and deploying the frontend.

The flag only controls frontend visibility and interaction. It is not an
authentication, authorization, or data-protection boundary; backend APIs and
backup compatibility must be changed separately if a feature later needs to be
strictly unavailable.

`recruitmentArchive` controls `/recruitment` and both navigation entries and is explicitly `true`. The route requires authentication and the shared `requiresBeta` gate. Its workspace no longer polls independent recruitment access. `/admin/recruitment-access` redirects to `/manage`; the retired access settings and historical grants do not control current access. Public catalog GET remains public; private recruitment requests and shared account endpoints are protected by backend Beta policy. The timeline composes a paper-style Banner from each pool and its UP portraits whenever the workspace is visible. See [recruitment archive](../recruitment-archive.md#时间线横幅卡布局).

`activityCalendar` is explicitly `true`. `/calendar` and both suggestion routes require authentication and shared Beta eligibility, without admin testing restrictions. Navigation exposes the feature entrance; routing and backend policy enforce access. Today summaries, subscriptions and private items work for ordinary eligible users. Management and suggestion review retain `activity_calendar:write`. Feature-disabled pages remain lazy and prevent API initialization. See [activity calendar](../activity-calendar.md).

`redeemCodes` is explicitly `true`. It controls the Today card, its layout preference, and the `/redeem-codes/admin` entry in the management workspace. The API allows public catalog reads, requires JWT and Beta eligibility for redemption writes, and requires `activity_calendar:write` for management. See the redeem-code section of the [API contract](../api-contract.md).
