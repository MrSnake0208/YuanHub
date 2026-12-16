<template>
  <div class="page-profile">
    <IslandSidebar />

    <main id="main-content" class="profile-main">
      <header class="page-header page-header--mobile-context">
        <div class="wrap profile-wrap">
          <section class="game-account-summary" aria-label="游戏账号" :aria-busy="accountsLoading">
            <span id="game-accounts" class="account-summary-anchor" aria-hidden="true" />
            <div class="profile-title-row">
              <h1 class="page-header-title">账号与连接码</h1>
              <AccountSwitcher v-if="accounts.length && !accountBlockedReason" :accounts="accounts"
                :account-id="activeAccount.id" :loading="accountsLoading" :disabled="busy || !beta.canUseBetaFeatures" />
            </div>
            <div v-if="accountsLoading || accountBlockedReason || !currentAccount" class="account-summary-copy">
              <p v-if="accountsLoading" role="status">正在读取游戏账号…</p>
              <div v-else-if="!beta.canUseBetaFeatures" class="account-summary-beta">
                <p>云端游戏账号和连接码需要内测资格，现有连接仍可查看和撤销。</p>
                <router-link class="account-summary-beta-link touch-target" :to="betaLanding">去领取资格</router-link>
              </div>
              <div v-else-if="accountLoadError" class="account-summary-error" role="alert">
                <p>{{ accountLoadError }}</p>
                <button class="text-btn" type="button" @click="loadAccounts">重试</button>
              </div>
              <template v-else-if="accounts.length">
                <p v-if="!currentAccount">尚未选择当前账号</p>
              </template>
              <p v-else>尚未创建游戏账号</p>
            </div>
            <button class="account-summary-manage" :class="{ 'account-summary-manage-existing': accounts.length > 0 }" type="button"
              aria-haspopup="dialog" :aria-expanded="!!accountManagerView" :disabled="accountsLoading || !!accountBlockedReason"
              @click="openAccountManager(accounts.length ? 'list' : 'create', $event)">
              {{ accountsLoading || accountBlockedReason || accounts.length ? '管理游戏账号' : '创建游戏账号' }}
            </button>
          </section>
        </div>
      </header>

      <div class="wrap profile-wrap profile-content">
        <section class="conn-card" aria-labelledby="connect-apps-heading" :aria-busy="initialTokenLoad">
          <header class="conn-card-head">
            <h2 id="connect-apps-heading" tabindex="-1">连接应用</h2>
            <p class="conn-safety-line">
              <ShieldCheck :size="14" aria-hidden="true" />连接码不是登录密码，请仅提供给你信任的工具。
            </p>
          </header>
          <p v-if="!connectionsAllowed" class="app-desc" role="status">连接暂不可用。仍可查看、收窄权限或停止现有连接。</p>
          <p v-else-if="!syncAllowed" class="app-desc" role="status">
            {{ !instanceAllows('dataSync') ? '上传同步已暂停或暂时无法确认。' : '下载暂不可用，需要读取档案的同步操作已暂停。' }}
          </p>
          <details v-if="canReviewTraining" class="failures-bar" @toggle="toggleReviews">
            <summary class="failures-summary">核对联动批次</summary>
            <div class="failures-body">
              <p v-if="reviewError" role="alert">{{ reviewError }} <button type="button" @click="loadReviews">重试</button></p>
              <p v-else-if="reviewLoading" role="status">正在核对联动批次…</p>
              <p v-else-if="!reviewOptions.length" role="status">没有可核对的联动计划。</p>
              <label v-else>游戏账号
                <select v-model="reviewAccount">
                  <option value="">选择要核对的账号</option>
                  <option v-for="account in reviewOptions" :key="account.id" :value="account.id">{{ account.game }} · {{ account.name }}</option>
                </select>
              </label>
              <OperatorTrainingRunControls v-if="reviewAccount" :key="reviewAccount" :account-id="reviewAccount" active review-only />
            </div>
          </details>
          <div v-if="initialTokenLoad" class="conn-skeleton">
            <span class="sr-only skeleton-status" role="status">正在加载应用与连接列表…</span>
            <div v-for="n in 3" :key="n" class="app-row skeleton-row" aria-hidden="true">
              <div class="skeleton-fill sk-icon" />
              <div class="sk-copy"><div class="skeleton-fill sk-title" /><div class="skeleton-fill sk-desc" /></div>
              <div class="skeleton-fill sk-btn" />
            </div>
          </div>
          <div v-if="error" class="conn-error-state" role="alert">
            <div class="conn-error-copy">
              <AlertCircle :size="18" aria-hidden="true" />
              <div><strong>连接列表读取失败</strong><p>{{ error }}</p></div>
            </div>
            <button type="button" class="btn-outline" @click="loadTokens"><RefreshCw :size="14" aria-hidden="true" />重试</button>
          </div>
          <div v-if="!initialTokenLoad" class="conn-list">
            <template v-for="group in connectionSections" :key="group.kind">
              <OperatorMatchConnection v-if="group.kind === 'match'"
                :key="[auth.userInfo?.id, auth.sessionGeneration].join(':')" :user-id="auth.userInfo?.id" :enabled="beta.canUseBetaFeatures && showToolEntry('operatorMatch')" :grants-ready="grantsReady"
                @feedback="toast" />
              <component :is="group.kind === 'advanced' ? 'details' : 'div'" v-else
                class="app-block" :class="{ 'dev-details': group.kind === 'advanced' }"
                v-bind="group.kind === 'advanced' ? { open: devOpen } : {}" @toggle.self="onDevToggle">
                <component :is="group.kind === 'advanced' ? 'summary' : 'div'" class="app-row"
                  :class="{ 'dev-summary': group.kind === 'advanced' }">
                  <div class="app-icon" :class="group.iconClass" aria-hidden="true">
                    <img v-if="group.icon" :src="group.icon" alt="" />
                    <KeyRound v-else :size="19" />
                  </div>
                  <div class="app-copy">
                    <div class="app-title-line">
                      <h3 :id="group.kind === 'maayuan' ? 'maayuan-app-title' : undefined">{{ group.title }}</h3>
                      <span v-if="group.kind === 'maayuan'" class="brand-tag">推荐</span>
                      <span v-else-if="group.kind === 'advanced' && tokensLoaded" class="count-pill">{{ group.items.length }} 条</span>
                    </div>
                    <p class="app-desc">
                      <span>{{ group.description }}</span>
                      <a v-if="group.downloadUrl" class="app-inline-link" :href="group.downloadUrl" target="_blank" rel="noopener noreferrer">
                        {{ group.downloadLabel }}<ExternalLink :size="12" aria-hidden="true" />
                      </a>
                    </p>
                  </div>
                  <div class="row-actions">
                    <span v-if="group.kind === 'advanced'" class="fold-indicator" aria-hidden="true">
                      <span class="fold-closed">展开</span><span class="fold-open">收起</span>
                      <ChevronDown class="fold-chev" :size="16" />
                    </span>
                    <template v-else>
                      <span v-if="group.accountCount" class="connected-count">已连接 {{ group.accountCount }} 个账号</span>
                      <button v-if="syncAllowed" :id="group.kind === 'maayuan' ? 'profile-connect-maayuan' : undefined"
                        class="btn-primary btn-connect" type="button" aria-haspopup="dialog"
                        :aria-expanded="dialogMode === group.kind" :disabled="busy"
                        @click="openConnectDialog(group.kind, $event.currentTarget)">连接</button>
                    </template>
                  </div>
                </component>

                <ul v-if="group.items.length" class="sub-list" :class="{ 'is-dev-list': group.kind === 'advanced' }"
                  :aria-label="group.title + '已有连接'" role="list">
                  <li v-for="item in group.items" :key="item.token_id" class="sub-row"
                    :class="{ 'is-highlighted': highlightedTokenId === item.token_id }">
                    <div class="sub-copy">
                      <div class="sub-primary-line">
                        <strong v-if="group.kind === 'advanced'" class="sub-account">{{ tokenLabel(item) }}</strong>
                        <span v-if="item.deleted" class="game-badge is-daihao">已删除账号</span>
                        <strong v-else-if="group.kind !== 'advanced'" class="sub-account">{{ item.accountName }}</strong>
                        <span v-else class="sub-owner">{{ item.accountName }}</span>
                        <span v-if="item.game" class="game-badge" :class="item.game === '如鸢' ? 'is-ruyuan' : 'is-daihao'">{{ item.game }}</span>
                        <span v-if="item.token_hint" class="sub-hint">尾号 {{ item.token_hint }}</span>
                        <span v-if="highlightedTokenId === item.token_id" class="new-badge">新连接</span>
                      </div>

                      <div class="sub-meta-line">
                        <template v-if="item.created_at">
                          <span>创建于 {{ formatCreateTime(item.created_at) }}</span><span class="meta-dot" aria-hidden="true">·</span>
                        </template>
                        <div class="perm-anchor" @click.stop @keydown.esc.stop="closePermissions(true)">
                          <button :id="permissionPanelId(item.token_id) + '-trigger'" class="perm-trigger" type="button"
                            :aria-expanded="openPermTokenId === item.token_id" :aria-controls="openPermTokenId === item.token_id ? permissionPanelId(item.token_id) : undefined"
                            @click="openPermTokenId = openPermTokenId === item.token_id ? '' : item.token_id">
                            权限 ({{ item.scopeList.length }})<ChevronDown class="perm-chev" :size="13" aria-hidden="true" />
                          </button>
                          <div v-if="openPermTokenId === item.token_id" :id="permissionPanelId(item.token_id)" class="perm-popover" role="region" aria-label="已授权权限详情">
                            <div class="perm-pop-head">
                              <strong>已授权能力（{{ item.scopeList.length }} 项）</strong>
                              <button type="button" class="perm-pop-close" aria-label="关闭权限详情" @click="closePermissions(true)"><X :size="13" aria-hidden="true" /></button>
                            </div>
                            <ul v-if="item.scopeList.length" class="perm-pop-list" role="list">
                              <li v-for="scope in item.scopeList" :key="scope"><Check :size="13" aria-hidden="true" />{{ permissionTitle(scope) }}
                                <span v-if="!item.scopes?.includes(scope) || !canGrant(scope)">（暂不可用）</span></li>
                            </ul>
                            <p v-if="!item.scopeList.length" class="perm-pop-list">权限信息无法识别。<button class="btn-text-muted" type="button" @click="loadTokens">重新读取连接</button></p>
                          </div>
                        </div>
                        <template v-if="group.kind === 'maayuan' && canPreviewTrainingRun && !item.deleted && (executionAllowed || item.scopeList.includes(trainingRunScope))">
                          <span class="meta-dot" aria-hidden="true">·</span>
                          <label class="training-switch">
                            <input class="field-unstyled" type="checkbox" role="switch" :checked="item.scopeList.includes(trainingRunScope)" :disabled="busy"
                              @change="changeTrainingPermission(item, $event)" />
                            <span class="switch-track" aria-hidden="true" />按储备方案自动刷历练
                          </label>
                        </template>
                      </div>
                      <div v-if="connectionsAllowed && beta.canUseBetaFeatures && !item.deleted && item.scopeList.includes('inventory:write')" class="sub-meta-line">
                        <button type="button" class="btn-text-muted" :disabled="firstSync[item.token_id] === '读取中…'" @click="checkSync(item)">核对首次同步</button>
                        <span role="status">{{ firstSync[item.token_id] }}</span>
                        <span v-if="!instanceAllows('dataSync')">上传已暂停</span>
                      </div>
                    </div>
                    <div class="sub-actions">
                      <button v-if="syncAllowed && group.kind === 'advanced' && canUpgradeForMaaYuan(item)" class="btn-upgrade"
                        type="button" :disabled="busy || !grantsReady" @click="upgradeForMaaYuan(item)">
                        {{ updatingTokenId === item.token_id ? '正在更新…' : '补齐 MaaYuan 同步权限' }}
                      </button>
                      <button v-if="connectionsAllowed && !item.deleted && beta.canUseBetaFeatures" class="btn-outline btn-copy" type="button" :disabled="busy"
                        :class="{ 'is-copied': copiedTokenId === item.token_id }"
                        @click="copyExistingToken(item)">
                        <component :is="copiedTokenId === item.token_id ? Check : Copy" :size="14" aria-hidden="true" />
                        {{ copyingTokenId === item.token_id ? '正在复制…' : copiedTokenId === item.token_id ? '已复制' : '复制连接码' }}
                      </button>
                      <button v-if="!item.deleted && beta.canUseBetaFeatures" class="btn-text-muted btn-edit-scopes"
                        type="button" aria-haspopup="dialog" :disabled="busy || !item.scopeList.length"
                        @click="openScopeEditor(item)">{{ connectionsAllowed ? '修改权限' : '收窄权限' }}</button>
                      <button class="btn-text-danger btn-stop" type="button" :disabled="busy" @click="removeToken(item)">停止连接</button>
                    </div>
                  </li>
                </ul>

                <div v-if="group.kind === 'advanced'" class="dev-footer-row">
                  <span v-if="tokensLoaded && !group.items.length" class="dev-empty-note">暂无自定义 API 访问凭证。</span>
                  <button v-if="connectionsAllowed" class="btn-outline btn-create-api" type="button" aria-haspopup="dialog"
                    :aria-expanded="dialogMode === 'advanced'" :disabled="busy" @click="openConnectDialog('advanced', $event.currentTarget)">
                    <Plus :size="14" aria-hidden="true" />创建 API 访问凭证
                  </button>
                </div>
              </component>
            </template>
          </div>

          <details v-if="recentFailures.length" class="failures-bar">
            <summary class="failures-summary">
              <span class="failures-left"><AlertCircle :size="14" aria-hidden="true" />最近失败记录（{{ recentFailures.length }}）</span>
              <ChevronDown class="failures-chev" :size="15" aria-hidden="true" />
            </summary>
            <div class="failures-body">
              <ul class="failures-list"><li v-for="(failure, index) in recentFailures" :key="index">{{ failure }}</li></ul>
              <button class="btn-text-muted" type="button" @click="clearFailures">清空记录</button>
            </div>
          </details>
        </section>

        <AccountBackupCard id="backup-restore" :account="!accountsLoading && !accountBlockedReason ? currentAccount : undefined" />
        <AccountChoices v-if="auth.userInfo?.id" :key="auth.userInfo.id" />
        <ShareRevocation v-if="auth.userInfo?.id" />
        <section v-if="auth.userInfo?.id && (canReadFeedback || canReadDiagnostics)" class="conn-card admin-card" aria-labelledby="admin-ai-heading">
          <header class="conn-card-head admin-card-head">
            <h2 id="admin-ai-heading">管理员 AI 接入</h2><span class="count-pill">仅管理员可见</span>
          </header>
          <IntegrationReaderConnection v-if="canReadFeedback" :key="'feedback-' + auth.userInfo.id"
            scope="feedback:read" :user-id="auth.userInfo.id" />
          <IntegrationReaderConnection v-if="canReadDiagnostics" :key="'diagnostics-' + auth.userInfo.id"
            scope="diagnostics:read" :user-id="auth.userInfo.id" />
        </section>
      </div>

      <ProfileConnectionDialog :open="!!dialogMode" :grants-ready="grantsReady || !!scopeEditor" :mode="dialogMode" :accounts="accounts"
        v-model:account-id="dialogAccountId" v-model:training="maaTrainingRun" v-model:scopes="dialogScopes" v-model:remark="customRemark"
        :scope-editor="scopeEditor" :scopes-changed="scopesChanged" :loses-maa-sync="losesMaaSync"
        :accounts-loading="accountsLoading" :account-error="accountBlockedReason" :from-today="cameFromToday"
        :can-preview-training-run="canPreviewTrainingRun && executionAllowed" :scope-warning="scopeWarning"
        :permission-groups="permissionGroups" :permissions-loading="permissionsLoading" :permission-error="permissionError"
        :result="newToken" :submitting="scopeEditor ? busy : !!creatingMode" :copied="tokenCopied" :error="createError"
        @close="closeConnectDialog" @submit="scopeEditor ? saveScopes() : createConnection()" @copy="copyCreatedToken" @choose-account="chooseDialogAccount"
        @retry-accounts="loadAccounts" @retry-permissions="loadPermissions" @create-account="openAccountManager('create', $event)" />

      <GameAccountManager v-if="accountManagerView" presentation="dialog" :initial-view="accountManagerView"
        :accounts="accounts" :loading="accountsLoading" :load-error="accountBlockedReason" @reload="loadAccounts" @close="accountManagerView = ''" />

      <Teleport to="body">
        <div v-if="notice" class="profile-toast-wrap">
          <div class="profile-toast-pill" :class="{ 'is-err': noticeError }" :role="noticeError ? 'alert' : 'status'">
            <span>{{ notice }}</span>
            <router-link v-if="noticeAction" class="profile-toast-action touch-target" :to="noticeAction.to">{{ noticeAction.label }}</router-link>
            <button type="button" class="profile-toast-close" :class="{ 'touch-target': noticeAction }" aria-label="关闭提示" @click="dismissNotice"><X :size="14" aria-hidden="true" /></button>
          </div>
        </div>
      </Teleport>
      <SiteFooter>
        <template #big
          >账号与连接码<br /><span>应用 · 账号 · 安全连接</span></template
        >
        <template #fine
          ><b>YuanHub</b> · 应用与数据连接<br />连接码不是登录密码，请只填写到你信任的工具中</template
        >
      </SiteFooter>
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute } from "vue-router";
import { AlertCircle, Check, ChevronDown, Copy, ExternalLink, KeyRound, Plus, RefreshCw, ShieldCheck, X } from "@lucide/vue";
import AccountBackupCard from "../../components/account/AccountBackupCard.vue";
import { listTrainingReviews } from "../../api/operatorTrainingRun.js";
import { accountChoices as consentInfo } from "../../store/accountChoices.js";
import AccountChoices from "../../components/account/AccountChoices.vue";
import OperatorTrainingRunControls from "../../components/operator/OperatorTrainingRunControls.vue";
import { instanceAllows } from "../../config/instanceFeatures.js";
import { allowsTools, allowsToolSync, showToolEntry } from "../../config/toolAccess.js";
import { toolEntries } from "../../config/toolEntries.js";
import ShareRevocation from "../../components/account/ShareRevocation.vue";
import AccountSwitcher from "../../components/AccountSwitcher.vue";
import GameAccountManager from "../../components/GameAccountManager.vue";
import IntegrationReaderConnection from "../../components/IntegrationReaderConnection.vue";
import IslandSidebar from "../../components/IslandSidebar.vue";
import OperatorMatchConnection from "../../components/OperatorMatchConnection.vue";
import ProfileConnectionDialog from "../../components/ProfileConnectionDialog.vue";
import SiteFooter from "../../components/SiteFooter.vue";
import { listAccounts } from "../../api/accounts.js";
import { deleteOpenApiToken, generateOpenApiToken, getConnectionFirstSync, getOpenApiTokenSecret, getOpenApiPermissions, getOpenApiTokens, updateOpenApiTokenScopes } from "../../api/openApi.js";
import { useAccountListUpdates } from "../../store/accountList.js";
import { activeAccount, normalizeAccountGame } from "../../store/activeAccount.js";
import { auth } from "../../store/auth.js";
import { beta } from "../../store/beta.js";
import { ADMIN_PERMISSIONS, canManageAnyFeedback, hasPermission } from "../../utils/authPermissions.js";
import { betaLandingFor } from "@/utils/betaAccess.js";
import { copyText } from "../../utils/copyText.js";
import { dialog } from "../../utils/dialog.js";
import { FALLBACK_DESCRIPTIONS, MAAYUAN_REQUIRED_SCOPES, YUANASSIST_BASE_SCOPES, YUANASSIST_GRANTS, scopeChanges, descByKey, formatCreateTime, hasEveryScope, mergeScopes, scopeKeys } from "../../utils/openApiToken.js";
import "@/styles/page-header.css";
import "@/styles/skeleton.css";

const connectionsAllowed = computed(() => showToolEntry());
const grantsReady = computed(() => allowsTools());
const syncAllowed = computed(allowsToolSync);
const executionAllowed = computed(() => allowsTools("taskExecution"));
const firstSync = ref({});
const reviewAccount = ref("");
const reviewOptions = ref([]);
const reviewLoading = ref(false);
const reviewError = ref("");
const restricted = computed(() => consentInfo.value?.owner === auth.userInfo?.id && consentInfo.value?.state?.restricted);
const canReviewTraining = computed(() => beta.canUseBetaFeatures && (canPreviewTrainingRun.value || restricted.value));
let reviewVersion = 0;
function resetReviews() {
  reviewVersion++;
  reviewAccount.value = "";
  reviewOptions.value = [];
  reviewError.value = "";
  reviewLoading.value = false;
}
function toggleReviews(event) {
  if (event.currentTarget.open) void loadReviews();
  else resetReviews();
}
async function loadReviews() {
  resetReviews();
  const version = reviewVersion;
  reviewLoading.value = true;
  try {
    const rows = await listTrainingReviews(auth.userInfo?.id);
    if (version !== reviewVersion || !profileAlive) return;
    if (!Array.isArray(rows)) throw new Error();
    reviewOptions.value = rows;
  } catch (err) {
    if (version === reviewVersion) reviewError.value = err.status === 403 ? "没有联动执行权限。" : "暂时无法核对联动计划。";
  } finally {
    if (version === reviewVersion) reviewLoading.value = false;
  }
}
function canGrant(scope) {
  if (!connectionsAllowed.value) return false;
  if (scope === trainingRunScope) return executionAllowed.value && canPreviewTrainingRun.value;
  if (scope === "operator:daily-tasks:write" || !scope.endsWith(":write")) return instanceAllows("syncDownload");
  return instanceAllows("dataSync") && (instanceAllows("syncDownload") || ["inventory:write", "operator:write"].includes(scope));
}
const trainingRunScope = "operator:training-run:write";
const route = useRoute();
const betaLanding = computed(() => betaLandingFor(route.fullPath));

const tokens = ref([]);
const permissions = ref([]);
const accounts = ref([]);
const accountsLoading = ref(true);
const accountLoadError = ref("");
const accountBlockedReason = computed(() => beta.canUseBetaFeatures
  ? accountLoadError.value
  : "云端游戏账号需先取得内测资格；现有连接仍可查看和撤销。");
const accountManagerView = ref("");
const initialTokenLoad = ref(true);
const tokensLoaded = ref(false);
const error = ref("");
const permissionsLoading = ref(false);
const permissionError = ref("");
const creatingMode = ref("");
const createError = ref("");
const updatingTokenId = ref("");
const copyingTokenId = ref("");
const copiedTokenId = ref("");
const highlightedTokenId = ref("");
const openPermTokenId = ref("");
const devOpen = ref(null);
const notice = ref("");
const noticeError = ref(false);
const noticeAction = ref(null);
const recentFailures = ref([]);
let noticeTimer, highlightTimer, copyTimer;
let accountLoadVersion = 0, tokenLoadVersion = 0, ownerVersion = 0, connectionContextVersion = 0;
let profileAlive = true;

const dialogMode = ref("");
const newToken = ref(null);
const tokenCopied = ref(false);
const maaAccountId = ref("");
const maaAccountChosen = ref(false);
const maaTrainingRun = ref(false);
const yaAccountId = ref("");
const yaAccountChosen = ref(false);
const customAccountId = ref("");
const customAccountChosen = ref(false);
const customScopes = ref([]);
const scopeEditor = ref(null);
const customRemark = ref("");
const accountSelections = { maayuan: maaAccountId, yuanassist: yaAccountId, advanced: customAccountId };
const accountChoices = { maayuan: maaAccountChosen, yuanassist: yaAccountChosen, advanced: customAccountChosen };
const dialogAccountId = computed({
  get: () => accountSelections[dialogMode.value]?.value || "",
  set: id => { if (dialogMode.value) accountSelections[dialogMode.value].value = id; },
});
const yaSelectedAccount = computed(() => accounts.value.find(account => account.id === yaAccountId.value));
const currentAccount = computed(() => accounts.value.find(account => account.id === activeAccount.id));
const canReadFeedback = computed(() => canManageAnyFeedback(auth.adminAccess));
const canReadDiagnostics = computed(() => {
  const access = auth.adminAccess;
  return access?.roles?.includes("MAAYUAN_DIAGNOSTICS_READER") || access?.superAdmin || access?.operatorAreas?.includes("MAAYUAN");
});
const canPreviewTrainingRun = computed(() => auth.isLoggedIn && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.OPERATOR_TRAINING_RUN_USE));
const cameFromToday = computed(() => route.query.connect === "maayuan" && route.query.from === "today");
const busy = computed(() => initialTokenLoad.value || !!creatingMode.value || !!updatingTokenId.value || !!copyingTokenId.value);

const editablePermissions = computed(() => {
  const original = scopeEditor.value?.original || [];
  const available = permissions.value.filter(item => item.scope !== trainingRunScope && canGrant(item.scope));
  return [...available, ...original.filter(scope => !available.some(item => item.scope === scope)).map(scope => ({ scope }))];
});
const scopeWarning = computed(() => {
  const editor = scopeEditor.value;
  if (!editor?.preset) return "";
  const affected = customScopes.value.filter(scope => !editor.stored.includes(scope) && !YUANASSIST_BASE_SCOPES.includes(scope));
  if (!affected.length) return "";
  const names = affected.map(permissionTitle).join("、");
  if (!hasEveryScope(customScopes.value, YUANASSIST_BASE_SCOPES)) return "基础权限不全，以下预设权限将暂停：" + names;
  return hasEveryScope(editor.original, YUANASSIST_BASE_SCOPES) ? "" : "恢复基础权限后，以下已授权预设项会按站点设置恢复：" + names;
});
const permissionGroups = computed(() => [
  { key: "inventory", title: "库存数据" },
  { key: "operator", title: "密探数据" },
  { key: "star", title: "星石采集" },
  { key: "calendar", title: "活动日历" },
  { key: "recruitment", title: "招募档案" },
].map(group => ({
  ...group,
  items: editablePermissions.value.filter(permission => permission.scope.startsWith(group.key + ":"))
    .map(permission => ({ ...permission, title: friendlyPermissionTitle(permission.scope), description: permissionMeta(permission) })),
})).filter(group => group.items.length));

const listedScopes = computed(() => new Set(permissionGroups.value.flatMap(group => group.items.map(item => item.scope))));
const dialogScopes = computed({
  get: () => scopeEditor.value ? customScopes.value.filter(scope => listedScopes.value.has(scope)) : customScopes.value,
  set: selected => {
    // 未列出的权限不推断为主动撤销。
    const editor = scopeEditor.value;
    customScopes.value = editor
      ? mergeScopes(editor.original.filter(scope => !listedScopes.value.has(scope)), selected)
      : selected;
  },
});
const scopesChanged = computed(() => {
  const original = scopeEditor.value?.original;
  return !!original && (original.length !== customScopes.value.length || !hasEveryScope(customScopes.value, original));
});

const losesMaaSync = computed(() => {
  const editor = scopeEditor.value;
  return editor && hasEveryScope(editor.original, MAAYUAN_REQUIRED_SCOPES)
    && !hasEveryScope(customScopes.value, MAAYUAN_REQUIRED_SCOPES);
});

const groupedTokens = computed(() => {
  const accountsById = new Map(accounts.value.map(account => [account.id, account]));
  const groups = { maayuan: [], yuanassist: [], advanced: [] };
  for (const token of tokens.value) {
    if (token.token_id === newToken.value?.token_id) continue;
    const account = accountsById.get(token.account_id);
    const kind = supportsYuanAssist(token) ? "yuanassist" : isMaaYuanPreset(token) ? "maayuan" : "advanced";
    groups[kind].push({
      ...token,
      accountName: account?.name || token.account_name || token.account_id,
      deleted: !account && token.account_name === "已删除账号",
      game: account ? normalizeAccountGame(account.game) : "",
      scopeList: scopeKeys(token.granted_scopes ?? token.scopes),
    });
  }
  return groups;
});
const otherTokens = computed(() => groupedTokens.value.advanced);
const connectionSections = computed(() => [
  {
    kind: "maayuan", title: "MaaYuan 同步", icon: "/icons/maa.webp", iconClass: "is-maa",
    description: "连接码填在 MaaYuan 主界面的 YuanHub 连接码",
    downloadUrl: toolEntries.maayuan, downloadLabel: "下载电脑版",
  },
  {
    kind: "yuanassist", title: "YuanAssist", icon: "/icons/yuanassist.webp", iconClass: "is-ya",
    description: "在 YuanAssist 中绑定 YuanHub 时粘贴",
    downloadUrl: toolEntries.yuanassist, downloadLabel: "下载安卓版",
  },
  { kind: "match" },
  { kind: "advanced", title: "其他连接与开发者 API", description: "为自建脚本或第三方工具手动配置权限与访问凭证" },
].map(group => {
  const items = groupedTokens.value[group.kind];
  return items ? { ...group, items, accountCount: new Set(items.filter(item => !item.deleted).map(item => item.account_id)).size } : group;
}));

function openAccountManager(view, event) {
  if (accountsLoading.value || accountLoadError.value || !beta.canUseBetaFeatures || accountManagerView.value) return;
  event.currentTarget?.focus();
  accountManagerView.value = view;
}

function onDevToggle(event) {
  devOpen.value = event.currentTarget.open;
}

function permissionPanelId(tokenId) {
  return "profile-permissions-" + encodeURIComponent(tokenId);
}
function closePermissions(restoreFocus = false) {
  const tokenId = openPermTokenId.value;
  if (!tokenId) return;
  openPermTokenId.value = "";
  if (restoreFocus === true) document.getElementById(permissionPanelId(tokenId) + "-trigger")?.focus();
}
async function clearFailures() {
  recentFailures.value = [];
  await nextTick();
  document.querySelector("#connect-apps-heading")?.focus({ preventScroll: true });
}

function permissionTitle(scope) {
  if (scope === trainingRunScope && !canPreviewTrainingRun.value) return "自动刷历练（需管理员权限）";
  return FRIENDLY_PERMISSION_TITLES[scope] || descByKey(scope, permissions.value, FALLBACK_DESCRIPTIONS);
}
const FRIENDLY_PERMISSION_TITLES = {
  "inventory:read": "查看当前库存",
  "inventory:write": "导入并更新库存",
  "inventory:export": "下载完整库存备份",
  "operator:read": "查看当前密探数据与养成状态",
  "operator:panel:read": "计算密探面板",
  "operator:write": "导入并更新密探数据",
  "operator:export": "下载完整密探备份",
  "operator:scan:write": "上传密探自动采集结果",
  "operator:daily-tasks:write": "在手机小组件中记录今日历练完成",
  "operator:training-run:write": "按储备方案自动刷历练",
  "star:sync:write": "完整星石扫描自动同步（重建背包）",
  "star:inventory:read": "查看星石背包",
  "star:inventory:write": "逐颗新增、修改或删除星石",
  "calendar:read": "查看活动日历与订阅",
  "recruitment:read": "查看招募记录并导出备份",
  "recruitment:write": "新增、修改、删除或导入招募记录",
  "recruitment:sync:read": "招募同步对照",
  "recruitment:sync:write": "上传招募记录",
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
function supportsMaaYuan(tokenItem) {
  return hasEveryScope(tokenItem && tokenItem.scopes, MAAYUAN_REQUIRED_SCOPES);
}
function isMaaYuanPreset(tokenItem) {
  return tokenItem.remark === "MaaYuan" && supportsMaaYuan(tokenItem);
}
function supportsYuanAssist(tokenItem) {
  return tokenItem.preset_kind === "YUANASSIST";
}
function canUpgradeForMaaYuan(tokenItem) {
  if (tokenItem.remark === "YuanAssist" || supportsMaaYuan(tokenItem)) return false;
  const scopes = scopeKeys(tokenItem.scopes);
  return ["inventory:write", "operator:scan:write", "star:sync:write"].some(scope => scopes.includes(scope));
}
function tokenLabel(tokenItem) {
  return tokenItem.remark || "自定义 API 连接";
}

function toast(text, isError, action = null) {
  notice.value = text;
  noticeError.value = !!isError;
  noticeAction.value = action;
  if (noticeTimer) clearTimeout(noticeTimer);
  noticeTimer = null;
  if (isError) recentFailures.value = [text, ...recentFailures.value].slice(0, 5);
  else noticeTimer = setTimeout(dismissNotice, 4200);
}
function dismissNotice() { if (noticeTimer) clearTimeout(noticeTimer); noticeTimer = null; notice.value = ""; noticeError.value = false; noticeAction.value = null; }

function promptBetaForConnection() {
  toast("需要内测资格才能创建连接码", true, { label: "立即前往", to: betaLanding.value });
}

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
    if (!maaAccountChosen.value) maaAccountId.value = defaultId;
  }
  if (creatingMode.value !== "yuanassist") {
    if (!yaSelectedAccount.value) yaAccountChosen.value = false;
    if (!yaAccountChosen.value) yaAccountId.value = defaultId;
  }
  if (creatingMode.value !== "advanced") {
    if (!accounts.value.some(account => account.id === customAccountId.value)) customAccountChosen.value = false;
    if (!customAccountChosen.value) customAccountId.value = defaultId;
  }
}

async function loadTokens() {
  const version = ++tokenLoadVersion;
  const userId = auth.userInfo?.id;
  const isCurrent = () => profileAlive && version === tokenLoadVersion && userId === auth.userInfo?.id;
  error.value = "";
  try {
    const data = await getOpenApiTokens(userId);
    if (!isCurrent()) return;
    if (!Array.isArray(data)) throw new Error("连接列表响应无效，请重新读取");
    tokens.value = data;
    tokensLoaded.value = true;
    devOpen.value ??= otherTokens.value.some(canUpgradeForMaaYuan);
  } catch (err) {
    if (isCurrent()) error.value = humanErr(err, "连接列表加载失败，请稍后重试");
  } finally {
    if (isCurrent()) initialTokenLoad.value = false;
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
  accountLoadError.value = "";
  if (!beta.canUseBetaFeatures) {
    accounts.value = []; accountsLoading.value = false;
    return;
  }
  accountsLoading.value = true;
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

function chooseDialogAccount() {
  const kind = dialogMode.value;
  if (!kind) return;
  accountChoices[kind].value = true;
}

function openConnectDialog(kind, trigger) {
  if (!connectionsAllowed.value || (kind !== "advanced" && !syncAllowed.value)) return;
  if (!beta.canUseBetaFeatures) { promptBetaForConnection(); return; }
  if (dialogMode.value || creatingMode.value) return;
  trigger?.focus({ preventScroll: true });
  closePermissions();
  createError.value = "";
  customScopes.value = [];
  customRemark.value = "";
  maaTrainingRun.value = false;
  applyDefaultAccounts();
  dialogMode.value = kind;
}

function openScopeEditor(item) {
  if (busy.value || dialogMode.value || item.deleted || !item.scopeList.length) return;
  closePermissions();
  if (!beta.canUseBetaFeatures) { promptBetaForConnection(); return; }
  const isMaa = isMaaYuanPreset(item);
  scopeEditor.value = {
    id: item.token_id,
    kind: isMaa ? "maayuan" : "advanced",
    name: item.remark || (isMaa ? "MaaYuan" : tokenLabel(item)),
    accountName: item.accountName,
    original: item.scopeList,
    version: item.version,
    preset: supportsYuanAssist(item),
    stored: item.stored_scopes || item.scopeList,
  };
  customScopes.value = item.scopeList.slice();
  dialogMode.value = "edit";
}

async function saveScopes() {
  const editor = scopeEditor.value;
  if (!editor || busy.value || permissionsLoading.value || permissionError.value || !scopesChanged.value || !dialogScopes.value.length) return;
  if (!beta.canUseBetaFeatures) { promptBetaForConnection(); return; }
  const owner = auth.userInfo?.id;
  const version = ownerVersion;
  const isCurrent = () => profileAlive && version === ownerVersion && owner === auth.userInfo?.id;
  updatingTokenId.value = editor.id;
  createError.value = "";
  try {
    const changes = scopeChanges(editor.original, customScopes.value);
    if ((changes.grant.length && !grantsReady.value) || !changes.grant.every(canGrant)) throw new Error("当前只能收窄权限，请重新核对。");
    const restoring = editor.preset && !hasEveryScope(editor.original, YUANASSIST_BASE_SCOPES) &&
      hasEveryScope(customScopes.value, YUANASSIST_BASE_SCOPES);
    await updateOpenApiTokenScopes(editor.id, {
      ...changes, version: editor.version, expectedUserId: owner,
      ...(restoring && { confirmedScopes: customScopes.value.slice() }),
    });
    if (!isCurrent()) return;
    await loadTokens();
    if (!isCurrent() || scopeEditor.value !== editor) return;
    resetDialog();
    toast(editor.kind === "maayuan" ? "权限已更新，连接码不变，MaaYuan 无需重新填写" : "权限已更新，连接码不变");
  } catch (err) {
    if (isCurrent() && err.status === 409) {
      resetDialog();
      toast("权限已变化，请重新核对后再修改。", true);
      await loadTokens();
    } else if (isCurrent() && scopeEditor.value === editor) createError.value = humanErr(err, "权限更新失败，请稍后重试");
  } finally {
    if (isCurrent()) updatingTokenId.value = "";
  }
}

function openMaaYuanFromRoute() {
  if (route.query.connect === "maayuan" && beta.canUseBetaFeatures && syncAllowed.value) {
    openConnectDialog("maayuan", document.getElementById("profile-connect-maayuan"));
  }
}

function resetDialog() {
  dialogMode.value = "";
  scopeEditor.value = null;
  customScopes.value = [];
  newToken.value = null;
  tokenCopied.value = false;
  createError.value = "";
}

function highlightToken(id) {
  clearTimeout(highlightTimer);
  highlightedTokenId.value = id;
  highlightTimer = setTimeout(() => { highlightedTokenId.value = ""; }, 2600);
}

function closeConnectDialog() {
  if (creatingMode.value) return;
  const created = newToken.value;
  resetDialog();
  if (!created) return;
  // Keep the application rows in place while the result is open; retain only metadata afterward.
  const { token, ...item } = created;
  tokens.value = [{ ...item, token_hint: token.slice(-4) }, ...tokens.value.filter(entry => entry.token_id !== item.token_id)];
  if (otherTokens.value.some(entry => entry.token_id === item.token_id)) devOpen.value = true;
  highlightToken(item.token_id);
  void loadTokens();
}

async function createConnection() {
  if (!grantsReady.value || !beta.canUseBetaFeatures || creatingMode.value || newToken.value) return;
  const kind = dialogMode.value;
  const targetAccountId = dialogAccountId.value;
  if (!kind || accountsLoading.value || accountLoadError.value || !accounts.value.some(account => account.id === targetAccountId)) return;
  const isMaa = kind === "maayuan";
  const advanced = kind === "advanced";
  const remark = advanced ? customRemark.value || null : isMaa ? "MaaYuan" : "YuanAssist";
  if (!advanced && !syncAllowed.value) return;
  const scopes = advanced ? customScopes.value.slice() : isMaa ? [...MAAYUAN_REQUIRED_SCOPES]
    : [...YUANASSIST_BASE_SCOPES];
  if (isMaa && canPreviewTrainingRun.value && maaTrainingRun.value) scopes.push(trainingRunScope);
  if (!scopes.length || !scopes.every(canGrant) || (advanced && (permissionsLoading.value || permissionError.value))) return;

  const version = connectionContextVersion;
  const userId = auth.userInfo?.id;
  const isCurrent = () => profileAlive && version === connectionContextVersion && userId === auth.userInfo?.id && beta.canUseBetaFeatures;
  const label = advanced ? "API 访问凭证" : remark + " 连接码";
  creatingMode.value = kind;
  createError.value = "";
  try {
    const created = await generateOpenApiToken({
      accountId: targetAccountId, scopes, remark, expectedUserId: userId,
      ...(kind === "yuanassist" && { presetKind: "YUANASSIST", confirmedScopes: YUANASSIST_GRANTS }),
    });
    if (!isCurrent()) return;
    if (!created?.token_id || typeof created.token !== "string" || !created.token || created.account_id !== targetAccountId) {
      throw new Error("连接码响应无效，请重新读取现有连接");
    }
    newToken.value = created;
    tokenCopied.value = false;
    toast(label + "已创建");
  } catch (err) {
    if (!isCurrent()) return;
    const selection = accountSelections[kind];
    selection.value = targetAccountId;
    accountChoices[kind].value = true;
    createError.value = humanErr(err, label + "创建失败");
    toast(createError.value, true);
  } finally {
    if (isCurrent()) {
      creatingMode.value = "";
      applyDefaultAccounts();
    }
  }
}

function recordExistingCopy(item) {
  copiedTokenId.value = item.token_id;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => { copiedTokenId.value = ""; }, 2000);
  toast("连接码已复制");
}

async function copyCreatedToken(token) {
  const created = newToken.value;
  const kind = dialogMode.value;
  const userId = auth.userInfo?.id;
  const isCurrent = () => profileAlive && userId === auth.userInfo?.id && newToken.value === created && beta.canUseBetaFeatures;
  try {
    await copyText(token);
  } catch {
    if (isCurrent()) {
      createError.value = "复制失败，请手动选择连接码复制";
      toast(createError.value, true);
    }
    return;
  }
  if (!isCurrent()) return;
  createError.value = "";
  tokenCopied.value = true;
  const app = kind === "maayuan" ? "MaaYuan" : kind === "yuanassist" ? "YuanAssist" : "";
  toast(app ? `连接码已复制，可以去 ${app} 中粘贴了` : "连接码已复制");
}
async function changeTrainingPermission(tokenItem, event) {
  const enabled = event.target.checked;
  event.target.checked = !enabled;
  if (busy.value || !beta.canUseBetaFeatures || !canPreviewTrainingRun.value) return;
  const owner = auth.userInfo?.id;
  const version = ownerVersion;
  const isCurrent = () => profileAlive && version === ownerVersion && owner === auth.userInfo?.id;
  const scopes = tokenItem.scopeList;
  const next = enabled ? mergeScopes(scopes, trainingRunScope) : scopes.filter(scope => scope !== trainingRunScope);
  if (!next.length) { toast("这是连接的唯一权限，如需撤销请停止连接。", true); return; }
  const action = enabled ? "允许" : "撤销";
  if (!await dialog.confirm({
    title: action + "自动刷历练权限？",
    message: "将更新「" + (tokenItem.account_name || tokenItem.account_id) + "」的「" + tokenLabel(tokenItem) + "」连接码。",
    confirmText: action
  }) || !isCurrent() || !beta.canUseBetaFeatures || !canPreviewTrainingRun.value) return;
  updatingTokenId.value = tokenItem.token_id;
  try {
    if (enabled && !executionAllowed.value) return;
    await updateOpenApiTokenScopes(tokenItem.token_id, { ...scopeChanges(scopes, next), version: tokenItem.version, expectedUserId: owner });
    if (!isCurrent()) return;
    await loadTokens();
    if (isCurrent()) toast("自动刷历练权限已更新");
  } catch (err) {
    if (isCurrent() && err.status === 409) await loadTokens();
    if (isCurrent()) toast(humanErr(err, "权限更新失败，请稍后重试"), true);
  } finally {
    if (isCurrent()) updatingTokenId.value = "";
  }
}

async function upgradeForMaaYuan(tokenItem) {
  if (!beta.canUseBetaFeatures) { promptBetaForConnection(); return; }
  const id = tokenItem && tokenItem.token_id;
  if (!id || updatingTokenId.value) return;
  const ownerId = auth.userInfo?.id;
  const version = ownerVersion;
  const isCurrent = () => profileAlive && version === ownerVersion && ownerId === auth.userInfo?.id;
  const nextScopes = mergeScopes(tokenItem.scopeList, MAAYUAN_REQUIRED_SCOPES);
  const label = tokenLabel(tokenItem);
  if (!(await dialog.confirm({
      title: "补齐 MaaYuan 权限",
      message: "将为“" +
        label +
        "”补齐 MaaYuan 的库存上传、密探采集上传、密探读取和星石截图上传权限。连接码不会变化，原有权限也会保留。",
      type: "danger",
      confirmText: "补齐权限",
    })) || !isCurrent() || !beta.canUseBetaFeatures) return;
  updatingTokenId.value = id;
  try {
    if (!syncAllowed.value || !grantsReady.value) return;
    await updateOpenApiTokenScopes(id, { ...scopeChanges(tokenItem.scopeList, nextScopes), version: tokenItem.version, expectedUserId: ownerId });
    if (!isCurrent()) return;
    toast("MaaYuan 权限已补全，原连接码无需重新填写");
    await loadTokens();
  } catch (err) {
    if (isCurrent() && err.status === 409) await loadTokens();
    if (isCurrent()) toast(humanErr(err, "权限更新失败，请稍后重试"), true);
  } finally {
    if (isCurrent()) updatingTokenId.value = "";
  }
}

async function removeToken(tokenItem) {
  const id = tokenItem && tokenItem.token_id;
  if (!id || busy.value) return;
  const label = tokenLabel(tokenItem);
  const account = tokenItem.account_name || tokenItem.account_id;
  const ownerId = auth.userInfo?.id;
  const version = ownerVersion;
  const isCurrent = () => profileAlive && version === ownerVersion && ownerId === auth.userInfo?.id;
  if (!(await dialog.confirm({
      title: "停止连接",
      message: "停止“" +
        label +
        "”访问“" +
        account +
        "”后，使用这条连接码的工具将立即无法继续上传或读取数据。",
      type: "danger",
      confirmText: "停止连接",
    })) || !isCurrent()) return;
  updatingTokenId.value = id;
  try {
    await deleteOpenApiToken(id, tokenItem.version, ownerId);
    if (!isCurrent()) return;
    tokens.value = tokens.value.filter(token => token.token_id !== id);
    toast("连接已停止");
    await loadTokens();
  } catch (err) {
    if (isCurrent() && err.status === 409) await loadTokens();
    if (isCurrent()) toast(humanErr(err, "停止连接失败，请稍后重试"), true);
  } finally {
    if (isCurrent()) updatingTokenId.value = "";
  }
}

async function checkSync(item) {
  const owner = auth.userInfo?.id;
  const version = connectionContextVersion;
  const current = () => profileAlive && owner === auth.userInfo?.id && version === connectionContextVersion && connectionsAllowed.value;
  if (!current()) return;
  firstSync.value[item.token_id] = "读取中…";
  try {
    const data = await getConnectionFirstSync(item.token_id, owner);
    if (!current()) return;
    if (data?.connection_id !== item.token_id || data.account_id !== item.account_id || typeof data.synced !== "boolean" ||
        (data.synced && (!data.record_id || !data.synced_at))) throw new Error();
    firstSync.value[item.token_id] = data.synced ? "首次同步于 " + formatCreateTime(data.synced_at) : "暂无可核实的同步记录";
  } catch {
    if (current()) firstSync.value[item.token_id] = "暂时无法确认同步记录";
  }
}

async function copyExistingToken(tokenItem) {
  if (!connectionsAllowed.value) return;
  const contextVersion = connectionContextVersion;
  const id = tokenItem?.token_id;
  if (!id || copyingTokenId.value) return;
  const ownerId = auth.userInfo?.id;
  const version = ownerVersion;
  const isCurrent = () => profileAlive && contextVersion === connectionContextVersion && connectionsAllowed.value && version === ownerVersion && ownerId === auth.userInfo?.id;
  copyingTokenId.value = id;
  try {
    const tokenPromise = getOpenApiTokenSecret(id, ownerId).then(function (result) {
      if (!isCurrent() || !connectionsAllowed.value) throw new Error("连接当前不可用");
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
        if (!isCurrent()) return;
        recordExistingCopy(tokenItem);
        return;
      } catch (_clipboardError) {
        if (!isCurrent()) return;
      }
    }
    const token = await tokenPromise;
    if (!isCurrent()) return;
    await copyText(token);
    if (isCurrent()) recordExistingCopy(tokenItem);
  } catch (err) {
    if (isCurrent()) toast(humanErr(err, "连接码复制失败"), true);
  } finally {
    if (isCurrent()) copyingTokenId.value = "";
  }
}

useAccountListUpdates(next => {
  invalidateAccountLoad();
  accounts.value = next;
});

watch([accounts, () => activeAccount.id], applyDefaultAccounts);
watch(connectionsAllowed, allowed => {
  if (allowed) return;
  connectionContextVersion++;
  firstSync.value = {};
  copyingTokenId.value = "";
  if (!scopeEditor.value) resetDialog();
  creatingMode.value = "";
}, { flush: "sync" });
watch(maaAccountId, () => { maaTrainingRun.value = false; });
watch([canReviewTraining, restricted], resetReviews);
watch(canPreviewTrainingRun, allowed => { if (!allowed) maaTrainingRun.value = false; }, { flush: "sync" });
watch(() => beta.canUseBetaFeatures, allowed => {
  if (!allowed) {
    connectionContextVersion++;
    copyingTokenId.value = "";
    firstSync.value = {};
    resetDialog();
    creatingMode.value = "";
    accountManagerView.value = "";
  }
  void loadAccounts();
}, { flush: "sync" });
watch([() => auth.userInfo?.id, () => auth.sessionGeneration], ([userId]) => {
  ownerVersion++;
  resetReviews();
  firstSync.value = {};
  connectionContextVersion++;
  tokenLoadVersion++;
  accountLoadVersion++;
  resetDialog();
  for (const id of Object.values(accountSelections)) id.value = "";
  for (const chosen of Object.values(accountChoices)) chosen.value = false;
  accounts.value = [];
  tokens.value = [];
  initialTokenLoad.value = !!userId;
  tokensLoaded.value = false;
  creatingMode.value = "";
  copyingTokenId.value = "";
  updatingTokenId.value = "";
  copiedTokenId.value = "";
  highlightedTokenId.value = "";
  closePermissions();
  devOpen.value = null;
  accountManagerView.value = "";
  dismissNotice();
  recentFailures.value = [];
  if (userId) {
    void loadTokens();
    void loadAccounts();
  }
}, { flush: "sync" });

watch([() => route.query.connect, syncAllowed], () => {
  if (!initialTokenLoad.value && !accountsLoading.value) openMaaYuanFromRoute();
}, { flush: "post" });
onMounted(async () => {
  window.addEventListener("click", closePermissions);
  void loadPermissions();
  const listLoad = loadTokens();
  await beta.loadMe();
  if (!profileAlive) return;
  await loadAccounts();
  await listLoad;
  await nextTick();
  if (profileAlive) openMaaYuanFromRoute();
});
onBeforeUnmount(() => {
  profileAlive = false;
  window.removeEventListener("click", closePermissions);
  clearTimeout(noticeTimer);
  clearTimeout(highlightTimer);
  clearTimeout(copyTimer);
});
</script>

<style src="./profilePageDesktop.css"></style>
<style src="./profilePageMobile.css"></style>
