<template>
  <div class="page-star">
    <IslandSidebar />
    <main id="main-content" class="star-main">
      <CompactToolHeader help-page-key="star" help-in-actions mobile-context mobile-description title="星石背包" description="作者：Drifty Yan · 独立创作">
        <template #account>
          <span v-if="completionDemo" class="star-sync-meta">隔离演示 · 虚构账号，未连接完成接口</span>
          <DataAccountContextBar v-else compact :accounts="accounts" :account-id="accountId" :game="accountGame"
            :is-logged-in="auth.isLoggedIn" :loading="accountsLoading" :error="accountError"
            :before-switch="closeBagEditorIfAllowed"
            :switch-disabled="!productReady || starExchangeBusy || cloudWriteBusy || growthBottlePending" switch-disabled-reason="星石工作区或瓶子库存正在保存或等待确认，请处理完成后再切换账号。" />
        </template>
        <template #before-help>
          <button v-if="!completionDemo" type="button" class="act-btn archive-toggle star-share-toggle"
            :aria-label="`分享背包 · ${bagShareStatus}`" :title="`分享背包 · ${bagShareStatus}`"
            aria-haspopup="dialog" aria-controls="star-share-dialog" :aria-expanded="showShare" @click="showShare = true">
            <Share2 :size="15" aria-hidden="true" /><span class="archive-toggle-label">分享背包</span>
            <small class="star-share-status" :class="{ 'is-sharing': bagShareStatus === '已开启' }">{{ bagShareStatus === '状态异常，请查看分享管理' ? '状态异常' : bagShareStatus }}</small>
          </button>
          <button type="button" class="act-btn archive-toggle" :disabled="!productReady || accountsLoading || starExchangeBusy || !selectedHostAccount()"
            aria-label="导入/导出" title="导入/导出" aria-haspopup="dialog" @click="openStarExchange">
            <Archive :size="15" aria-hidden="true" /><span class="archive-toggle-label">导入/导出</span>
          </button>
        </template>
        <template #actions="{ helpOpen, helpId, toggleHelp }">
          <details class="tool-more">
            <summary aria-label="更多页面操作">更多</summary>
            <div class="tool-more-content" @click="$event.currentTarget.parentElement.open = false; $event.currentTarget.parentElement.querySelector('summary').focus()">
              <button type="button" class="act-btn ghost" :aria-expanded="helpOpen" :aria-controls="helpId" @click="toggleHelp">
                <CircleHelp :size="15" aria-hidden="true" />帮助
              </button>
              <router-link class="act-btn ghost" to="/star/share">查看他人星石背包</router-link>
            </div>
          </details>
        </template>
        <template #help>
          <p>导入截图并核对识别结果后，管理当前背包、养成计划与经验星曜。未登录时可先在本机使用，登录后同步当前账号数据。</p>
          <details>
            <summary>上传、分类与重叠</summary>
            <p>手机和电脑网页端均可手动上传 JPG、PNG 等图片。首次 OCR 需要下载本机识别资源，请保持页面前台并使用稳定网络。</p>
            <p>使用同一账号、同一次背包查看过程的完整原始截图；期间不要升级、分解、获得或消耗星石。不要裁切、拼接或涂改，保留分类、完整行、等级、品质、名称与上下界面。</p>
            <p>系统推荐分类后，可拖到正确的池；触屏可长按缩略图再拖动。确认本池或一键确认全部后开始识别。重复整行才添加前后图关系；没有重复就直接识别。</p>
          </details>
          <details>
            <summary>检查识别异常</summary>
            <p>{{ bagReviewInfo.intro }}</p>
            <section v-for="section in bagReviewInfo.sections" :key="section.title"><h3>{{ section.title }}</h3><p>{{ section.body }}</p></section>
          </details>
        </template>
        <template #help-extra>
          <div class="star-help-examples"><button type="button" @click="helpExampleKind = 'screenshots'">查看截图重点示例</button><button type="button" @click="helpExampleKind = 'overlap'">查看重复整行对照</button></div>
          <button v-if="TUTORIALS_ENABLED && productReady" type="button" class="star-help-tutorial" @click="replayBagTutorial()"><CircleHelp :size="16" aria-hidden="true" />重新查看使用教程</button>
          <p>独立创作 · 著作权归作者 Drifty Yan 所有。</p>
        </template>
      </CompactToolHeader>
      <section>
        <div class="wrap">
          <div class="star-summary-row">
            <div class="tool-summary" aria-label="星石概览">
              <template v-if="productReady"><span>当前背包 <b>{{ summary.currentCount }}</b> 颗</span><span v-if="summary.planInheritancePending">旧养成计划待继承</span><span v-else>养成计划 <b>{{ summary.planCount }}</b> 颗</span></template>
              <span v-else role="status">正在准备当前账号的星石数据…</span>
              <span v-if="activeTab === 'import'" class="star-privacy-note" title="图片识别在本机完成。手动截图由浏览器读取。登录后同步背包数据。">本机识别</span>
              <span v-if="cloudSyncMessage && !cloudSyncError && !cloudNeedsRetry && !cloudRecoveryBusy" class="star-sync-meta" role="status"
                :title="cloudSyncMessage"><Check v-if="cloudSyncMessage === '星石云端状态已保存'" :size="16" aria-hidden="true" />{{ cloudSyncMessage === '星石云端状态已保存' ? '已同步' : cloudSyncMessage }}</span>
            </div>
            <SoftSelect
              v-if="activeTab === 'review' && starDisplayModeAvailable && (summary.currentCount || starBrowseEmpty || cloudSyncError)"
              class="star-display-mode"
              aria-label="星石视图"
              :model-value="starDisplayMode"
              :options="starDisplayOptions"
              :disabled="!productReady || starExchangeBusy || cloudRecoveryBusy"
              @change="setStarDisplayMode"
            />
          </div>
          <DataExchangeDialog v-model:open="showArchive" v-model:tab="starExchangeTab" :account-name="selectedHostAccount()?.displayName" :game="accountGame" :busy="starExchangeBusy" :backdrop-dirty="!!starSelectedFile && !starImportSuccess">
            <template #import>
              <input ref="starImportFile" type="file" hidden accept=".json,application/json" :disabled="!productReady || starExchangeBusy" @change="onStarImportFile" />
              <BackupImportPanel feature="星石" :account-name="selectedHostAccount()?.displayName" :filename="starSelectedFile?.name" :source-name="starImportSourceName"
                :sources="starImportSources" :full-backup="false" :disabled="!productReady || starExchangeBusy" :done="starImportSuccess"
                @choose="starImportFile.click()" @again="clearStarFile">
                <template v-if="starImportPreview">
                  <BackupImportSummary :counts="starImportPreview.preview.maayuan
                    ? [['主星', starImportPreview.preview.counts.main], ['辅星', starImportPreview.preview.counts.support]]
                    : [['星石', starImportPreview.preview.inventoryCount], ['有养成计划', starImportPreview.preview.plannedCount]]">
                    请核对当前账号，确认后才会替换背包。
                  </BackupImportSummary>
                  <div class="backup-import-warning" role="note">
                    <strong>确认替换背包</strong>
                    <p v-if="starImportPreview.preview.maayuan">将用识别结果更新背包和经验星曜。原有佩戴与养成计划按现有保护和继承规则处理。</p>
                    <p v-else>确认后将替换当前账号的星石背包、养成计划和经验星曜，无法恢复密探佩戴关系或识别原始资料。</p>
                    <p v-if="starImportPreview.preview.alreadySynced">本批次或相同完整结果已保存，确认不会重复重建背包。</p>
                  </div>
                  <BackupImportDetails>
                    <dl class="star-import-details">
                      <div v-if="starImportPreview.preview.maayuan"><dt>类型</dt><dd>{{ starImportPreview.preview.sourceLabel }}</dd></div>
                      <div><dt>背包</dt><dd>{{ starImportPreview.preview.bag.currentCount ?? '—' }} / {{ starImportPreview.preview.bag.capacity ?? '—' }}</dd></div>
                      <div><dt>经验星曜</dt><dd>橙 {{ starImportPreview.preview.experience.orange ?? '未知' }} · 紫 {{ starImportPreview.preview.experience.purple ?? '未知' }} · 白 {{ starImportPreview.preview.experience.white ?? '未知' }}</dd></div>
                    </dl>
                  </BackupImportDetails>
                </template>
                <p v-if="starExchangeBusy && !starImportPreview" role="status">正在核对备份…</p>
                <div v-if="starExchangeError" class="backup-import-actions">
                  <p class="star-exchange-error" role="alert">{{ starExchangeError }}</p>
                  <button v-if="starImportCanRetry" class="backup-import-text" type="button" :disabled="starExchangeBusy" @click="previewStarFile(starSelectedFile)">重试</button>
                </div>
                <ImportMoreOptions><ImportGuide :sources="starImportSources" detail /></ImportMoreOptions>
              </BackupImportPanel>
            </template>
            <template #import-footer><button v-if="starImportPreview && !starImportSuccess" type="button" class="btn primary" :disabled="!productReady || starExchangeBusy" @click="confirmStarImport">{{ starExchangeBusy ? '替换中…' : '确认导入' }}</button></template>
            <template #export>
              <BackupExportPanel title="星石备份" contents="星石背包、养成计划和经验星曜" :notice="starExportNotice">
                <template #feedback>
                  <p v-if="starExchangeError" class="star-exchange-error" role="alert">{{ starExchangeError }}</p>
                </template>
              </BackupExportPanel>
            </template>
            <template #export-footer><button type="button" class="btn primary" :disabled="!productReady || !selectedHostAccount() || starExchangeBusy" @click="exportStarArchive">{{ starExchangeBusy ? '正在处理…' : '下载备份' }}</button></template>
          </DataExchangeDialog>
          <OperatorShareManager v-if="!completionDemo" v-model:open="showShare" dialog-id="star-share-dialog"
            :key="auth.userInfo?.id" :account-id="selectedHostAccount()?.accountId || ''" :account-name="selectedHostAccount()?.displayName"
            :is-logged-in="auth.isLoggedIn" @share-change="bagShare = $event">
            <template #image="{ open }">
              <StarBagImageShare v-if="open" :read-inventory="readBagImageInventory" />
            </template>
          </OperatorShareManager>
          <p
            v-if="cloudSyncError || cloudNeedsRetry || cloudRecoveryBusy"
            class="star-sync-state"
            :class="{ 'is-error': cloudSyncError, 'is-warning': cloudNeedsRetry }"
            role="status"
            aria-live="polite"
          >
            <span v-if="cloudSyncError || cloudNeedsRetry || cloudRecoveryBusy">{{ cloudSyncError || cloudSyncMessage }}</span>
            <button
              v-if="(cloudRecoveryAction && productReady && accountId) || cloudRecoveryBusy"
              type="button"
              class="star-sync-retry star-sync-cloud"
              :disabled="cloudRecoveryBusy || starExchangeBusy"
              :aria-busy="cloudRecoveryBusy"
              @click="recoverStarCloud"
            >{{ cloudRecoveryBusy ? (cloudRecoveryMode === 'recover' ? '恢复中…' : '加载中…') : (cloudRecoveryAction === 'recover' ? '恢复云端' : '重新加载') }}</button>
          </p>
          <ToolTaskPrompt v-if="productReady && activeTab === 'review' && !summary.currentCount && !starBrowseEmpty && !cloudSyncError" class="star-empty" title="建立你的星石背包" description="图片识别过程仅在本机完成。">
            <div class="star-empty-buttons">
              <button type="button" class="btn primary star-import-action" @click="setTab('import')">导入截图</button>
              <button type="button" class="btn ghost" @click="openManualStarAdd">手动添加星石</button>
            </div>
            <button type="button" class="link" @click="helpExampleKind = 'screenshots'">查看支持的截图格式与说明</button>
          </ToolTaskPrompt>
          <ToolTaskPrompt v-if="TUTORIALS_ENABLED && emptyBagTutorialOpen" class="star-empty-tutorial" title="背包暂时为空" description="建立背包后可查看使用教程。" role="status">
            <button type="button" class="btn primary" @click="dismissRecognitionTutorial(); setTab('import')">导入截图</button>
            <button type="button" class="link" @click="dismissRecognitionTutorial">关闭说明</button>
          </ToolTaskPrompt>
          <div v-show="summary.currentCount || starBrowseEmpty || activeTab === 'import' || cloudSyncError" class="star-workbench">
          <div class="star-workbench-header">
          <div class="star-tabs tool-workspace-tabs" role="tablist" aria-label="星石工作区" @keydown="onWorkspaceTabKeydown" @focusin="onWorkspaceTabFocus" @focusout="onWorkspaceTabFocus">
            <button
              type="button" role="tab" id="star-tab-bag" aria-controls="product-root" :tabindex="starReviewView === 'bag' || activeTab !== 'review' ? 0 : -1"
              :aria-selected="activeTab === 'review' && starReviewView === 'bag'"
              :class="{ on: activeTab === 'review' && starReviewView === 'bag' }"
              @click="setWorkspaceView('bag')"
            >
              背包整理
            </button>
            <button type="button" role="tab" id="star-tab-plan" aria-controls="product-root" :tabindex="starReviewView === 'plan' && activeTab === 'review' ? 0 : -1" :aria-selected="activeTab === 'review' && starReviewView === 'plan'" :class="{ on: activeTab === 'review' && starReviewView === 'plan' }" @click="setWorkspaceView('plan')">养成计划</button>
          </div>
          <button v-if="TUTORIALS_ENABLED && productReady && (activeTab === 'import' || starReviewView === 'plan')" type="button" class="star-tutorial-replay" @click="activeTab === 'review' ? openTutorial('plan') : replayRecognitionTutorial()">
            <CircleHelp :size="16" aria-hidden="true" />{{ activeTab === 'review' ? '重新查看养成教程' : '重新查看识别教程' }}
          </button>
          <button v-if="activeTab === 'review'" type="button" class="btn primary star-import-action" @click="setTab('import')">导入截图 <Plus :size="16" aria-hidden="true" /></button>
          </div>
          <div v-if="TUTORIALS_ENABLED && productReady && activeTab === 'review' && starReviewView === 'bag'" class="star-workbench-actions">
            <button type="button" class="star-tutorial-replay" @click="replayBagTutorial()"><CircleHelp :size="16" aria-hidden="true" />重新查看使用教程</button>
          </div>
          </div>
          <div id="product-root" ref="mountRoot" :inert="starExchangeBusy || cloudRecoveryBusy" :role="activeTab === 'review' ? 'tabpanel' : 'region'" :aria-labelledby="activeTab === 'review' ? 'star-tab-' + starReviewView : undefined" :aria-label="activeTab === 'import' ? '截图识别' : undefined" tabindex="0" v-show="productReady && (summary.currentCount || starBrowseEmpty || activeTab === 'import' || cloudSyncError)" :class="{ 'is-plan-view': starReviewView === 'plan', 'is-bag-view': starReviewView === 'bag', 'filters-open': starFiltersOpen, 'is-empty-view': activeTab === 'review' && !summary.currentCount && !starBrowseEmpty && !cloudSyncError }"></div>
          <RecognitionExampleModal :items="recognitionTutorialExamples[helpExampleKind] || []" @close="helpExampleKind = null" />
          <RecognitionTutorial v-if="TUTORIALS_ENABLED" :open="recognitionTutorialOpen" :replay-id="recognitionTutorialReplayId" :root="mountRoot" :mode="tutorialMode" :bag-grid="bagGridEnabled" :plan-switch-blocked="summary.planInheritancePending || summary.planInheritanceOpen || cloudWriteBusy || growthBottlePending || !productReady || activeTab !== 'review' || starReviewView !== 'plan'" @step-change="revealTutorialStep" @close="dismissRecognitionTutorial" />
          <p v-if="!productReady && !mountError && accountError && !mountBusy" class="yuanstar-mount-loading" role="status">
            暂时无法读取当前账号的数据，请重新加载。
            <button type="button" class="star-sync-retry" @click="syncHostAccount({ fresh: true }).catch(() => {})">重新加载当前账号</button>
          </p>
          <template v-else-if="!productReady && !mountError">
            <p class="sr-only skeleton-status" role="status">正在读取当前账号的背包…</p>
            <StarSkeleton :view="activeTab === 'import' ? 'import' : starReviewView" />
          </template>
          <div v-if="mountError" class="yuanstar-mount-error" role="alert">
            星石页面未能加载：{{ mountError }}
            <button type="button" :disabled="mountBusy" @click="mountProduct">重试加载</button>
          </div>
        </div>
      </section>
      <SiteFooter>
        <template #big>星石养成<br /><span>背包 · 整理 · 计划</span></template>
        <template #fine>
          <b>YuanHub</b> · 星石养成工作区<br />
          MaaYuan × 鸢BWiki × 辟雍学府 × YuanAssist 共同搭建<br />
          数据仅供参考，请以游戏内实际背包为准
        </template>
      </SiteFooter>
    </main>
  </div>
</template>

<script setup>
import StarSkeleton from "@/components/skeleton/StarSkeleton.vue";
import { downloadBlob } from '../../utils/downloadFile.js';
import { backupDownloadNotice, FULL_BACKUP_MAX_BYTES, unwrapFullBackup } from '../../utils/backupFile.js';
import BackupExportPanel from '../../components/BackupExportPanel.vue';
import BackupImportPanel from '../../components/BackupImportPanel.vue';
import BackupImportSummary from '../../components/BackupImportSummary.vue';
import BackupImportDetails from '../../components/BackupImportDetails.vue';
import { accountIdentityVersion, useAccountListUpdates } from '../../store/accountList.js'
import { normalizeMaaYuanInventory, starImportKind } from './maayuanInventoryImport.js'
import { assertNoStarImportDraft } from './starImportDraftGuard.js'
import { previewStarInventoryImport, confirmStarInventoryImport } from '../../api/starInventoryImport.js'
import { relabelStarArchive } from './starArchiveExport.js'
import { onWorkspaceTabKeydown, onWorkspaceTabFocus } from "../../utils/workspaceTabs.js";
import { starDiscPath, STAR_QUALITY_LABELS } from "../../data/starDiscs.js";
import { usePersistedTab } from "../../utils/persistedTab.js";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { onBeforeRouteLeave } from "vue-router";
import { Archive, CircleHelp, Check, Plus, Share2 } from "@lucide/vue";
import CompactToolHeader from "../../components/CompactToolHeader.vue";
import ToolTaskPrompt from "../../components/ToolTaskPrompt.vue";
import RecognitionTutorial from "./RecognitionTutorial.vue";
import RecognitionExampleModal from "./RecognitionExampleModal.vue";
import { recognitionTutorialExamples, tutorialStorageKey, tutorialSeen, markTutorialSeen, shouldAutoStartTutorial, tutorialOcrRunning } from "./recognitionTutorial.js";
import { bagReviewInfo, createBagTutorialGate } from "./bagTutorial.js";
import DataAccountContextBar from "../../components/DataAccountContextBar.vue";
import SoftSelect from "../../components/ui/SoftSelect.vue";
import DataExchangeDialog from "../../components/DataExchangeDialog.vue";
import ImportGuide from "../../components/ImportGuide.vue";
import ImportMoreOptions from "../../components/ImportMoreOptions.vue";
import OperatorShareManager from "../../components/operator/OperatorShareManager.vue";
import StarBagImageShare from "../../components/star/StarBagImageShare.vue";
import IslandSidebar from "../../components/IslandSidebar.vue";
import SiteFooter from "../../components/SiteFooter.vue";
import { listAccounts } from "../../api/accounts.js";
import { getCurrent as getCurrentInventory, importInventory } from "../../api/inventory.js";
import { createGrowthPlanInventoryWriter, growthPlanInventorySession } from "./growthPlanInventory.js";
import { createStarCompletionApi } from '../../api/starCompletions.js';
import { createStarCompletionPort } from './starCompletionPort.js';
import { FEATURE_KEYS, isFeatureEnabled, TUTORIALS_ENABLED } from '../../config/features.js';
import { auth } from "../../store/auth.js";
import { activeAccount, isAccountGame } from "../../store/activeAccount.js";
import {
  disposeYuanStarHandle,
  stepYuanStarLevelFromOne,
  waitForYuanStarDisposal,
} from "./embedLifecycle.js";
import { createStarCloudCoordinator } from "./starCloudCoordinator.js";
import { createCloudPlanInheritancePort } from "./starCloudPlanInheritance.js";
import { starCloudFeedback } from "./starCloudStatus.js";
import { createLatestAccountSync } from "./latestAccountSync.js";
import { migrateLegacyYuanStarHostAccount } from "./legacyHostAccountMigration.js";
import { bindStarExchangePreview, isStarExchangePreviewCurrent } from "./starExchangePreviewScope.js";

import { loadEmbedModule } from "./embedResources.js";
import { observeLocalOcrProgressCopy } from "./localOcrProgressCopy.js";
import { observeBagNameGroups } from "./bagNameGroups.js";
import { observeGrowthPlanFilter } from "./growthPlanFilter.js";
import { observeStarDetailSort } from "./starDetailSort.js";

const bagDiscQualities = Object.fromEntries(Object.entries(STAR_QUALITY_LABELS).map(([key, label]) => [label, key]));
const completionDemo = import.meta.env.DEV && isFeatureEnabled(FEATURE_KEYS.STAR_COMPLETION_DEMO);
const mountRoot = ref(null);
let bagNameGroups, growthPlanFilter, starDetailSort;
const mountError = ref("");
const mountBusy = ref(false);
const accounts = ref([]);
useAccountListUpdates(next => { accounts.value = next })
const accountsLoading = ref(false);
const accountError = ref("");
const activeTab = usePersistedTab(
  "star-tabs",
  "review",
  ["import", "review"],
);
const summary = ref({ currentCount: 0, planCount: 0, gameVersion: "如鸢", planInheritancePending: false, planInheritanceOpen: false });
watch(() => summary.value.planInheritancePending || summary.value.planInheritanceOpen, blocked => { if (blocked) recognitionTutorialOpen.value = false; });
const starReviewView = usePersistedTab('star-review-view', 'bag', ['bag', 'plan']);
const starDisplayMode = ref('images');
const starDisplayOptions = [
  { value: 'images', label: '图片视图' },
  { value: 'table', label: '表格视图' },
];
const starDisplayModeAvailable = ref(false);
const growthBottlePending = ref(false);
function growthBottleWriter(owner) {
  const userId = String(auth.userInfo?.id || '');
  const context = starContextVersion, identity = accountIdentityVersion;
  return createGrowthPlanInventoryWriter({
    state: growthPlanInventorySession(userId, owner),
    getCurrent: args => getCurrentInventory(args, { expectedUserId: userId, fresh: true }),
    importInventory: doc => importInventory(doc, { expectedUserId: userId }),
    isCurrent: account => !unmounted && context === starContextVersion && identity === accountIdentityVersion && auth.isLoggedIn &&
      userId === String(auth.userInfo?.id || '') && account === selectedHostAccount()?.accountId,
  });
}
async function runGrowthBottleOperation(owner, operation) {
  const writer = growthBottleWriter(owner);
  const context = starContextVersion, identity = accountIdentityVersion;
  growthBottlePending.value = true;
  try { return await operation(writer); }
  finally {
    if (!unmounted && context === starContextVersion && identity === accountIdentityVersion && owner === selectedHostAccount()?.accountId)
      growthBottlePending.value = writer.hasPending();
  }
}
function syncStarDisplayMode(source) {
  if (!source) return;
  starDisplayModeAvailable.value = typeof source.setInventoryDisplayMode === 'function';
  starDisplayMode.value = source.getInventoryDisplayMode?.() ?? 'images';
  bagGridEnabled.value = typeof source.closeBagEditorIfAllowed === 'function' && starDisplayMode.value === 'images';
}
watch(starReviewView, view => {
  handle?.setReviewView?.(view);
  syncStarDisplayMode(handle);
}, { flush: 'sync' });
const starBrowseEmpty = ref(false);
const bagGridEnabled = ref(false);
const starFiltersOpen = ref(false);
const cloudSyncMessage = ref("");
const cloudSyncError = ref("");
const cloudNeedsRetry = ref(false);
const cloudRecoveryBusy = ref(false);
const cloudRecoveryAction = ref("");
const cloudRecoveryMode = ref("");
const productReady = ref(false);
const cloudWriteBusy = ref(false);
const recognitionTutorialOpen = ref(false);
const helpExampleKind = ref(null);
const emptyBagTutorialOpen = ref(false);
const recognitionTutorialReplayId = ref(0);
const tutorialMode = ref("recognition");
const tutorialCloudReady = ref(false);
const tutorialCloudHistory = ref(false);
const tutorialAccountReady = ref(false);
const recognitionTutorialKey = computed(() => tutorialStorageKey(auth.isLoggedIn ? auth.userInfo?.id : null));
const bagTutorialKey = computed(() => tutorialStorageKey(auth.isLoggedIn ? auth.userInfo?.id : null, "bag"));
const bagTutorialGate = createBagTutorialGate();
const bagTutorialOwner = () => bagTutorialKey.value + ":" + (accountId.value || "guest");
let tutorialCheckSequence = 0;
let recognitionTutorialOwnerKey = "";
let localOcrProgressObserver = null;
let tutorialStatusObserver = null;
let tutorialStatusFrame = 0;

function replayRecognitionTutorial() {
  openTutorial("recognition");
}
function replayBagTutorial() {
  openTutorial("bag");
}
function openTutorial(mode) {
  if (!TUTORIALS_ENABLED || !productReady.value || summary.value.planInheritancePending || summary.value.planInheritanceOpen) return;
  if (mode !== 'bag' && !closeBagEditorIfAllowed()) return;
  if (recognitionTutorialOpen.value || emptyBagTutorialOpen.value) dismissRecognitionTutorial();
  tutorialMode.value = mode;
  recognitionTutorialOwnerKey = tutorialStorageKey(auth.isLoggedIn ? auth.userInfo?.id : null, mode);
  if (mode === 'bag' && !summary.value.currentCount) {
    emptyBagTutorialOpen.value = true;
    return;
  }
  const tab = mode === "recognition" ? "import" : "review";
  if (mode !== 'recognition') {
    starReviewView.value = mode === 'plan' ? 'plan' : 'bag';
    starBrowseEmpty.value = true;
  }
  if (activeTab.value !== tab) setTab(tab);
  recognitionTutorialReplayId.value++;
  // A new component opening always starts at step 1.
  recognitionTutorialOpen.value = true;
}
function revealTutorialStep(step) {
  // Paging explains the current workspace; a missing target never switches pages.
  if (tutorialMode.value === 'bag' && activeTab.value === 'review' && starReviewView.value === 'bag' && step.id === 'find') starFiltersOpen.value = true;
}
function dismissRecognitionTutorial() {
  if (!TUTORIALS_ENABLED) return;
  markTutorialSeen(recognitionTutorialOwnerKey || recognitionTutorialKey.value);
  recognitionTutorialOpen.value = false;
  emptyBagTutorialOpen.value = false;
}
async function checkRecognitionTutorial() {
  if (!TUTORIALS_ENABLED || summary.value.planInheritancePending || summary.value.planInheritanceOpen) return;
  const sequence = ++tutorialCheckSequence;
  if (!productReady.value || !tutorialAccountReady.value || accountsLoading.value || accountError.value ||
      (auth.isLoggedIn && (!auth.userInfo?.id || !selectedHostAccount() || !tutorialCloudReady.value))) return;
  const currentHandle = handle, key = recognitionTutorialKey.value, context = starContextVersion;
  let status;
  try { status = await currentHandle?.getRecognitionTutorialStatus?.(); } catch (_) { return; }
  if (context !== starContextVersion || sequence !== tutorialCheckSequence || currentHandle !== handle || key !== recognitionTutorialKey.value || unmounted) return;
  if (!status?.ready || typeof status.hasHistory !== 'boolean' || tutorialOcrRunning(mountRoot.value)) return;
  const hasHistory = status.hasHistory || tutorialCloudHistory.value;
  const bagEligible = bagTutorialGate.loaded(bagTutorialOwner(), hasHistory);
  if (!bagEligible) markTutorialSeen(bagTutorialKey.value);
  if (bagTutorialGate.shouldStart(bagTutorialOwner(), {
    reviewing: activeTab.value === "review", ready: status.ready, seen: tutorialSeen(bagTutorialKey.value),
    hasEvidence: Boolean(mountRoot.value?.querySelector('.ocr-review [data-review-image]')) &&
      mountRoot.value?.querySelector('.ocr-review .ocr-summary em')?.textContent?.trim() === '已保存识别结果，可再次核对',
  }) && !recognitionTutorialOpen.value && !emptyBagTutorialOpen.value && summary.value.currentCount > 0) replayBagTutorial();
  // Remember experienced users even if they later switch to an empty game account.
  if (hasHistory) { if (!bagEligible) markTutorialSeen(key); return; }
  if (shouldAutoStartTutorial({ ready: status.ready, importing: activeTab.value === 'import', seen: tutorialSeen(key), hasHistory }) && !recognitionTutorialOpen.value && !emptyBagTutorialOpen.value) replayRecognitionTutorial();
}
const showArchive = ref(false);
const starExchangeTab = ref("import");
const starImportSources = [
  { title: "本站星石备份", from: "在星石页「导入/导出」里导出的备份。" },
  { title: "MaaYuan 识别结果", from: "MaaYuan 完整识别后保存的结果文件。游戏截图请用页面上的「导入截图」。" },
];
const starExportNotice = ref("");
watch(showArchive, open => { starExportNotice.value = ""; if (!open) clearStarFile(); });
const showShare = ref(false);
const bagShare = ref(null);
const bagShareStatus = computed(() => {
  if (!auth.isLoggedIn) return '未开启';
  const owner = selectedHostAccount();
  if (!owner) return accountsLoading.value ? '读取中…' : '未开启';
  return bagShare.value?.accountId === owner.accountId ? bagShare.value.starStatus : '读取中…';
});
async function readBagImageInventory() {
  if (!productReady.value || !handle) throw new Error('星石背包正在加载，请稍后重试。');
  const owner = selectedHostAccount()?.accountId;
  const current = handle;
  const filtered = current.getBagImageFilter?.() ?? null;
  const snapshot = await current.getCloudBusinessSnapshot();
  if (!productReady.value || handle !== current || owner !== selectedHostAccount()?.accountId) {
    throw new Error('账号已切换，请重新打开分享窗口。');
  }
  return { inventory: snapshot.inventory, filtered };
}
const starImportPreview = ref(null);
const starSelectedFile = shallowRef(null);
const starImportSourceName = ref("");
const starImportSuccess = ref("");
const starImportCanRetry = ref(false);
const starImportFile = ref(null);
const starExchangeError = ref("");
const starExchangeBusy = ref(false);
let handle = null;
let unmounted = false;
let mountedAccountId = "";
let rejectedSwitchMessage = "";
let starContextVersion = 0;
let starImportSelection = 0;
const queueAccountSync = createLatestAccountSync();

const accountId = computed({
  get: function () {
    return activeAccount.id;
  },
  set: function (value) {
    activeAccount.set(value);
  },
});
const accountGame = computed({
  get: function () {
    return activeAccount.gameFor(accountId.value);
  },
  set: function (value) {
    activeAccount.setGame(value, accountId.value);
  },
});
function message(error, fallback) {
  return error instanceof Error && error.message ? error.message : fallback;
}
function selectedHostAccount() {
  if (!auth.isLoggedIn) return null;
  const account = accounts.value.find(function (item) {
    return item.id === accountId.value;
  });
  return account
    ? {
        accountId: account.id,
        displayName: account.name,
        gameVersion: isAccountGame(account.game)
          ? account.game
          : accountGame.value,
      }
    : null;
}
const starCloud = createStarCloudCoordinator({
  selectedHostAccount,
  onState: function (state) {
    if (state.accountId && state.accountId !== accountId.value) return;
    cloudWriteBusy.value = !!(state.replacing || state.error || state.writer?.saving || state.writer?.pending || state.writer?.error);
    cloudRecoveryAction.value = state.canReloadCloud ? "recover" : (state.error || state.recoveryRequired || state.commandPending) ? "reload" : "";
    tutorialCloudReady.value = Boolean(state.ready);
    tutorialCloudHistory.value = Boolean(state.writer?.revision > 0 || state.writer?.generation > 0);
    const feedback = starCloudFeedback(state);
    cloudSyncMessage.value = feedback.message;
    cloudSyncError.value = feedback.error;
    cloudNeedsRetry.value = Boolean(state.recoveryRequired);
  },
});
function clearCloudSyncFeedback() {
  if (cloudNeedsRetry.value || cloudRecoveryBusy.value) return;
  cloudSyncMessage.value = "";
  cloudSyncError.value = "";
}
async function recoverStarCloud() {
  if (!cloudRecoveryAction.value || cloudRecoveryBusy.value || starExchangeBusy.value || !handle || !selectedHostAccount()) return;
  if (!closeBagEditorIfAllowed()) return;
  const mode = cloudRecoveryAction.value, session = starCloud.state(), currentHandle = handle;
  const context = starContextVersion, identity = accountIdentityVersion;
  const isCurrent = () => !unmounted && context === starContextVersion && identity === accountIdentityVersion && currentHandle === handle && session === starCloud.state();
  cloudRecoveryMode.value = mode;
  cloudRecoveryBusy.value = true;
  try {
    if (mode === "recover") {
      const recovered = await starCloud.discardAndReload({ isCurrent });
      if (!isCurrent()) return;
      if (recovered) {
        cloudSyncMessage.value = "已恢复云端背包，可继续编辑。";
        cloudSyncError.value = "";
      } else cloudSyncError.value = "未能恢复云端背包，待同步记录仍保留。请检查网络、浏览器存储或账号状态后再次恢复。";
    } else await syncHostAccount({ readOnly: true });
  } catch (error) {
    if (isCurrent()) cloudSyncError.value = "未能读取或核对云端背包，本机记录仍保留，请重新加载。";
  } finally { cloudRecoveryBusy.value = false; }
}
function resetStarImportState() {
  ++starImportSelection;
  starExchangeBusy.value = false;
  starImportPreview.value = null;
  starExchangeError.value = "";
  showArchive.value = false;
  if (starImportFile.value) starImportFile.value.value = "";
}
function rejectStaleStarImportPreview() {
  starImportPreview.value = null;
  showArchive.value = false;
  if (starImportFile.value) starImportFile.value.value = "";
  starExchangeError.value = "账号已切换，请重新选择 JSON 档案后再试。";
}
async function loadAccounts() {
  if (!auth.isLoggedIn) {
    accounts.value = [];
    accountId.value = "";
    return;
  }
  accountsLoading.value = true;
  accountError.value = "";
  try {
    const identity = accountIdentityVersion;
    const list = await listAccounts(auth.userInfo?.id, () => {
      if (!unmounted && identity === accountIdentityVersion) void loadAccounts();
    });
    if (unmounted) return;
    if (!Array.isArray(list)) throw new Error("子账号列表不完整，请重新加载。");
    accounts.value = list;
    activeAccount.syncAccounts(accounts.value);
    if (
      !accounts.value.some(function (account) {
        return account.id === accountId.value;
      })
    )
      accountId.value = accounts.value[0]?.id || "";
  } catch (error) {
    accountError.value = message(error, "子账号加载失败");
  } finally {
    accountsLoading.value = false;
  }
}
async function syncHostAccount({ readOnly = false, fresh = false, migratedHost } = {}) {
  if (completionDemo) return false;
  if (!handle) return false;
  const host = selectedHostAccount(), identity = accountIdentityVersion;
  if (!host || host.accountId !== mountedAccountId) productReady.value = false;
  tutorialAccountReady.value = false;
  return queueAccountSync(async function (isLatest) {
    const currentHandle = handle;
    const isCurrent = () => isLatest() && !unmounted && identity === accountIdentityVersion && currentHandle === handle && (host?.accountId || "") === (selectedHostAccount()?.accountId || "");
    const previousAccountId = mountedAccountId;
    try {
      if (!isCurrent()) return false;
      const alreadyMigrated = migratedHost && host?.accountId === migratedHost.accountId &&
        host.gameVersion === migratedHost.gameVersion && host.displayName === migratedHost.displayName;
      if (host && !alreadyMigrated) {
        await migrateLegacyYuanStarHostAccount(host);
      }
      if (!isCurrent()) return false;
      await currentHandle.setHostAccount(host);
      if (!isCurrent()) return false;
      mountedAccountId = host?.accountId || "";
      growthBottlePending.value = host ? growthBottleWriter(host.accountId).hasPending() : false;
      if (previousAccountId && previousAccountId !== mountedAccountId)
        resetStarImportState();
      clearCloudSyncFeedback();
      const entered = await starCloud.enter(currentHandle, { readOnly, fresh, isCurrent });
      if (!isCurrent()) return false;
      if (host && !entered) cloudSyncError.value = "暂时无法读取云端背包，请重试加载；本机数据没有被覆盖。";
      tutorialAccountReady.value = !host || entered;
      if (host) { accountError.value = rejectedSwitchMessage; rejectedSwitchMessage = ""; }
      productReady.value = true;
      currentHandle.setReviewView?.(starReviewView.value);
      syncStarDisplayMode(currentHandle);
      currentHandle.setActiveTab(activeTab.value);
      starDetailSort?.restore();
      if (entered) void currentHandle.recoverCompletion?.();
      return true;
    } catch (error) {
      if (!isCurrent()) return false;
      rejectedSwitchMessage = message(error, "星石账号切换失败");
      if (mountedAccountId && accounts.value.some(account => account.id === mountedAccountId)) accountId.value = mountedAccountId;
      accountError.value = rejectedSwitchMessage;
      throw error;
    }
  });
}
function openStarExchange() {
  clearCloudSyncFeedback();
  if (!handle || !productReady.value) {
    cloudSyncError.value = "星石工作区尚未加载完成。";
    return;
  }
  starExchangeTab.value = "import";
  showArchive.value = true;
  starExchangeError.value = "";
}
async function exportStarArchive() {
  clearCloudSyncFeedback();
  if (!handle || !productReady.value) {
    cloudSyncError.value = "星石工作区尚未加载完成。";
    return;
  }
  const host = selectedHostAccount();
  if (!host || starExchangeBusy.value) return;
  const source = handle, context = starContextVersion, identity = accountIdentityVersion, selection = starImportSelection;
  const current = () => !unmounted && showArchive.value && source === handle && context === starContextVersion && identity === accountIdentityVersion && selection === starImportSelection && productReady.value;
  starExchangeBusy.value = true;
  starExchangeError.value = "";
  starExportNotice.value = "";
  try {
    const data = await relabelStarArchive(source.exportDataExchange(), host.displayName, host.gameVersion);
    if (!current()) return;
    downloadBlob(data.blob, data.filename);
    starExportNotice.value = backupDownloadNotice(data.filename);
  } catch (error) {
    if (current()) starExchangeError.value = message(error, "导出档案失败。");
  } finally {
    if (selection === starImportSelection) starExchangeBusy.value = false;
  }
}
function clearStarFile() {
  starImportPreview.value = null;
  starSelectedFile.value = null;
  starImportSourceName.value = starImportSuccess.value = starExchangeError.value = "";
  starImportCanRetry.value = false;
}
function onStarImportFile(event) {
  const file = event?.target?.files?.[0];
  if (event?.target) event.target.value = "";
  return previewStarFile(file);
}
async function previewStarFile(file) {
  if (!file || !handle || !productReady.value || starExchangeBusy.value) return;
  const source = handle, context = starContextVersion, identity = accountIdentityVersion;
  const host = selectedHostAccount(), selection = ++starImportSelection;
  clearStarFile();
  starSelectedFile.value = file;
  const current = () => !unmounted && source === handle && context === starContextVersion && identity === accountIdentityVersion && selection === starImportSelection && productReady.value;
  starExchangeBusy.value = true;
  try {
    const text = file.size > FULL_BACKUP_MAX_BYTES ? undefined : await file.text();
    await unwrapFullBackup(file, 'star', { text });
    if (!current()) return;
    if (file.size > 20 * 1024 * 1024) throw new Error('文件超过 20 MB 限制。');
    const raw = JSON.parse(text);
    if (!current()) return;
    let preview;
    if (starImportKind(raw) === 'backup') {
      preview = await source.previewDataExchangeImport(file);
      if (current() && typeof raw.accountDisplayName === 'string') starImportSourceName.value = raw.accountDisplayName;
    } else {
      if (!host) throw new Error('请先登录并选择目标游戏账号，再导入 MaaYuan 识别结果。');
      const normalized = await normalizeMaaYuanInventory(raw);
      if (!current()) return;
      const body = { ...normalized, game: host.gameVersion };
      const remote = await previewStarInventoryImport(host.accountId, body);
      if (!current()) return;
      if (remote.account_id !== host.accountId || remote.game !== host.gameVersion) throw new Error('目标账号已变化，请重新选择文件。');
      const doc = normalized.document;
      preview = { maayuan: true, fileName: file.name, format: 'json', sourceLabel: normalized.source_format === 'local-ocr' ? 'MaaYuan 本地完整识别' : 'MaaYuan 结构化同步批次',
        accountName: host.displayName, game: host.gameVersion, counts: doc.counts, inventoryCount: doc.inventory.length,
        bag: { currentCount: doc.inventory.length, capacity: doc.bag?.capacity ?? null }, experience: doc.experience,
        alreadySynced: remote.already_synced, body: { ...body, expected_generation: remote.generation, expected_revision: remote.revision } };
    }
    if (current()) starImportPreview.value = { ...bindStarExchangePreview(preview, accountId.value), context, identity, selection };
  } catch (error) {
    if (current()) starImportCanRetry.value = true;
    if (current()) starExchangeError.value = error instanceof SyntaxError ? "JSON 无法解析，请检查文件内容后重新选择。" : message(error, "导入档案校验失败，请核对文件后重新选择。");
  } finally {
    if (selection === starImportSelection) starExchangeBusy.value = false;
  }
}
async function confirmStarImport() {
  if (!handle || !starImportPreview.value || starExchangeBusy.value) return;
  const bound = starImportPreview.value, source = handle;
  const current = () => !unmounted && source === handle && bound.context === starContextVersion && bound.identity === accountIdentityVersion && bound.selection === starImportSelection && isStarExchangePreviewCurrent(bound, accountId.value);
  if (!current()) { rejectStaleStarImportPreview(); return; }
  if (!closeBagEditorIfAllowed()) return;
  const preview = bound.preview;
  starExchangeBusy.value = true;
  starExchangeError.value = "";
  let lease, submitted = false;
  try {
    if (preview.maayuan) {
      await assertNoStarImportDraft(bound.accountId, mountRoot.value);
      if (!current()) return;
      const scope = starCloud.ocrRebuildScope();
      if (scope.generation !== preview.body.expected_generation || scope.revision !== preview.body.expected_revision) {
        starImportPreview.value = null;
        starImportCanRetry.value = true;
        throw new Error('预览后背包已变化，请重试预览。');
      }
      lease = starCloud.beginCompletion(scope);
      // No write before this point. The lease prevents local edits during POST/read/adoption.
      await confirmStarInventoryImport(bound.accountId, preview.body);
      submitted = true;
      if (!current() || !lease.isCurrent()) return;
      // Validated cloud read and adoption use the existing coordinator; no workspace remount.
      await lease.refresh();
      if (!current() || !lease.isCurrent()) return;
      // The pending-plan port reads a command scope, which is available only
      // after the import lease has released its write lock.
      lease.release();
      lease = null;
      source.setReviewView?.(starReviewView.value);
      cloudSyncMessage.value = preview.alreadySynced ? '本次识别结果已保存，未重复重建。' : '识别结果已保存；如有旧计划待继承，请前往养成计划处理。';
    } else await source.confirmDataExchangeImport(preview);
    if (!current()) return;
    starImportSuccess.value = preview.alreadySynced ? "本批次已保存，未重复重建。" : `已导入 ${preview.inventoryCount} 颗星石。`;
    starImportPreview.value = null;
  } catch (error) {
    if (!current()) return;
    if (lease && (submitted || ![400, 401, 403, 404, 409, 422].includes(Number(error?.status)))) {
      const recovery = '补传结果尚待核对，请重新加载云端后重试同一文件；原文件与本机草稿保留。';
      lease.fail(new Error(recovery));
      starExchangeError.value = message(error, '暂时无法确认同步结果') + '。' + recovery;
      return;
    }
    if (error?.code === "cloud_replacement_local_pending" || error?.code === "star_rebuild_uncertain") {
      starImportPreview.value = null;
      starExchangeError.value = error?.code === "star_rebuild_uncertain"
        ? "尚无法确认档案是否已替换，请先重新加载核对，不要重复导入。"
        : message(error, "云端档案已替换，本机尚未同步完成，请重新加载核对。");
    } else starExchangeError.value = message(error, preview.maayuan
      ? '补传未确认成功，请保留原文件并重试同一批次；不要生成新批次。'
      : '档案尚未导入，请核对文件后重试。');
  } finally {
    lease?.release();
    if (bound.selection === starImportSelection) starExchangeBusy.value = false;
  }
}
async function mountProduct() {
  if (mountBusy.value || unmounted) return;
  mountBusy.value = true;
  mountError.value = "";
  productReady.value = false;
  try {
    await waitForYuanStarDisposal();
    if (unmounted || !mountRoot.value) return;
    mountRoot.value.replaceChildren();
    if (import.meta.env.DEV && isFeatureEnabled(FEATURE_KEYS.STAR_COMPLETION_DEMO)) {
      const { mountStarCompletionDemo, loadStarCompletionDemoProduct } = await import('./dev/starCompletionDemo.js');
      const product = await loadStarCompletionDemoProduct(loadEmbedModule);
      if (unmounted || !mountRoot.value) return;
      handle = await mountStarCompletionDemo(product, mountRoot.value, next => { summary.value = next; });
      productReady.value = true; activeTab.value = 'review'; starReviewView.value = 'plan';
      return;
    }
    const identity = accountIdentityVersion;
    const [product] = await Promise.all([loadEmbedModule(), loadAccounts()]);
    if (unmounted || !mountRoot.value) return;
    if (accountError.value) throw new Error(accountError.value);
    if (identity !== accountIdentityVersion) throw new Error("登录身份已变化，请重新加载星石背包。");
    const initialHostAccount = selectedHostAccount();
    const context = starContextVersion;
    if (initialHostAccount)
      await migrateLegacyYuanStarHostAccount(initialHostAccount);
    if (unmounted || !mountRoot.value) return;
    if (identity !== accountIdentityVersion || context !== starContextVersion) throw new Error("账号已切换，请重新加载星石背包。");
    const mountedHandle = product.mountYuanStar(mountRoot.value, {
      completion: createStarCompletionPort({
        api: createStarCompletionApi({ userId: String(auth.userInfo?.id || '') }), coordinator: starCloud,
        identity: () => auth.isLoggedIn ? { userId: String(auth.userInfo?.id || ''), game: selectedHostAccount()?.gameVersion } : null,
        enabled: isFeatureEnabled(FEATURE_KEYS.STAR_COMPLETION),
      }),
      assetBaseUrl: "/yuanstar-embed/",
      embedded: true,
      bagDiscUrl: (kind, quality) => starDiscPath(kind === '主星' ? 'main' : 'support', bagDiscQualities[quality]),
      reviewView: starReviewView.value,
      onReadBreakthroughInventory: owner => runGrowthBottleOperation(owner, writer => writer.read(owner)),
      onSaveBreakthroughInventory: (owner,id,count) => runGrowthBottleOperation(owner, writer => writer.save(owner,id,count)),
      onAcceptBreakthroughInventory: (owner,id,count) => runGrowthBottleOperation(owner, writer => writer.acceptCurrent(owner,id,count)),
      hostAccount: initialHostAccount,
      onBusinessStateCommitted: function (event) { return starCloud.committed(event); },
      onPrepareBulkDelete: (owner, ids, undo) => auth.isLoggedIn ? starCloud.prepareBulkDelete(owner, ids, undo) : null,
      onApplyRecoveredPlan: function (snapshot, scope) { return starCloud.applyRecoveredPlan(snapshot, scope); },
      cloudPlanInheritance: createCloudPlanInheritancePort({ coordinator: starCloud }),
      getOcrRebuildScope: function () { return starCloud.ocrRebuildScope(); },
      onOcrRebuild: async function (snapshot, recoveryPointId, scope) {
        const owner = bagTutorialOwner(), context = starContextVersion;
        const result = await starCloud.rebuildOcr(snapshot, recoveryPointId, scope);
        // Observe the existing successful OCR handoff. The tour also waits for the persisted review DOM.
        if (TUTORIALS_ENABLED && !unmounted && context === starContextVersion && owner === bagTutorialOwner()) bagTutorialGate.ocrCompleted(owner);
        return result;
      },
      onReplacementImport: function (snapshot) { if (TUTORIALS_ENABLED) bagTutorialGate.cancelOcr(bagTutorialOwner()); return starCloud.replaceImport(snapshot); },
      onListRecoveryPoints: function () { return starCloud.listRecoveryPoints(); },
      onRestoreRecoveryPoint: function (pointId) { if (TUTORIALS_ENABLED) bagTutorialGate.cancelOcr(bagTutorialOwner()); return starCloud.restorePoint(pointId); },
      onRestoreLocalPoint: function (snapshot) { if (TUTORIALS_ENABLED) bagTutorialGate.cancelOcr(bagTutorialOwner()); return starCloud.restoreLocal(snapshot); },
      onSummaryChange: function (nextSummary) {
        summary.value = nextSummary;
      },
      onActiveTabChange: function (tab) {
        if (tab === 'review' && activeTab.value === 'import') starBrowseEmpty.value = true;
        activeTab.value = tab;
      },
      onReviewViewChange: function (view) {
        starReviewView.value = view;
      },
    });
    if (unmounted) {
      await mountedHandle.dispose();
      return;
    }
    handle = mountedHandle;
    syncStarDisplayMode(mountedHandle);
    localOcrProgressObserver?.disconnect();
    localOcrProgressObserver = observeLocalOcrProgressCopy(mountRoot.value);
    await syncHostAccount({ migratedHost: initialHostAccount });
  } catch (error) {
    productReady.value = false;
    if (handle) {
      const failedHandle = handle;
      handle = null;
      try { await disposeYuanStarHandle(failedHandle); } catch (_error) {}
    }
    if (!unmounted) mountError.value = message(error, "请稍后重试。");
  } finally {
    mountBusy.value = false;
  }
}
function setTab(tab) {
  if (tab === activeTab.value || !closeBagEditorIfAllowed()) return;
  if (tab === 'review' && activeTab.value === 'import') starBrowseEmpty.value = true;
  activeTab.value = tab;
  if (productReady.value) handle?.setActiveTab(tab);
}
function closeBagEditorIfAllowed() {
  return handle?.closeBagEditorIfAllowed?.() !== false;
}
onBeforeRouteLeave(closeBagEditorIfAllowed);

function setStarDisplayMode(mode) {
  if (!handle?.setInventoryDisplayMode?.(mode)) return;
  starDisplayMode.value = mode;
  bagGridEnabled.value = mode === 'images';
}
function setWorkspaceView(view) {
  if (view !== starReviewView.value && !closeBagEditorIfAllowed()) return;
  starReviewView.value = view;
  setTab('review');
}
async function openManualStarAdd() {
  starBrowseEmpty.value = true;
  setWorkspaceView('bag');
  await nextTick();
  const addButton = mountRoot.value?.querySelector('#add-current-row');
  if (addButton && !addButton.disabled) addButton.click();
}
watch([() => auth.isLoggedIn, () => auth.userInfo?.id], resetStarImportState, { flush: 'sync' });
watch([accountId, accountGame, () => auth.userInfo?.id, () => auth.isLoggedIn], () => {
  showShare.value = false;
  bagNameGroups?.reset();
}, { flush: 'sync' });
watch([accountId, accountGame], () => {
  if (completionDemo) return;
  starContextVersion++;
  ++tutorialCheckSequence;
  recognitionTutorialOpen.value = false;
  emptyBagTutorialOpen.value = false;
  recognitionTutorialOwnerKey = '';
  starBrowseEmpty.value = false;
  tutorialAccountReady.value = false;
  bagTutorialGate.reset();
  productReady.value = false;
  starCloud.leave();
  resetStarImportState();
  if (handle && !unmounted) void syncHostAccount().catch(() => {});
}, { flush: "sync" });
if (TUTORIALS_ENABLED) {
  watch([productReady, tutorialAccountReady, tutorialCloudReady, tutorialCloudHistory, activeTab, recognitionTutorialKey, summary], () => { void checkRecognitionTutorial(); }, { flush: "post" });
  watch(recognitionTutorialKey, () => {
    ++tutorialCheckSequence;
    recognitionTutorialOpen.value = false;
    emptyBagTutorialOpen.value = false;
    recognitionTutorialOwnerKey = '';
    bagTutorialGate.reset();
  }, { flush: "sync" });
  watch([activeTab, starReviewView], ([tab, view]) => {
    if ((recognitionTutorialOpen.value || emptyBagTutorialOpen.value) && (tab !== (tutorialMode.value === "recognition" ? "import" : "review") || (tutorialMode.value === "plan" && view !== "plan"))) dismissRecognitionTutorial();
  });
}
onMounted(function () {
  bagNameGroups = observeBagNameGroups(mountRoot.value, closeBagEditorIfAllowed);
  growthPlanFilter = observeGrowthPlanFilter(mountRoot.value);
  starDetailSort = observeStarDetailSort(mountRoot.value);
  document.addEventListener('click', stepYuanStarLevelFromOne, true);
  if (completionDemo) { void mountProduct(); return; }
  // Draft restoration may finish after the first summary. Recheck on the
  // embed's actual render, without polling or changing its business lifecycle.
  if (TUTORIALS_ENABLED) {
    tutorialStatusObserver = new MutationObserver(() => {
      if (tutorialStatusFrame) return;
      tutorialStatusFrame = requestAnimationFrame(() => {
        tutorialStatusFrame = 0;
        void checkRecognitionTutorial();
      });
    });
    if (mountRoot.value) tutorialStatusObserver.observe(mountRoot.value, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['class', 'disabled'] });
  }
  void mountProduct();
});
onBeforeUnmount(function () {
  bagNameGroups?.disconnect();
  growthPlanFilter?.disconnect();
  starDetailSort?.disconnect();
  document.removeEventListener('click', stepYuanStarLevelFromOne, true);
  localOcrProgressObserver?.disconnect();
  tutorialStatusObserver?.disconnect();
  cancelAnimationFrame(tutorialStatusFrame);
  unmounted = true;
  starCloud.leave();
  productReady.value = false;
  const current = handle;
  handle = null;
  if (current) void disposeYuanStarHandle(current).catch(function () {});
});
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.star-main :deep(.compact-tool-description) { color: var(--ink); }
.page-star #product-root :deep(.product-toast) {
  pointer-events: none;
}
.star-tutorial-replay, .star-help-tutorial {
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
}
.star-help-examples button { border: 1px solid var(--line); border-radius: 12px; background: var(--cream); color: var(--ink); cursor: pointer; }
.star-help-examples button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.archive-toggle {
  border: 1.5px solid var(--line);
  border-radius: 999px;
  color: var(--ink-60);
  background: transparent;
  cursor: pointer;
  transition: all 0.3s var(--ease);
}
.archive-toggle:disabled {
  cursor: not-allowed;
  opacity: 0.45;
}
.star-import-details { margin: 0; }
.star-import-details dd { margin: 0; }
.star-exchange-error { color: var(--theme-danger-text, var(--rouge)); }
.star-sync-state {
  color: var(--ink-60);
}
.star-sync-state.is-error {
  color: var(--theme-danger-text, var(--rouge));
}
.star-sync-retry {
  border: 0;
  background: transparent;
  color: var(--theme-strong-text, var(--tea));
  text-decoration: underline;
  text-underline-offset: 2px;
  cursor: pointer;
}
.star-sync-retry:hover:not(:disabled) { color: var(--theme-accent-text, var(--accent)); }
.star-sync-retry:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; border-radius: 2px; }
.star-sync-retry:disabled { opacity: .55; cursor: wait; }
.star-sync-cloud { max-width: calc(100% - 8px); white-space: normal; text-align: start; overflow-wrap: anywhere; }
#product-root {
  background: transparent;
}
.yuanstar-mount-error {
  border: 1px solid var(--theme-danger-line, rgba(166, 81, 74, 0.45));
  border-radius: 14px;
  color: var(--theme-danger-text, var(--rouge));
  background: var(--surface);
}
.yuanstar-mount-loading { color: var(--ink-60); }
.yuanstar-mount-error button {
  border: 1px solid currentColor;
  border-radius: 8px;
  background: transparent;
  color: inherit;
  cursor: pointer;
}
.yuanstar-mount-error button:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
.star-import-action { border-radius: 8px; }
.star-empty-buttons { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; }

.star-summary-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 8px;
}
.star-summary-row > .tool-summary { min-width: 0; margin: 0; }
.star-summary-row > .star-display-mode,
.star-workbench-header > .star-import-action { inline-size: 6.4rem; }
.star-workbench-header > .star-import-action {
  margin-inline-start: auto;
  justify-content: center;
  gap: 5px;
  padding-inline: 8px;
}
@media (max-width: 767px) {
  .star-workbench-header { flex-wrap: wrap; }
  .star-workbench-header > .star-tutorial-replay { order: 1; flex-basis: 100%; }
}
.star-display-mode {
  grid-column: 2;
  justify-self: end;
  --control-h: 32px;
}
.star-display-mode :deep(.soft-select-trigger),
.star-display-mode :deep(.soft-select-option) {
  align-items: center;
  font-size: 13px;
  line-height: 1.25;
}
.star-display-mode :deep(.soft-select-trigger) { padding: 4px 26px 4px 10px; }
.star-display-mode :deep(.soft-select-option) { padding: 4px 6px; }
.star-display-mode :deep(.soft-select-trigger::after) { right: 10px; }
.page-star #product-root :deep(.review-toolbar) { border: 0; border-radius: 0; background: transparent; }
.page-star #product-root :deep(.is-bag-view .bag-filters) { border: 1px solid var(--line); border-radius: var(--radius-card, 12px); background: var(--surface); }
.page-star #product-root :deep(.filter-strip) { border: 0; }
.page-star #product-root :deep(.filter-strip #name-filter) { background: var(--surface); }
.page-star #product-root :deep(.filter-strip #clear-filter) { border: 0; background: transparent; color: var(--theme-strong-text, var(--tea)); }
.page-star #product-root:not(.filters-open) :deep(.inventory-facts) { border: 0; background: transparent; }
.page-star #product-root :deep(.review-overview) { border-radius: 8px; background: var(--surface); }
.page-star #product-root :deep(.inventory-facts .save-state) { border-radius: 4px; background: var(--surface); }
.page-star #product-root :deep(.inventory-panel > header h2) { color: var(--theme-strong-text, var(--tea)); }
/* 嵌入产物的控件尺寸由宿主覆盖。 */
.page-star #product-root :deep(:is(.star-completion-dialog .button, .completion-boundary, .image-lightbox footer .button)) { min-height: var(--control-h); }
.page-star #product-root :deep(.star-completion-dialog button:is([data-completion-close], [data-completion-confirm])) { min-height: var(--control-h-lg); }
.page-star #product-root :deep(:is(.completion-resource-primary input, .is-bag-view .bag-counts input, .is-bag-view .bag-stock-input)) { min-height: var(--control-h); padding-block: 5px; font-weight: 400; }
.page-star #product-root :deep(.lightbox-tools .button) { min-width: var(--control-h-sm); min-height: var(--control-h-sm); }
.page-star #product-root :deep(.image-lightbox .icon-button) { min-width: var(--control-h-lg); min-height: var(--control-h-lg); }
:global(body:has(.page-star) .plan-inheritance-dialog :is(.button, .yuanstar-dropdown-portal-option, .inheritance-groups summary)) { min-height: var(--control-h); }
:global(body:has(.page-star) .plan-inheritance-dialog :is(header .button, button[data-inheritance-confirm])) { min-height: var(--control-h-lg); }
@media (max-width: 767px) {
  .page-star #product-root :deep(:is(.completion-resource-primary input, .is-bag-view .bag-counts input, .is-bag-view .bag-stock-input)) { font-size: 16px; }
}
/* Star actions keep the same compact height for mouse and touch input.
   Inline name tooltips, image previews and modal backdrops are content surfaces. */
.star-sync-state.is-error, .star-sync-state.is-warning { border: 1px solid currentColor; border-radius: 8px; background: var(--surface); }
.star-sync-state.is-warning:not(.is-error) { color: var(--theme-accent-text, var(--accent-strong)); }
</style>
<style scoped>
.star-share-toggle { border-radius: 10px; background: color-mix(in srgb, var(--yellow) 28%, var(--surface)); color: var(--theme-strong-text, var(--tea)); }
.star-share-status { display: inline-flex; align-items: center; gap: 5px; padding: 1px 6px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); font-size: 10px; font-weight: 700; line-height: 1.45; }
.star-share-status::before { content: ''; width: 6px; height: 6px; flex: none; border-radius: 50%; background: var(--ink-60); }
.star-share-status.is-sharing::before { background: var(--theme-success-bg, #6f9f76); box-shadow: 0 0 0 2px rgb(111 159 118 / 14%); }
</style>
<style scoped src="./starBagHost.css"></style>
<style scoped src="./starHostDesktop.css"></style>
<style scoped src="./starHostMobile.css"></style>
