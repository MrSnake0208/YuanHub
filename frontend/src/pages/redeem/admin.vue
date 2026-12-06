<template>
  <div>
    <IslandSidebar />
    <DraftGuard v-if="guardReady" ref="draftGuard" :dirty="dirty || batchDirty || busyWrite" :busy="busyWrite" />
    <main id="main-content" class="adm-catalog adm-main adm-main-workspace" :class="{ 'adm-show-detail': mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="兑换码管理">
          <template v-if="permitted && loaded" #context>共 <b>{{ entries.length }}</b> 条</template>
          <template v-if="permitted" #actions>
            <button type="button" class="adm-icon touch-target" aria-label="刷新目录" title="刷新目录" :disabled="!!operation" @click="load()">
              <RefreshCw :size="16" :class="{ 'adm-spin': operation === 'load' }" aria-hidden="true" />
            </button>
            <div ref="menuAnchor" class="adm-pop-anchor" @focusout="onMenuFocusOut" @keydown.esc.stop.prevent="closeMenu(true)">
              <button ref="menuTrigger" type="button" class="adm-icon touch-target" aria-label="更多操作" title="更多操作"
                :aria-expanded="showMenu" aria-controls="redeem-admin-menu" :disabled="!!operation" @click="toggleMenu">
                <Ellipsis :size="16" aria-hidden="true" />
              </button>
              <div v-show="showMenu" id="redeem-admin-menu" class="adm-pop">
                <button type="button" @click="openBatch"><ClipboardPaste :size="16" aria-hidden="true" />批量粘贴<small>先预览</small></button>
              </div>
            </div>
            <button ref="newTrigger" type="button" class="adm-btn adm-btn-primary touch-target" aria-label="新增兑换码"
              :disabled="!!operation" @click="openEditor('create', null, $event.currentTarget)">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新增兑换码</span>
            </button>
          </template>
        </AdminPageHeader>

        <div v-if="!permitted" class="adm-empty" role="alert">
          <strong>需要活动日历维护权限。</strong>
          <RouterLink class="adm-btn" to="/user/profile">返回个人中心</RouterLink>
        </div>
        <template v-else>
          <div class="adm-toolbar" aria-label="兑换码筛选">
            <select v-model="gameFilter" class="adm-select" aria-label="按游戏筛选">
              <option value="">全部游戏</option><option v-for="game in ACCOUNT_GAMES" :key="game">{{ game }}</option>
            </select>
            <select v-model="statusFilter" class="adm-select" aria-label="按状态筛选">
              <option value="">全部状态</option><option v-for="(label, value) in statuses" :key="value" :value="value">{{ label }}</option>
            </select>
            <span class="adm-count" aria-live="polite">显示 <b>{{ loaded ? filtered.length : '—' }}</b> / 共 {{ loaded ? entries.length : '—' }}</span>
          </div>

          <div class="adm-split">
            <section ref="listRegion" class="adm-pane adm-pane-list" aria-label="兑换码目录" tabindex="-1">
              <div ref="listBody" class="adm-pane-body">
                <template v-if="operation === 'load' && !loaded">
                  <p class="adm-sr-only" role="status">正在读取兑换码…</p>
                  <ul class="adm-catalog-list" aria-hidden="true">
                    <li v-for="n in 8" :key="n" class="adm-catalog-row adm-return-target adm-catalog-skeleton adm-catalog-skeleton-compact"><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /></li>
                  </ul>
                </template>
                <div v-else-if="listError && !loaded" class="adm-empty" role="alert">
                  <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ listError }}</strong>
                  <button class="adm-btn adm-btn-sm" type="button" @click="load()">重试</button>
                </div>
                <div v-else-if="!filtered.length" class="adm-empty">
                  <SearchX :size="28" aria-hidden="true" /><strong>{{ hasFilters ? '没有符合条件的兑换码' : '目录中暂无兑换码' }}</strong>
                  <button v-if="hasFilters" class="adm-btn adm-btn-sm" type="button" @click="gameFilter = ''; statusFilter = ''">清除筛选</button>
                  <button v-else class="adm-btn adm-btn-sm" type="button" :disabled="!!operation" @click="openEditor('create', null, $event.currentTarget)">新增兑换码</button>
                </div>
                <ul v-else class="adm-catalog-list">
                  <li v-for="entry in filtered" :key="entry.item.id">
                    <button type="button" class="adm-catalog-row adm-return-target" :data-redeem-id="entry.item.id" :aria-pressed="entry.item.id === selectedId"
                      :disabled="!!operation" @click="openEditor('edit', entry.item, $event.currentTarget)">
                      <span class="adm-catalog-title">
                        <strong class="adm-trunc" :title="entry.item.code"><code>{{ entry.item.code }}</code></strong>
                        <span v-if="entry.status !== 'available'" class="adm-badge" :class="statusTone[entry.status]">{{ statuses[entry.status] }}</span>
                        <span v-if="entry.item.id === selectedId && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                      </span>
                      <span class="adm-catalog-meta adm-catalog-path">
                        <span class="adm-catalog-game">{{ entry.item.game }}</span>
                        <span class="adm-trunc" :title="entry.item.rewards">{{ entry.item.rewards || '未填写奖励说明' }}</span>
                      </span>
                      <span class="adm-mono adm-catalog-meta adm-trunc" :title="validityLabel(entry.item)">{{ validityLabel(entry.item, true) }}</span>
                    </button>
                  </li>
                </ul>
              </div>
            </section>

            <section class="adm-pane adm-pane-detail" aria-label="兑换码编辑">
              <div v-if="operation === 'load' && !loaded" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
                <i class="skeleton-fill skeleton-title" /><i v-for="n in 6" :key="n" class="skeleton-fill skeleton-control" />
              </div>
              <div v-else-if="!form" class="adm-empty">
                <template v-if="filtered.length">
                  <MousePointerClick :size="28" aria-hidden="true" /><strong>从左侧选择一条兑换码</strong>
                </template>
              </div>
              <template v-else>
                <button ref="backTrigger" type="button" class="adm-back" :disabled="!!operation" @click="returnToList">
                  <ArrowLeft :size="18" aria-hidden="true" />返回列表
                </button>
                <div class="adm-pane-head">
                  <div class="redeem-admin-heading">
                    <h2 ref="editorHeading" tabindex="-1">{{ mode === 'edit' ? form.code : '新增兑换码' }}</h2>
                    <p v-if="mode === 'edit'" class="adm-pane-sub">
                      {{ form.game }}<template v-if="form.original.event_id"> · 关联活动：{{ activityTitle(form.original) }}</template>
                    </p>
                  </div>
                  <div v-if="mode === 'edit'" class="adm-pane-tools">
                    <button type="button" class="adm-btn adm-btn-sm touch-target" :class="{ 'adm-btn-quiet': form.enabled }"
                      :disabled="!!operation || dirty || conflict" @click="toggleEnabled(form.original)">{{ form.enabled ? '停用' : '启用' }}</button>
                  </div>
                </div>
                <div ref="editorBody" class="adm-pane-body">
                  <div v-if="editorError || conflict" class="adm-alert redeem-admin-editor-alert" role="alert">
                    <TriangleAlert :size="16" aria-hidden="true" />
                    <span v-if="conflict">
                      {{ editorError || '记录已被更新。' }} 本地版本 r{{ form.original.version }}，服务器版本 {{ latestItem && latestItem.version !== form.original.version ? 'r' + latestItem.version : '未读取' }}。
                    </span>
                    <span v-else>{{ editorError }}</span>
                    <button v-if="conflict" type="button" class="adm-btn adm-btn-sm" :disabled="!!operation" @click="reloadAfterConflict">读取最新</button>
                  </div>
                  <form id="redeem-admin-form" class="adm-form" :class="{ 'adm-form-busy': operation === 'save' }" @submit.prevent="submitEditor()">
                    <RedeemAdminFields :form="form" :mode="mode" :busy="!!operation" :activity-catalog="activityCatalog"
                      v-model:event-search="eventSearch" @retry-activities="loadActivities(form.game)" />
                  </form>
                </div>
                <footer class="adm-pane-foot adm-save-wrap-mobile">
                  <span class="adm-save-state adm-save-state-fluid" :class="{ 'adm-save-state-dirty': dirty && operation !== 'save' }" role="status">
                    {{ form.original?.version > 0 ? 'r' + form.original.version + ' · ' : '' }}{{ operation === 'save' ? '正在保存…' : dirty ? '有未保存修改' : mode === 'create' ? '尚未创建' : '已保存' }}
                  </span>
                  <button v-if="mode === 'create' || dirty || conflict" type="button" class="adm-btn touch-target" :disabled="!!operation" @click="discardEditor">放弃修改</button>
                  <button type="submit" form="redeem-admin-form" class="adm-btn adm-btn-primary touch-target"
                    :disabled="!!operation || conflict || (mode === 'edit' && !dirty)" :aria-label="operation === 'save' ? '正在保存' : undefined">
                    <LoaderCircle v-if="operation === 'save'" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                    <span :class="{ 'adm-btn-saving-label': operation === 'save' }">保存兑换码</span>
                  </button>
                </footer>
              </template>
            </section>
          </div>
        </template>
      </div>

      <Teleport to="body">
        <div v-if="batchVisible" class="adm-mask" :class="{ 'adm-mask-short': shortViewport }" :style="viewportStyle">
          <section ref="dialogPanel" class="adm-dialog redeem-admin-dialog" role="dialog" aria-modal="true" aria-labelledby="redeem-batch-dialog-title" tabindex="-1" @focusin="revealFocusedControl">
            <header class="adm-dialog-head">
              <h2 id="redeem-batch-dialog-title">批量粘贴兑换码</h2>
              <button ref="dialogClose" type="button" class="adm-icon adm-icon-lg adm-btn-quiet touch-target" aria-label="关闭" :disabled="!!operation" @click="closeBatch">
                <X :size="18" aria-hidden="true" />
              </button>
            </header>
            <div ref="dialogBody" class="adm-dialog-body">
              <form id="redeem-batch-form" class="adm-form redeem-admin-batch-form" :class="{ 'adm-form-busy': !!operation }" @submit.prevent="submitEditor(true)">
                <RedeemAdminFields :form="batchForm" mode="batch" :busy="!!operation" :activity-catalog="activityCatalogs[batchForm.game]"
                  v-model:event-search="batchEventSearch" @retry-activities="loadActivities(batchForm.game)" />
              </form>
              <p v-if="batchError" class="adm-alert" role="alert">{{ batchError }}</p>
              <section v-if="currentPreview || currentResult" class="redeem-admin-preview" aria-labelledby="redeem-batch-title">
                <h3 id="redeem-batch-title" ref="batchHeading" tabindex="-1">{{ currentResult ? '新增结果' : '批量预览' }}</h3>
                <p role="status">{{ batchSummary }}</p>
                <ol aria-label="批量处理明细">
                  <li v-for="row in batchReport.rows" :key="row.row" :value="row.row">
                    <strong>{{ batchStatuses[row.status] }}</strong> · <code>{{ row.code || '兑换码为空' }}</code>
                    <span v-if="row.rewards"> · {{ row.rewards }}</span>
                    <span v-if="row.message"> · {{ row.message }}</span>
                  </li>
                </ol>
              </section>
            </div>
            <footer class="adm-dialog-foot">
              <button type="button" class="adm-btn touch-target" :disabled="!!operation" @click="closeBatch">{{ currentResult ? '关闭' : '取消' }}</button>
              <button v-if="!currentPreview && !currentResult" type="submit" form="redeem-batch-form" class="adm-btn adm-btn-primary touch-target"
                :disabled="!!operation">{{ operation === 'preview' ? '预览中…' : '预览兑换码' }}</button>
              <button v-if="currentPreview" type="button" class="adm-btn adm-btn-primary touch-target" :disabled="!!operation || !batchReady"
                @click="commitBatch">{{ operation === 'commit' ? '新增中…' : '新增 ' + batchReady + ' 条' }}</button>
            </footer>
          </section>
        </div>
      </Teleport>
      <p v-if="listError && loaded" class="adm-notice" role="alert">{{ listError }}</p>
      <p v-else-if="listNotice" class="adm-notice" role="status">{{ listNotice }}</p>
    </main>
  </div>
</template>

<script setup>
import { computed, defineComponent, nextTick, onBeforeUnmount, onMounted, ref, toRef, watch } from 'vue'
import { ArrowLeft, ClipboardPaste, Ellipsis, LoaderCircle, MousePointerClick, Plus, RefreshCw, SearchX, TriangleAlert, X } from '@lucide/vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate } from 'vue-router'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import RedeemAdminFields from './RedeemAdminFields.vue'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { useViewportTier } from '@/composables/useViewportTier.js'
import IslandSidebar from '@/components/IslandSidebar.vue'
import { listAdminActivityCalendar } from '@/api/activityCalendar.js'
import { createRedeemCode, createRedeemCodeBatch, listAdminRedeemCodes, previewRedeemCodeBatch, setRedeemCodeEnabled, updateRedeemCode } from '@/api/redeemCodes.js'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'
import { SERVER_TIME_ZONE } from '@/data/activityCalendar.js'
import { ACCOUNT_GAMES, DEFAULT_ACCOUNT_GAME } from '@/store/activeAccount.js'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'

const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
const permitted = computed(() => !!identity.value && isFeatureEnabled(FEATURE_KEYS.REDEEM_CODES) &&
  hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ACTIVITY_CALENDAR_WRITE))
const statuses = { available: '可用', upcoming: '未开始', expired: '已过期', disabled: '已停用' }
const batchStatuses = { ready: '待新增', created: '已新增', duplicate: '重复', invalid: '无效' }
const statusTone = { upcoming: 'adm-badge-info', expired: 'adm-badge-warn', disabled: 'adm-badge-danger' }
const gameFilter = ref(''), statusFilter = ref('')
const hasFilters = computed(() => !!(gameFilter.value || statusFilter.value))
const entries = ref([]), operation = ref(''), listError = ref(''), listNotice = ref(''), loaded = ref(false)
const mode = ref(''), form = ref(null), baseline = ref(''), editorError = ref(''), conflict = ref(false)
const selectedId = computed(() => form.value?.original?.id)
const latestItem = computed(() => entries.value.find(entry => entry.item.id === selectedId.value)?.item)
const activityCatalogs = ref({}), eventSearch = ref('')
const activityGame = computed(() => form.value?.game)
const activityCatalog = computed(() => activityCatalogs.value[activityGame.value])
const batchForm = ref(null), batchReport = ref(null), batchBaseline = ref(''), batchError = ref(''), batchEventSearch = ref('')
const batchVisible = computed(() => !!batchForm.value)
const editorHeading = ref(null), editorBody = ref(null), listRegion = ref(null), listBody = ref(null), backTrigger = ref(null), newTrigger = ref(null)
const menuAnchor = ref(null), menuTrigger = ref(null), showMenu = ref(false)
const dialogPanel = ref(null), dialogBody = ref(null), dialogClose = ref(null), batchHeading = ref(null)
const { isPhone } = useViewportTier()
const mobileDetail = ref(false)
const filtered = computed(() => entries.value.filter(entry => (!gameFilter.value || entry.item.game === gameFilter.value) &&
  (!statusFilter.value || entry.status === statusFilter.value)))
const signature = computed(() => JSON.stringify(form.value))
const batchSignature = computed(() => JSON.stringify(batchForm.value))
const currentPreview = computed(() => batchReport.value?.signature === batchSignature.value && !batchReport.value.committed)
const currentResult = computed(() => batchReport.value?.signature === batchSignature.value && batchReport.value.committed)
const batchReady = computed(() => batchReport.value?.rows.filter(row => row.status === 'ready').length || 0)
const batchSummary = computed(() => {
  const rows = batchReport.value.rows
  const result = batchReport.value.committed ? '已新增 ' + rows.filter(row => row.status === 'created').length + ' 条' : '待新增 ' + batchReady.value + ' 条'
  return result + ' · 重复 ' + rows.filter(row => row.status === 'duplicate').length + ' 条 · 无效 ' +
    rows.filter(row => row.status === 'invalid').length + ' 条'
})
const dirty = computed(() => !!form.value && signature.value !== baseline.value)
const batchDirty = computed(() => batchVisible.value && batchSignature.value !== batchBaseline.value)
const busyWrite = computed(() => !!operation.value && operation.value !== 'load')
const guardReady = ref(false), draftGuard = ref(null)
const DraftGuard = defineComponent({
  props: { dirty: Boolean, busy: Boolean },
  setup(props, { expose }) {
    onBeforeRouteLeave(() => !props.busy)
    onBeforeRouteUpdate(() => !props.busy)
    expose({ confirm: useUnsavedChanges(toRef(props, 'dirty'), '兑换码编辑') })
    return () => null
  }
})
// Register after the startup router callback has finished mounting the app.
onMounted(() => { guardReady.value = true })
const confirmDiscard = () => draftGuard.value.confirm()
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(batchVisible, dialogBody, dialogPanel)
useBodyScrollLock(batchVisible)
useModalFocus(() => batchVisible.value, dialogPanel, {
  initialFocus: () => dialogClose.value,
  onEscape: closeBatch,
  preventScroll: true,
  preventRestoreScroll: true
})

const localTimeFormat = new Intl.DateTimeFormat('en-CA', {
  timeZone: SERVER_TIME_ZONE, year: 'numeric', month: '2-digit', day: '2-digit',
  hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23'
})
let generation = 0, listScrollY = 0, listScrollTop = 0, returnTarget
const current = (user, ticket) => permitted.value && identity.value === user && generation === ticket

function activityTitle(item) {
  const catalog = activityCatalogs.value[item.game]
  return catalog?.items.find(entry => entry.item.id === item.event_id)?.item.title ||
    (catalog?.loading ? '正在读取…' : '暂不可用')
}

async function loadActivities(game, fresh = false) {
  const previous = activityCatalogs.value[game]
  if (!permitted.value || !game || previous?.loading || (previous?.ready && !previous.error && !fresh)) return
  const user = identity.value, ticket = generation
  const catalog = { items: previous?.items || [], loading: true, error: false, ready: !!previous?.ready }
  activityCatalogs.value[game] = catalog
  try {
    const result = await listAdminActivityCalendar({ game })
    if (current(user, ticket)) activityCatalogs.value[game] = { items: [...result.items].reverse(), loading: false, error: false, ready: true }
  } catch {
    if (current(user, ticket)) activityCatalogs.value[game] = { ...catalog, loading: false, error: true }
  }
}

function localTime(value) {
  if (!value) return ''
  const parts = Object.fromEntries(localTimeFormat.formatToParts(new Date(value)).map(({ type, value }) => [type, value]))
  return parts.year.padStart(4, '0') + '-' + parts.month + '-' + parts.day + 'T' + parts.hour + ':' + parts.minute + ':' + parts.second
}
function validityLabel(item, compact = false) {
  const time = value => localTime(value).replace('T', ' ').slice(0, 16)
  const end = item.expire_at ? time(item.expire_at) : '截止时间未知'
  return (item.start_at ? time(item.start_at) + ' — ' : (item.expire_at ? '截止 ' : '')) + end + (compact ? '' : '（北京时间）')
}
function datePayload(draft, key) {
  const value = draft[key]
  const original = draft.original?.[key]
  if (!value) return null
  if (original && new Date(value + '+08:00').getTime() === Math.floor(Date.parse(original) / 1000) * 1000) return original
  return new Date(value + '+08:00').toISOString()
}

async function load({ keepDraft = false } = {}) {
  if (!permitted.value || operation.value) return
  const user = identity.value, ticket = generation
  operation.value = 'load'; listError.value = ''
  try {
    const result = await listAdminRedeemCodes(user)
    if (current(user, ticket)) {
      entries.value = result.items
      loaded.value = true
      if (!keepDraft && !dirty.value && !conflict.value && mode.value !== 'create') {
        const row = latestItem.value || filtered.value[0]?.item
        if (!row) mobileDetail.value = false
        selectItem(row)
      }
      const games = new Set(result.items.filter(entry => entry.item.event_id).map(entry => entry.item.game))
      if (activityGame.value) games.add(activityGame.value)
      if (batchForm.value) games.add(batchForm.value.game)
      for (const game of games) void loadActivities(game, true)
      return result.items
    }
  } catch (error) {
    if (current(user, ticket)) listError.value = error?.message || '兑换码目录读取失败，请刷新'
  } finally {
    if (current(user, ticket)) operation.value = ''
  }
}

function makeForm(item) {
  return {
    game: item?.game || gameFilter.value || DEFAULT_ACCOUNT_GAME,
    code: item?.code || '', rewards: item?.rewards || '', batchText: '',
    source_note: item?.source_note || '', source_url: item?.source_url || '',
    event_id: item?.event_id || '',
    start_at: localTime(item?.start_at), expire_at: localTime(item?.expire_at),
    enabled: item?.enabled ?? true, original: item
  }
}

function selectItem(item, next = item ? 'edit' : '') {
  form.value = next ? makeForm(item) : null
  baseline.value = signature.value
  mode.value = next
  editorError.value = ''; eventSearch.value = ''; conflict.value = false
  if (editorBody.value) editorBody.value.scrollTop = 0
}

async function openEditor(next, item, source) {
  const ticket = generation, draft = form.value
  if (operation.value) return
  if (item?.id !== selectedId.value || next === 'create') {
    if (!await confirmDiscard() || generation !== ticket || draft !== form.value || operation.value) return
    selectItem(item, next)
    listNotice.value = ''
  }
  listScrollY = window.scrollY
  listScrollTop = listBody.value?.scrollTop || 0
  returnTarget = source
  mobileDetail.value = true
  await nextTick()
  if (isPhone.value) {
    window.scrollTo({ top: 0, behavior: 'instant' })
    backTrigger.value?.focus({ preventScroll: true })
  } else editorHeading.value?.focus({ preventScroll: true })
}

async function restoreList(id) {
  mobileDetail.value = false
  await nextTick()
  if (listBody.value) listBody.value.scrollTop = listScrollTop
  const row = id && listBody.value?.querySelector(`[data-redeem-id="${CSS.escape(id)}"]`)
  const target = row || (returnTarget?.isConnected && !returnTarget.disabled ? returnTarget : newTrigger.value || listRegion.value)
  if (isPhone.value) {
    window.scrollTo({ top: listScrollY, behavior: 'instant' })
    row?.scrollIntoView?.({ block: 'nearest', behavior: 'instant' })
  }
  target?.focus({ preventScroll: true })
}

async function returnToList() {
  const ticket = generation, draft = form.value, id = selectedId.value
  if (operation.value || !await confirmDiscard() || generation !== ticket || draft !== form.value || operation.value) return
  if (dirty.value || mode.value === 'create' || conflict.value) selectItem(latestItem.value || filtered.value[0]?.item)
  await restoreList(id)
}

async function discardEditor() {
  const ticket = generation, draft = form.value
  if (operation.value || !await confirmDiscard() || generation !== ticket || draft !== form.value || operation.value) return
  const creating = mode.value === 'create'
  selectItem(latestItem.value || filtered.value[0]?.item)
  if (creating && isPhone.value) await restoreList()
  else await nextTick(() => editorHeading.value?.focus({ preventScroll: true }))
}

async function toggleMenu() {
  if (showMenu.value) return closeMenu()
  showMenu.value = true
  await nextTick()
  menuAnchor.value?.querySelector('.adm-pop button')?.focus()
}

function closeMenu(restore = false) {
  if (!showMenu.value) return
  showMenu.value = false
  if (restore) menuTrigger.value?.focus()
}

function onMenuFocusOut(event) {
  if (!menuAnchor.value?.contains(event.relatedTarget)) closeMenu()
}

function onOutsidePointer(event) {
  if (!menuAnchor.value?.contains(event.target)) closeMenu()
}

function openBatch() {
  if (operation.value) return
  closeMenu(true)
  batchError.value = ''; batchEventSearch.value = ''; batchReport.value = null
  batchForm.value = makeForm()
  batchBaseline.value = batchSignature.value
}

async function closeBatch() {
  const ticket = generation, draft = batchForm.value
  if (operation.value || !draft || (batchDirty.value && !await confirmDiscard()) ||
      generation !== ticket || draft !== batchForm.value || operation.value) return
  batchForm.value = null
}

async function reloadAfterConflict() {
  if (!conflict.value || operation.value) return
  const draft = form.value, ticket = generation, previous = JSON.parse(baseline.value)
  const refreshed = await load({ keepDraft: true })
  if (!refreshed || generation !== ticket || form.value !== draft) return
  const latest = latestItem.value
  if (!latest) {
    editorError.value = '目录中已找不到这条兑换码。'
    return
  }
  selectItem(latest)
  // Rebase only the fields edited locally; unchanged fields follow the latest server version.
  for (const key of ['rewards', 'start_at', 'expire_at', 'source_note', 'source_url', 'event_id']) {
    if (draft[key] !== previous[key]) form.value[key] = draft[key]
  }
}

function replaceEntry(entry) {
  const index = entries.value.findIndex(current => current.item.id === entry.item.id)
  if (index === -1) entries.value.unshift(entry)
  else entries.value[index] = entry
}

async function submitEditor(batch = false) {
  const draft = batch ? batchForm.value : form.value
  if (!permitted.value || !draft || operation.value || (!batch && (conflict.value || (mode.value === 'edit' && !dirty.value)))) return
  const user = identity.value, ticket = generation
  const errorMessage = batch ? batchError : editorError
  errorMessage.value = ''
  try {
    const { game, code, rewards, enabled, original, batchText, source_note, source_url, event_id } = draft
    const details = { source_note, source_url, start_at: datePayload(draft, 'start_at'), expire_at: datePayload(draft, 'expire_at') }
    if (batch || mode.value !== 'edit' || event_id !== (original.event_id || '')) details.event_id = event_id || null
    if (batch) {
      if (currentPreview.value || currentResult.value) return
      const items = batchText.split(/[\r\n\u2028\u2029]+/).map(line => line.trim()).filter(Boolean).map(line => {
        const separator = line.search(/\s/)
        if (separator === -1) return { code: line }
        return { code: line.slice(0, separator), rewards: line.slice(separator).trim() }
      })
      if (!items.length || items.length > 200) throw new Error('请填写 1 至 200 行兑换码')
      operation.value = 'preview'
      const payload = { ...details, game, enabled, items }
      const result = await previewRedeemCodeBatch(payload, user)
      if (!current(user, ticket)) return
      batchReport.value = { signature: batchSignature.value, payload, rows: result.items, committed: false }
      await nextTick()
      batchHeading.value?.focus()
      return
    }
    operation.value = 'save'
    const entry = mode.value === 'edit'
      ? await updateRedeemCode(original.id, { ...details, expected_version: original.version, rewards }, user)
      : await createRedeemCode({ ...details, game, code, rewards, enabled }, user)
    if (!current(user, ticket)) return
    replaceEntry(entry)
    listNotice.value = '兑换码已保存'
    selectItem(entry.item)
  } catch (error) {
    if (!current(user, ticket)) return
    errorMessage.value = error?.message || '操作失败，请重试'
    if (!batch && mode.value === 'edit' && error?.code === 'redeem_code_conflict') conflict.value = true
  } finally {
    if (current(user, ticket)) operation.value = ''
  }
}

async function commitBatch() {
  if (operation.value || !currentPreview.value || !batchReady.value) return
  const user = identity.value, ticket = generation, preview = batchReport.value
  operation.value = 'commit'; batchError.value = ''
  try {
    const result = await createRedeemCodeBatch(preview.payload, user)
    if (!current(user, ticket)) return
    batchReport.value = { ...preview, rows: result.items, committed: true }
    batchBaseline.value = batchSignature.value
    await nextTick()
    batchHeading.value?.focus()
  } catch (error) {
    if (current(user, ticket)) batchError.value = error?.message || '批量新增失败，请重试'
  } finally {
    if (current(user, ticket)) {
      operation.value = ''
      if (batchReport.value?.committed) void load()
    }
  }
}

async function toggleEnabled(item) {
  if (!permitted.value || operation.value || dirty.value || conflict.value) return
  const user = identity.value, ticket = generation
  operation.value = 'toggle'; editorError.value = ''; listNotice.value = ''
  try {
    const entry = await setRedeemCodeEnabled(item.id, { enabled: !item.enabled, expected_version: item.version }, user)
    if (!current(user, ticket)) return
    replaceEntry(entry)
    listNotice.value = entry.item.enabled ? '兑换码已启用' : '兑换码已停用'
    selectItem(entry.item)
  } catch (error) {
    if (!current(user, ticket)) return
    editorError.value = error?.message || '兑换码状态更新失败，请重试'
    conflict.value = error?.code === 'redeem_code_conflict'
  } finally {
    if (current(user, ticket)) operation.value = ''
  }
}

watch([identity, permitted], () => {
  generation++
  mobileDetail.value = false; batchForm.value = null; returnTarget = null
  selectItem()
  activityCatalogs.value = {}
  entries.value = []; operation.value = ''; listError.value = ''; listNotice.value = ''; loaded.value = false
  void load()
}, { immediate: true, flush: 'sync' })
watch(activityGame, game => { if (game) void loadActivities(game) })
watch(() => batchForm.value?.game, game => { if (game) void loadActivities(game) })
watch([gameFilter, statusFilter], () => {
  if (!loaded.value || operation.value || dirty.value || conflict.value || mode.value === 'create') return
  if (!filtered.value.some(entry => entry.item.id === selectedId.value)) {
    selectItem(filtered.value[0]?.item)
    if (!form.value) mobileDetail.value = false
  }
})
onMounted(() => document.addEventListener('pointerdown', onOutsidePointer))
onBeforeUnmount(() => {
  generation++
  document.removeEventListener('pointerdown', onOutsidePointer)
})
</script>

<style scoped src="./redeemAdmin.css"></style>
