<template>
  <div v-if="canUseBattleImages" class="page-battle-images">
    <IslandSidebar />
    <main id="main-content" class="battle-tool" :class="{ 'is-recording': kind === 'actions' && recording }" :style="stickyStyle">
      <div v-if="!isPhone" ref="stickyAnchor" class="battle-sticky-anchor">
        <div v-if="showStickyBar" class="battle-sticky-bar">
          <div class="wrap battle-sticky-controls">
            <details ref="stickyDraftMenu" class="battle-draft-menu battle-sticky-draft" name="battle-drafts" @keydown.esc.stop="closeDraftMenu(true)">
              <summary><template v-if="cloud"><span class="battle-draft-prefix">我的攻略 ·</span><span class="battle-draft-current">{{ currentTitle }}</span></template><template v-else>我的攻略</template><ChevronDown :size="14" aria-hidden="true" /></summary>
              <BattleDraftMenu v-bind="draftMenuBindings" :clear-disabled="!canClearDraft" @clear="clearDraftFromMenu" />
            </details>
            <span class="battle-sticky-divider" aria-hidden="true"></span>
            <div v-if="editor" class="battle-sticky-modes" role="group" aria-label="切换编辑内容">
              <button v-for="mode in MODES" :key="mode.value" type="button" :aria-pressed="kind === mode.value" @click="switchStickyMode(mode.value)">
                <component :is="mode.icon" :size="15" aria-hidden="true" />{{ mode.label }}
              </button>
            </div>
            <div class="battle-sticky-actions">
              <span class="battle-save-status">{{ saveStatus }}</span>
              <button class="battle-sticky-top" type="button" aria-label="回到页面顶部" @click="backToTop"><ArrowUp :size="15" aria-hidden="true" /></button>
              <button ref="stickyExportButton" class="battle-primary" type="button" :disabled="accountsLoading || exportBusy" @click="openExportFrom($event.currentTarget)">
                <Download :size="15" aria-hidden="true" />{{ exportLabel }}
              </button>
            </div>
          </div>
          <div v-if="showStickyColumns" class="battle-sticky-column-strip" aria-hidden="true">
            <div class="wrap">
              <div class="battle-sticky-column-frame">
                <table class="battle-sticky-column-table">
                  <colgroup :style="{ '--battle-slot-count': battleRecorder.displayColumns.length, '--battle-filled-count': battleRecorder.filledColumnCount }">
                    <col class="battle-leading-column">
                    <col v-for="column in battleRecorder.displayColumns" :key="column.slots[0]" class="battle-slot-column" :class="{ 'is-filled-slot': column.name }">
                    <col class="battle-remark-column">
                  </colgroup>
                  <tbody><tr>
                    <td class="battle-sticky-column-label">回合</td>
                    <td v-for="column in battleRecorder.displayColumns" :key="column.slots[0]" :class="{ 'is-empty-slot': !column.name }">
                      <span class="battle-sticky-column-cell">
                        <b>{{ column.position }}</b>
                        <span v-if="column.merged" class="battle-pair-portraits">
                          <span v-for="(member, index) in column.operators" :key="column.slots[index]">
                            <img v-if="battleRecorder.portraits[column.slots[index]]" :src="battleRecorder.portraits[column.slots[index]]" alt="">
                            <span v-else>{{ member.name.slice(-1) }}</span>
                          </span>
                        </span>
                        <img v-else-if="column.name && battleRecorder.portraits[column.slots[0]]" :src="battleRecorder.portraits[column.slots[0]]" alt="">
                        <strong v-if="column.name">{{ column.name }}</strong>
                        <span v-else>空</span>
                      </span>
                    </td>
                    <td class="battle-sticky-column-label">备注</td>
                  </tr></tbody>
                </table>
              </div>
            </div>
          </div>
        </div>
      </div>
      <CompactToolHeader ref="toolHeader" help-page-key="battle-images" mobile-context title="配队与操作图">
        <template #account>
          <div class="battle-header-account">
            <DataAccountContextBar v-if="userId" compact :accounts="accounts" :account-id="sourceAccountId" :game="account?.game || ''" :is-logged-in="true" :loading="accountsLoading" :error="accountError" :before-switch="beforeAccountSwitch" />
            <label v-if="!account" class="battle-game-field">游戏<select v-model="draft.game" aria-label="游戏"><option>如鸢</option><option>代号鸢</option></select></label>
            <button v-if="accountError" type="button" @click="loadAccounts">重试读取账号</button>
            <span v-if="account && !accountsLoading && loading" class="battle-header-status" role="status">正在读取我的密探…</span>
            <button v-if="account && !accountsLoading && error" type="button" :disabled="loading" @click="readAccount">重试读取</button>
          </div>
        </template>
        <template #help>
          <p>五位密探固定成列。点击练度直接填写，点击密探、命盘、星石或动作展开编辑。命盘可按词条标记携带、必须或禁用。练度方案可复用单人或整队的练度、命盘和星石。</p>
          <p>登录并选择游戏账号后，攻略随账号保存在云端且仅本人可见。未登录时只保存在当前浏览器，清理浏览器数据会丢失。修改攻略不写回账号档案。未知信息可留空，PNG 无法恢复攻略，图片与攻略均不会自动上传。</p>
        </template>
        <template #help-extra>
          <p>每个游戏账号最多保存 {{ draftLimit }} 份云端攻略，可在「我的攻略」切换或新建{{ isPhone ? '（手机底栏）' : '' }}。{{ isPhone ? '「清空攻略」' : '「我的攻略」里的「清空当前攻略」' }}会清空当前攻略并保留署名，可立即撤销。</p>
        </template>
        <template #primary-actions>
          <span class="battle-save-status" role="status">{{ saveStatus }}</span>
          <button ref="exportButton" class="battle-primary" type="button" :disabled="accountsLoading || exportBusy" @click="openExportFrom($event.currentTarget)">
            <Download :size="16" aria-hidden="true" />{{ exportLabel }}
          </button>
        </template>
        <template #actions>
          <details v-if="!isPhone" ref="draftMenu" class="battle-draft-menu" name="battle-drafts" @keydown.esc.stop="closeDraftMenu(true)">
            <summary><template v-if="cloud"><span class="battle-draft-prefix">我的攻略 ·</span><span class="battle-draft-current">{{ currentTitle }}</span></template><template v-else>我的攻略</template><ChevronDown :size="14" aria-hidden="true" /></summary>
            <BattleDraftMenu v-bind="draftMenuBindings" :clear-disabled="!canClearDraft" @clear="clearDraftFromMenu" />
          </details>
        </template>
      </CompactToolHeader>
      <div class="wrap battle-document">
        <input ref="fileInput" type="file" accept=".json,application/json" aria-label="选择攻略文件" hidden @change="importDraft">
        <p v-if="fileError" ref="fileErrorEl" role="alert" class="battle-error">{{ fileError }}</p>
        <p v-if="saveError" role="alert" class="battle-error">
          {{ saveError }}
          <button v-if="discError" type="button" @click="kind = 'team'; teamEditor?.revealDiscError()">定位命盘问题</button>
          <button v-else type="button" @click="retrySave">{{ blocked ? '覆盖本机存档' : '重试保存' }}</button>
        </p>
        <p v-if="cloudError || failedUndo" role="alert" class="battle-error">
          {{ cloudError || '撤销失败，可导出已删除的攻略文件。' }}
          <template v-if="conflict">
            <button type="button" :disabled="cloudMutating" @click="resolveConflict(true)">{{ missingCloudDraft ? '另存为云端攻略' : '保留本机修改' }}</button>
            <button v-if="missingCloudDraft" type="button" @click="downloadDraft(draft)">导出本机草稿</button>
            <button type="button" :disabled="cloudMutating" @click="useCloudVersion">{{ missingCloudDraft ? '放弃本机草稿' : '载入云端版本' }}</button>
          </template>
          <button v-else-if="cloudError && !cloudLoading && (!failedUndo || cloudUnavailable)" type="button" @click="retryCloud">重试</button>
          <button v-if="failedUndo" ref="undoExportButton" type="button" @click="downloadDraft(failedUndo.value)">导出已删除的攻略</button>
        </p>
        <p v-if="error" role="alert" class="battle-error">{{ error }}</p>
        <p v-if="accountsLoading || cloudLoading" role="status">{{ accountsLoading ? '正在读取账号与攻略…' : '正在读取云端攻略…' }}</p>
        <template v-else-if="!cloudUnavailable">
          <div class="battle-meta-heading">
            <strong>出图文字</strong><span class="battle-field-hint">配队图与操作图共用</span>
          </div>
          <section class="battle-meta" aria-label="图片基本信息">
            <div class="battle-text-field">
              <div class="battle-field-heading">
                <label id="battle-guide-title-label" for="battle-guide-title" class="battle-field-label">攻略名</label>
                <span id="battle-guide-title-hint" class="battle-field-hint">显示在图片顶部 · 选填</span>
              </div>
              <input id="battle-guide-title" v-model="draft.title" class="battle-title-input" type="text" aria-labelledby="battle-guide-title-label" aria-label="标题或关卡" aria-describedby="battle-guide-title-hint" maxlength="120" placeholder="给这份攻略起个名字，如「兰台 30 层低配」">
            </div>
            <div class="battle-text-field">
              <div class="battle-field-heading">
                <label for="battle-guide-author" class="battle-field-label">署名</label>
                <span id="battle-guide-author-hint" class="battle-field-hint">选填</span>
              </div>
              <input id="battle-guide-author" v-model="draft.author" type="text" aria-describedby="battle-guide-author-hint" maxlength="60" placeholder="作者昵称或 ID">
            </div>
          </section>
          <!-- 两种出图共用这份选填说明。 -->
          <Teleport defer to="#battle-note-after-workspace" :disabled="isPhone">
            <section class="battle-common-note battle-text-field" aria-labelledby="battle-note-title">
              <div class="battle-field-heading">
                <h2 id="battle-note-title"><label for="battle-guide-note" class="battle-field-label">打法说明</label></h2>
                <span id="battle-guide-note-hint" class="battle-field-hint">{{ isPhone || isTablet ? '显示在图底 · 选填' : '显示在图片底部 · 配队图与操作图共用' }}</span>
              </div>
              <textarea id="battle-guide-note" v-model="draft.note" aria-describedby="battle-guide-note-hint" maxlength="2000" rows="2" placeholder="写下打法思路、配队要求或替换建议（可选）"></textarea>
            </section>
          </Teleport>
          <div class="battle-mode-bar" :class="{ 'has-team-tools': !isPhone && kind === 'team' }">
            <div class="battle-modes" role="tablist" aria-label="编辑内容" @keydown="moveTab">
              <button v-for="mode in MODES" :id="`battle-tab-${mode.value}`" :key="mode.value" type="button" role="tab" :aria-selected="kind === mode.value" :tabindex="kind === mode.value ? 0 : -1" aria-controls="battle-editor" @click="kind = mode.value">
                <component :is="mode.icon" :size="17" aria-hidden="true" />{{ mode.label }}
              </button>
            </div>
            <button ref="clearDraftButton" type="button" class="battle-clear-draft touch-target" :disabled="!canClearDraft" @click="clearDraft"><Eraser :size="16" aria-hidden="true" />清空攻略</button>
            <div v-show="!isPhone && kind === 'team'" id="battle-tab-tools-team" class="battle-tab-tools"></div>
            <div v-show="!isPhone && kind === 'actions'" id="battle-tab-tools-actions" class="battle-tab-tools"></div>
          </div>
          <p v-if="catalogError" role="alert" class="battle-hint">{{ catalogError }} <button type="button" @click="loadCatalog">重试图鉴</button></p>
          <div id="battle-editor" ref="editor" class="battle-workspace" role="tabpanel" :aria-labelledby="`battle-tab-${kind}`">
            <BattleTeamEditor :key="revision" ref="teamEditor" v-show="kind === 'team'" v-model:operators="draft.operators" :game="draft.game" :title="draft.title" :catalog="catalog" :account-entries="entries" :cloud="cloud" :preset-library="presetLibrary" tab-tools="#battle-tab-tools-team" @pending-name="pendingName = $event" />
            <BattleRecorder :key="revision" ref="battleRecorder" v-show="kind === 'actions'" :active="kind === 'actions'" :operators="draft.operators" :catalog="catalog" :rounds="draft.rounds" :targets="draft.targets" :absent-targets="draft.absentTargets" tab-tools="#battle-tab-tools-actions" :export-disabled="accountsLoading || exportBusy" @export="openExportFrom" @recording="recording = $event" @pick-member="(index, trigger) => teamEditor?.pickMember(index, trigger)" />
          </div>
          <div v-show="!isPhone" id="battle-note-after-workspace" class="battle-note-placement"></div>
          <Teleport to="body">
            <div v-if="exportOpen" class="page-battle-images battle-tool battle-dialog-mask" v-on="exportBackdropClose">
              <section ref="exportPanel" class="battle-dialog battle-export-dialog" role="dialog" aria-modal="true" aria-labelledby="battle-export-title" tabindex="-1">
                <header class="battle-dialog-header">
                  <h3 id="battle-export-title" ref="exportHeading" tabindex="-1">{{ kind === 'team' ? '配队图' : '操作图' }}</h3>
                  <button type="button" class="battle-dialog-close" aria-label="关闭图片预览，返回编辑" @click="closeExport"><X :size="18" aria-hidden="true" /></button>
                </header>
                <BattleImageExport ref="exporter" :draft="draft" :kind="kind" :catalog="catalog" @busy="exportBusy = $event" />
              </section>
            </div>
          </Teleport>
        </template>
        <p v-if="cloud" class="battle-local-note battle-cloud-note"><Info :size="14" aria-hidden="true" />攻略随站点账号同步到云端，仅本人可见；换设备登录同一账号即可继续编辑。图片不会自动上传。</p>
        <p v-else class="battle-local-note"><Info :size="14" aria-hidden="true" />攻略仅保存在当前浏览器，清理浏览器数据会丢失。登录并选择游戏账号后可使用云端攻略；图片与攻略均不会自动上传。</p>
      </div>
      <!-- 手机端页头随页面滚走，底部常驻草稿和生成入口。 -->
      <div class="battle-mobile-dock">
        <button ref="draftChip" type="button" class="battle-draft-chip" aria-haspopup="dialog" :aria-expanded="draftSheetOpen" :aria-controls="draftSheetOpen ? 'battle-draft-sheet' : undefined" @click="openDraftSheet">
          <span class="battle-draft-chip-copy">
            <b>{{ currentTitle }}</b>
            <span>{{ cloud ? `我的攻略 ${drafts.length}/${draftLimit}` : '本机攻略' }} · <span role="status">{{ saveStatus }}</span></span>
          </span>
          <ChevronUp :size="16" aria-hidden="true" />
        </button>
        <button ref="dockExportButton" class="battle-primary" type="button" :disabled="accountsLoading || exportBusy" @click="openExportFrom($event.currentTarget)">
          <Download :size="16" aria-hidden="true" />{{ exportLabel }}
        </button>
      </div>
      <template v-if="isPhone && draftSheetOpen">
        <div class="battle-draft-scrim" aria-hidden="true" v-on="draftBackdropClose"></div>
        <section id="battle-draft-sheet" ref="draftSheet" class="battle-draft-sheet" role="dialog" aria-modal="true" aria-labelledby="battle-draft-sheet-title" tabindex="-1">
          <div class="battle-draft-handle" aria-hidden="true"></div>
          <header class="battle-draft-sheet-header">
            <div>
              <h2 id="battle-draft-sheet-title">我的攻略</h2>
              <p>{{ cloudDraftCaption || '攻略保存在当前浏览器' }}</p>
            </div>
            <button type="button" class="battle-draft-sheet-close touch-target" aria-label="关闭攻略面板" @click="closeDraftMenu()"><X :size="18" aria-hidden="true" /></button>
          </header>
          <BattleDraftMenu v-bind="draftMenuBindings" mobile />
        </section>
      </template>
      <div v-if="undoNotice && !modalFocusState.active" class="battle-undo-anchor">
        <div class="battle-undo-toast" role="status">
          <span>{{ undoNotice.message }}</span>
          <button ref="undoButton" type="button" class="touch-target" :disabled="cloudLoading || cloudMutating" @click="undoDraftChange">撤销</button>
        </div>
      </div>
    </main>
  </div>
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { downloadBlob } from '../../utils/downloadFile.js'
import './battleImages.css'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { onBeforeRouteLeave, useRouter } from 'vue-router'
import { auth } from '../../store/auth.js'
import { beta } from '../../store/beta.js'
import { betaLandingFor } from '../../utils/betaAccess.js'
import { FEATURE_KEYS } from '../../config/features.js'
import { isFeatureAccessible } from '../../utils/featureAccess.js'
import { ArrowUp, ChevronDown, ChevronUp, Download, Eraser, Info, ListOrdered, UsersRound, X } from '@lucide/vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import CompactToolHeader from '../../components/CompactToolHeader.vue'
import BattleDraftMenu from '../../components/work/BattleDraftMenu.vue'
import BattleTeamEditor from '../../components/work/BattleTeamEditor.vue'
import BattleRecorder from '../../components/work/BattleRecorder.vue'
import BattleImageExport from '../../components/work/BattleImageExport.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import { battleFileName, battleImageError, createBattleDraft } from '../../utils/battleImages.js'
import { BATTLE_DRAFT_MAX_BYTES, decodeBattleDraft, encodeBattleDraft } from '../../utils/battleDraft.js'
import { useBattleDraft } from '../../composables/useBattleDraft.js'
import { useBattlePresets } from '../../composables/useBattlePresets.js'
import { useBattleAccountSource } from '../../composables/useBattleAccountSource.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { modalFocusState, useModalFocus } from '../../composables/useModalFocus.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { activeAccount } from '../../store/activeAccount.js'
import { dialog } from '../../utils/dialog.js'

const router = useRouter()
const { isPhone, isTablet } = useViewportTier()
const canUseBattleImages = computed(() => isFeatureAccessible(FEATURE_KEYS.BATTLE_IMAGES, auth) && (
  auth.accessToken && auth.userInfo?.id
    ? beta.userId === String(auth.userInfo.id) && beta.canUseBetaFeatures
    : beta.campaign?.accessMode === 'OPEN' && !beta.publicError
))
watch(canUseBattleImages, allowed => {
  if (!allowed) void router.replace(betaLandingFor(router.currentRoute.value.fullPath))
})
const { userId, account, accounts, accountsLoading, accountError, loadAccounts, catalog, catalogError, loadCatalog, entries, loading, loaded, error, readAccount } = useBattleAccountSource()
const sourceAccountId = computed(() => userId.value ? activeAccount.id : '')
const accountGame = computed(() => account.value?.game || '')
const {
  draft, key, revision, dirty, status, saveError, discError, blocked, replace, overwrite,
  cloud, drafts, draftLimit, currentId, cloudLoading, cloudError, cloudUnavailable, conflict, missingCloudDraft, syncing,
  scopeSeq, cloudMutating, flush, switchTo, create, remove, restoreDeleted, resolveConflict, retryCloud,
} = useBattleDraft(userId, sourceAccountId, accountGame)
const presetLibrary = useBattlePresets(userId, sourceAccountId)
const draftTitle = item => item.title?.trim() || '未命名攻略'
const currentTitle = computed(() => draftTitle(draft.value))
const draftsFull = computed(() => cloud.value && drafts.value.length >= draftLimit.value)
const draftBusy = computed(() => cloud.value && (cloudLoading.value || cloudUnavailable.value || cloudMutating.value))
const cloudDraftCaption = computed(() => cloud.value ? `云端攻略 ${drafts.value.length}/${draftLimit.value} · 当前游戏账号` : '')
const draftMenuBindings = computed(() => ({
  cloudCaption: cloudDraftCaption.value,
  drafts: drafts.value.map(item => ({ id: item.id, title: draftTitle(item) })),
  currentId: currentId.value,
  busy: draftBusy.value,
  createDisabled: accountsLoading.value || draftBusy.value || draftsFull.value,
  importDisabled: importing.value || accountsLoading.value || draftBusy.value || draftsFull.value,
  fullTitle: draftsFull.value ? `每个账号最多 ${draftLimit.value} 份云端攻略，请先删除不需要的攻略` : undefined,
  roster: account.value && !accountsLoading.value && (loaded.value || error.value)
    ? { count: entries.value.length, loaded: loaded.value, loading: loading.value, error: error.value }
    : null,
  onOpen: openDraft,
  onRemove: removeDraft,
  onCreate: newDraft,
  onImport: () => { closeDraftMenu(); fileInput.value?.click() },
  onExport: exportDraft,
  onReadAccount: () => { closeDraftMenu(); readAccount() },
}))
const saveStatus = computed(() => {
  if (pendingName.value) return '密探名称尚未确认'
  if (cloud.value && syncing.value) return '正在同步到云端…'
  return status.value || (cloud.value ? '编辑后自动同步到云端' : '编辑后自动保存到本机')
})
// recording：操作表编辑区展开中，手机端底部改显示回合栏（见 battleImagesMobile.css）。
const recording = ref(false)
const kind = ref('team'), fileInput = ref(null), fileError = ref(''), importing = ref(false)
const pendingName = ref(false), exportOpen = ref(false), exporter = ref(null), exportPanel = ref(null), exportHeading = ref(null), teamEditor = ref(null), exportButton = ref(null), dockExportButton = ref(null), fileErrorEl = ref(null)
const exportBusy = ref(false), draftMenu = ref(null)
const exportLabel = computed(() => exportBusy.value ? '正在生成…' : kind.value === 'team' ? '生成配队图' : '生成操作图')
const editor = ref(null), battleRecorder = ref(null), toolHeader = ref(null)
const stickyAnchor = ref(null), stickyDraftMenu = ref(null), stickyExportButton = ref(null)
const stickyOffset = ref(null), headerPast = ref(false), passedActionHead = shallowRef(null)
const STICKY_BAR_HEIGHT = 52
const stickyStyle = computed(() => isPhone.value ? undefined : {
  '--battle-sticky-height': `${STICKY_BAR_HEIGHT}px`,
  '--battle-sticky-top': isTablet.value ? `${stickyOffset.value ?? 0}px` : undefined,
})
const showStickyBar = computed(() => !isPhone.value && headerPast.value)
const actionTableHead = computed(() => !isPhone.value && kind.value === 'actions' ? battleRecorder.value?.tableHead : null)
const showStickyColumns = computed(() => showStickyBar.value && actionTableHead.value && passedActionHead.value === actionTableHead.value && !battleRecorder.value.overflowing)
const draftChip = ref(null), draftSheet = ref(null), draftSheetOpen = ref(false)
const clearDraftButton = ref(null), undoButton = ref(null), undoExportButton = ref(null)
const undoNotice = shallowRef(null), failedUndo = shallowRef(null)
const draftText = computed(() => JSON.stringify(draft.value))
const blankDraft = computed(() => ({ ...createBattleDraft(), game: draft.value.game, author: draft.value.author }))
const canClearDraft = computed(() => !missingCloudDraft.value && !accountsLoading.value && !draftBusy.value && stringifyDraftFields(draft.value) !== stringifyDraftFields(blankDraft.value))
let undoTimer
let exportOpener = null
let backToTopScroll
const MODES = [{ value: 'team', label: '配队表', icon: UsersRound }, { value: 'actions', label: '操作表', icon: ListOrdered }]
const currentTab = () => document.getElementById(`battle-tab-${kind.value}`)

watch([stickyAnchor, isTablet], ([anchor, tablet], _, onCleanup) => {
  stickyOffset.value = anchor ? 0 : null
  const shell = tablet && anchor?.closest('.page-battle-images')?.querySelector(':scope > .mobile-shell')
  if (!shell) return

  let frame
  function updateOffset() {
    const { bottom, height } = shell.getBoundingClientRect()
    // Follow the transformed border box while the shell slides, clamped to its pinned range.
    stickyOffset.value = Math.max(0, Math.min(height, bottom))
    frame = shell.getAnimations?.().length ? requestAnimationFrame(updateOffset) : undefined
  }
  function scheduleUpdate() {
    frame ??= requestAnimationFrame(updateOffset)
  }
  const stateObserver = new MutationObserver(scheduleUpdate)
  stateObserver.observe(shell, { attributes: true, attributeFilter: ['class'] })
  const sizeObserver = typeof ResizeObserver === 'function' ? new ResizeObserver(scheduleUpdate) : null
  sizeObserver?.observe(shell, { box: 'border-box' })
  updateOffset()
  onCleanup(() => {
    stateObserver.disconnect()
    sizeObserver?.disconnect()
    if (frame !== undefined) cancelAnimationFrame(frame)
  })
}, { flush: 'post' })

function observeScrollPast(target, top, setPassed, onCleanup) {
  if (!target || top === null || typeof IntersectionObserver !== 'function') {
    setPassed(false)
    return
  }
  // Include the page below the viewport so a jump past the target still crosses the top edge.
  const rootMargin = `-${top}px 0px ${document.documentElement.scrollHeight}px 0px`
  const observer = new IntersectionObserver(entries => {
    const { isIntersecting, boundingClientRect } = entries.at(-1)
    setPassed(!isIntersecting && boundingClientRect.height > 0 && boundingClientRect.bottom <= top)
  }, { rootMargin })
  observer.observe(target)
  onCleanup(() => {
    observer.disconnect()
    observer.takeRecords()
  })
}
watch([() => toolHeader.value?.$el, stickyOffset], ([header, top], _, onCleanup) => {
  observeScrollPast(header, top, passed => { headerPast.value = passed }, onCleanup)
}, { flush: 'post' })
watch([actionTableHead, stickyOffset], ([head, top], _, onCleanup) => {
  observeScrollPast(head, top === null ? null : top + STICKY_BAR_HEIGHT, passed => {
    passedActionHead.value = passed ? head : null
  }, onCleanup)
}, { flush: 'post' })

watch(showStickyBar, async shown => {
  const focused = document.activeElement
  if (shown && draftMenu.value?.open) {
    const restoreFocus = draftMenu.value.contains(focused)
    closeDraftMenu()
    if (restoreFocus) {
      await nextTick()
      stickyDraftMenu.value?.querySelector('summary')?.focus({ preventScroll: true })
    }
  }
  if (shown || !stickyAnchor.value?.contains(focused)) return
  let target = currentTab()
  if (stickyDraftMenu.value?.contains(focused)) {
    target = isPhone.value ? draftChip.value : draftMenu.value?.querySelector('summary')
  } else if (focused === stickyExportButton.value) {
    target = isPhone.value ? dockExportButton.value : exportButton.value
  }
  if (!target || target.disabled) target = currentTab()
  target?.focus({ preventScroll: true })
})

const scrollBehavior = () => window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches ? 'instant' : 'smooth'
async function switchStickyMode(mode) {
  if (kind.value === mode) return
  backToTopScroll?.abort()
  kind.value = mode
  await nextTick()
  editor.value?.scrollIntoView({ block: 'start', behavior: scrollBehavior() })
}
function backToTop() {
  backToTopScroll?.abort()
  const behavior = scrollBehavior()
  if (behavior === 'instant' || window.scrollY <= 0) {
    window.scrollTo({ top: 0, behavior: 'instant' })
    currentTab()?.focus({ preventScroll: true })
    return
  }
  const scroll = new AbortController()
  backToTopScroll = scroll
  const supportsScrollEnd = 'onscrollend' in document
  document.addEventListener(supportsScrollEnd ? 'scrollend' : 'scroll', () => {
    const atTop = window.scrollY <= 0
    if (!supportsScrollEnd && !atTop) return
    scroll.abort()
    if (atTop) currentTab()?.focus({ preventScroll: true })
  }, { passive: true, signal: scroll.signal })
  window.scrollTo({ top: 0, behavior })
}

async function moveTab(event) {
  const index = MODES.findIndex(mode => mode.value === kind.value)
  const next = { ArrowLeft: index - 1, ArrowRight: index + 1, Home: 0, End: MODES.length - 1 }[event.key]
  if (next === undefined) return
  event.preventDefault()
  kind.value = MODES[(next + MODES.length) % MODES.length].value
  await nextTick()
  currentTab()?.focus()
}
useBodyScrollLock(draftSheetOpen)
useModalFocus(draftSheetOpen, draftSheet, {
  initialFocus: () => draftSheet.value?.querySelector('button:not(:disabled)'),
  onEscape: () => closeDraftMenu(),
  preventRestoreScroll: true,
  preventScroll: true,
})
watch(isPhone, phone => { if (!phone) draftSheetOpen.value = false })
function openDraftSheet() {
  draftChip.value?.focus({ preventScroll: true })
  draftSheetOpen.value = true
}
const openDraftMenu = () => [stickyDraftMenu.value, draftMenu.value].find(menu => menu?.open)
function closeDraftMenu(restoreFocus = false) {
  if (draftSheetOpen.value) {
    draftSheetOpen.value = false
    draftChip.value?.focus({ preventScroll: true })
    return
  }
  const menu = openDraftMenu()
  if (!menu) return
  const isSticky = menu === stickyDraftMenu.value
  const restoreStickyFocus = isSticky && menu.contains(document.activeElement)
  menu.open = false
  if (restoreFocus || restoreStickyFocus) menu.querySelector('summary')?.focus({ preventScroll: isSticky })
}
function closeDraftMenuOutside(event) {
  backToTopScroll?.abort()
  const menu = openDraftMenu()
  if (menu && !menu.contains(event.target)) menu.open = false
}

// 载入草稿时校验会重排字段，空白比较不依赖字段顺序。
function stringifyDraftFields(value) {
  return JSON.stringify(value, (_, item) => {
    if (!item || typeof item !== 'object' || Array.isArray(item)) return item
    return Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b)))
  })
}
function dismissUndo() {
  const notice = undoNotice.value
  if (!notice) return
  clearTimeout(undoTimer)
  undoNotice.value = null
  if (undoButton.value && document.activeElement === undoButton.value) {
    nextTick(() => {
      if (!alive || modalFocusState.active) return
      const clearTrigger = isPhone.value
        ? (notice.deleted ? draftChip.value : canClearDraft.value ? clearDraftButton.value : null)
        : (stickyDraftMenu.value || draftMenu.value)?.querySelector('summary')
      const target = clearTrigger?.getClientRects().length ? clearTrigger : currentTab()
      target?.focus({ preventScroll: true })
    })
  }
}
watch([currentId, key, revision, draftText, pendingName], () => {
  if (!undoNotice.value?.deleted) dismissUndo()
}, { flush: 'sync' })
watch(scopeSeq, () => {
  dismissUndo()
  failedUndo.value = null
}, { flush: 'sync' })
function showUndo(notice, duration, focus) {
  clearTimeout(undoTimer)
  undoNotice.value = notice
  undoTimer = setTimeout(dismissUndo, duration)
  if (focus) nextTick(() => {
    if (undoNotice.value === notice) undoButton.value?.focus({ preventScroll: true })
  })
}
function clearDraftFromMenu(event) {
  closeDraftMenu(true)
  clearDraft(event)
}
function clearDraft(event) {
  if (!canClearDraft.value) return
  const previous = JSON.parse(draftText.value)
  replace(blankDraft.value)
  pendingName.value = false
  showUndo({ value: previous, message: '已清空当前攻略' }, 6000, event.detail === 0)
}
async function undoDraftChange() {
  const notice = undoNotice.value
  if (!notice || cloudLoading.value || cloudMutating.value) return
  if (notice.deleted?.removingCurrent && pendingName.value) {
    if (!await confirmPendingName() || undoNotice.value !== notice || cloudLoading.value || cloudMutating.value) return
  }
  dismissUndo()
  if (!notice.deleted) { replace(notice.value); return }
  const deleted = notice.deleted
  if (await restoreDeleted(deleted) || !alive || deleted.seq !== scopeSeq.value) return
  failedUndo.value = deleted
  await nextTick()
  undoExportButton.value?.scrollIntoView?.({ block: 'nearest' })
  if (!modalFocusState.active) undoExportButton.value?.focus({ preventScroll: true })
}

function openExportFrom(el) { exportOpener = el; return openExport() }
async function openExport() {
  fileError.value = pendingName.value ? '请先确认密探名称，再生成图片。' : battleImageError(draft.value, kind.value)
  if (fileError.value) {
    if (fileError.value === discError.value) { kind.value = 'team'; await nextTick(); teamEditor.value?.revealDiscError(); return }
    // 底部按钮触发时错误提示在页面顶部，滚到可见处避免“点了没反应”。
    await nextTick(); fileErrorEl.value?.scrollIntoView?.({ block: 'center', behavior: 'auto' })
    return
  }
  exportOpen.value = true
  await nextTick()
  await exporter.value?.generate()
}
// 预览弹窗无录入内容：Esc、关闭按钮都直接返回编辑；生成中关闭会取消生成。
useModalFocus(exportOpen, exportPanel, { initialFocus: () => exportHeading.value, onEscape: () => closeExport() })
watch(exportOpen, (isOpen, _, onCleanup) => {
  if (!isOpen) return
  const previous = document.body.style.overflow
  document.body.style.overflow = 'hidden'
  onCleanup(() => { document.body.style.overflow = previous })
})
async function closeExport() {
  exportOpen.value = false
  await nextTick()
  const primaryButton = showStickyBar.value ? stickyExportButton.value : exportButton.value
  const opener = exportOpener === exportButton.value ? primaryButton : exportOpener
  const visible = [opener, primaryButton, dockExportButton.value].find(el => el?.isConnected && el.getClientRects().length)
  visible?.focus({ preventScroll: true })
}
watch(kind, () => { exportOpen.value = false; fileError.value = '' })
const unsaved = computed(() => dirty.value || pendingName.value)
let alive = true
watch(revision, () => { exportOpen.value = false; fileError.value = ''; pendingName.value = false })
watch([account, revision], () => { if (account.value && !missingCloudDraft.value) draft.value.game = account.value.game }, { immediate: true })
onBeforeRouteLeave(() => !canUseBattleImages.value || !unsaved.value || dialog.confirm({ title: '离开图片工具？', message: '仍有未确认或未保存的输入，离开后将丢失。请先修正输入、确认密探名称并保存或导出攻略。', confirmText: '仍然离开', cancelText: '继续编辑' }))
async function beforeAccountSwitch() {
  void flush()
  return dialog.confirm({ title: '切换攻略账号？', message: unsaved.value ? '仍有未确认或未保存的输入。请取消，修正输入并保存或导出备份；继续切换会丢失未保存内容。' : '当前攻略会继续保留，切换后打开另一个账号的独立攻略。不会替换原攻略的阵容。', confirmText: '切换账号' })
}
async function confirmPendingName() {
  return !pendingName.value || dialog.confirm({ title: '放弃未确认的密探名称？', message: '密探名称尚未确认，切换攻略后这次输入会丢失。', confirmText: '仍然切换', cancelText: '继续编辑' })
}
async function openDraft(id) {
  closeDraftMenu()
  if (id === currentId.value || !await confirmPendingName()) return
  fileError.value = ''
  if (!await switchTo(id) && !cloudError.value) fileError.value = '当前攻略尚未同步到云端，请处理同步问题后再切换。'
}
async function removeDraft({ id, title }, focus) {
  closeDraftMenu(focus)
  const scope = scopeSeq.value
  if (!await dialog.confirm({ type: 'danger', title: '删除云端攻略？', message: `“${title}”将从云端删除。删除后可立即撤销，提示消失后将无法恢复。`, confirmText: '删除攻略' })) return
  if (!alive || scope !== scopeSeq.value) return
  const deleted = await remove(id)
  if (alive && deleted?.seq === scopeSeq.value) {
    showUndo({ deleted, message: `已删除“${draftTitle(deleted.value)}”` }, 8000, focus)
  }
}
async function useCloudVersion() {
  const scope = scopeSeq.value, missing = missingCloudDraft.value
  const action = missing ? '放弃本机草稿' : '载入云端版本'
  if (await dialog.confirm({ type: 'danger', title: action + '？', message: '本机尚未同步的修改将被丢弃。如需保留，请先导出攻略文件。', confirmText: action }) &&
      alive && scopeSeq.value === scope && missingCloudDraft.value === missing) await resolveConflict(false)
}
async function retrySave() {
  const scope = key.value
  if (blocked.value && !await dialog.confirm({ title: '覆盖本机存档？', message: '无法读取的原存档将被当前编辑内容替换。', confirmText: '覆盖存档' })) return
  if (alive && scope === key.value) overwrite()
}
async function newDraft() {
  closeDraftMenu()
  if (cloud.value) {
    if (await confirmPendingName()) { fileError.value = ''; await create() }
    return
  }
  const scope = key.value, previous = JSON.stringify(draft.value)
  if (!await dialog.confirm({ title: '新建攻略？', message: '会保留署名并替换当前内容。如需保留当前内容，请先导出攻略文件。', confirmText: '新建攻略' })) return
  if (!alive || scope !== key.value || previous !== JSON.stringify(draft.value)) return
  replace({ ...createBattleDraft(), game: account.value?.game || draft.value.game, author: draft.value.author.trim() })
}
function exportDraft() {
  closeDraftMenu()
  fileError.value = ''
  if (pendingName.value) { fileError.value = '请先确认密探名称，再导出攻略。'; return }
  if (discError.value) { fileError.value = `攻略未导出：${discError.value}`; return }
  downloadDraft(draft.value)
}
function downloadDraft(value) {
  try {
    downloadBlob(new Blob([encodeBattleDraft(value)], { type: 'application/json' }), battleFileName(value.title, '配队草稿', 'json'))
  } catch (reason) { fileError.value = reason.message || '攻略导出失败，请重试。' }
}
async function importDraft(event) {
  const file = event.target.files?.[0], scope = key.value, previous = JSON.stringify(draft.value)
  event.target.value = ''
  if (!file) return
  importing.value = true; fileError.value = ''
  try {
    if (file.size > BATTLE_DRAFT_MAX_BYTES) throw new Error('攻略文件不能超过 1 MB。')
    const value = decodeBattleDraft(await file.text())
    if (!alive || scope !== key.value) return
    if (account.value && value.game !== account.value.game) throw new Error('攻略游戏与当前账号不同，请先切换到对应游戏账号。')
    // 云草稿：导入总是新建一份，不覆盖正在编辑的草稿。
    if (cloud.value) {
      if (await confirmPendingName() && alive && scope === key.value) await create(value)
      return
    }
    if (!await dialog.confirm({ title: '导入攻略文件？', message: '将替换当前攻略的全部内容，不会写入密探与星石档案。原内容如需保留，请先导出。', confirmText: '替换攻略' })) return
    if (!alive || scope !== key.value) return
    if (previous !== JSON.stringify(draft.value)) throw new Error('读取文件期间攻略已变化，请重新导入。')
    replace(value)
  } catch (reason) { if (alive && scope === key.value) fileError.value = reason.message || '攻略导入失败。' }
  finally { importing.value = false }
}
function beforeUnload(event) { if (unsaved.value) { event.preventDefault(); event.returnValue = '' } }
// 页面隐藏（切后台、关标签）或离开时立即同步，不等待停顿计时。
function flushWhenHidden() { if (document.visibilityState === 'hidden') void flush() }
onMounted(() => { window.addEventListener('beforeunload', beforeUnload); document.addEventListener('pointerdown', closeDraftMenuOutside); document.addEventListener('visibilitychange', flushWhenHidden) })
onBeforeUnmount(() => {
  backToTopScroll?.abort()
  dismissUndo()
  alive = false; void flush()
  window.removeEventListener('beforeunload', beforeUnload); document.removeEventListener('pointerdown', closeDraftMenuOutside); document.removeEventListener('visibilitychange', flushWhenHidden)
})
const exportBackdropClose = useBackdropClose(closeExport, { busy: exportBusy })
const draftBackdropClose = useBackdropClose(() => closeDraftMenu(), { busy: () => importing.value || cloudLoading.value || syncing.value })
</script>

<style src="./battleImagesMobile.css"></style>
