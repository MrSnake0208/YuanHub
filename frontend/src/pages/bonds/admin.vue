<template>
  <div>
    <main id="main-content" class="adm-catalog adm-main adm-main-workspace" :class="{ 'adm-show-detail': mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="羁绊目录管理">
          <template v-if="permitted && data" #context>
            草稿 <b>{{ draft.length }}</b> 条<span class="adm-context-sep">·</span>已发布 <b>{{ data.published.entries.length }}</b> 条<span class="adm-bond-version"><span class="adm-context-sep">·</span><span :title="data.published.catalog_version">{{ catalogVersionLabel }}</span></span>
          </template>
          <template v-if="permitted" #actions>
            <button class="adm-icon touch-target" type="button" aria-label="重新读取目录" title="重新读取目录" :disabled="busy" @click="reload">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <div ref="menuAnchor" class="adm-pop-anchor" @focusout="onMenuFocusOut" @keydown.esc.stop.prevent="closeMenu(true)">
              <button ref="menuTrigger" class="adm-icon touch-target" type="button" aria-label="羁绊目录更多操作" title="羁绊目录更多操作" :aria-expanded="showMenu" aria-controls="adm-bond-menu" :disabled="busy || !data" @click="toggleMenu">
                <Ellipsis :size="16" aria-hidden="true" />
              </button>
              <div v-show="showMenu" id="adm-bond-menu" class="adm-pop">
                <button type="button" :disabled="dirty || conflict" @click="previewPublication()"><Send :size="16" aria-hidden="true" />预览发布</button>
                <button type="button" @click="download"><FileDown :size="16" aria-hidden="true" />导出本地草稿</button>
                <button type="button" @click="openDialog('import')"><FileUp :size="16" aria-hidden="true" />选择目录 JSON</button>
                <button type="button" @click="openDialog('history')"><History :size="16" aria-hidden="true" />历史版本与回滚</button>
                <button type="button" :disabled="dirty || conflict" @click="discard"><Trash2 :size="16" aria-hidden="true" />放弃服务器草稿</button>
              </div>
            </div>
            <button ref="newButton" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新增组合" :disabled="busy || !data" @click="openEditor()">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新增组合</span>
            </button>
          </template>
        </AdminPageHeader>

        <p v-if="!permitted" class="adm-alert" role="alert">需要羁绊目录管理权限。</p>
        <template v-else>
          <div class="adm-toolbar">
            <div class="adm-seg" role="group" aria-label="游戏">
              <button v-for="item in ['代号鸢', '如鸢']" :key="item" type="button" :aria-pressed="game === item" :disabled="busy" @click="switchGame(item)">{{ item }}</button>
            </div>
            <label class="adm-search"><Search :size="16" aria-hidden="true" /><input ref="searchInput" v-model="query" type="search" aria-label="搜索成员或 ID" placeholder="搜索成员或 ID"></label>
            <span class="adm-count" aria-live="polite">显示 <b>{{ loading ? '—' : shownEntries.length }}</b> / 共 {{ data ? draft.length : '—' }}</span>
          </div>

          <div class="adm-split">
            <section class="adm-pane adm-pane-list" aria-label="羁绊条目列表">
              <div ref="listRegion" class="adm-pane-body">
                <p v-if="loading && !data" class="adm-sr-only" role="status">正在读取羁绊目录…</p>
                <ul v-if="loading && !data" class="adm-catalog-list" aria-hidden="true">
                  <li v-for="n in 10" :key="n" class="adm-catalog-row adm-catalog-skeleton"><i v-for="line in 3" :key="line" class="skeleton-fill skeleton-line" /></li>
                </ul>
                <div v-else-if="!data && error" ref="errorSummary" class="adm-empty" role="alert" tabindex="-1">
                  <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ error }}</strong>
                  <button class="adm-btn adm-btn-sm" type="button" @click="reload">重试</button>
                </div>
                <div v-else-if="!shownEntries.length" class="adm-empty">
                  <SearchX :size="28" aria-hidden="true" /><strong>{{ query ? '没有匹配条目' : '目录中暂无组合' }}</strong>
                  <button v-if="query" class="adm-btn adm-btn-sm" type="button" @click="query = ''">清除搜索</button>
                </div>
                <ul v-else class="adm-catalog-list">
                  <li v-for="{ row, index } in shownEntries" :key="index">
                    <button type="button" class="adm-catalog-row" :aria-pressed="selected === index && !adding" :disabled="busy" @click="openEditor(index)">
                      <span class="adm-catalog-title">
                        <strong class="adm-trunc" :title="namesOf(row)">{{ namesOf(row) }}</strong>
                        <span v-if="row.status !== 'active'" class="adm-badge" :class="{ 'adm-badge-warn': row.status === 'invalid' }">{{ STATUS[row.status] }}</span>
                        <span v-if="changedRow(index)" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                      </span>
                      <span class="adm-catalog-meta adm-catalog-path">
                        <span class="adm-catalog-game">{{ game }}</span><span class="adm-trunc">{{ attributesOf(row) }}</span>
                      </span>
                      <span class="adm-mono adm-catalog-id adm-trunc" :title="row.bond_id">{{ row.bond_id || '保存后分配 ID' }}</span>
                    </button>
                  </li>
                </ul>
                <p v-if="visibleEntries.length > shownEntries.length" class="adm-bond-list-hint">仅显示前 100 条，请搜索缩小范围。</p>
              </div>
            </section>

            <section ref="editorRegion" class="adm-pane adm-pane-detail adm-detail-fill" aria-label="羁绊条目编辑" tabindex="-1">
              <div v-if="loading && !data" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
                <i class="skeleton-fill skeleton-title" /><i v-for="n in 3" :key="n" class="skeleton-fill skeleton-control" />
              </div>
              <button v-if="editing || adding" class="adm-back" type="button" :disabled="busy" @click="returnToList"><ArrowLeft :size="18" aria-hidden="true" />返回列表</button>
              <div v-if="editing || adding" class="adm-pane-head">
                <div class="adm-bond-heading">
                  <h2>
                    <span v-if="adding">新增组合</span>
                    <template v-else>
                      <span>{{ namesOf(editing) }}</span>
                      <span class="adm-badge" :class="{ 'adm-badge-info': editing.status === 'active' }">{{ STATUS[editing.status] }}</span>
                    </template>
                  </h2>
                  <p v-if="!adding" class="adm-pane-sub">{{ game }} · {{ attributesOf(editing) }}</p>
                  <p v-else class="adm-pane-sub">{{ game }} · 每种天气生成一个条目</p>
                </div>
              </div>
              <div v-if="data" ref="editorBody" class="adm-pane-body">
                <div v-if="conflict || error" ref="errorSummary" class="adm-alert adm-bond-error" role="alert" tabindex="-1">
                  <TriangleAlert :size="16" aria-hidden="true" />
                  <span v-if="conflict">
                    本地草稿基于 r{{ data.revision }}，服务器版本{{ latestRevision == null ? '已变更' : '为 r' + latestRevision }}。本地草稿仍保留；可先导出，再重新读取整份目录。
                    <template v-if="error"> {{ error }}</template>
                  </span>
                  <span v-else>{{ error }}</span>
                  <button v-if="conflict" class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="readLatest">读取最新</button>
                </div>
                <form v-if="adding" id="adm-bond-add" class="adm-form" @submit.prevent="addCombination">
                  <fieldset class="adm-fieldset" :disabled="busy">
                    <legend>组合成员</legend>
                    <label class="adm-field"><span>搜索密探</span><input v-model="memberQuery" type="search" placeholder="输入密探名称"></label>
                    <div class="adm-bond-options">
                      <label v-for="op in memberOptions" :key="op.id"><input v-model="newMembers" type="checkbox" :value="op.id" :disabled="!newMembers.includes(op.id) && newMembers.length >= 3">{{ op.name }}</label>
                    </div>
                    <p class="adm-pane-sub">请选择 2 或 3 名不同成员。<template v-if="newMembers.length">已选：{{ newMembers.map(operatorName).join('、') }}</template></p>
                  </fieldset>
                  <fieldset class="adm-fieldset" :disabled="busy">
                    <legend>触发条件与效果</legend>
                    <div class="adm-grid-2">
                      <label class="adm-field"><span>行动</span><select v-model="newAction"><option v-for="(label, key) in ACTIONS" :key="key" :value="key">{{ label }}</option></select></label>
                      <label class="adm-field"><span>效果</span><select v-model="newEffect"><option value="positive">一拍即合</option><option value="negative">貌合神离</option></select></label>
                    </div>
                    <div class="adm-bond-options" role="group" aria-label="天气">
                      <label v-for="(label, key) in WEATHERS" :key="key"><input v-model="newWeathers" type="checkbox" :value="key">{{ label }}</label>
                    </div>
                  </fieldset>
                </form>
                <div v-else-if="editing" class="adm-form" :class="{ 'adm-form-busy': saving }">
                  <fieldset class="adm-fieldset" :disabled="busy">
                    <legend>效果与状态</legend>
                    <div class="adm-grid-2">
                      <label class="adm-field"><span>效果</span><select v-model="editing.effect"><option value="positive">一拍即合</option><option value="negative">貌合神离</option></select></label>
                      <label class="adm-field"><span>状态</span><select v-model="editing.status"><option v-for="(label, key) in STATUS" :key="key" :value="key">{{ label }}</option></select></label>
                    </div>
                  </fieldset>
                  <fieldset class="adm-fieldset">
                    <legend>条目标识</legend>
                    <p class="adm-mono">{{ editing.bond_id || '保存草稿时系统发号' }}</p>
                    <p class="adm-pane-sub">成员、行动或天气变更时，请新增条目并下架或作废旧条目。已有 ID 不能改作其他组合。</p>
                  </fieldset>
                </div>
                <div v-else class="adm-empty"><strong>{{ draft.length ? '没有可显示的匹配条目' : '还没有组合' }}</strong></div>
              </div>
              <div v-else-if="!loading" class="adm-empty"><strong>{{ error ? '目录未加载' : '还没有组合' }}</strong></div>
              <footer v-if="data" class="adm-pane-foot adm-save-wrap-mobile">
                <span class="adm-save-state" :class="{ 'adm-save-state-dirty': !saving && (newDirty || dirty || conflict) }" role="status">
                  {{ saving ? '正在保存…' : newDirty || dirty || conflict ? '有未保存修改' : adding ? '尚未添加' : data.revision > 0 ? 'r' + data.revision + ' · 已保存' : '已保存' }}
                </span>
                <button v-if="adding || dirty || conflict" class="adm-btn touch-target" type="button" :disabled="busy" @click="discardChanges">放弃修改</button>
                <button v-if="adding" class="adm-btn adm-btn-primary touch-target" type="submit" form="adm-bond-add" :disabled="busy || newMembers.length < 2 || !newWeathers.length">添加到本地草稿</button>
                <button v-else class="adm-btn adm-btn-primary touch-target" type="button" :disabled="busy || !dirty || conflict" :aria-label="saving ? '正在保存' : undefined" @click="save">
                  <LoaderCircle v-if="saving" :size="16" class="adm-spin adm-btn-spinner" aria-hidden="true" /><span :class="{ 'adm-btn-saving-label': saving }">保存草稿</span>
                </button>
              </footer>
            </section>
          </div>
          <p v-if="notice" class="adm-notice" role="status">{{ notice }}</p>
        </template>
      </div>
    </main>

    <Teleport to="body">
      <div v-if="permitted && data && dialogVisible" class="adm-mask" :class="{ 'adm-mask-short': shortViewport }" :style="viewportStyle">
        <section ref="dialogPanel" class="adm-dialog adm-bond-dialog" tabindex="-1" role="dialog" aria-modal="true" aria-labelledby="adm-bond-dialog-title" :aria-busy="busy">
          <header class="adm-dialog-head">
            <h2 id="adm-bond-dialog-title" ref="dialogHeading" tabindex="-1">{{ dialogTitle }}</h2>
            <button class="adm-icon" type="button" aria-label="关闭" :disabled="busy" @click="closeDialog"><X :size="16" aria-hidden="true" /></button>
          </header>
          <div ref="dialogBody" class="adm-dialog-body">
            <p v-if="error" ref="modalError" class="adm-alert" role="alert" tabindex="-1">{{ error }}</p>
            <template v-if="activeDialog === 'import'">
              <p>仅使用已获授权的数据。支持本站目录文件或转换工具产物；待处理资料不自动加入可发布草稿。</p>
              <label class="adm-field"><span>选择目录 JSON</span><input type="file" accept=".json,application/json" :disabled="busy" @change="readImport"></label>
              <template v-if="importCandidate">
                <p>待合并 {{ importCandidate.length }} 条；{{ pendingCount }} 条因游戏可用性冲突留在转换产物中，尚未发布。</p>
                <details><summary>查看前 20 条资料</summary><pre>{{ JSON.stringify(importCandidate.slice(0, 20), null, 2) }}</pre></details>
              </template>
            </template>
            <template v-else-if="activeDialog === 'history'">
              <p>当前发布版本：<span class="adm-mono">{{ data.published.catalog_version }}</span></p>
              <p>最多保留 5 份已发布版本。回滚前请核对预览。</p>
              <p v-if="!data.history.length">暂无历史版本。</p>
              <ul v-else class="adm-bond-history">
                <li v-for="snapshot in data.history" :key="snapshot.catalog_version">
                  <span class="adm-mono">{{ snapshot.catalog_version }} · {{ snapshot.entries.length }} 条</span>
                  <button class="adm-btn adm-btn-sm" type="button" :disabled="busy || dirty || conflict" @click="previewPublication(snapshot.catalog_version)">预览恢复</button>
                </li>
              </ul>
            </template>
            <template v-else-if="publication">
              <p>将变更 {{ publication.changes.length }} 条 · 修订 {{ publication.expected_revision }}。{{ restoreVersion ? '回滚' : '发布' }}会影响所有账号的目录和计数。</p>
              <ul v-if="publication.errors.length"><li v-for="item in publication.errors" :key="item" class="adm-bond-preview-error">{{ item }}</li></ul>
              <details><summary>逐项变更</summary><ul><li v-for="entry in publication.changes" :key="entry.bond_id">{{ namesOf(entry) }} · {{ attributesOf(entry) }} · {{ STATUS[entry.status] }}</li></ul></details>
            </template>
            <p v-if="busy" role="status">处理中…</p>
          </div>
          <footer class="adm-dialog-foot">
            <button class="adm-btn" type="button" :disabled="busy" @click="closeDialog">{{ activeDialog === 'history' ? '关闭' : '取消' }}</button>
            <button v-if="activeDialog === 'import'" class="adm-btn adm-btn-primary" type="button" :disabled="busy || !importCandidate" @click="acceptLocalImport">将预览合并到本地草稿</button>
            <button v-if="activeDialog === 'publish'" class="adm-btn" :class="restoreVersion ? 'adm-btn-danger' : 'adm-btn-primary'" type="button" :disabled="busy || dirty || conflict || !publication || publication.errors.length > 0" @click="publish">{{ restoreVersion ? '确认回滚此预览' : '确认发布此预览' }}</button>
          </footer>
        </section>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import { cloneData } from '@/utils/browserPolyfills.js'
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { computed, nextTick, onMounted, onScopeDispose, ref, watch } from 'vue'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { ArrowLeft, Ellipsis, FileDown, FileUp, History, LoaderCircle, Plus, RefreshCw, Search, SearchX, Send, Trash2, TriangleAlert, X } from '@lucide/vue'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '../../utils/authPermissions.js'
import { BUSINESS_TIMEZONE } from '../../utils/businessDay.js'
import { useUnsavedChanges } from '../../utils/useUnsavedChanges.js'
import { dialog } from '../../utils/dialog.js'
import { getOperatorCatalog } from '../../api/operator.js'
import { bondAdminAction, getBondAdminCatalog } from '../../api/bonds.js'
import { ACTIONS, downloadBondFile, STATUS, WEATHERS } from './rules.js'
const game = ref('代号鸢'), data = ref(null), draft = ref([]), baseline = ref('[]'), operators = ref([]), busy = ref(false), error = ref(''), notice = ref(''), query = ref(''), selected = ref(null), publication = ref(null), restoreVersion = ref(null), importCandidate = ref(null), pendingCount = ref(0), errorSummary = ref(null)
const newMembers = ref([]), newWeathers = ref(['sunny']), newAction = ref('arson'), newEffect = ref('positive'), memberQuery = ref('')
const adding = ref(false), mobileDetail = ref(false), saving = ref(false), loading = ref(false)
const conflict = ref(false), latestRevision = ref(null)
const listRegion = ref(null), editorRegion = ref(null), editorBody = ref(null), modalError = ref(null)
const newButton = ref(null), searchInput = ref(null)
const menuAnchor = ref(null), menuTrigger = ref(null), showMenu = ref(false)
const activeDialog = ref(''), dialogPanel = ref(null), dialogBody = ref(null), dialogHeading = ref(null)
const dialogVisible = computed(() => !!activeDialog.value)
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(dialogVisible, dialogBody, dialogPanel)
useBodyScrollLock(dialogVisible)
useModalFocus(dialogVisible, dialogPanel, {
  initialFocus: () => dialogHeading.value,
  onEscape: closeDialog,
  afterFocus: revealFocusedControl,
  preventRestoreScroll: true,
})
const { isPhone } = useViewportTier()
const catalogVersionLabel = computed(() => {
  const { catalog_version: version, published_at: publishedAt } = data.value.published
  const date = new Date(publishedAt || '')
  if (Number.isNaN(date.getTime())) return '版本 ' + version.replace(/^bonds-/, '').slice(0, 8)
  return '目录版本 ' + date.toLocaleString('zh-CN', {
    timeZone: BUSINESS_TIMEZONE, year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hour12: false
  }).replaceAll('/', '-')
})
const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
const permitted = computed(() => !!identity.value && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.BOND_CATALOG_WRITE))
const dirty = computed(() => JSON.stringify(draft.value) !== baseline.value)
const newDirty = computed(() => adding.value && (
  newMembers.value.length > 0 || newWeathers.value.join() !== 'sunny' || newAction.value !== 'arson' || newEffect.value !== 'positive'
))
const confirmDiscard = useUnsavedChanges(computed(() => dirty.value || newDirty.value), '羁绊目录草稿')
const operatorName = id => operators.value.find(o => o.id === id)?.name || id
const namesOf = row => row.members.map(operatorName).join('、')
const attributesOf = row => [ACTIONS[row.action], WEATHERS[row.weather], row.effect === 'positive' ? '一拍即合' : '貌合神离'].join(' · ')
const memberOptions = computed(() => operators.value.filter(o => o.games.includes(game.value) && (!memberQuery.value || o.name.includes(memberQuery.value) || newMembers.value.includes(o.id))))
const visibleEntries = computed(() => draft.value.map((row, index) => ({ row, index })).filter(({ row }) => !query.value || [row.bond_id, ...row.members.map(operatorName)].join(' ').includes(query.value)))
const shownEntries = computed(() => visibleEntries.value.slice(0, 100))
const editing = computed(() => draft.value[selected.value])
const changedRow = index => JSON.stringify(draft.value[index]) !== JSON.stringify(data.value.draft[index])
const dialogTitle = computed(() => ({ import: '本地目录文件预览', history: '历史版本', publish: restoreVersion.value ? '回滚预览' : '发布预览' })[activeDialog.value])
let listScrollY = 0, noticeTimer, confirming = false

function clearNew() {
  adding.value = false
  newMembers.value = []; newWeathers.value = ['sunny']; newAction.value = 'arson'; newEffect.value = 'positive'; memberQuery.value = ''
}
async function confirmEditorChange(keepDraft = false) {
  if (confirming) return false
  if (!newDirty.value && (!keepDraft || !dirty.value)) return true
  confirming = true
  try {
    return await dialog.confirm(newDirty.value
      ? { title: '放弃正在录入的组合？', message: '还未添加到本地草稿的组合将丢弃，已有目录草稿会保留。', confirmText: '放弃修改' }
      : { title: '继续维护目录？', message: '已有修改会保留在本地草稿中，还没有保存到服务器。', confirmText: '继续维护', cancelText: '留在当前条目' })
  } finally { confirming = false }
}
async function openEditor(index = null) {
  if (busy.value || confirming || (adding.value && index === null)) return
  const t = capture()
  if ((index !== selected.value || adding.value) && !await confirmEditorChange(true)) return
  if (!matches(t) || busy.value) return
  if (isPhone.value && !mobileDetail.value) listScrollY = window.scrollY
  clearNew()
  adding.value = index === null
  if (!adding.value) selected.value = index
  if (isPhone.value) mobileDetail.value = true
  await nextTick()
  if (editorBody.value) editorBody.value.scrollTop = 0
  if (isPhone.value) window.scrollTo({ top: 0, behavior: 'instant' })
  editorRegion.value?.focus({ preventScroll: true })
}
async function returnToList() {
  if (busy.value || confirming) return
  const t = capture(), fromNew = adding.value
  if (!await confirmEditorChange()) return
  if (!matches(t)) return
  clearNew()
  await restoreListScroll(fromNew)
}
async function restoreListScroll(fromNew = false) {
  mobileDetail.value = false
  await nextTick()
  if (isPhone.value) window.scrollTo({ top: listScrollY, behavior: 'instant' })
  const row = listRegion.value?.querySelector('[aria-pressed="true"]')
  const target = fromNew ? newButton.value : row || searchInput.value
  target?.focus({ preventScroll: true })
}
async function discardChanges() {
  if (busy.value) return
  if (adding.value) {
    clearNew()
    if (isPhone.value) await restoreListScroll(true)
    return
  }
  const t = capture()
  if (!await confirmDiscard() || !matches(t)) return
  if (conflict.value) { await load(); return }
  draft.value = JSON.parse(baseline.value)
  if (!editing.value) selected.value = shownEntries.value[0]?.index ?? null
  error.value = ''
  if (mobileDetail.value && !editing.value) await restoreListScroll()
}
function resetEditor() {
  selected.value = null
  mobileDetail.value = false
  clearNew()
}
function showNotice(message) {
  notice.value = message
  clearTimeout(noticeTimer)
  noticeTimer = setTimeout(() => { notice.value = '' }, 3500)
}
async function toggleMenu() {
  if (showMenu.value) { closeMenu(); return }
  showMenu.value = true
  await nextTick()
  menuAnchor.value?.querySelector('.adm-pop button:not(:disabled)')?.focus()
}
function closeMenu(restore = false) {
  showMenu.value = false
  if (restore) menuTrigger.value?.focus()
}
function onMenuFocusOut(event) {
  if (!menuAnchor.value?.contains(event.relatedTarget)) closeMenu()
}
function onOutsidePointer(event) {
  if (!menuAnchor.value?.contains(event.target)) closeMenu()
}
function openDialog(name) {
  closeMenu(true)
  error.value = ''
  activeDialog.value = name
}
function closeDialog() {
  if (busy.value) return
  activeDialog.value = ''; error.value = ''; importCandidate.value = null
}

let alive = true, serial = 0
const capture = () => ({ serial: ++serial, identity: identity.value, game: game.value })
const matches = t => alive && t.serial === serial && t.identity === identity.value && t.game === game.value && permitted.value
function accept(value, saved = false) {
  const selectedId = editing.value?.bond_id
  const index = selectedId
    ? value.draft.findIndex(row => row.bond_id === selectedId)
    : saved ? selected.value : null
  data.value = value; draft.value = cloneData(value.draft); baseline.value = JSON.stringify(draft.value); publication.value = null; importCandidate.value = null
  conflict.value = false; latestRevision.value = null
  selected.value = index != null && index >= 0 && draft.value[index] ? index : shownEntries.value[0]?.index ?? null
  if (!editing.value) mobileDetail.value = false
}
async function run(action) {
  if (!permitted.value || busy.value) return null
  const t = capture(); busy.value = true; error.value = ''; notice.value = ''
  try { const result = await action(t); return matches(t) ? result : null }
  catch (e) {
    if (matches(t)) {
      if (e.status === 409) { conflict.value = true; latestRevision.value = null }
      error.value = e.status === 409 ? '服务器目录版本已变更，本地草稿仍保留。' : e.message
      await nextTick()
      const target = modalError.value || errorSummary.value
      target?.focus()
    }
    return null
  }
  finally { if (matches(t)) busy.value = false }
}
const beginOperators = useCatalogUpdates('operator', value => { operators.value = value.operators })
async function load() {
  if (!permitted.value || busy.value) return
  const acceptOperators = beginOperators(() => permitted.value)
  loading.value = true
  const result = await run(async t => ({ data: await getBondAdminCatalog(t.game, t.identity), operators: await getOperatorCatalog() }))
  if (result) { acceptOperators(result.operators); accept(result.data); clearNew() }
  if (!busy.value) loading.value = false
}
async function reload() {
  if (busy.value) return
  const t = capture()
  if (await confirmDiscard() && matches(t)) await load()
}
async function readLatest() {
  const result = await run(t => getBondAdminCatalog(t.game, t.identity))
  if (result) latestRevision.value = result.revision
}
async function switchGame(value) {
  if (busy.value || game.value === value) return
  const t = capture()
  if (!await confirmDiscard() || !matches(t)) return
  serial++
  resetEditor()
  game.value = value; data.value = null; draft.value = []; baseline.value = '[]'; conflict.value = false; latestRevision.value = null
  await load()
}
async function save() {
  if (busy.value || !dirty.value || conflict.value) return
  saving.value = true
  const result = await run(t => bondAdminAction(t.game, t.identity, 'draft', { expected_revision: data.value.revision, entries: draft.value }))
  saving.value = false
  if (result) {
    accept(result, true)
    showNotice('服务器草稿已保存，尚未发布。')
  }
}
async function previewPublication(restore = null) {
  if (busy.value || dirty.value || conflict.value) return
  const fromMenu = !activeDialog.value
  if (fromMenu) { openDialog('publish'); publication.value = null }
  restoreVersion.value = restore
  const result = await run(t => bondAdminAction(t.game, t.identity, 'preview', { expected_revision: data.value.revision, restore_version: restore }))
  if (result) {
    publication.value = result
    activeDialog.value = 'publish'
    await nextTick()
    if (dialogBody.value) dialogBody.value.scrollTop = 0
    dialogHeading.value?.focus({ preventScroll: true })
  }
}
async function publish() {
  if (!publication.value || dirty.value || busy.value || conflict.value) return
  const t = capture(), revision = data.value.revision, restore = restoreVersion.value
  const confirmed = await dialog.confirm({
    title: restore ? '回滚公共羁绊目录？' : '发布公共羁绊目录？',
    message: restore ? '将以所选历史版本恢复全站目录与有效计数。请确认已核对回滚预览。' : '将修改全站目录与有效计数。请确认数据分发授权及游戏可用性已核实。',
    type: restore ? 'danger' : undefined,
    confirmText: restore ? '确认回滚' : '发布',
    cancelText: '返回核对',
  })
  if (!confirmed || !matches(t) || dirty.value || revision !== data.value.revision) return
  const result = await run(t => bondAdminAction(t.game, t.identity, 'publish', { expected_revision: revision, restore_version: restore }))
  if (result) { accept(result); closeDialog(); showNotice(restore ? '公共目录已回滚。' : '公共目录已发布。') }
}
async function discard() {
  if (busy.value || dirty.value || conflict.value) return
  closeMenu(true)
  const t = capture()
  if (!await dialog.confirm({ title: '放弃服务器草稿？', message: '草稿将恢复到当前已发布目录。已分配ID和历史仍保留。', type: 'danger', confirmText: '放弃服务器草稿' }) || !matches(t)) return
  const result = await run(t => bondAdminAction(t.game, t.identity, 'discard', { expected_revision: data.value.revision }))
  if (result) { accept(result); showNotice('服务器草稿已恢复到发布版本。') }
}
function addCombination() {
  if (busy.value || newMembers.value.length < 2 || newMembers.value.length > 3 || !newWeathers.value.length) return
  const firstAdded = draft.value.length
  error.value = ''
  for (const weather of newWeathers.value) {
    const members = [...newMembers.value].sort()
    const existing = draft.value.find(e => [...e.members].sort().join('|') === members.join('|') && e.action === newAction.value && e.weather === weather)
    if (existing) { error.value = '组合已存在，请在条目维护中更正效果；没有新增重复条目。'; continue }
    draft.value.push({ game: game.value, members, action: newAction.value, weather, effect: newEffect.value, status: 'active' })
  }
  publication.value = null
  if (draft.value.length > firstAdded) {
    selected.value = firstAdded
    clearNew()
    if (editorBody.value) editorBody.value.scrollTop = 0
    showNotice('组合已添加到本地草稿，保存后才会同步到服务器。')
  }
}
function download() { closeMenu(true); downloadBondFile({ format: 'yuanhub-bond-catalog', schema_version: 1, game: game.value, entries: draft.value }, '羁绊目录草稿') }
async function readImport(event) {
  const file = event.target.files?.[0]; event.target.value = ''
  if (!file || busy.value) return
  importCandidate.value = null
  const result = await run(async t => {
    if (file.size > 2 * 1024 * 1024) throw new Error('目录文件最多2MiB。')
    const document = JSON.parse(await file.text())
    const conversion = document.format === 'yuanhub-bond-conversion'
    if (document.schema_version !== 1 || !conversion && document.format !== 'yuanhub-bond-catalog') throw new Error('不支持的目录文件格式。')
    const source = conversion ? document.catalogs.find(c => c.game === t.game) : document
    if (source?.game !== t.game || !Array.isArray(source.entries) || source.entries.length > 5000) throw new Error('文件游戏或条目数不匹配。')
    return { entries: source.entries, pending: conversion ? (document.pending || []).filter(p => p.entry.game === t.game).length : 0 }
  })
  if (result) { importCandidate.value = result.entries; pendingCount.value = result.pending }
}
function acceptLocalImport() {
  if (!importCandidate.value || busy.value) return
  const next = [...draft.value]
  const fileOrder = new Map()
  for (const entry of importCandidate.value) {
    if (!entry || !Array.isArray(entry.members) || !ACTIONS[entry.action] || !WEATHERS[entry.weather] || entry.game !== game.value) { error.value = '文件存在非法条目，未合并。'; return }
    const old = next.find(e => e.bond_id && e.bond_id === entry.bond_id)
    const same = next.find(e => [...e.members].sort().join('|') === [...entry.members].sort().join('|') && e.action === entry.action && e.weather === entry.weather)
    if (old && old !== same || same && old !== same) { error.value = '文件稳定ID与身份冲突，未合并。请使用当前目录重新转换。'; return }
    const index = old ? next.indexOf(old) : next.length
    next[index] = entry
    fileOrder.set(index, entry)
  }
  if (fileOrder.size === next.length) {
    if (editing.value) selected.value = [...fileOrder.keys()].indexOf(selected.value)
    draft.value = [...fileOrder.values()]
  } else {
    draft.value = next
  }
  publication.value = null; closeDialog()
  if (!editing.value) selected.value = shownEntries.value[0]?.index ?? null
  showNotice('预览已合并到本地草稿；尚未保存或发布。')
}
watch(draft, () => { publication.value = null }, { deep: true })
watch(query, () => {
  if (!adding.value && !dirty.value && !conflict.value && !shownEntries.value.some(entry => entry.index === selected.value)) {
    selected.value = shownEntries.value[0]?.index ?? null
  }
})
watch([identity, permitted], () => {
  serial++; resetEditor(); closeMenu(); busy.value = false; saving.value = false; loading.value = false; closeDialog()
  data.value = null; draft.value = []; baseline.value = '[]'; publication.value = null; conflict.value = false; latestRevision.value = null
  notice.value = ''
  if (permitted.value) load()
}, { immediate: true })
onMounted(() => document.addEventListener('pointerdown', onOutsidePointer))
onScopeDispose(() => {
  alive = false; serial++
  document.removeEventListener('pointerdown', onOutsidePointer)
  clearTimeout(noticeTimer)
})
</script>

<style scoped>
.adm-bond-history { list-style: none; }
.adm-bond-list-hint { padding: 10px 14px; color: var(--ink-60); font-size: 12px; }
.adm-bond-heading { min-width: 0; }
.adm-bond-heading h2 { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.adm-bond-error { margin: 12px 16px 0; }
.adm-bond-options { display: flex; flex-wrap: wrap; gap: 4px 12px; }
.adm-bond-options label { display: inline-flex; align-items: center; gap: 6px; min-height: var(--control-h-sm); font-size: 14px; }
.adm-form .adm-mono { overflow-wrap: anywhere; }
.adm-bond-dialog .adm-dialog-body { display: grid; gap: 12px; overflow-wrap: anywhere; font-size: 14px; }
.adm-bond-dialog .adm-field input { padding-block: 6px; }
.adm-bond-dialog pre { white-space: pre-wrap; }
.adm-bond-dialog ul:not(.adm-bond-history) { padding-inline-start: 18px; }
.adm-bond-history li { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; padding-block: 6px; }
.adm-bond-preview-error { color: var(--theme-danger-text, var(--rouge)); }
</style>
<style scoped src="./bondsAdminMobile.css"></style>
