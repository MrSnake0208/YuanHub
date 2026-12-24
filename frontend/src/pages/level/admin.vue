<template>
  <div>
    <main id="main-content" class="adm-catalog adm-main adm-main-workspace" :class="{ 'adm-show-detail': mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="关卡管理">
          <template v-if="catalogVersion" #context>
            共 <b>{{ rows.length }}</b> 条<span class="adm-context-sep">·</span>目录版本 <time :title="catalogVersion">{{ catalogVersionLabel }}</time>
          </template>
          <template #actions>
            <button class="adm-icon touch-target" type="button" aria-label="刷新目录" title="刷新目录" :disabled="busy || loading" @click="load()">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <div ref="menuAnchor" class="adm-pop-anchor" @focusout="onMenuFocusOut" @keydown.esc.stop.prevent="closeMenu(true)">
              <button ref="menuTrigger" class="adm-icon touch-target" type="button" aria-label="导入、导出与分类树" title="导入、导出与分类树" :aria-expanded="showMenu" aria-controls="adm-level-menu" :disabled="busy || loading" @click="toggleMenu">
                <Ellipsis :size="16" aria-hidden="true" />
              </button>
              <div v-show="showMenu" id="adm-level-menu" class="adm-pop">
                <button type="button" @click="openDialog('import')"><FileUp :size="16" aria-hidden="true" />批量导入<small>先预览</small></button>
                <button type="button" :disabled="exporting" @click="downloadExport"><FileDown :size="16" aria-hidden="true" />{{ exporting ? '导出中…' : '导出 JSON' }}</button>
                <button type="button" :disabled="!!error" @click="openDialog('tree')"><ListTree :size="16" aria-hidden="true" />查看分类树</button>
              </div>
            </div>
            <button ref="newTrigger" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新建关卡" :disabled="busy || loading" @click="openNew">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新建关卡</span>
            </button>
          </template>
        </AdminPageHeader>

        <div class="adm-toolbar adm-level-toolbar">
          <label class="adm-search"><Search :size="16" aria-hidden="true" /><input v-model.trim="filters.q" type="search" placeholder="搜索名称、Stage ID、Level ID" aria-label="搜索关卡名称或 ID" /></label>
          <div class="adm-level-selects">
            <select v-model="filters.game" class="adm-select" aria-label="按游戏筛选">
              <option value="">全部游戏</option><option v-for="game in GAME_OPTIONS" :key="game" :value="game">{{ game }}</option>
            </select>
            <select v-model="filters.catOne" class="adm-select" aria-label="按一级分类筛选">
              <option value="">全部分类</option><option v-for="category in categoryOptions" :key="category" :value="category">{{ category }}</option>
            </select>
            <select v-model="sortBy" class="adm-select" aria-label="排序方式">
              <option value="">默认排序</option>
              <option value="start-desc">开始时间 新→旧</option>
              <option value="start-asc">开始时间 旧→新</option>
              <option value="end-desc">结束时间 新→旧</option>
              <option value="end-asc">结束时间 旧→新</option>
            </select>
          </div>
          <div class="adm-seg" role="group" aria-label="目录状态">
            <button v-for="(label, status) in STATUS_FILTERS" :key="status" type="button" :aria-pressed="filters.status === status" @click="filters.status = status">{{ label }}</button>
          </div>
          <span class="adm-count" aria-live="polite">显示 <b>{{ loading || error ? '—' : filteredRows.length }}</b> / 共 {{ loading || error ? '—' : rows.length }}</span>
        </div>

        <div class="adm-split">
          <section class="adm-pane adm-pane-list" aria-label="关卡列表">
            <div ref="listBody" class="adm-pane-body">
              <p v-if="loading" class="adm-sr-only" role="status">正在加载公共关卡库…</p>
              <ul v-if="loading" class="adm-catalog-list" aria-hidden="true">
                <li v-for="n in 10" :key="n" class="adm-catalog-row adm-return-target adm-catalog-skeleton"><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /></li>
              </ul>
              <div v-else-if="error" class="adm-empty" role="alert">
                <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ error }}</strong>
                <button class="adm-btn adm-btn-sm" type="button" @click="load()">重试</button>
              </div>
              <div v-else-if="!filteredRows.length" class="adm-empty">
                <SearchX :size="28" aria-hidden="true" /><strong>{{ hasFilters ? '没有符合条件的关卡' : '目录中暂无关卡' }}</strong>
                <button v-if="hasFilters" class="adm-btn adm-btn-sm" type="button" @click="clearFilters">清除筛选</button>
              </div>
              <ul v-else class="adm-catalog-list">
                <li v-for="{ row, timeStatus } in listRows" :key="row.id">
                  <button class="adm-catalog-row adm-return-target" type="button" :data-level-id="row.id" :aria-pressed="row.id === form?.id" :disabled="busy" @click="openEdit(row)">
                    <span class="adm-catalog-title">
                      <strong class="adm-trunc" :title="row.name">{{ row.name || '未命名' }}</strong>
                      <span v-if="row.status === 'ARCHIVED'" class="adm-badge">已归档</span>
                      <span v-else-if="!row.isOpen" class="adm-badge adm-badge-info">未开放</span>
                      <span v-else-if="timeStatus" class="adm-badge" :class="{ 'adm-badge-info': timeStatus === '进行中', 'adm-badge-line': timeStatus === '已结束' }">{{ timeStatus }}</span>
                      <span v-if="row.id === form?.id && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                    </span>
                    <span class="adm-catalog-meta adm-catalog-path">
                      <span class="adm-catalog-game">{{ row.game || '—' }}</span><span class="adm-trunc" :title="pathOf(row)">{{ pathOf(row) }}</span>
                      <span v-if="row.sortOrder" class="adm-catalog-order" title="排序值">#{{ row.sortOrder }}</span>
                    </span>
                    <span class="adm-catalog-id adm-mono adm-trunc" :title="row.levelId">{{ row.stageId || '—' }}</span>
                  </button>
                </li>
              </ul>
            </div>
          </section>

          <section class="adm-pane adm-pane-detail" aria-label="关卡编辑">
            <div v-if="loading && !form" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
              <i class="skeleton-fill skeleton-title" /><i v-for="n in 6" :key="n" class="skeleton-fill skeleton-control" />
            </div>
            <div v-else-if="!form" class="adm-empty"><MousePointerClick :size="28" aria-hidden="true" /><strong>从左侧选择一条关卡</strong></div>
            <template v-else>
              <button ref="backTrigger" class="adm-back" type="button" :disabled="busy" @click="returnToList"><ArrowLeft :size="18" aria-hidden="true" />返回列表</button>
              <div class="adm-pane-head">
                <div class="adm-level-heading">
                  <h2>
                    <span class="adm-trunc" :title="form.name">{{ isNew ? '新建关卡' : form.name || '未命名' }}</span>
                    <span v-if="!isNew" class="adm-badge" :class="{ 'adm-badge-info': form.status !== 'ARCHIVED' }">{{ statusLabel(form.status) }}</span>
                  </h2>
                  <p v-if="!isNew" class="adm-pane-sub adm-trunc" :title="pathOf(form)">{{ form.game }} · {{ pathOf(form) }}</p>
                </div>
                <div v-if="!isNew" class="adm-pane-tools">
                  <button class="adm-btn adm-btn-sm touch-target" type="button" :class="{ 'adm-btn-quiet': form.status !== 'ARCHIVED' }" :disabled="busy || !!conflict" @click="changeArchiveState">
                    <component :is="form.status === 'ARCHIVED' ? ArchiveRestore : Archive" :size="15" aria-hidden="true" />{{ form.status === 'ARCHIVED' ? '恢复' : '归档' }}
                  </button>
                </div>
              </div>

              <div ref="editorBody" class="adm-pane-body">
                <div v-if="conflict || editorError" ref="editorErrorSummary" class="adm-alert adm-level-error" role="alert" tabindex="-1">
                  <TriangleAlert :size="16" aria-hidden="true" />
                  <span v-if="conflict">
                    这条关卡的服务器版本为 {{ conflict.latest ? `r${conflict.latest.revision}` : '未知' }}，你的改动基于 r{{ form.revision }}。读取最新后再保存，本地改动会保留。
                    <template v-if="editorError"> {{ editorError }}</template>
                  </span>
                  <span v-else>{{ editorError }}</span>
                  <button v-if="conflict" type="button" class="adm-btn adm-btn-sm" :disabled="busy" @click="reloadAfterConflict">读取最新</button>
                </div>
                <LevelEditor
                  :form="form" :is-new="isNew" :busy="busy" :games="GAME_OPTIONS" :before-leave="canLeave"
                  :show-calendar="showCalendarSchedules" :schedules="visibleSchedules" :default-schedule-end="defaultScheduleEnd"
                  @save="save"
                />
              </div>

              <footer class="adm-pane-foot">
                <span class="adm-save-state" :class="{ 'adm-save-state-dirty': dirty && !saving }" role="status">
                  <span>{{ form.revision > 0 ? `r${form.revision} · ` : '' }}{{ saving ? '正在保存…' : dirty ? '有未保存修改' : isNew ? '尚未创建' : '已保存' }}</span>
                </span>
                <button v-if="isNew || dirty || conflict" class="adm-btn touch-target" type="button" :disabled="busy" @click="discardChanges">放弃修改</button>
                <button form="adm-level-form" class="adm-btn adm-btn-primary touch-target" type="submit" :disabled="busy || !!conflict || (!isNew && !dirty)" :aria-label="saving ? '正在保存' : undefined">
                  <LoaderCircle v-if="saving" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                  <span :class="{ 'adm-btn-saving-label': saving }">{{ isNew ? '创建关卡' : '保存' }}</span>
                </button>
              </footer>
            </template>
          </section>
        </div>
      </div>

      <Teleport to="body">
        <div v-if="activeDialog" class="adm-mask" :class="{ 'adm-mask-short': shortViewport }" :style="viewportStyle">
          <section ref="dialogPanel" class="adm-dialog adm-level-dialog" role="dialog" aria-modal="true" aria-labelledby="adm-level-dialog-title" tabindex="-1" @focusin="revealFocusedControl">
            <header class="adm-dialog-head">
              <h2 id="adm-level-dialog-title">{{ activeDialog === 'import' ? '批量导入关卡' : '分类树预览' }}</h2>
              <button class="adm-icon adm-icon-lg adm-btn-quiet touch-target" type="button" aria-label="关闭" :disabled="importLoading" @click="closeDialog"><X :size="18" aria-hidden="true" /></button>
            </header>
            <div ref="dialogBody" class="adm-dialog-body">
              <template v-if="activeDialog === 'import'">
                <label class="adm-field">
                  <span>粘贴导出的 JSON 或 <code>{ levels: [...] }</code><em>预览不会写入</em></span>
                  <textarea v-model="importText" class="adm-mono" rows="6" aria-label="关卡导入 JSON" placeholder='{ "levels": [] }' :disabled="importLoading" @input="previewResult = null" />
                </label>
                <div class="adm-level-import-preview">
                  <button type="button" class="adm-btn adm-btn-sm" :disabled="importLoading || !importText.trim()" @click="previewImport"><Search :size="15" aria-hidden="true" />{{ importLoading ? '处理中…' : '预览导入' }}</button>
                </div>
                <p v-if="importError" class="adm-alert" role="alert">{{ importError }}</p>
                <template v-if="previewResult">
                  <dl class="adm-level-stats" aria-live="polite">
                    <div v-for="item in importStats" :key="item.key"><dt>{{ item.label }}</dt><dd>{{ item.value }}</dd></div>
                  </dl>
                  <ul v-if="previewResult.errorDetails.length || previewResult.conflictDetails.length" class="adm-level-import-details">
                    <li v-for="(detail, index) in previewResult.errorDetails.concat(previewResult.conflictDetails)" :key="index">{{ detailText(detail) }}</li>
                  </ul>
                </template>
              </template>
              <template v-else>
                <p class="adm-level-tree-help">{{ categoryNodeCount }} 个节点 · 仅供检查目录层级</p>
                <ul v-if="catalogTree.length" class="adm-level-tree">
                  <li v-for="game in catalogTree" :key="game.label">
                    <strong>{{ game.label }}</strong>
                    <ul>
                      <li v-for="one in game.children" :key="one.label">
                        {{ one.label }}
                        <ul>
                          <li v-for="two in one.children" :key="two.label">
                            {{ two.label }}
                            <ul>
                              <li v-for="three in two.children" :key="three.label">{{ three.label }} <small>{{ three.count }} 条</small></li>
                            </ul>
                          </li>
                        </ul>
                      </li>
                    </ul>
                  </li>
                </ul>
                <p v-else class="adm-level-tree-help">暂无可预览的分类。</p>
              </template>
            </div>
            <footer v-if="activeDialog === 'import'" class="adm-dialog-foot">
              <button type="button" class="adm-btn touch-target" :disabled="importLoading" @click="closeDialog">取消</button>
              <button type="button" class="adm-btn adm-btn-primary touch-target" :disabled="!canCommitImport" @click="commitImport"><FileUp :size="15" aria-hidden="true" />确认导入</button>
            </footer>
          </section>
        </div>
      </Teleport>
      <p v-if="notice" class="adm-notice" :role="noticeIsError ? 'alert' : 'status'">{{ notice }}</p>
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { Archive, ArchiveRestore, ArrowLeft, Ellipsis, FileDown, FileUp, ListTree, LoaderCircle, MousePointerClick, Plus, RefreshCw, Search, SearchX, TriangleAlert, X } from '@lucide/vue'
import { useRoute, useRouter } from 'vue-router'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import LevelEditor from './LevelEditor.vue'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { CALENDAR_GAMES, isCalendarDate } from '../../data/activityCalendar.js'
import { BUSINESS_TIMEZONE } from '@/utils/businessDay.js'
import { dialog } from '@/utils/dialog.js'
import { downloadBlob } from '../../utils/downloadFile.js'
import {
  archiveAdminLevel,
  commitAdminLevelImport,
  createAdminLevel,
  exportAdminLevelCatalog,
  isLevelRevisionConflict,
  listAdminLevelCatalog,
  normalizeLevelImportPreview,
  previewAdminLevelImport,
  restoreAdminLevel,
  toLevelImportDocument,
  updateAdminLevel
} from '../../api/level.js'

const GAME_OPTIONS = ['代号鸢', '如鸢', '通用']
const STATUS_FILTERS = { '': '全部', ACTIVE: '有效', ARCHIVED: '已归档' }
const CALENDAR_LEVEL_TYPES = new Set(['活动', '地宫', '洞窟', '家具', '白鹄'])
const router = useRouter()
const route = useRoute()
const { isPhone } = useViewportTier()
const rows = ref([])
const catalogVersion = ref('')
const catalogVersionLabel = computed(() => {
  if (!/^\d{4}-\d{2}-\d{2}T/.test(catalogVersion.value)) return catalogVersion.value
  const date = new Date(catalogVersion.value)
  return Number.isNaN(date.getTime()) ? catalogVersion.value : date.toLocaleString('zh-CN', {
    timeZone: BUSINESS_TIMEZONE, year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hour12: false
  }).replaceAll('/', '-')
})
const loading = ref(true)
const error = ref('')
const notice = ref('')
const noticeIsError = ref(false)
const exporting = ref(false)
const filters = reactive({ game: '', catOne: '', status: '', q: '' })
const sortBy = ref('')

const form = ref(null)
let initialForm = null
const saving = ref(false)
const archiving = ref(false)
const reloading = ref(false)
const editorError = ref('')
const editorErrorSummary = ref(null)
const conflict = ref(null)
let confirming = false
let leavingForPermission = false

const mobileDetail = ref(false)
const listBody = ref(null)
const editorBody = ref(null)
const newTrigger = ref(null)
const backTrigger = ref(null)
let listScrollY = 0
let listScrollTop = 0
let returnRowId = ''
let previousRowId = ''
let noticeTimer

const menuAnchor = ref(null)
const menuTrigger = ref(null)
const showMenu = ref(false)
const activeDialog = ref('')
const dialogPanel = ref(null)
const dialogBody = ref(null)
const importText = ref('')
const importLoading = ref(false)
const importError = ref('')
const importDocument = ref(null)
const previewResult = ref(null)
const canCommitImport = computed(() => !importLoading.value && !!previewResult.value && !previewResult.value.invalid && !previewResult.value.conflicts)
const dialogVisible = computed(() => Boolean(activeDialog.value))
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(dialogVisible, dialogBody, dialogPanel)
useBodyScrollLock(dialogVisible)
useModalFocus(() => dialogVisible.value, dialogPanel, {
  initialFocus: () => dialogPanel.value?.querySelector('.adm-dialog-head button'),
  onEscape: closeDialog,
  preventScroll: true,
  preventRestoreScroll: true
})

const isNew = computed(() => !!form.value && !form.value.id)
const dirty = computed(() => !!form.value && JSON.stringify(form.value) !== JSON.stringify(initialForm))
const busy = computed(() => saving.value || archiving.value || reloading.value || importLoading.value)
const showCalendarSchedules = computed(() => CALENDAR_LEVEL_TYPES.has(form.value?.catOne))
const visibleSchedules = computed(() => form.value.calendarSchedules.filter(schedule => form.value.game === '通用' || schedule.game === form.value.game))
const scheduleEndFor = category => ['洞窟', '白鹄'].includes(category) ? '04:59' : '23:59'
const defaultScheduleEnd = computed(() => scheduleEndFor(form.value?.catOne))

function makeForm(row) {
  const schedules = row?.calendar_schedules ?? row?.calendarSchedules
  return {
    id: row?.id ?? '', game: row?.game ?? '通用', catOne: row?.catOne ?? '', catTwo: row?.catTwo ?? '',
    catThree: row?.catThree ?? '', name: row?.name ?? '', levelId: row?.levelId ?? '', stageId: row?.stageId ?? '',
    status: row?.status ?? 'ACTIVE', isOpen: row?.isOpen ?? true, sortOrder: row?.sortOrder ?? 0,
    endTime: row?.endTime ?? '', revision: row?.revision ?? 0, calendarSubtype: sharedSubtype(schedules),
    calendarSchedules: scheduleDrafts(schedules)
  }
}

// 日历分类是整条关卡共用的一份值；读取已保存日程里第一个有值的分类。
function sharedSubtype(schedules = []) {
  const saved = (schedules || []).find(schedule => schedule?.subtype === 'SIGN_IN' || schedule?.subtype === 'LARGE_EVENT')
  return saved?.subtype ?? 'LARGE_EVENT'
}

function scheduleDrafts(schedules = []) {
  return CALENDAR_GAMES.map(game => {
    const saved = schedules.find(schedule => schedule.game === game)
    return {
      game,
      startDate: saved?.start_date ?? saved?.startDate ?? '',
      startTime: saved?.start_time ?? saved?.startTime,
      endDate: saved?.end_date ?? saved?.endDate ?? '',
      endTime: saved?.end_time ?? saved?.endTime
    }
  })
}

function levelWindow(row) {
  const schedules = row.calendar_schedules ?? row.calendarSchedules ?? []
  if (!schedules.length) {
    const month = row.catOne === '白鹄' && /^(?!0000)(\d{4})年(0?[1-9]|1[0-2])月$/.exec(row.name.trim())
    if (month) {
      const first = new Date(`${month[1]}-${month[2].padStart(2, '0')}-01T00:00:00Z`)
      // 北京时间 05:00 比同日 UTC 零点早三小时。
      const start = first.getTime() - 3 * 3600000
      const end = first.setUTCMonth(first.getUTCMonth() + 1) - 3 * 3600000 - 60000
      return { start, end }
    }
    return { end: Date.parse(row.endTime) }
  }
  const times = scheduleDrafts(schedules).filter(time => time.startDate || time.endDate)
  return {
    start: Math.min(...times.map(time => Date.parse(`${time.startDate}T${time.startTime ?? '05:00'}+08:00`))),
    end: Math.max(...times.map(time => Date.parse(`${time.endDate}T${time.endTime ?? scheduleEndFor(row.catOne)}+08:00`)))
  }
}

function timeStatusOf({ start, end }, now) {
  if (Number.isFinite(start) && now < start) return '未开始'
  if (Number.isFinite(end) && now > end) return '已结束'
  return Number.isFinite(start) || Number.isFinite(end) ? '进行中' : ''
}

const windows = computed(() => new Map(rows.value.map(row => [row.id, levelWindow(row)])))
const hasFilters = computed(() => Object.values(filters).some(Boolean))
const filteredRows = computed(() => {
  const query = filters.q.toLowerCase()
  const result = rows.value.filter(row => {
    if (filters.game && row.game !== filters.game) return false
    if (filters.catOne && row.catOne !== filters.catOne) return false
    if (filters.status && row.status !== filters.status) return false
    if (!query) return true
    return [row.game, row.catOne, row.catTwo, row.catThree, row.name, row.stageId, row.levelId]
      .filter(Boolean).join(' ').toLowerCase().includes(query)
  })
  if (!sortBy.value) return result
  const [key, direction] = sortBy.value.split('-')
  return result.sort((a, b) => {
    const left = windows.value.get(a.id)[key]
    const right = windows.value.get(b.id)[key]
    if (!Number.isFinite(left)) return Number.isFinite(right) ? 1 : 0
    if (!Number.isFinite(right)) return -1
    return direction === 'asc' ? left - right : right - left
  })
})
const listRows = computed(() => {
  const now = Math.floor(Date.now() / 60000) * 60000
  return filteredRows.value.map(row => ({ row, timeStatus: timeStatusOf(windows.value.get(row.id), now) }))
})
const categoryOptions = computed(() => [...new Set(rows.value.map(row => row.catOne).filter(Boolean))].sort())
function clearFilters() { Object.assign(filters, { game: '', catOne: '', status: '', q: '' }) }
function pathOf(row) { return [row.catOne, row.catTwo, row.catThree].filter(segment => segment && segment !== '无').join(' › ') || '—' }

function treeNode(label) {
  return { label: label || '未分类', count: 0, children: [] }
}

function findOrCreate(nodes, label) {
  let node = nodes.find(function (item) { return item.label === (label || '未分类') })
  if (!node) {
    node = treeNode(label)
    nodes.push(node)
  }
  return node
}

const catalogTree = computed(function () {
  const tree = []
  rows.value.forEach(function (row) {
    const game = findOrCreate(tree, row.game)
    const one = findOrCreate(game.children, row.catOne)
    const two = findOrCreate(one.children, row.catTwo)
    const three = findOrCreate(two.children, row.catThree)
    game.count += 1
    one.count += 1
    two.count += 1
    three.count += 1
  })
  return tree
})

const categoryNodeCount = computed(function () {
  return catalogTree.value.reduce(function (total, game) {
    return total + 1 + game.children.reduce(function (oneTotal, one) {
      return oneTotal + 1 + one.children.reduce(function (twoTotal, two) {
        return twoTotal + 1 + two.children.length
      }, 0)
    }, 0)
  }, 0)
})

const importStats = computed(function () {
  if (!previewResult.value) return []
  return [
    { key: 'added', label: '新增', value: previewResult.value.added },
    { key: 'updated', label: '更新', value: previewResult.value.updated },
    { key: 'identical', label: '完全相同', value: previewResult.value.identical },
    { key: 'duplicate', label: '重复', value: previewResult.value.duplicate },
    { key: 'invalid', label: '错误', value: previewResult.value.invalid },
    { key: 'conflicts', label: '冲突', value: previewResult.value.conflicts }
  ]
})

function statusLabel(status) {
  return status === 'ARCHIVED' ? '已归档' : '有效'
}

function detailText(value) {
  if (typeof value === 'string') return value
  if (!value || typeof value !== 'object') return String(value)
  return value.message || value.reason || value.detail || JSON.stringify(value)
}

function humanError(err, fallback) {
  if (!err) return fallback
  if (/Failed to fetch|NetworkError|fetch/i.test(err.message || '')) return '暂时无法连接 YuanHub，请检查网络后重试；仍失败时请反馈。'
  return err.message || fallback
}

async function leaveIfForbidden(err) {
  if (err?.status !== 403) return false
  leavingForPermission = true
  await router.replace({ path: '/forbidden', query: { from: '/level/admin' } })
  return true
}

function showNotice(message, failed = false) {
  clearTimeout(noticeTimer)
  notice.value = message
  noticeIsError.value = failed
  noticeTimer = setTimeout(() => { notice.value = '' }, 3500)
}

async function readCatalog() {
  const data = await listAdminLevelCatalog()
  rows.value = data.levels.sort((a, b) => a.sortOrder - b.sortOrder || a.id.localeCompare(b.id))
  catalogVersion.value = data.catalogVersion || rows.value.map(row => row.updatedAt).filter(Boolean).sort().pop() || ''
}

async function load(preferredId = '') {
  loading.value = true
  error.value = ''
  try {
    await readCatalog()
    if (dirty.value || isNew.value || conflict.value) return
    const id = preferredId || form.value?.id || route.query.id
    const match = rows.value.find(row => row.id === id)
    selectRow(match || filteredRows.value[0])
  } catch (err) {
    if (await leaveIfForbidden(err)) return
    error.value = humanError(err, '公共关卡库加载失败')
    if (mobileDetail.value) showNotice(error.value, true)
  } finally {
    loading.value = false
  }
}

function selectRow(row, creating = false) {
  initialForm = (row || creating) ? makeForm(row) : null
  form.value = initialForm ? makeForm(initialForm) : null
  editorError.value = ''
  conflict.value = null
  if (editorBody.value) editorBody.value.scrollTop = 0
}

watch(() => [filters.game, filters.catOne, filters.status, filters.q], () => {
  if (dirty.value || isNew.value || conflict.value || busy.value) return
  if (!filteredRows.value.some(row => row.id === form.value?.id)) selectRow(filteredRows.value[0])
})

async function mayDiscard() {
  if (confirming) return false
  if (!dirty.value) return true
  confirming = true
  try {
    return await dialog.confirm({ title: '放弃关卡修改？', message: '当前关卡有未保存的修改。继续会丢弃这些修改。', confirmText: '放弃修改' })
  } finally {
    confirming = false
  }
}

function canLeave() { return leavingForPermission || (!busy.value && mayDiscard()) }

async function openNew() {
  if (busy.value || !(await mayDiscard())) return
  previousRowId = form.value?.id || previousRowId
  selectRow(null, true)
  await showDetail()
}

async function openEdit(row) {
  if (busy.value) return
  if (form.value?.id === row.id) {
    if (!isPhone.value) return
  } else {
    if (!(await mayDiscard())) return
    selectRow(row)
  }
  await showDetail(row.id)
}

async function showDetail(id = '') {
  if (!isPhone.value) return
  listScrollY = window.scrollY
  listScrollTop = listBody.value?.scrollTop || 0
  returnRowId = id
  mobileDetail.value = true
  await nextTick()
  window.scrollTo({ top: 0, behavior: 'instant' })
  backTrigger.value?.focus({ preventScroll: true })
}

async function restoreListScroll(id) {
  mobileDetail.value = false
  await nextTick()
  if (listBody.value) listBody.value.scrollTop = listScrollTop
  window.scrollTo({ top: listScrollY, behavior: 'instant' })
  const row = id && listBody.value?.querySelector(`[data-level-id="${CSS.escape(id)}"]`)
  if (row && id !== returnRowId) row.scrollIntoView({ block: 'nearest', behavior: 'instant' })
  const focusTarget = row || newTrigger.value
  focusTarget?.focus({ preventScroll: true })
}

async function returnToList() {
  if (busy.value || !(await mayDiscard())) return
  const id = form.value?.id
  if (isNew.value) selectRow(rows.value.find(row => row.id === previousRowId) || filteredRows.value[0])
  else if (dirty.value || conflict.value) selectRow(rows.value.find(row => row.id === id) || filteredRows.value[0])
  await restoreListScroll(id)
}
async function discardChanges() {
  if (busy.value) return
  if (mobileDetail.value && isNew.value) {
    selectRow(rows.value.find(row => row.id === previousRowId) || filteredRows.value[0])
    await restoreListScroll('')
  } else {
    const id = isNew.value ? previousRowId : form.value?.id
    selectRow(rows.value.find(row => row.id === id) || filteredRows.value[0])
  }
}

function isRevisionConflict(err) {
  // The API also uses 409 for duplicate Stage/Level IDs, which have no revision to reload.
  return isLevelRevisionConflict(err) && (!err.code || err.code === 'level_revision_conflict')
}

async function findConflictVersion() {
  try {
    await readCatalog()
    conflict.value.latest = rows.value.find(row => row.id === form.value.id) || null
  } catch (err) {
    if (await leaveIfForbidden(err)) return
    editorError.value = humanError(err, '读取服务器版本失败，请重试。')
  }
}

async function showConflict() {
  conflict.value = { latest: null }
  await findConflictVersion()
}

async function reloadAfterConflict() {
  if (!conflict.value || busy.value) return
  reloading.value = true
  editorError.value = ''
  try {
    await findConflictVersion()
    const latest = conflict.value.latest
    if (!latest) {
      editorError.value ||= '服务器未返回这条关卡，暂时无法恢复保存。'
      return
    }
    // Rebase only changed fields so a full replacement does not undo unrelated server edits.
    const merge = (base, draft, server) => Object.fromEntries(Object.entries(server).map(([key, value]) => [
      key, draft[key] === base[key] ? value : draft[key]
    ]))
    const server = makeForm(latest)
    const draft = form.value
    const merged = merge(initialForm, draft, server)
    merged.calendarSchedules = server.calendarSchedules.map((schedule, index) => merge(
      initialForm.calendarSchedules[index], draft.calendarSchedules[index], schedule
    ))
    initialForm = server
    form.value = merged
    conflict.value = null
    showNotice('已读取最新版本，本地改动仍在表单中。')
  } finally {
    reloading.value = false
  }
}

async function save() {
  if (!form.value || busy.value || conflict.value || (!isNew.value && !dirty.value)) return
  saving.value = true
  editorError.value = ''
  try {
    const { name, catOne, catTwo, catThree, stageId, levelId, sortOrder } = form.value
    const required = [[name, '名称', 256], [catOne, '一级分类', 128], [stageId, 'Stage ID', 512], [levelId, 'Level ID', 512]]
    const missing = required.filter(([value]) => !value.trim()).map(([, label]) => label)
    if (missing.length) throw new Error(`请填写${missing.join('、')}。`)
    for (const [value, label, max] of [...required, [catTwo, '二级分类', 128], [catThree, '三级分类', 128]]) {
      if (value.trim().length > max) throw new Error(`${label}最多 ${max} 字。`)
    }
    const sort = Number(sortOrder)
    if (!Number.isInteger(sort) || Math.abs(sort) > 1000000) {
      throw new Error('排序值须为 -1000000 到 1000000 之间的整数。')
    }
    const schedules = showCalendarSchedules.value
      ? visibleSchedules.value.filter(schedule => schedule.startDate || schedule.endDate)
      : []
    const calendarSchedules = schedules.map(schedule => {
      const { game, startDate, endDate } = schedule
      const startTime = schedule.startTime ?? '05:00'
      const endTime = schedule.endTime ?? defaultScheduleEnd.value
      if (!isCalendarDate(startDate) || !isCalendarDate(endDate) || !startTime || !endTime) {
        throw new Error(`${game}请填写完整的开始和结束日期、时间。`)
      }
      if (`${startDate}T${startTime}` > `${endDate}T${endTime}`) {
        throw new Error(`${game}的结束时间不能早于开始时间。`)
      }
      return { game, startDate, startTime, endDate, endTime, subtype: form.value.catOne === '活动' ? form.value.calendarSubtype : undefined }
    })
    const payload = { ...form.value, calendarSchedules, endTime: calendarSchedules.length ? null : form.value.endTime }
    // 共用分类已展开进每个日程，不再作为独立字段提交。
    delete payload.calendarSubtype
    const saved = isNew.value ? await createAdminLevel(payload) : await updateAdminLevel(payload.id, payload)
    const listOffset = listBody.value?.scrollTop || 0
    selectRow(saved)
    await load(saved.id)
    if (!error.value && !filteredRows.value.some(row => row.id === saved.id)) clearFilters()
    await nextTick()
    if (listBody.value) listBody.value.scrollTop = listOffset
    if (!isPhone.value) listBody.value?.querySelector(`[data-level-id="${CSS.escape(saved.id)}"]`)?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
    showNotice(error.value ? '关卡已保存，目录读取失败，请刷新列表。' : '关卡已保存。', !!error.value)
  } catch (err) {
    if (!isNew.value && isRevisionConflict(err)) await showConflict()
    else if (await leaveIfForbidden(err)) return
    else editorError.value = err?.code === 'level_conflict' ? 'Stage ID 或 Level ID 已被使用。' : humanError(err, '保存失败')
    await nextTick()
    editorErrorSummary.value?.focus()
  } finally {
    saving.value = false
  }
}

async function changeArchiveState() {
  if (busy.value || confirming || conflict.value || !form.value?.id) return
  const { id, status, revision, name } = initialForm
  const restoring = status === 'ARCHIVED'
  archiving.value = true
  editorError.value = ''
  try {
    const confirmed = await dialog.confirm({
      title: restoring ? '恢复关卡？' : '归档关卡？',
      message: restoring ? `「${name}」将重新出现在有效目录中。` : `「${name}」归档后将从玩家目录隐藏，已有引用不会失效。`,
      confirmText: restoring ? '恢复关卡' : '归档关卡'
    })
    if (!confirmed) return
    const updated = restoring ? await restoreAdminLevel(id, revision) : await archiveAdminLevel(id, revision)
    // Archive only changes the status and revision; leave any form edits untouched.
    initialForm = makeForm(updated)
    form.value.status = updated.status
    form.value.revision = updated.revision
    await load(id)
    showNotice(restoring ? '关卡已恢复。' : '关卡已归档。')
  } catch (err) {
    if (isRevisionConflict(err)) await showConflict()
    else if (await leaveIfForbidden(err)) return
    else editorError.value = humanError(err, restoring ? '恢复失败' : '归档失败')
    await nextTick()
    editorErrorSummary.value?.focus()
  } finally {
    archiving.value = false
  }
}

async function toggleMenu() {
  if (showMenu.value) return closeMenu()
  showMenu.value = true
  await nextTick()
  menuAnchor.value?.querySelector('.adm-pop button:not(:disabled)')?.focus()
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
function openDialog(name) {
  closeMenu(true)
  activeDialog.value = name
}
function closeDialog() {
  if (!importLoading.value) activeDialog.value = ''
}

function parseImport() {
  let parsed
  try {
    parsed = JSON.parse(importText.value)
  } catch (_err) {
    throw new Error('导入内容不是有效 JSON')
  }
  return toLevelImportDocument(parsed)
}

async function previewImport() {
  if (importLoading.value) return
  importLoading.value = true
  importError.value = ''
  previewResult.value = null
  try {
    importDocument.value = parseImport()
    previewResult.value = normalizeLevelImportPreview(await previewAdminLevelImport(importDocument.value))
  } catch (err) {
    if (await leaveIfForbidden(err)) return
    importError.value = humanError(err, '导入预览失败')
  } finally {
    importLoading.value = false
  }
}

async function commitImport() {
  if (!canCommitImport.value) return
  importLoading.value = true
  importError.value = ''
  try {
    await commitAdminLevelImport(importDocument.value)
    previewResult.value = null
    importDocument.value = null
    activeDialog.value = ''
    await load()
    showNotice('导入已确认。')
  } catch (err) {
    if (await leaveIfForbidden(err)) return
    importError.value = humanError(err, '导入确认失败')
  } finally {
    importLoading.value = false
  }
}

async function downloadExport() {
  closeMenu(true)
  exporting.value = true
  try {
    const exported = await exportAdminLevelCatalog()
    const document = toLevelImportDocument(exported)
    const blob = new Blob([JSON.stringify(document, null, 2) + '\n'], { type: 'application/json;charset=utf-8' })
    downloadBlob(blob, 'level-catalog.json')
    showNotice('已导出当前关卡目录。')
  } catch (err) {
    if (await leaveIfForbidden(err)) return
    showNotice(humanError(err, '导出失败'), true)
  } finally {
    exporting.value = false
  }
}

onMounted(() => {
  document.addEventListener('pointerdown', onOutsidePointer)
  load()
})
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onOutsidePointer)
  clearTimeout(noticeTimer)
})
</script>

<style scoped>
.adm-level-selects { display: grid; grid-template-columns: 112px 112px 156px; gap: 8px; }
.adm-level-selects .adm-select { width: 100%; min-width: 0; }
@media (min-width: 1200px) {
  .adm-level-toolbar { flex-wrap: nowrap; }
}
@media (max-width: 767px) {
  .adm-level-selects { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .adm-level-selects .adm-select:last-child { grid-column: 1 / -1; }
}
.adm-level-heading { min-width: 0; }
.adm-level-heading h2 { display: flex; align-items: center; gap: 8px; }
.adm-level-heading .adm-badge { flex: none; }
.adm-level-error { margin: 12px 16px 0; }
.adm-level-dialog > .adm-dialog-head { align-items: center; }
.adm-level-import-preview { display: flex; justify-content: flex-end; margin-block: 10px; }
.adm-level-stats {
  display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 8px; margin-top: 12px;
  padding: 10px 12px; border: 1px solid var(--line); border-radius: 8px; font-size: 13px; color: var(--ink-60);
}
.adm-level-stats > div { display: flex; flex-direction: column-reverse; }
.adm-level-stats dd { font: 700 20px var(--font-d); color: var(--ink); }
.adm-level-import-details { margin-top: 8px; padding-inline-start: 18px; color: var(--ink-60); font-size: 13px; overflow-wrap: anywhere; }
.adm-level-tree, .adm-level-tree ul { list-style: none; }
.adm-level-tree ul { padding-inline-start: 16px; border-inline-start: 1px solid var(--line); }
.adm-level-tree li { padding: 4px; font-size: 13px; overflow-wrap: anywhere; }
.adm-level-tree-help, .adm-level-tree small { color: var(--ink-60); font-size: 13px; }
.adm-level-tree-help { margin-bottom: 10px; }
</style>
<style scoped src="./levelAdminMobile.css"></style>
