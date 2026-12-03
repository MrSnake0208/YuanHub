<template>
  <div class="page-profile">
    <IslandSidebar />

    <main id="main-content" class="profile-main">
      <header class="page-header page-header--mobile-context">
        <div class="wrap">
          <section class="game-account-summary" aria-label="游戏账号" :aria-busy="accountsLoading">
            <span id="game-accounts" class="account-summary-anchor" aria-hidden="true" />
            <div class="profile-title-row">
              <h1 class="page-header-title">账号与连接码</h1>
              <AccountSwitcher v-if="accounts.length && !accountLoadError" :accounts="accounts"
                :account-id="activeAccount.id" :loading="accountsLoading" :disabled="busy || !beta.canUseBetaFeatures" />
              <TutorialEntry v-if="TUTORIALS_ENABLED" task="account-create" label="账号教程" />
            </div>
            <div v-if="accountsLoading || accountLoadError || !currentAccount" class="account-summary-copy">
              <p v-if="accountsLoading" role="status">正在读取游戏账号…</p>
              <div v-else-if="accountLoadError" class="account-summary-error" role="alert">
                <p>{{ accountLoadError }}</p>
                <button class="text-btn" type="button" @click="loadAccounts">重试</button>
              </div>
              <template v-else-if="accounts.length">
                <p v-if="!currentAccount">尚未选择当前账号</p>
              </template>
              <p v-else>尚未创建游戏账号</p>
            </div>
            <button class="act-btn ghost account-summary-manage" :class="{ 'account-summary-manage-existing': accounts.length > 0 }" type="button" data-tour="account-create"
              aria-haspopup="dialog" :aria-expanded="!!accountManagerView" :disabled="accountsLoading || !!accountLoadError"
              @click="openAccountManager(accounts.length ? 'list' : 'create', $event)">
              {{ accountsLoading || accountLoadError || accounts.length ? '管理游戏账号' : '创建游戏账号' }}
            </button>
          </section>
        </div>
      </header>

      <section>
        <div class="wrap">
          <OnboardingGuide v-if="TUTORIALS_ENABLED" :tasks="['today-first-data', 'operator-first-entry', 'inventory-first-baseline', 'account-create', 'maayuan-first-sync']" :target="maaTutorialTarget" />

          <GameAccountManager
            v-if="accountManagerView"
            presentation="dialog"
            :initial-view="accountManagerView"
            :accounts="accounts"
            :loading="accountsLoading"
            :load-error="accountLoadError"
            @reload="loadAccounts"
            @close="accountManagerView = ''"
          />

          <div class="connection-card" :class="{ 'is-adding': addingConnection }" v-reveal>
            <button v-if="addingConnection" class="mobile-connection-back text-btn" type="button" :disabled="!!creatingMode" @click="showConnectionManager">
              <ArrowLeft :size="16" aria-hidden="true" />返回连接管理
            </button>
            <div class="card-head">
              <div>
                <h2 ref="connectionHeading" tabindex="-1"><span class="desktop-connection-title">应用与数据连接</span><span class="mobile-connection-title">{{ addingConnection ? '添加连接' : '现有连接' }}</span></h2>
                <p class="card-sub">
                  连接码仅用于授权工具访问，你可以随时停止连接。
                </p>
                <p class="mobile-connection-hint">{{ addingConnection ? '选择要连接的应用，确认账号与访问权限。' : '以下展示全部游戏账号的连接。' }}</p>
              </div>
              <button ref="addConnectionButton" class="mobile-add-connection act-btn ghost" type="button" @click="openConnectionSetup"><Plus :size="16" aria-hidden="true" />添加连接</button>
            </div>

            <article
              class="app-pass connection-setup"
              aria-labelledby="maayuan-app-title"
            >
              <div class="app-seal" aria-hidden="true">
                <img src="/icons/maa.webp" alt="" />
              </div>
              <div class="app-copy">
                <div class="app-title-row">
                  <h3 id="maayuan-app-title" tabindex="-1">
                    MaaYuan 同步
                  </h3>
                  <span class="brand-outline">联合共建</span>
                  <button v-if="TUTORIALS_ENABLED" class="act-btn ghost maayuan-tutorial-entry" type="button" @click="beginMaaYuanTutorial()">连接教程</button>
                </div>
                <p class="app-guide app-wide">
                  创建连接码后，填入 MaaYuan 主界面的
                  <strong class="app-code-slot">YuanHub 连接码</strong>，即可在百宝箱运行对应任务。
                </p>
                <p class="app-guide app-narrow">
                  在 MaaYuan 的「百宝箱」任务里选择对应模式运行，结果会同步到连接码绑定的账号。
                </p>
                <div v-if="TUTORIALS_ENABLED" id="maayuan-tutorial-start" />
              </div>
              <ul class="app-task-map" role="list" aria-label="MaaYuan 使用的数据能力与对应任务">
                <li
                  v-for="task in MAAYUAN_SYNC_TASKS"
                  :key="task.title"
                  class="app-task"
                  :class="{ 'no-read': task.readOnly }"
                >
                  <div class="app-task-head">
                    <component :is="task.icon" :size="15" aria-hidden="true" />
                    <span>{{ task.title }}</span>
                    <span v-if="task.readOnly" class="app-task-role app-wide">仅读取</span>
                  </div>
                  <p class="app-task-path app-wide">
                    <span>百宝箱 · {{ task.mode }}</span>
                    <span v-if="task.option" class="app-task-option">{{ task.option }}</span>
                  </p>
                  <span class="app-task-mobile-mode app-narrow">{{ task.mobileMode || task.mode }}</span>
                </li>
              </ul>
              <div class="app-actions">
                <p class="app-narrow">连接码填在 MaaYuan 主界面「YuanHub 连接码」</p>
                <a class="app-install-link" :href="MAAYUAN_INSTALL_URL" target="_blank" rel="noopener noreferrer">
                  <span class="app-wide">还没装 MaaYuan？</span>
                  <span class="app-narrow">还没安装 MaaYuan？</span>
                  <span class="app-install-cta">
                    下载与安装<ExternalLink class="app-wide" :size="13" aria-hidden="true" /><ArrowUpRight class="app-narrow" :size="14" aria-hidden="true" />
                  </span>
                </a>
                <button
                  class="act-btn primary app-connect"
                  type="button"
                  data-tour="maayuan-sync"
                  :class="{ 'tutorial-target': maaGuideActive && onboarding.waitingFor === 'maa_connect' }"
                  :disabled="busy"
                  :aria-expanded="showMaaYuanConnect"
                  aria-controls="maayuan-connect-panel"
                  @click="openMaaYuanConnect"
                >
                  <Link2 :size="17" aria-hidden="true" />{{
                    showMaaYuanConnect ? "收起" : "连接 MaaYuan"
                  }}
                </button>
              </div>
            </article>

            <form
              v-if="showMaaYuanConnect"
              ref="maaYuanConnectPanel"
              tabindex="-1"
              id="maayuan-connect-panel"
              class="connect-panel connection-setup"
              aria-labelledby="connect-panel-title"
              @submit.prevent="createMaaYuanConnection"
            >
              <div v-if="TUTORIALS_ENABLED" id="maayuan-tutorial-form" />
              <div class="panel-title">
                <span class="step-mark">1</span>
                <div>
                  <h3 id="connect-panel-title">选择数据保存到哪个账号</h3>
                  <p>连接码只会绑定一个游戏账号，不能访问你的其他账号。</p>
                </div>
              </div>
              <p v-if="cameFromToday" class="today-connect-note" role="note">
                以后可从「账号与连接码」管理连接。
              </p>

              <div
                v-if="accountsLoading"
                class="account-inline-state"
                role="status"
              >
                正在加载游戏账号…
              </div>
              <div
                v-else-if="accountLoadError"
                class="account-inline-state error"
                role="alert"
              >
                <span>{{ accountLoadError }}</span>
                <button class="text-btn" type="button" @click="loadAccounts">
                  重新加载
                </button>
              </div>
              <template v-else-if="accounts.length">
                <label class="field-label" for="maayuan-account"
                  >游戏账号</label
                >
                <select
                  id="maayuan-account"
                  ref="maaAccountSelect"
                  v-model="maaAccountId"
                  @change="chooseMaaAccount"
                  class="form-control"
                  :class="{ 'tutorial-target': maaGuideActive && onboarding.waitingFor === 'maa_account' }"
                  :disabled="creatingMode === 'maayuan'"
                  aria-describedby="maayuan-account-help"
                >
                  <option v-if="maaGuideActive && !onboarding.maaYuan.accountId" value="" disabled>请选择游戏账号</option>
                  <option
                    v-for="account in accounts"
                    :key="account.id"
                    :value="account.id"
                  >
                    {{ connectionAccountLabel(account) }}
                  </option>
                </select>
                <p id="maayuan-account-help" class="field-help">
                  本次连接将绑定：{{ connectionAccountLabel(maaSelectedAccount) }}。采集数据仅保存到此账号。
                </p>
              </template>
              <section
                v-else
                class="quick-account"
                aria-labelledby="quick-account-title"
              >
                <div class="quick-account-heading">
                  <h4 id="quick-account-title">还没有游戏账号</h4>
                  <p>创建完成后这里会自动出现可绑定账号。</p>
                </div>
                <button class="act-btn primary quick-account-manage-link" type="button" aria-haspopup="dialog"
                  @click="openAccountManager('create', $event)">创建游戏账号</button>
              </section>

              <div class="panel-title grant-title">
                <span class="step-mark">2</span>
                <div>
                  <h3>确认 MaaYuan 可以做什么</h3>
                  <p>读取密探状态，用于按养成状态筛选。</p>
                </div>
              </div>

              <div class="grant-review">
                <div class="grant-column allow">
                  <h4>将会允许</h4>
                  <p>
                    <Check :size="17" aria-hidden="true" />上传并更新游戏库存
                  </p>
                  <p>
                    <Check
                      :size="17"
                      aria-hidden="true"
                    />上传自动采集到的密探数据
                  </p>
                  <p>
                    <Check :size="17" aria-hidden="true" />读取当前密探数据与养成状态
                  </p>
                  <p>
                    <Check :size="17" aria-hidden="true" />自动同步星石背包（保留旧背包及计划来源，清空旧佩戴）
                  </p>
                </div>
                <div class="grant-column deny">
                  <h4>不会允许</h4>
                  <p>
                    <X :size="17" aria-hidden="true" />读取 YuanHub 中已有的库存
                  </p>
                  <p>
                    <X :size="17" aria-hidden="true" />导出完整密探备份
                  </p>
                  <p><X :size="17" aria-hidden="true" />访问其他游戏账号</p>
                </div>
              </div>

              <label v-if="canPreviewTrainingRun" class="scope-option">
                <input v-model="maaTrainingRun" type="checkbox" :disabled="creatingMode === 'maayuan'" />
                按储备方案自动刷历练
              </label>

              <p class="stable-token-note">
                <KeyRound :size="17" aria-hidden="true" />以后更新权限仍需你确认，连接码无需重新填写。
              </p>
              <div class="scan-impact" role="note">
                <p><TriangleAlert :size="17" aria-hidden="true" /><strong>完整扫描的数据影响</strong></p>
                <p>将更新背包并清空旧佩戴；旧背包和未完成计划来源会保留。</p>
              </div>
              <div class="panel-actions">
                <button
                  class="act-btn ghost"
                  type="button"
                  :disabled="creatingMode === 'maayuan'"
                  @click="closeMaaYuanForm"
                >
                  取消
                </button>
                <button
                  class="act-btn primary"
                  type="submit"
                  :class="{ 'tutorial-target': maaGuideActive && onboarding.waitingFor === 'maa_create' }"
                  :disabled="creatingMode === 'maayuan' || !maaAccountId"
                >
                  {{
                    creatingMode === "maayuan"
                      ? "正在创建…"
                      : "创建 MaaYuan 连接码"
                  }}
                </button>
              </div>
            </form>

            <section
              v-if="newToken"
              ref="newTokenPanel"
              class="new-token"
              aria-labelledby="new-token-title"
              tabindex="-1"
            >
              <div v-if="TUTORIALS_ENABLED && newTokenKind === 'maayuan'" id="maayuan-tutorial-copy" />
              <div class="success-heading">
                <span class="success-icon"
                  ><Check :size="20" aria-hidden="true"
                /></span>
                <div>
                  <h3 id="new-token-title">
                    {{
                      newTokenKind === "maayuan"
                        ? "MaaYuan 连接码已创建"
                        : "API 访问凭证已创建"
                    }}
                  </h3>
                  <p>
                    连接码只会在页面完整显示这一次。以后可在“现有连接”中再次复制。
                  </p>
                </div>
              </div>
              <p v-if="newTokenKind === 'maayuan'" class="paste-steps">复制连接码后，前往 MaaYuan 开启同步。仅创建连接码不表示同步成功。</p>
              <details v-if="newTokenKind === 'maayuan' && tokenCopied" class="paste-steps">
                <summary>现在去 MaaYuan 完成设置</summary>
                <p>打开「百宝箱 · 自动识别背包」，开启「同步至 YuanHub」，在「YuanHub 连接码」粘贴刚复制的内容，运行一次任务，然后回到 YuanHub 检查库存。</p>
                <p>星石 → YuanHub 网页端先导入截图；MaaYuan 自动采集接入中。</p>
              </details>
              <div class="nt-row">
                <code class="nt-code">{{ newToken.token }}</code>
                <button
                  class="t-btn copy"
                  type="button"
                  @click="copyToken(newToken.token)"
                  :class="{ 'tutorial-target': maaGuideActive && onboarding.waitingFor === 'maa_copy' && onboarding.maaYuan.connectionId === newToken.token_id }"
                >
                  <Copy :size="16" aria-hidden="true" />{{
                    tokenCopied ? "已复制" : "复制连接码"
                  }}
                </button>
              </div>
              <div class="nt-footer">
                <p>
                  保存到：<b>{{
                    newToken.account_name || newToken.account_id
                  }}</b>
                </p>
                <button class="text-btn" type="button" @click="finishNewToken">
                  {{ newTokenKind === "maayuan" ? "收起填写说明" : "我已保存" }}
                </button>
              </div>
            </section>

            <div
              v-if="notice"
              class="notice-line"
              :class="{ err: noticeError }"
              :role="noticeError ? 'alert' : 'status'"
            >
              <span>{{ notice }}</span>
              <button type="button" aria-label="关闭提示" @click="dismissNotice"><X :size="16" aria-hidden="true" /></button>
            </div>
            <details v-if="recentFailures.length" class="failure-history">
              <summary>最近失败记录（{{ recentFailures.length }}）</summary>
              <ul><li v-for="(failure, index) in recentFailures" :key="index">{{ failure }}</li></ul>
            </details>

            <OperatorMatchConnection
              :key="auth.userInfo?.id || 'guest'"
              :user-id="auth.userInfo?.id"
              :enabled="beta.canUseBetaFeatures"
              :mobile-view="addingConnection ? 'add' : 'manage'"
            />

            <section
              class="connections-section"
              aria-labelledby="connections-title"
            >
              <div class="subsection-head">
                <div>
                  <h3 id="connections-title"><span class="desktop-connection-title">现有连接</span><span class="mobile-connection-title">同步与 API 连接</span></h3>
                </div>
                <span v-if="!loading && !error" class="connection-count">{{ tokenCount }} 条</span>
              </div>

              <div v-if="TUTORIALS_ENABLED" id="maayuan-tutorial-connection" />
              <div v-if="loading" class="state">正在加载连接…</div>
              <div v-else-if="error" class="state err">
                {{ error
                }}<button class="link" type="button" @click="loadTokens">
                  重试
                </button>
              </div>
              <div v-else-if="tokens.length === 0" class="state empty-state">
                <Link2 :size="25" aria-hidden="true" />
                <strong>还没有连接任何工具</strong>
                <span
                  >连接码只会访问所选账号。</span
                >
                <button
                  class="act-btn primary"
                  type="button"
                  @click="openMaaYuanConnect"
                >
                  连接 MaaYuan
                </button>
              </div>
              <div v-else class="connection-groups">
                <div v-for="group in connectionGroups" :key="group.key">
                  <h4 class="connection-group-heading">
                    <component
                      :is="canCollapseConnectionGroups ? 'button' : 'span'"
                      class="connection-group-label"
                      :class="{ 'connection-group-toggle': canCollapseConnectionGroups }"
                      :type="canCollapseConnectionGroups ? 'button' : undefined"
                      :aria-expanded="canCollapseConnectionGroups ? !isConnectionGroupCollapsed(group.key) : undefined"
                      :aria-controls="canCollapseConnectionGroups ? connectionGroupListId(group.key) : undefined"
                      @click="toggleConnectionGroup(group.key)"
                    >
                      <span class="connection-group-label-content">
                        <span>{{ group.name }}</span>
                        <span
                          v-if="group.game"
                          class="status-tag connection-game"
                          :class="{
                            'is-daihao': group.game === '代号鸢',
                            'is-ruyuan': group.game === '如鸢',
                          }"
                        >
                          {{ group.game }}
                        </span>
                        <span v-if="!group.deleted || isConnectionGroupCollapsed(group.key)" class="connection-group-count">
                          <template v-if="!group.deleted">{{ group.tokens.length }} 条</template>
                          <template v-if="isConnectionGroupCollapsed(group.key)">{{ group.deleted ? "已折叠" : " · 已折叠" }}</template>
                        </span>
                      </span>
                      <ChevronDown v-if="canCollapseConnectionGroups" class="connection-group-chevron" :size="18" aria-hidden="true" />
                    </component>
                  </h4>
                  <ul :id="connectionGroupListId(group.key)" v-show="!isConnectionGroupCollapsed(group.key)" class="token-list">
                    <li
                      v-for="tokenItem in group.tokens"
                      :key="tokenItem.token_id"
                      class="token-item"
                    >
                      <div
                        class="connection-icon"
                        :class="{ maayuan: supportsMaaYuan(tokenItem) }"
                        aria-hidden="true"
                      >
                        <img
                          v-if="supportsMaaYuan(tokenItem)"
                          src="/icons/maa.webp"
                          alt=""
                        />
                        <KeyRound v-else :size="21" />
                      </div>
                      <div class="connection-main">
                        <div
                          v-if="TUTORIALS_ENABLED && maaConnectionTutorialOutletId && onboarding.maaYuan.connectionId === tokenItem.token_id"
                          :id="maaConnectionTutorialOutletId"
                        />
                        <div class="connection-title-row">
                          <h5>{{ tokenLabel(tokenItem) }}</h5>
                          <span v-if="tokenItem.token_hint" class="connection-code-hint">尾号 {{ tokenItem.token_hint }}</span>
                          <span
                            v-if="supportsMaaYuan(tokenItem)"
                            class="status-tag ready"
                            >已授权 MaaYuan</span
                          >
                          <span v-else class="status-tag">自定义权限</span>
                        </div>
                        <p class="connection-scope connection-scope-desktop">
                          可以：{{ scopeDesc(tokenItem.scopes) }}
                        </p>
                        <details class="connection-permissions">
                          <summary>{{ scopeSummary(tokenItem.scopes) }}<ChevronDown :size="15" aria-hidden="true" /></summary>
                          <p>完整权限：{{ scopeDesc(tokenItem.scopes) }}</p>
                          <button v-if="!scopeKeys(tokenItem.scopes).length" class="text-btn" type="button" :disabled="busy" @click="loadTokens">重新读取连接</button>
                        </details>
                        <label v-if="canPreviewTrainingRun && !group.deleted && scopeKeys(tokenItem.scopes).length" class="scope-option">
                          <input type="checkbox" :checked="scopeKeys(tokenItem.scopes).includes(trainingRunScope)" :disabled="busy"
                            @change="changeTrainingPermission(tokenItem, $event)" />
                          按储备方案自动刷历练
                        </label>
                        <p v-if="tokenItem.created_at" class="connection-created">
                          创建于 {{ formatCreateTime(tokenItem.created_at) }}
                        </p>
                      </div>
                      <div class="connection-actions">
                        <button
                          class="t-btn copy"
                          type="button"
                          :disabled="busy"
                          @click="copyExistingToken(tokenItem)"
                          :class="{ 'tutorial-target': maaGuideActive && onboarding.waitingFor === 'maa_copy' && onboarding.maaYuan.connectionId === tokenItem.token_id }"
                        >
                          <Copy :size="15" aria-hidden="true" />{{ copyingTokenId === tokenItem.token_id ? "正在复制…" : "复制连接码" }}
                        </button>
                        <button
                          class="t-btn del"
                          type="button"
                          :disabled="busy"
                          @click="removeToken(tokenItem)"
                        >
                          停止连接
                        </button>
                        <button
                          v-if="canUpgradeForMaaYuan(tokenItem)"
                          class="t-btn update"
                          type="button"
                          :disabled="busy"
                          @click="upgradeForMaaYuan(tokenItem)"
                        >
                          {{ updatingTokenId === tokenItem.token_id ? "正在更新…" : "补齐 MaaYuan 同步权限" }}
                        </button>
                      </div>
                    </li>
                  </ul>
                </div>
              </div>
            </section>

            <details class="advanced-zone" @focusin="addingConnection = true">
              <summary>
                <span class="advanced-icon"
                  ><KeyRound :size="19" aria-hidden="true"
                /></span>
                <span
                  ><b>开发者与第三方 API</b
                  ><small
                    >为自建脚本或尚未适配的平台手动配置访问权限</small
                  ></span
                >
                <ChevronDown
                  class="advanced-chevron"
                  :size="18"
                  aria-hidden="true"
                />
              </summary>
              <form class="advanced-form" @submit.prevent="createAdvancedToken">
                <div class="advanced-warning">
                  这里会展示 API
                  权限名称，适合清楚第三方工具实际需要哪些权限的用户。
                </div>
                <label class="field-label" for="advanced-account"
                  >绑定游戏账号</label
                >
                <select
                  id="advanced-account"
                  v-model="customAccountId"
                  @change="customAccountChosen = true"
                  class="form-control"
                  :disabled="!accounts.length || creatingMode === 'advanced'"
                >
                  <option v-if="!accounts.length" value="">暂无可用账号</option>
                  <option
                    v-for="account in accounts"
                    :key="account.id"
                    :value="account.id"
                  >
                    {{ connectionAccountLabel(account) }}
                  </option>
                </select>

                <fieldset class="scope-fieldset">
                  <legend>这个工具可以做什么</legend>
                  <p v-if="permissionsLoading" class="permission-state">
                    正在加载可用权限…
                  </p>
                  <div
                    v-else-if="permissionError"
                    class="permission-state error"
                  >
                    {{ permissionError }}
                    <button
                      class="text-btn"
                      type="button"
                      @click="loadPermissions"
                    >
                      重新加载
                    </button>
                  </div>
                  <template v-else>
                    <div
                      v-for="group in permissionGroups"
                      :key="group.key"
                      class="scope-group"
                    >
                      <h4>{{ group.title }}</h4>
                      <label
                        v-for="permission in group.items"
                        :key="permission.scope"
                        class="scope-option"
                      >
                        <input
                          v-model="customScopes"
                          type="checkbox"
                          :value="permission.scope"
                        />
                        <span
                          ><b>{{ friendlyPermissionTitle(permission.scope) }}</b
                          ><small>{{ permissionMeta(permission) }}</small></span
                        >
                      </label>
                    </div>
                  </template>
                </fieldset>

                <label class="field-label" for="advanced-remark"
                  >连接名称 <span>可选</span></label
                >
                <input
                  id="advanced-remark"
                  v-model.trim="customRemark"
                  class="form-control"
                  autocomplete="off"
                  placeholder="例如：自建库存脚本"
                />
                <div class="panel-actions">
                  <button
                    class="act-btn primary"
                    type="submit"
                    :disabled="
                      creatingMode === 'advanced' ||
                      !customAccountId ||
                      !customScopes.length ||
                      permissionsLoading ||
                      !!permissionError
                    "
                  >
                    {{
                      creatingMode === "advanced"
                        ? "正在创建…"
                        : "创建 API 访问凭证"
                    }}
                  </button>
                </div>
              </form>
            </details>
            <p class="connection-safety"><ShieldCheck :size="15" aria-hidden="true" />连接码不是登录密码，请仅提供给你信任的工具。</p>
          </div>
          <AccountBackupCard id="backup-restore" :account="!accountsLoading && !accountLoadError ? currentAccount : undefined" />
          <IntegrationReaderConnection
            v-if="auth.userInfo?.id && canManageAnyFeedback(auth.adminAccess)"
            :key="'feedback-' + auth.userInfo.id"
            scope="feedback:read"
            :user-id="auth.userInfo.id"
          />
          <IntegrationReaderConnection
            v-if="auth.userInfo?.id && canReadDiagnostics"
            :key="'diagnostics-' + auth.userInfo.id"
            scope="diagnostics:read"
            :user-id="auth.userInfo.id"
          />
        </div>
      </section>

      <SiteFooter>
        <template #big
          >账号与连接码<br /><span>应用 · 账号 · 安全连接</span></template
        >
        <template #fine
          ><b>YuanHub</b> · 应用与数据连接<br />MaaYuan × 鸢BWiki × 辟雍学府 ×
          YuanAssist 共同搭建<br />连接码不是登录密码，请只填写到你信任的工具中</template
        >
      </SiteFooter>
    </main>
  </div>
</template>

<script setup>
import { copyText } from "../../utils/copyText.js";
import IntegrationReaderConnection from "../../components/IntegrationReaderConnection.vue";
import { ADMIN_PERMISSIONS, canManageAnyFeedback, hasPermission } from "../../utils/authPermissions.js";
import OperatorMatchConnection from "../../components/OperatorMatchConnection.vue";
import { TUTORIALS_ENABLED } from "../../config/features.js";
import { useOnboardingStore } from '../../stores/onboarding.js'
import { recordMaaYuanAction, refreshTutorialBusiness, tutorialBusiness } from '../../utils/onboardingTour.js'
import { useAccountListUpdates } from '../../store/accountList.js'
import '@/styles/page-header.css'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute } from "vue-router";
import {
  ArrowLeft,
  ArrowUpRight,
  Check,
  ChevronDown,
  Copy,
  ExternalLink,
  KeyRound,
  Link2,
  PackageOpen,
  Plus,
  ScanLine,
  ShieldCheck,
  Sparkles,
  TriangleAlert,
  X,
} from "@lucide/vue";
import IslandSidebar from "../../components/IslandSidebar.vue";
import OnboardingGuide from "../../components/OnboardingGuide.vue";
import TutorialEntry from "../../components/TutorialEntry.vue";
import SiteFooter from "../../components/SiteFooter.vue";
import { auth } from "../../store/auth.js";
import { beta } from "../../store/beta.js";
import AccountSwitcher from "../../components/AccountSwitcher.vue";
import AccountBackupCard from "../../components/account/AccountBackupCard.vue";
import GameAccountManager from "../../components/GameAccountManager.vue";
import { listAccounts } from "../../api/accounts.js";
import {
  deleteOpenApiToken,
  generateOpenApiToken,
  getOpenApiTokenSecret,
  getOpenApiPermissions,
  getOpenApiTokens,
  updateOpenApiTokenScopes,
} from "../../api/openApi.js";
import { activeAccount, normalizeAccountGame } from "../../store/activeAccount.js";
import { dialog } from "../../utils/dialog.js";
import {
  FALLBACK_DESCRIPTIONS as FALLBACK_SCOPES,
  MAAYUAN_REQUIRED_SCOPES,
  formatCreateTime as _formatCreateTime,
  hasEveryScope,
  mergeScopes,
  scopeDesc as _scopeDesc,
  scopeKeys,
} from "../../utils/openApiToken.js";

const MAAYUAN_INSTALL_URL = "https://maayuan.com/Started/Install.html";
const MAAYUAN_SYNC_TASKS = [
  { title: "上传库存", mode: "自动识别背包", option: "打开「同步到YuanHub」", icon: PackageOpen },
  { title: "上传密探采集结果", mode: "采集密探信息", option: "打开「同步至YuanHub」", icon: ScanLine },
  { title: "自动同步星石背包", mode: "星石背包整理", icon: Sparkles },
  {
    title: "读取密探养成状态",
    mode: "采集密探信息",
    option: "「仅更新养成中的密探」",
    mobileMode: "仅更新养成中的密探",
    icon: ShieldCheck,
    readOnly: true,
  },
];

const onboarding = useOnboardingStore();
const canReadDiagnostics = computed(() => {
  const access = auth.adminAccess;
  return access?.roles?.includes('MAAYUAN_DIAGNOSTICS_READER') || access?.superAdmin || access?.operatorAreas?.includes('MAAYUAN');
});
onboarding.initialize(String(auth.userInfo?.id || 'guest'));
const maaGuideActive = computed(() => onboarding.active && onboarding.tutorialTask === 'maayuan-first-sync' && onboarding.ownerId === String(auth.userInfo?.id || 'guest'));
const maaTutorialTarget = computed(() => {
  if (onboarding.tutorialTask !== 'maayuan-first-sync') return '';
  if (showMaaYuanConnect.value && ['maa_account', 'maa_create'].includes(onboarding.waitingFor)) return '#maayuan-tutorial-form';
  if (['maa_copy', 'maa_sync', 'verified'].includes(onboarding.waitingFor)) {
    if (newToken.value?.token_id === onboarding.maaYuan.connectionId) return '#maayuan-tutorial-copy';
    if (maaConnectionTutorialOutletId.value) return `[id="${maaConnectionTutorialOutletId.value}"]`;
    if (tokens.value.some(token => token.token_id === onboarding.maaYuan.connectionId)) return '#maayuan-tutorial-connection';
  }
  return '#maayuan-tutorial-start';
});
const tokens = ref([]);
const permissions = ref([]);
const accounts = ref([]);
const connectionGroups = computed(() => {
  const accountsById = new Map(accounts.value.map(account => [account.id, account]));
  const groups = new Map();
  // 列表已按创建时间倒序，首次遇到的连接决定该组的位置。
  for (const tokenItem of tokens.value) {
    const account = accountsById.get(tokenItem.account_id);
    const deleted = !account && tokenItem.account_name === "已删除账号";
    const key = deleted ? "deleted" : `account:${tokenItem.account_id}`;
    if (!groups.has(key)) {
      groups.set(key, {
        key,
        deleted,
        name: account?.name || tokenItem.account_name || tokenItem.account_id,
        game: account?.game,
        tokens: [],
      });
    }
    groups.get(key).tokens.push(tokenItem);
  }
  const deletedGroup = groups.get("deleted");
  groups.delete("deleted");
  return deletedGroup ? [...groups.values(), deletedGroup] : [...groups.values()];
});
const canCollapseConnectionGroups = computed(() => connectionGroups.value.length >= 2);
const collapsedConnectionGroups = ref(readCollapsedConnectionGroups(auth.userInfo?.id));
useAccountListUpdates(next => {
  invalidateAccountLoad();
  accounts.value = next;
});
const accountsLoading = ref(true);
const accountLoadError = ref("");
const loading = ref(false);
const permissionsLoading = ref(false);
const error = ref("");
const maaTutorialGroupKey = computed(() => {
  if (!maaGuideActive.value || loading.value || error.value) return "";
  if (!["maa_copy", "maa_sync", "verified"].includes(onboarding.waitingFor)) return "";
  const tokenId = onboarding.maaYuan.connectionId;
  const group = connectionGroups.value.find(group => group.tokens.some(token => token.token_id === tokenId));
  return group?.key || "";
});
const maaConnectionTutorialOutletId = computed(() => {
  const key = maaTutorialGroupKey.value;
  if (!key || isConnectionGroupCollapsed(key)) return "";
  return `maayuan-tutorial-connection-${encodeURIComponent(key)}-${encodeURIComponent(onboarding.maaYuan.connectionId)}`;
});
const permissionError = ref("");
const creatingMode = ref("");
const updatingTokenId = ref("");
const copyingTokenId = ref("");
const notice = ref("");
const noticeError = ref(false);
const recentFailures = ref([]);
let noticeTimer = null;
let layoutFrame = null;
let accountLoadVersion = 0;
let profileAlive = true;

const showMaaYuanConnect = ref(false);
const addingConnection = ref(false);
const connectionHeading = ref(null);
const addConnectionButton = ref(null);
let connectionManagerScroll = 0;
const maaAccountId = ref("");
const maaTrainingRun = ref(false);
const trainingRunScope = "operator:training-run:write";
const canPreviewTrainingRun = computed(() => auth.isLoggedIn && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.OPERATOR_TRAINING_RUN_USE));
watch([maaAccountId, showMaaYuanConnect], () => { maaTrainingRun.value = false; });
const customAccountId = ref("");
const maaAccountChosen = ref(false);
const customAccountChosen = ref(false);
const maaSelectedAccount = computed(() => accounts.value.find(account => account.id === maaAccountId.value));
const customScopes = ref([]);
watch(canPreviewTrainingRun, allowed => {
  if (allowed) return;
  maaTrainingRun.value = false;
  customScopes.value = customScopes.value.filter(scope => scope !== trainingRunScope);
}, { flush: "sync" });
const customRemark = ref("");
const newToken = ref(null);
const newTokenPanel = ref(null);
const newTokenKind = ref("maayuan");
const tokenCopied = ref(false);
const maaAccountSelect = ref(null);
const maaYuanConnectPanel = ref(null);
const route = useRoute();

const accountManagerView = ref("");
const currentAccount = computed(() => accounts.value.find(account => account.id === activeAccount.id));

function openAccountManager(view, event) {
  if (accountsLoading.value || accountLoadError.value || !beta.canUseBetaFeatures || accountManagerView.value) return;
  event.currentTarget.focus();
  accountManagerView.value = view;
}

const tokenCount = computed(function () {
  return tokens.value.length;
});
const busy = computed(function () {
  return (
    loading.value ||
    !!creatingMode.value ||
    !!updatingTokenId.value ||
    !!copyingTokenId.value
  );
});
const cameFromToday = computed(function () {
  return route.query.connect === "maayuan" && route.query.from === "today";
});
const permissionGroups = computed(function () {
  return [
    {
      key: "inventory",
      title: "库存数据",
      items: permissions.value.filter(function (permission) {
        return permission.scope.startsWith("inventory:");
      }),
    },
    {
      key: "operator",
      title: "密探数据",
      items: permissions.value.filter(function (permission) {
        return permission.scope.startsWith("operator:") && (canPreviewTrainingRun.value || permission.scope !== trainingRunScope);
      }),
    },
    {
      key: "star",
      title: "星石采集",
      items: permissions.value.filter(function (permission) {
        return permission.scope.startsWith("star:");
      }),
    },
    {
      key: "calendar",
      title: "活动日历",
      items: permissions.value.filter(function (permission) {
        return permission.scope.startsWith("calendar:");
      }),
    },
  ].filter(function (group) {
    return group.items.length;
  });
});

const FRIENDLY_PERMISSION_TITLES = {
  "inventory:read": "查看当前库存",
  "inventory:write": "导入并更新库存",
  "inventory:export": "下载完整库存备份",
  "operator:read": "查看当前密探数据与养成状态",
  "operator:write": "导入并更新密探数据",
  "operator:export": "下载完整密探备份",
  "operator:scan:write": "上传密探自动采集结果",
  "operator:daily-tasks:write": "在手机小组件中记录今日历练完成",
  "operator:training-run:write": "按储备方案自动刷历练",
  "star:sync:write": "完整星石扫描自动同步（重建背包）",
  "calendar:read": "查看活动日历与订阅",
};

function friendlyPermissionTitle(scope) {
  return FRIENDLY_PERMISSION_TITLES[scope] || scope;
}
function permissionMeta(permission) {
  const description =
    permission && permission.description ? permission.description.trim() : "";
  return description && description !== permission.scope
    ? description + " · " + permission.scope
    : permission.scope;
}
function scopeDesc(scope) {
  return (
    scopeKeys(scope)
      .map(function (key) {
        if (key === trainingRunScope && !canPreviewTrainingRun.value) return "自动刷历练（需管理员权限）";
        return (
          FRIENDLY_PERMISSION_TITLES[key] ||
          _scopeDesc([key], permissions.value, FALLBACK_SCOPES)
        );
      })
      .join("、") || "权限信息无法识别"
  );
}
function scopeSummary(scopes) {
  const keys = scopeKeys(scopes);
  if (!keys.length) return "权限信息无法识别";
  return scopeDesc(keys.slice(0, 2)) + (keys.length > 2 ? ` 等 ${keys.length} 项权限` : "");
}
function supportsMaaYuan(tokenItem) {
  return hasEveryScope(tokenItem && tokenItem.scopes, MAAYUAN_REQUIRED_SCOPES);
}
function canUpgradeForMaaYuan(tokenItem) {
  if (supportsMaaYuan(tokenItem)) return false;
  const scopes = scopeKeys(tokenItem.scopes);
  return ["inventory:write", "operator:scan:write", "star:sync:write"].some(scope => scopes.includes(scope));
}
function tokenLabel(tokenItem) {
  return tokenItem.remark || "自定义 API 连接";
}
function formatCreateTime(value) {
  return _formatCreateTime(value);
}

function toast(text, isError) {
  notice.value = text;
  noticeError.value = !!isError;
  if (noticeTimer) clearTimeout(noticeTimer);
  noticeTimer = null;
  if (isError) recentFailures.value = [text, ...recentFailures.value].slice(0, 5);
  else noticeTimer = setTimeout(dismissNotice, 4200);
}
function dismissNotice() { if (noticeTimer) clearTimeout(noticeTimer); noticeTimer = null; notice.value = ""; noticeError.value = false; }

function humanErr(err, fallback) {
  if (!err) return fallback;
  if (err.status === 429)
    return "这个账号的连接数量已达上限，请先停止一条不用的连接";
  const msg = err.message;
  if (!msg) return fallback;
  if (/Failed to fetch|NetworkError|fetch/i.test(msg))
    return "网络异常，请稍后重试";
  return msg;
}

function applyDefaultAccounts() {
  const defaultId = accounts.value.find(account => account.id === activeAccount.id)?.id || accounts.value[0]?.id || "";
  if (creatingMode.value !== "maayuan") {
    if (!accounts.value.some(account => account.id === maaAccountId.value)) maaAccountChosen.value = false;
    if (!maaAccountChosen.value) maaAccountId.value = maaGuideActive.value && !onboarding.maaYuan.accountId ? "" : defaultId;
  }
  if (creatingMode.value !== "advanced") {
    if (!accounts.value.some(account => account.id === customAccountId.value)) customAccountChosen.value = false;
    if (!customAccountChosen.value) customAccountId.value = defaultId;
  }
}

function connectionAccountLabel(account) {
  return account ? normalizeAccountGame(account.game) + " · " + account.name : "未选择游戏账号";
}

async function loadTokens() {
  const userId = auth.userInfo?.id;
  loading.value = true;
  error.value = "";
  try {
    const data = await getOpenApiTokens();
    if (userId !== auth.userInfo?.id) return;
    tokens.value = Array.isArray(data) ? data : [];
  } catch (err) {
    if (userId === auth.userInfo?.id) error.value = humanErr(err, "连接列表加载失败，请稍后重试");
  } finally {
    loading.value = false;
  }
}

function invalidateAccountLoad() {
  accountLoadVersion++;
  accountsLoading.value = false;
  accountLoadError.value = "";
}

async function loadAccounts() {
  const version = ++accountLoadVersion;
  const ownerId = auth.userInfo?.id;
  const isCurrent = () => profileAlive && version === accountLoadVersion && ownerId === auth.userInfo?.id;
  if (!beta.canUseBetaFeatures) {
    accounts.value = []; accountsLoading.value = false;
    accountLoadError.value = "云端游戏账号需先取得内测资格；现有连接仍可查看和撤销。";
    return;
  }
  accountsLoading.value = true;
  accountLoadError.value = "";
  try {
    const data = await listAccounts(ownerId);
    if (!isCurrent()) return;
    accounts.value = Array.isArray(data) ? data : [];
    activeAccount.syncAccounts(accounts.value);
    if (!accounts.value.some(function (account) { return account.id === activeAccount.id; })) {
      activeAccount.set(accounts.value[0] && accounts.value[0].id);
    }
  } catch (err) {
    if (!isCurrent()) return;
    accounts.value = [];
    accountLoadError.value = humanErr(err, "游戏账号加载失败，请重新加载");
  } finally {
    if (isCurrent()) {
      accountsLoading.value = false;
      applyDefaultAccounts();
    }
  }
}

async function loadPermissions() {
  permissionsLoading.value = true;
  permissionError.value = "";
  try {
    const data = await getOpenApiPermissions();
    permissions.value = Array.isArray(data) ? data : [];
    if (!permissions.value.length)
      permissionError.value = "暂时无法取得可用权限，请重新加载";
  } catch (err) {
    permissions.value = [];
    permissionError.value = humanErr(err, "权限列表加载失败，请重新加载");
  } finally {
    permissionsLoading.value = false;
  }
}

function beginMaaYuanTutorial(connection) {
  if (!TUTORIALS_ENABLED) return;
  onboarding.initialize(String(auth.userInfo?.id || 'guest'));
  if (connection && connection.token_id !== onboarding.maaYuan.connectionId) onboarding.setMaaYuanCheckpoint({ connectionId: connection.token_id, accountId: connection.account_id, phase: 'token-created' });
  onboarding.start('maayuan-first-sync');
  tutorialBusiness.maaFormOpen = showMaaYuanConnect.value;
  if (showMaaYuanConnect.value && !onboarding.maaYuan.connectionId && !onboarding.maaYuan.accountId) {
    if (maaAccountChosen.value && maaAccountId.value) recordMaaYuanAction('account', { accountId: maaAccountId.value });
    else maaAccountId.value = '';
  }
  void refreshTutorialBusiness();
}

function chooseMaaAccount() {
  maaAccountChosen.value = true;
  recordMaaYuanAction('account', { accountId: maaAccountId.value });
}

function closeMaaYuanForm() {
  showMaaYuanConnect.value = false;
  recordMaaYuanAction('connect', { open: false });
}

async function openConnectionSetup() {
  connectionManagerScroll = window.scrollY;
  addingConnection.value = true;
  await nextTick();
  connectionHeading.value?.scrollIntoView({ block: 'start', behavior: 'auto' });
  connectionHeading.value?.focus({ preventScroll: true });
}

async function showConnectionManager() {
  addingConnection.value = false;
  await nextTick();
  window.scrollTo({ top: connectionManagerScroll, behavior: 'auto' });
  addConnectionButton.value?.focus({ preventScroll: true });
}

function openMaaYuanConnect() {
  if (!beta.canUseBetaFeatures) { toast("请先前往内测页面确认体验资格。", true); return; }
  showMaaYuanConnect.value = !showMaaYuanConnect.value;
  if (showMaaYuanConnect.value) {
    addingConnection.value = true;
    applyDefaultAccounts();
    if (maaGuideActive.value && !onboarding.maaYuan.accountId) maaAccountId.value = "";
    void nextTick(() => {
      maaAccountSelect.value?.scrollIntoView({ block: 'center', behavior: 'auto' });
      maaAccountSelect.value?.focus({ preventScroll: true });
    });
  }
  recordMaaYuanAction('connect', { open: showMaaYuanConnect.value });
}

async function revealMaaYuanConnect() {
  if (!beta.canUseBetaFeatures) return;
  addingConnection.value = true;
  showMaaYuanConnect.value = true;
  applyDefaultAccounts();
  await nextTick();

  const panel = maaYuanConnectPanel.value;
  if (!panel) return;
  const reduceMotion = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
  panel.scrollIntoView({ behavior: reduceMotion ? "auto" : "smooth", block: "start" });
  (maaAccountSelect.value || panel).focus({ preventScroll: true });
}

async function openMaaYuanFromRoute() {
  if (route.query.connect === "maayuan") await revealMaaYuanConnect();
}

function connectionGroupListId(key) {
  return `profile-connection-group-${encodeURIComponent(key)}`;
}

function collapsedConnectionGroupsStorageKey(userId) {
  return `yuanhub:profile:collapsed-connection-groups:${userId}`;
}

function readCollapsedConnectionGroups(userId) {
  if (!userId) return new Set();
  try {
    const keys = JSON.parse(localStorage.getItem(collapsedConnectionGroupsStorageKey(userId)));
    if (Array.isArray(keys)) return new Set(keys.filter(key => typeof key === "string"));
  } catch {
    // 存储不可用或内容损坏时默认展开。
  }
  return new Set();
}

function isConnectionGroupCollapsed(key) {
  return canCollapseConnectionGroups.value && collapsedConnectionGroups.value.has(key);
}

function setConnectionGroupCollapsed(key, collapsed) {
  const keys = collapsedConnectionGroups.value;
  if (keys.has(key) === collapsed) return;
  if (collapsed) keys.add(key);
  else keys.delete(key);
  const userId = auth.userInfo?.id;
  if (!userId) return;
  try {
    localStorage.setItem(collapsedConnectionGroupsStorageKey(userId), JSON.stringify([...keys]));
  } catch {
    // 存储不可用时仍可在当前页面折叠。
  }
}

function toggleConnectionGroup(key) {
  if (canCollapseConnectionGroups.value) setConnectionGroupCollapsed(key, !isConnectionGroupCollapsed(key));
}

function showCreatedToken(created, kind, accountId) {
  if (created?.token_id) setConnectionGroupCollapsed(`account:${accountId}`, false);
  newToken.value = created || null;
  newTokenKind.value = kind;
  tokenCopied.value = false;
}

async function focusCreatedToken() {
  await nextTick();
  const panel = newTokenPanel.value;
  if (!panel) return;
  const reduceMotion =
    window.matchMedia &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  panel.scrollIntoView({
    behavior: reduceMotion ? "auto" : "smooth",
    block: "start",
  });
  panel.focus({ preventScroll: true });
}

function keepFocusedTokenVisible() {
  const panel = newTokenPanel.value;
  if (!panel || document.activeElement !== panel) return;
  if (layoutFrame) cancelAnimationFrame(layoutFrame);
  layoutFrame = requestAnimationFrame(function () {
    panel.scrollIntoView({ behavior: "auto", block: "start" });
  });
}

async function createMaaYuanConnection() {
  if (!beta.canUseBetaFeatures) { toast("请先前往内测页面确认体验资格。", true); return; }
  if (creatingMode.value) return;
  if (!maaAccountId.value) {
    toast("请先选择数据要保存到哪个游戏账号", true);
    return;
  }
  creatingMode.value = "maayuan";
  const userId = auth.userInfo?.id;
  const targetAccountId = maaAccountId.value;
  try {
    const created = await generateOpenApiToken({
      accountId: maaAccountId.value,
      scopes: maaTrainingRun.value ? [...MAAYUAN_REQUIRED_SCOPES, trainingRunScope] : MAAYUAN_REQUIRED_SCOPES.slice(),
      remark: "MaaYuan",
    });
    if (userId !== auth.userInfo?.id) return;
    if (!created?.token_id || typeof created.token !== 'string' || !created.token || (created.account_id && created.account_id !== targetAccountId)) throw new Error('连接码响应无效，请重新读取现有连接');
    showCreatedToken(created, "maayuan", targetAccountId);
    recordMaaYuanAction('created', { connectionId: created.token_id, accountId: targetAccountId });
    showMaaYuanConnect.value = false;
    addingConnection.value = false;
    await focusCreatedToken();
    if (userId !== auth.userInfo?.id) return;
    toast("MaaYuan 连接码已创建");
    await loadTokens();
  } catch (err) {
    if (userId === auth.userInfo?.id) {
      maaAccountId.value = targetAccountId;
      maaAccountChosen.value = true;
      toast(humanErr(err, "MaaYuan 连接码创建失败"), true);
    }
  } finally {
    creatingMode.value = "";
    applyDefaultAccounts();
  }
}

async function createAdvancedToken() {
  if (!beta.canUseBetaFeatures) { toast("请先前往内测页面确认体验资格。", true); return; }
  if (creatingMode.value) return;
  if (!customAccountId.value) {
    toast("请先选择要绑定的游戏账号", true);
    return;
  }
  if (!customScopes.value.length) {
    toast("请至少选择一项权限", true);
    return;
  }
  creatingMode.value = "advanced";
  const userId = auth.userInfo?.id;
  const targetAccountId = customAccountId.value;
  try {
    const created = await generateOpenApiToken({
      accountId: customAccountId.value,
      scopes: customScopes.value.slice(),
      remark: customRemark.value || null,
    });
    if (userId !== auth.userInfo?.id) return;
    showCreatedToken(created, "advanced", targetAccountId);
    addingConnection.value = false;
    await focusCreatedToken();
    if (userId !== auth.userInfo?.id) return;
    customScopes.value = [];
    customRemark.value = "";
    toast("API 访问凭证已创建");
    await loadTokens();
  } catch (err) {
    if (userId === auth.userInfo?.id) {
      customAccountId.value = targetAccountId;
      customAccountChosen.value = true;
      toast(humanErr(err, "API 访问凭证创建失败"), true);
    }
  } finally {
    creatingMode.value = "";
    applyDefaultAccounts();
  }
}

async function changeTrainingPermission(tokenItem, event) {
  const enabled = event.target.checked;
  event.target.checked = !enabled;
  if (busy.value || !beta.canUseBetaFeatures || !canPreviewTrainingRun.value) return;
  const owner = auth.userInfo?.id;
  const scopes = scopeKeys(tokenItem.scopes);
  const next = enabled ? mergeScopes(scopes, trainingRunScope) : scopes.filter(scope => scope !== trainingRunScope);
  if (!next.length) { toast("这是连接的唯一权限，如需撤销请停止连接。", true); return; }
  const action = enabled ? "允许" : "撤销";
  if (!await dialog.confirm({
    title: action + "自动刷历练权限？",
    message: "将更新「" + (tokenItem.account_name || tokenItem.account_id) + "」的「" + tokenLabel(tokenItem) + "」连接码。",
    confirmText: action
  }) || owner !== auth.userInfo?.id || !canPreviewTrainingRun.value) return;
  updatingTokenId.value = tokenItem.token_id;
  try {
    await updateOpenApiTokenScopes(tokenItem.token_id, next);
    if (owner !== auth.userInfo?.id) return;
    await loadTokens();
    toast("自动刷历练权限已更新");
  } catch (err) {
    if (owner === auth.userInfo?.id) toast(humanErr(err, "权限更新失败，请稍后重试"), true);
  } finally {
    updatingTokenId.value = "";
  }
}

async function upgradeForMaaYuan(tokenItem) {
  if (!beta.canUseBetaFeatures) { toast("请先前往内测页面确认体验资格。", true); return; }
  const id = tokenItem && tokenItem.token_id;
  if (!id || updatingTokenId.value) return;
  const ownerId = auth.userInfo?.id;
  const nextScopes = mergeScopes(tokenItem.scopes, MAAYUAN_REQUIRED_SCOPES);
  const label = tokenLabel(tokenItem);
  if (!(await dialog.confirm({
      title: "补齐 MaaYuan 权限",
      message: "将为“" +
        label +
        "”补齐 MaaYuan 的库存上传、密探采集上传、密探读取和星石截图上传权限。连接码不会变化，原有权限也会保留。",
      type: "danger",
      confirmText: "补齐权限",
    })) || auth.userInfo?.id !== ownerId) return;
  updatingTokenId.value = id;
  try {
    await updateOpenApiTokenScopes(id, nextScopes);
    toast("MaaYuan 权限已补全，原连接码无需重新填写");
    await loadTokens();
  } catch (err) {
    toast(humanErr(err, "权限更新失败，请稍后重试"), true);
  } finally {
    updatingTokenId.value = "";
  }
}

async function removeToken(tokenItem) {
  const id = tokenItem && tokenItem.token_id;
  if (!id) return;
  const label = tokenLabel(tokenItem);
  const account = tokenItem.account_name || tokenItem.account_id;
  const ownerId = auth.userInfo?.id;
  if (!(await dialog.confirm({
      title: "停止连接",
      message: "停止“" +
        label +
        "”访问“" +
        account +
        "”后，使用这条连接码的工具将立即无法继续上传或读取数据。",
      type: "danger",
      confirmText: "停止连接",
    })) || auth.userInfo?.id !== ownerId) return;
  try {
    await deleteOpenApiToken(id);
    toast("连接已停止");
    await loadTokens();
  } catch (err) {
    toast(humanErr(err, "停止连接失败，请稍后重试"), true);
  }
}

async function copyExistingToken(tokenItem) {
  const id = tokenItem?.token_id;
  if (!id || copyingTokenId.value) return;
  const ownerId = auth.userInfo?.id;
  copyingTokenId.value = id;
  try {
    const tokenPromise = getOpenApiTokenSecret(id).then(function (result) {
      if (auth.userInfo?.id !== ownerId) throw new Error("登录用户已切换");
      if (typeof result?.token !== "string" || !result.token) throw new Error("连接码响应无效");
      return result.token;
    });
    if (
      navigator.clipboard &&
      typeof navigator.clipboard.write === "function" &&
      typeof ClipboardItem === "function"
    ) {
      try {
        // WebKit 会在 await 后失去剪贴板所需的用户手势；先启动写入，再异步提供连接码。
        await navigator.clipboard.write([
          new ClipboardItem({
            "text/plain": tokenPromise.then(
              token => new Blob([token], { type: "text/plain" }),
            ),
          }),
        ]);
        await tokenPromise;
        if (auth.userInfo?.id !== ownerId) return;
        recordMaaYuanAction('copied', { connectionId: id, accountId: tokenItem.account_id });
        toast("连接码已复制");
        return;
      } catch (_clipboardError) {
        if (auth.userInfo?.id !== ownerId) return;
      }
    }
    const token = await tokenPromise;
    if (auth.userInfo?.id !== ownerId) return;
    if (await copyToken(token, true)) recordMaaYuanAction('copied', { connectionId: id, accountId: tokenItem.account_id });
  } catch (err) {
    if (auth.userInfo?.id === ownerId) toast(humanErr(err, "连接码复制失败"), true);
  } finally {
    copyingTokenId.value = "";
  }
}

async function copyToken(token, existing = false) {
  const ownerId = auth.userInfo?.id;
  const connectionId = newToken.value?.token_id;
  const accountId = newToken.value?.account_id || maaAccountId.value;
  try {
    await copyText(token);
  } catch (_err) {
    toast(existing ? "复制失败，请检查剪贴板权限" : "复制失败，请手动选择连接码复制", true);
    return false;
  }
  if (auth.userInfo?.id !== ownerId || !profileAlive) return false;
  if (!existing) {
    tokenCopied.value = true;
    if (newTokenKind.value === 'maayuan') recordMaaYuanAction('copied', { connectionId, accountId });
  }
  toast(existing ? "连接码已复制" : "连接码已复制，可以去 MaaYuan 中粘贴了");
  return true;
}

function finishNewToken() {
  newToken.value = null;
  tokenCopied.value = false;
}

watch(() => beta.canUseBetaFeatures, () => {
  if (!beta.canUseBetaFeatures) { showMaaYuanConnect.value = false; newToken.value = null; accountManagerView.value = ""; }
  void loadAccounts();
});
watch(() => auth.userInfo?.id, userId => {
  collapsedConnectionGroups.value = readCollapsedConnectionGroups(userId);
  accountLoadVersion++;
  accounts.value = [];
  accountManagerView.value = "";
  addingConnection.value = false;
  showMaaYuanConnect.value = false;
  dismissNotice(); recentFailures.value = []; newToken.value = null;
  tokens.value = [];
  onboarding.initialize(String(auth.userInfo?.id || 'guest'));
  void loadAccounts();
}, { flush: "sync" });
watch([accounts, () => activeAccount.id], function () {
  applyDefaultAccounts();
});
if (TUTORIALS_ENABLED) {
  watch([maaTutorialGroupKey, () => onboarding.maaYuan.connectionId, () => onboarding.waitingFor, addingConnection], ([key]) => {
    if (key) setConnectionGroupCollapsed(key, false);
  }, { immediate: true });
  watch([maaTutorialTarget, () => onboarding.waitingFor, addingConnection], async ([target, step]) => {
    if (step !== "maa_copy" || !maaConnectionTutorialOutletId.value || target === "#maayuan-tutorial-copy") return;
    await nextTick();
    if (target !== maaTutorialTarget.value || onboarding.waitingFor !== step) return;
    document.getElementById(maaConnectionTutorialOutletId.value)?.closest(".token-item")?.scrollIntoView({ block: "nearest" });
  }, { flush: "post" });
}
watch(
  () => route.query.connect,
  function (value) {
    if (value === "maayuan") void openMaaYuanFromRoute();
  },
);
onMounted(function () {
  window.addEventListener("resize", keepFocusedTokenVisible);
  Promise.all([loadPermissions(), loadTokens()]);
  void beta.loadMe().then(async function () {
    await loadAccounts();
    await openMaaYuanFromRoute();
  });
});
onBeforeUnmount(function () {
  profileAlive = false;
  tutorialBusiness.maaFormOpen = false;
  accountLoadVersion++;
  window.removeEventListener("resize", keepFocusedTokenVisible);
  if (layoutFrame) cancelAnimationFrame(layoutFrame);
  if (noticeTimer) clearTimeout(noticeTimer);
});
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.mobile-connection-back, .mobile-add-connection, .mobile-connection-title, .mobile-connection-hint, .connection-permissions { display: none; }
.scan-impact { margin-top: 16px; padding: 14px; border: 1px solid var(--theme-danger-text, var(--rouge)); border-radius: 12px; background: var(--surface); color: var(--theme-danger-text, var(--rouge)); font-size: 13px; line-height: 1.7; }
.scan-impact p { margin: 0; }
.scan-impact p:first-child { display: flex; align-items: center; gap: 7px; margin-bottom: 4px; }
.scan-impact svg { flex: none; }
.tutorial-target { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
.maayuan-other-tasks summary, details.paste-steps summary { cursor: pointer; }
.connection-safety { color: var(--ink-60); }
.account-summary-copy h2 { color: var(--theme-strong-text, var(--tea)); }
.account-summary-copy p { color: var(--ink-60); }
.account-summary-copy .account-summary-current { color: var(--ink); }
.account-summary-error p { color: var(--theme-danger-text, var(--rouge)); }
.account-summary-manage:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.section-kicker {
  color: var(--theme-accent-text, var(--accent-strong));
}
.connection-card {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 24px;
}
.card-head h2 {
  color: var(--ink);
}
.card-sub {
  color: var(--ink-60);
}
.app-pass {
  background: linear-gradient(135deg, var(--cream), var(--surface));
  border: 1.5px solid var(--line);
  border-radius: 22px;
}
.app-pass::after {
  content: none;
  color: var(--theme-muted, rgba(73, 59, 44, 0.045));
  pointer-events: none;
}
.app-seal {
  background: var(--yellow);
  border: 1px solid var(--line);
  border-radius: 28px 28px 28px 10px;
}
.brand-outline {
  color: var(--theme-info-text, var(--brand-blue));
  border: 1.5px solid var(--brand-blue);
  border-radius: 7px;
}
.app-guide {
  color: var(--ink-60);
}
.app-seal {
  transform: rotate(-2deg);
}
.app-seal img {
  transform: rotate(2deg);
}
.app-title-row h3 {
  font-family: var(--font-s);
  font-weight: 900;
}
.brand-outline {
  font-weight: 800;
}
.app-code-slot {
  border-radius: 6px;
  background: var(--paper);
  color: var(--ink);
  font-weight: 800;
}
.app-task-map {
  list-style: none;
}
.app-task {
  border: 1px solid var(--theme-wash-strong, transparent);
  border-radius: 14px;
  background: var(--paper);
  color: var(--ink);
}
.app-task.no-read {
  border-color: var(--theme-success-line, transparent);
  background: var(--theme-success-wash, rgba(191, 220, 192, 0.45));
}
.app-task-head {
  font-weight: 800;
}
.no-read .app-task-head svg {
  color: var(--theme-success-text, var(--ink));
}
.app-task-role {
  border-radius: 999px;
  background: var(--surface);
  color: var(--theme-success-text, var(--tea));
}
.app-task-path {
  font-weight: 700;
}
.app-task-option {
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
  color: var(--ink-60);
}
.app-install-link {
  color: var(--ink-60);
  font-weight: 600;
  text-decoration: none;
}
.app-install-cta {
  color: var(--theme-accent-text, var(--accent-strong));
  font-weight: 800;
  text-decoration: underline;
  text-underline-offset: 3px;
}
.app-install-link:hover .app-install-cta {
  color: var(--ink);
}
.app-pass .app-narrow {
  display: none;
}
.connect-panel {
  background: var(--paper);
  border: 1px solid var(--line);
  border-radius: 20px;
}
.panel-title h3 {
  color: var(--ink);
}
.panel-title p {
  color: var(--ink-60);
}
.today-connect-note {
  border: 1px solid var(--theme-line, rgba(215, 137, 53, 0.24));
  border-radius: 10px;
  background: var(--theme-wash, rgba(239, 210, 142, 0.14));
  color: var(--ink-60);
}
.step-mark {
  background: var(--tea);
  border-radius: 9px;
  color: var(--on-strong);
}
.grant-title {
  border-top: 1px dashed var(--line);
}
.field-label {
  color: var(--ink);
}
.field-label span {
  color: var(--ink-60);
}
.form-control {
  color: var(--ink);
  background: var(--surface);
  border: 1.5px solid var(--line);
  border-radius: 11px;
}
.form-control:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
.field-help {
  color: var(--ink-60);
}
.field-help a {
  color: var(--theme-accent-text, var(--accent-strong));
  text-underline-offset: 3px;
}
.account-inline-state {
  color: var(--ink-60);
  background: var(--surface);
  border: 1px dashed var(--line);
  border-radius: 12px;
}
.account-inline-state.error {
  color: var(--theme-danger-text, var(--rouge));
  border-color: var(--theme-danger-line, rgba(166, 81, 74, 0.35));
}
.quick-account {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 14px;
}
.quick-account-heading h4 {
  color: var(--ink);
}
.quick-account-heading p {
  color: var(--ink-60);
}
.game-choice {
  border: 0;
}
.game-choice legend {
  color: var(--ink);
}
.game-options label {
  color: var(--ink-60);
  background: var(--paper);
  border: 1.5px solid var(--line);
  border-radius: 10px;
  cursor: pointer;
  transition:
    color 0.2s var(--ease),
    background-color 0.2s var(--ease),
    border-color 0.2s var(--ease);
}
.game-options label.selected {
  color: var(--ink);
  background: var(--yellow);
  border-color: var(--yellow-deep);
}
.game-options label:focus-within {
  outline: 3px solid var(--theme-info-line, rgba(91, 106, 140, 0.3));
  outline-offset: 2px;
}
.game-options input {
  opacity: 0;
}
.game-options input:disabled + span {
  opacity: 0.5;
}
.field-error {
  color: var(--theme-danger-text, var(--rouge));
}
.grant-column {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 14px;
}
.grant-column h4 {
  color: var(--ink);
}
.grant-column p {
  color: var(--ink-60);
}
.grant-column.allow p svg {
  color: var(--theme-accent-text, var(--accent-strong));
}
.grant-column.deny p svg {
  color: var(--theme-info-text, var(--brand-blue));
}
.stable-token-note {
  color: var(--ink);
  background: var(--theme-wash-strong, rgba(239, 210, 142, 0.45));
  border-radius: 11px;
}
.act-btn {
  color: var(--ink);
  background: var(--paper);
  border: 1.5px solid var(--line);
  border-radius: 999px;
  cursor: pointer;
  transition:
    color 0.3s var(--ease),
    background-color 0.3s var(--ease),
    border-color 0.3s var(--ease),
    transform 0.3s var(--ease);
}
.act-btn.primary {
  color: var(--on-strong);
  background: var(--tea);
  border-color: transparent;
}
.act-btn.primary:hover:not(:disabled) {
  color: var(--on-strong);
  background: var(--accent);
}
.act-btn.ghost:hover:not(:disabled) {
  color: var(--ink);
  background: var(--cream);
  border-color: var(--ink);
}
.act-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.new-token {
  background: var(--yellow);
  border: 1px solid var(--theme-line, rgba(73, 59, 44, 0.14));
  border-radius: 18px;
}
.new-token:focus {
  outline: 3px solid var(--theme-line, rgba(215, 137, 53, 0.55));
  outline-offset: 3px;
}
.success-icon {
  color: var(--on-strong);
  background: var(--tea);
  border-radius: 11px;
}
.success-heading h3 {
  color: var(--ink);
}
.success-heading p {
  color: var(--ink-60);
}
.paste-steps li {
  color: var(--ink);
  background: var(--theme-surface, rgba(255, 253, 246, 0.68));
  border-radius: 10px;
}
.paste-step-copy small {
  color: var(--ink-60);
}
.paste-steps li span {
  color: var(--on-strong);
  background: var(--tea);
  border-radius: 50%;
}
.nt-code {
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 10px;
}
.nt-footer {
  color: var(--ink-60);
}
.text-btn {
  color: var(--theme-accent-text, var(--accent-strong));
  background: transparent;
  border: 0;
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 4px;
}
.notice-line {
  color: var(--ink);
  background: var(--yellow);
  border-radius: 12px;
}
.notice-line button { border: 0; background: transparent; color: inherit; cursor: pointer; }
.failure-history { color: var(--ink-60); }
.failure-history summary { cursor: pointer; }
.notice-line.err {
  color: var(--theme-danger-text, var(--rouge));
  background: var(--theme-danger-wash, rgba(166, 81, 74, 0.14));
}
.connections-section {
  border-top: 0;
}
.subsection-head h3 {
  color: var(--ink);
}
.connection-count {
  color: var(--ink-60);
}
.state {
  color: var(--ink-60);
  background: var(--surface);
  border: 1.5px dashed var(--line);
  border-radius: 18px;
}
.state.err {
  color: var(--ink-60);
}
.state .link {
  color: var(--theme-accent-text, var(--accent-strong));
  background: transparent;
  border: 0;
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 3px;
}
.empty-state strong {
  color: var(--ink);
}
.token-item {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 16px;
  transition:
    border-color 0.3s var(--ease),
    box-shadow 0.35s var(--ease),
    transform 0.35s var(--ease);
}
.token-item:hover {
  border-color: var(--theme-line, rgba(73, 59, 44, 0.24));
  box-shadow: 0 16px 30px -24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.3);
}
.connection-icon {
  color: var(--ink-60);
  background: var(--paper);
  border: 1px solid var(--line);
  border-radius: 14px;
}
.connection-icon.maayuan {
  background: var(--yellow);
}
.connection-group-heading,
.connection-title-row h5 {
  color: var(--ink);
  overflow-wrap: anywhere;
}
.connection-group-label {
  display: flex;
  align-items: center;
  gap: 8px;
}
.connection-group-label-content {
  flex: 1;
  min-width: 0;
}
.connection-group-toggle {
  width: 100%;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  text-align: start;
  cursor: pointer;
}
.connection-group-toggle:hover {
  color: var(--theme-accent-text, var(--accent-strong));
}
.connection-group-toggle:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 3px;
}
.connection-group-chevron {
  flex: none;
  color: var(--ink-60);
}
.connection-group-toggle[aria-expanded="false"] .connection-group-chevron {
  transform: rotate(-90deg);
}
.status-tag {
  color: var(--ink-60);
  background: var(--paper);
  border-radius: 6px;
}
.status-tag.ready {
  color: var(--theme-accent-text, var(--accent-strong));
  background: var(--theme-wash-strong, rgba(239, 210, 142, 0.58));
}
.connection-group-count {
  color: var(--ink-60);
  font-size: 12px;
  font-weight: 400;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.status-tag.connection-game {
  white-space: nowrap;
}
.status-tag.connection-game.is-daihao {
  color: var(--tea);
  background: color-mix(in srgb, var(--tea) 12%, transparent);
}
.status-tag.connection-game.is-ruyuan {
  color: var(--slate-deep);
  background: color-mix(in srgb, var(--slate) 14%, transparent);
}
.connection-scope {
  color: var(--ink-60);
}
.connection-created {
  color: var(--ink-60);
}
.connection-code-hint {
  color: var(--ink-60);
  font-size: 12px;
  font-weight: 400;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.t-btn {
  color: var(--ink-60);
  background: transparent;
  border: 1.5px solid var(--line);
  border-radius: 10px;
  cursor: pointer;
  transition:
    color 0.3s var(--ease),
    background-color 0.3s var(--ease),
    border-color 0.3s var(--ease);
}
.t-btn.copy {
  color: var(--ink);
  background: var(--surface);
  border-color: var(--line);
}
.t-btn.copy:hover:not(:disabled) {
  color: var(--on-strong);
  background: var(--accent);
  border-color: var(--accent);
}
.t-btn.update {
  color: var(--theme-accent-text, var(--accent-strong));
  background: transparent;
  border-color: transparent;
}
.t-btn.update:hover:not(:disabled) {
  background: var(--yellow);
  border-color: var(--yellow-deep);
}
.t-btn.del { color: var(--theme-danger-text, var(--rouge)); border-color: transparent; }
.t-btn.del:hover:not(:disabled) {
  color: var(--theme-danger-text, var(--rouge));
  border-color: var(--rouge);
}
.t-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.advanced-zone {
  border: 1px solid var(--line);
  border-radius: 16px;
  background: var(--cream);
}
.advanced-zone > summary {
  cursor: pointer;
}
.advanced-icon {
  color: var(--theme-info-text, var(--brand-blue));
  border: 1.5px solid var(--brand-blue);
  border-radius: 12px;
}
.advanced-zone summary b {
  color: var(--ink);
}
.advanced-zone summary small {
  color: var(--ink-60);
}
.advanced-chevron {
  color: var(--ink-35);
  transition: transform 0.25s var(--ease);
}
.advanced-form {
  border-top: 1px dashed var(--line);
}
.advanced-warning {
  color: var(--ink-60);
  background: var(--paper);
  border-radius: 10px;
}
.scope-fieldset {
  border: 0;
}
.scope-fieldset legend {
  color: var(--ink);
}
.scope-group h4 {
  color: var(--ink-60);
}
.scope-option {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 11px;
  cursor: pointer;
}
.scope-option:has(input:checked) {
  background: var(--theme-wash-strong, rgba(239, 210, 142, 0.32));
  border-color: var(--yellow-deep);
}
.scope-option input {
  accent-color: var(--accent);
}
.scope-option b {
  color: var(--ink);
}
.scope-option small {
  color: var(--ink-60);
}
.permission-state {
  color: var(--ink-60);
  background: var(--surface);
  border: 1px dashed var(--line);
  border-radius: 11px;
}
.permission-state.error {
  color: var(--theme-danger-text, var(--rouge));
}

@media (max-width: 640px) {
  .connection-card {
    border-radius: 20px;
  }
  .connection-icon {
    border-radius: 12px;
  }
}
</style>
<style scoped src="./profilePageDesktop.css"></style>
<style scoped src="./profilePageMobile.css"></style>
