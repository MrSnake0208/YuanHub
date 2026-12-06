<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-catalog adm-main" :class="{ 'adm-main-workspace': workspace === 'directory', 'adm-show-detail': mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="活动日历管理">
          <template v-if="permitted && workspace === 'directory'" #context>活动 <b>{{ loading || listError ? '—' : entries.length }}</b> 条</template>
          <template v-if="permitted && workspace === 'directory'" #actions>
            <button class="adm-icon touch-target" type="button" aria-label="筛选并刷新活动" title="筛选并刷新活动" :disabled="loading || busy" @click="applyFilters">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <div ref="menuAnchor" class="adm-pop-anchor" @focusout="onMenuFocusOut" @keydown.esc.stop.prevent="closeMenu(true)">
              <button ref="menuTrigger" class="adm-icon touch-target" type="button" aria-label="活动目录更多操作" title="活动目录更多操作" :aria-expanded="showMenu" aria-controls="adm-calendar-menu" :disabled="loading || busy" @click="toggleMenu">
                <Ellipsis :size="16" aria-hidden="true" />
              </button>
              <div v-show="showMenu" id="adm-calendar-menu" class="adm-pop">
                <button type="button" @click="openImport('activity')"><FileUp :size="16" aria-hidden="true" />批量导入</button>
                <button type="button" @click="openImport('classification')"><ListTree :size="16" aria-hidden="true" />导入更新分类</button>
                <button type="button" :disabled="exporting" @click="exportAll"><FileDown :size="16" aria-hidden="true" />{{ exporting ? '导出中…' : '导出全部' }}</button>
              </div>
            </div>
            <button ref="newButton" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新建活动" :disabled="loading || busy" @click="open()">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新建活动</span>
            </button>
          </template>
        </AdminPageHeader>

        <p v-if="!permitted" class="adm-alert" role="alert">需要活动日历维护权限。</p>
        <template v-else>
          <form class="adm-toolbar adm-calendar-toolbar" @submit.prevent="applyFilters">
            <nav class="adm-seg" aria-label="活动管理工作区">
              <button type="button" :aria-pressed="workspace === 'directory'" @click="switchWorkspace('directory')">活动目录</button>
              <button type="button" :aria-pressed="workspace === 'suggestions'" :disabled="busy" @click="switchWorkspace('suggestions')">用户建议</button>
            </nav>
            <template v-if="workspace === 'directory'">
              <label class="adm-search"><Search :size="16" aria-hidden="true" /><input v-model.trim="filters.search" type="search" maxlength="120" aria-label="搜索标题" placeholder="搜索活动标题"></label>
              <div class="adm-calendar-selects">
                <select v-model="filters.game" class="adm-select" aria-label="按游戏筛选"><option value="">全部游戏</option><option v-for="game in CALENDAR_GAMES" :key="game">{{ game }}</option></select>
                <select v-model="displayGroup" class="adm-select" aria-label="按类型筛选"><option value="">全部类型</option><option v-for="(label, key) in CALENDAR_DISPLAY_GROUPS" :key="key" :value="key">{{ label }}</option></select>
                <select v-model="filters.enabled" class="adm-select" aria-label="按启用状态筛选"><option value="">全部状态</option><option value="true">已启用</option><option value="false">已停用</option></select>
              </div>
              <details ref="advancedFilters" class="adm-calendar-filters adm-pop-anchor" @keydown.esc.stop.prevent="advancedFilters.open = false; advancedFilters.querySelector('summary').focus()">
                <summary class="adm-btn"><SlidersHorizontal :size="15" aria-hidden="true" />日期与排序</summary>
                <div class="adm-calendar-filter-pop">
                  <label class="adm-field"><span>日期范围起点</span><input v-model="filters.from" type="date"></label>
                  <label class="adm-field"><span>日期范围终点</span><input v-model="filters.to" type="date" :min="filters.from || undefined"></label>
                  <label class="adm-field"><span>排序</span><select v-model="sortOrder"><option value="desc">开始日期：由新到旧</option><option value="asc">开始日期：由旧到新</option></select></label>
                  <div class="adm-calendar-filter-actions">
                    <button class="adm-btn adm-btn-sm" type="button" :disabled="loading || busy || !hasFilters" @click="clearFilters">清空筛选</button>
                    <button class="adm-btn adm-btn-sm adm-btn-primary" type="submit" :disabled="loading || busy">应用筛选</button>
                  </div>
                </div>
              </details>
              <button class="adm-btn" type="submit" :disabled="loading || busy">筛选</button>
              <span class="adm-count" aria-live="polite">显示 <b>{{ loading || listError ? '—' : sortedEntries.length }}</b> / 共 {{ loading || listError ? '—' : entries.length }}</span>
            </template>
          </form>

          <div v-if="workspace === 'suggestions'" class="calendar-page adm-calendar-review">
            <CalendarSuggestionsReview ref="suggestionsReview" />
          </div>
          <div v-else class="adm-split">
            <section class="adm-pane adm-pane-list" aria-label="活动目录列表">
              <div ref="listRegion" class="adm-pane-body" tabindex="-1">
                <p v-if="loading && !sortedEntries.length" class="adm-sr-only" role="status">正在读取活动目录…</p>
                <ul v-if="loading && !sortedEntries.length" class="adm-catalog-list" aria-hidden="true">
                  <li v-for="n in 10" :key="n" class="adm-catalog-row adm-catalog-skeleton"><i v-for="line in 3" :key="line" class="skeleton-fill skeleton-line" /></li>
                </ul>
                <div v-else-if="listError" ref="listErrorSummary" class="adm-alert adm-calendar-error" role="alert" tabindex="-1">
                  <TriangleAlert :size="16" aria-hidden="true" /><span>{{ listError }}</span>
                </div>
                <div v-if="!loading && !sortedEntries.length && !listError" class="adm-empty">
                  <SearchX :size="28" aria-hidden="true" /><strong>{{ hasFilters ? '没有符合条件的活动' : '目录中暂无活动' }}</strong>
                  <button v-if="hasFilters" class="adm-btn adm-btn-sm" type="button" @click="clearFilters">清空筛选</button>
                </div>
                <ul v-if="sortedEntries.length" class="adm-catalog-list">
                  <li v-for="entry in sortedEntries" :key="entry.item.id">
                    <button type="button" class="adm-catalog-row" :data-calendar-id="entry.item.id" :aria-pressed="selectedId === entry.item.id" :disabled="loading || busy" @click="open(entry)">
                      <span class="adm-catalog-title">
                        <strong class="adm-trunc" :title="entry.item.title">{{ entry.item.title }}</strong>
                        <span v-if="!entry.enabled" class="adm-badge">已停用</span>
                        <span v-else-if="entry.read_only" class="adm-badge adm-badge-line" :title="readOnlySource(entry)">只读</span>
                        <span v-if="selectedId === entry.item.id && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                      </span>
                      <span class="adm-catalog-meta adm-catalog-path">
                        <span class="adm-catalog-game">{{ entry.item.game }}</span><span class="adm-trunc" :title="pathOf(entry.item)">{{ pathOf(entry.item) }}</span>
                        <time class="adm-trunc adm-calendar-row-date" :datetime="entry.item.start_date" :title="calendarRangeLabel(entry.item) + ' · ' + entry.item.time_zone">{{ entry.item.start_date }}</time>
                      </span>
                      <span class="adm-mono adm-trunc adm-catalog-id" :title="entry.item.id">{{ entry.item.id }}</span>
                    </button>
                  </li>
                </ul>
              </div>
            </section>

            <section ref="editor" class="adm-pane adm-pane-detail" aria-label="活动详情" tabindex="-1">
              <div v-if="loading && !editing" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
                <i class="skeleton-fill skeleton-title" /><i v-for="n in 6" :key="n" class="skeleton-fill skeleton-control" />
              </div>
              <div v-else-if="!editing" class="adm-empty"><strong>{{ listError ? '暂无可显示的活动' : '没有符合条件的活动' }}</strong></div>
              <template v-else>
                <button class="adm-back" type="button" :disabled="busy" @click="requestClose"><ArrowLeft :size="18" aria-hidden="true" />返回列表</button>
                <div class="adm-pane-head">
                  <div class="adm-calendar-heading">
                    <h2>
                      <span>{{ isNew ? '新建活动' : form?.title || readOnlyEntry?.item.title || '未命名活动' }}</span>
                      <span v-if="!isNew" class="adm-badge" :class="{ 'adm-badge-info': editingEntry.enabled }">{{ editingEntry.enabled ? '已启用' : '已停用' }}</span>
                    </h2>
                    <p v-if="!isNew" class="adm-pane-sub">
                      {{ form?.game || readOnlyEntry.item.game }}<template v-if="pathOf(form || readOnlyEntry.item)"> · {{ pathOf(form || readOnlyEntry.item) }}</template><template v-if="readOnlyEntry"> · {{ readOnlySource(readOnlyEntry) }}</template>
                    </p>
                  </div>
                </div>
                <div ref="editorBody" class="adm-pane-body">
                  <div v-if="error" ref="errorSummary" class="adm-alert adm-calendar-error" role="alert" tabindex="-1">
                    <TriangleAlert :size="16" aria-hidden="true" />
                    <span>{{ conflict && form?.version != null ? '本地基于 r' + form.version + '。' : '' }}{{ error }}</span>
                    <ul v-if="Object.keys(fieldErrors).length" class="adm-calendar-error-fields">
                      <li v-for="(message, key) in fieldErrors" :key="key"><a v-if="key !== 'version'" :href="'#calendar-' + key" @click.prevent="focusField(key)">{{ fieldLabels[key] }}：{{ message }}</a><span v-else>{{ message }}</span></li>
                    </ul>
                    <button v-if="conflict" class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="readLatest">{{ reloading ? '读取中…' : '读取最新' }}</button>
                  </div>
                  <form v-if="form" id="adm-calendar-form" class="adm-form adm-calendar-form" :class="{ 'adm-form-busy': busy }" novalidate @submit.prevent="save">
                    <fieldset class="adm-fieldset" :disabled="busy">
                      <legend>活动与分类</legend>
                      <label class="adm-field">
                        <span>标题</span><input id="calendar-title" v-model="form.title" type="text" maxlength="120" :aria-invalid="!!fieldErrors.title" :aria-describedby="fieldErrors.title ? 'error-title' : undefined" required>
                        <small v-if="fieldErrors.title" id="error-title">{{ fieldErrors.title }}</small>
                      </label>
                      <div class="adm-grid-3 adm-calendar-classification">
                        <label class="adm-field"><span>游戏</span><select id="calendar-game" v-model="form.game" :aria-invalid="!!fieldErrors.game" :aria-describedby="fieldErrors.game ? 'error-game' : undefined"><option v-for="game in CALENDAR_GAMES" :key="game">{{ game }}</option></select><small v-if="fieldErrors.game" id="error-game">{{ fieldErrors.game }}</small></label>
                        <CalendarClassificationFields :form="form" :errors="fieldErrors" />
                      </div>
                    </fieldset>
                    <fieldset class="adm-fieldset" :disabled="busy">
                      <legend>日历时间</legend>
                      <div class="adm-grid-2">
                        <label v-for="field in dateFields" :key="field.key" class="adm-field">
                          <span>{{ field.label }}</span>
                          <input :id="'calendar-' + field.key" v-model="form[field.key]" type="date" :aria-invalid="!!fieldErrors[field.key]" :aria-describedby="fieldErrors[field.key] ? 'error-' + field.key : field.key === 'end_date' ? 'calendar-end-date-hint' : undefined" :required="field.key !== 'end_date'">
                          <small v-if="field.key === 'end_date'" id="calendar-end-date-hint" class="adm-calendar-hint">留空表示持续进行，后续可补填。</small>
                          <small v-if="fieldErrors[field.key]" :id="'error-' + field.key">{{ fieldErrors[field.key] }}</small>
                        </label>
                      </div>
                      <label class="adm-calendar-check"><input v-model="form.precise" type="checkbox">填写精确时间</label>
                      <p class="adm-calendar-hint">按 {{ form.time_zone }} 记录；不填时间则只记录日期。</p>
                      <div v-if="form.precise" class="adm-grid-2">
                        <label v-for="key in (form.end_date ? ['start_time', 'end_time'] : ['start_time'])" :key="key" class="adm-field"><span>{{ fieldLabels[key] }}</span><input :id="'calendar-' + key" v-model="form[key]" type="time" required :aria-invalid="!!fieldErrors[key]" :aria-describedby="fieldErrors[key] ? 'error-' + key : undefined"><small v-if="fieldErrors[key]" :id="'error-' + key">{{ fieldErrors[key] }}</small></label>
                      </div>
                    </fieldset>
                    <fieldset class="adm-fieldset" :disabled="busy">
                      <legend>说明与公开状态</legend>
                      <label class="adm-field"><span>简短说明</span><textarea id="calendar-description" v-model="form.description" rows="3" maxlength="1000" :aria-invalid="!!fieldErrors.description" :aria-describedby="fieldErrors.description ? 'error-description' : undefined"></textarea><small v-if="fieldErrors.description" id="error-description">{{ fieldErrors.description }}</small></label>
                      <label class="adm-field"><span>来源链接</span><input id="calendar-source_url" v-model.trim="form.source_url" type="url" maxlength="2048" placeholder="https://…" :aria-invalid="!!fieldErrors.source_url" :aria-describedby="fieldErrors.source_url ? 'error-source_url' : undefined"><small v-if="fieldErrors.source_url" id="error-source_url">{{ fieldErrors.source_url }}</small></label>
                      <label class="adm-field"><span>来源备注（仅管理端）</span><textarea id="calendar-source_note" v-model="form.source_note" rows="2" maxlength="1000" :aria-invalid="!!fieldErrors.source_note" :aria-describedby="fieldErrors.source_note ? 'error-source_note' : undefined"></textarea><small v-if="fieldErrors.source_note" id="error-source_note">{{ fieldErrors.source_note }}</small></label>
                      <label class="adm-calendar-check"><input v-model="form.enabled" type="checkbox">启用活动（取消后不在公共日历展示）</label>
                    </fieldset>
                    <div v-if="editingEntry" class="adm-calendar-meta">
                      <p>手工整理 · 最近修改：{{ modifiedLabel(editingEntry.updated_at) }}</p>
                      <p class="adm-mono">{{ form.id }}</p>
                    </div>
                  </form>
                  <div v-else class="adm-form">
                    <section class="adm-calendar-read-only" aria-label="活动时间与来源">
                      <p>{{ calendarRangeLabel(readOnlyEntry.item) }} · {{ readOnlyEntry.item.time_zone }}</p>
                      <p v-if="readOnlyEntry.item.description" class="adm-calendar-description">{{ readOnlyEntry.item.description }}</p>
                      <p class="adm-calendar-hint">最近修改：{{ modifiedLabel(readOnlyEntry.updated_at) }}</p>
                      <p v-if="readOnlyEntry.source_note" class="adm-calendar-hint">来源备注：{{ readOnlyEntry.source_note }}</p>
                      <p class="adm-mono">{{ readOnlyEntry.item.id }}</p>
                      <template v-if="readOnlyEntry.item.source_type === 'LEVEL'">
                        <p class="adm-calendar-hint">关卡派生项只读，请在关卡管理修改。</p>
                        <RouterLink v-if="canManageLevels" class="adm-btn" to="/level/admin">去关卡管理 <ExternalLink :size="16" aria-hidden="true" /></RouterLink>
                      </template>
                      <RouterLink v-else-if="canManageRecruitment" class="adm-btn" to="/recruitment/admin">去招募卡池管理 <ExternalLink :size="16" aria-hidden="true" /></RouterLink>
                      <p v-else class="adm-calendar-hint">请由有招募卡池管理权限的成员维护。</p>
                    </section>
                  </div>
                </div>
                <footer v-if="form" class="adm-pane-foot adm-save-wrap-mobile">
                  <span class="adm-save-state" :class="{ 'adm-save-state-dirty': !saving && (dirty || conflict) }" role="status">
                    {{ saving ? '正在保存…' : dirty || conflict ? '有未保存修改' : isNew ? '尚未创建' : form.version > 0 ? 'r' + form.version + ' · 已保存' : '已保存' }}
                  </span>
                  <button v-if="dirty || isNew || conflict" class="adm-btn touch-target" type="button" :disabled="busy" @click="discardChanges">放弃修改</button>
                  <button class="adm-btn adm-btn-primary touch-target" type="submit" form="adm-calendar-form" :disabled="busy || conflict || (!dirty && !isNew)" :aria-label="saving ? '正在保存' : undefined">
                    <LoaderCircle v-if="saving" :size="16" class="adm-spin adm-btn-spinner" aria-hidden="true" /><span :class="{ 'adm-btn-saving-label': saving }">{{ isNew ? '创建活动' : '保存活动' }}</span>
                  </button>
                </footer>
              </template>
            </section>
          </div>
          <p v-if="notice" class="adm-notice" role="status">{{ notice }}</p>
        </template>
      </div>
      <CalendarClassificationImportDialog v-if="permitted && classificationImporting" :key="identity" @close="classificationImporting = false" @updated="load()" />
      <CalendarImportDialog v-if="permitted && importing" :key="identity" @close="importing = false" @imported="load()" />
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { ArrowLeft, Ellipsis, ExternalLink, FileDown, FileUp, ListTree, LoaderCircle, Plus, RefreshCw, Search, SearchX, SlidersHorizontal, TriangleAlert } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import CalendarSuggestionsReview from '@/components/calendar/CalendarSuggestionsReview.vue'
import CalendarClassificationFields from '@/components/calendar/CalendarClassificationFields.vue'
import { CALENDAR_DISPLAY_GROUPS, calendarDisplay } from '@/data/activityCalendarTypes.js'
import CalendarClassificationImportDialog from '@/components/calendar/CalendarClassificationImportDialog.vue'
import { downloadClassification } from '@/data/activityCalendarClassificationExchange.js'
import CalendarImportDialog from '@/components/calendar/CalendarImportDialog.vue'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'
import { dialog } from '@/utils/dialog.js'
import { createActivityCalendar, listAdminActivityCalendar, updateActivityCalendar, exportActivityCalendar } from '@/api/activityCalendar.js'
import { CALENDAR_GAMES, calendarForm, calendarPayload, calendarRangeLabel, isCalendarDate, normalizeCalendarItem, validateCalendarForm } from '@/data/activityCalendar.js'

const enabled = isFeatureEnabled(FEATURE_KEYS.ACTIVITY_CALENDAR)
const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
const permitted = computed(() => enabled && !!identity.value && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ACTIVITY_CALENDAR_WRITE))
const canManageRecruitment = computed(() => hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.RECRUITMENT_CATALOG_WRITE))
const canManageLevels = computed(() => hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.LEVEL_CATALOG_WRITE))
const filters = reactive({ game: '', category: '', enabled: '', from: '', to: '', search: '' })
const workspace = ref('directory'), suggestionsReview = ref(null)
const importing = ref(false), classificationImporting = ref(false), exporting = ref(false), displayGroup = ref('')
const entries = ref([]), form = ref(null), baseline = ref(''), originalEnabled = ref(true)
const editingEntry = ref(null), readOnlyEntry = computed(() => editingEntry.value?.read_only ? editingEntry.value : null)
const isNew = computed(() => !!form.value && !form.value.id)
const selectedId = computed(() => form.value?.id || readOnlyEntry.value?.item.id)
const editing = computed(() => !!(form.value || readOnlyEntry.value))
const { isPhone } = useViewportTier()
const mobileDetail = ref(false)
let listScrollY = 0, listScrollTop = 0, previousId, noticeTimer
const sortOrder = ref('desc')
const sortedEntries = computed(() => entries.value.filter(entry => !displayGroup.value || calendarDisplay(entry.item).group === displayGroup.value).sort((a, b) => {
  const order = a.item.start_date.localeCompare(b.item.start_date) || (a.item.start_time || '').localeCompare(b.item.start_time || '')
  return order * (sortOrder.value === 'asc' ? 1 : -1) || a.item.id.localeCompare(b.item.id)
}))
const loading = ref(false), saving = ref(false), reloading = ref(false), error = ref(''), notice = ref(''), fieldErrors = ref({}), conflict = ref(false)
const busy = computed(() => saving.value || reloading.value)
const hasFilters = computed(() => Object.values(filters).some(Boolean) || displayGroup.value || sortOrder.value !== 'desc')
const menuAnchor = ref(null), menuTrigger = ref(null), showMenu = ref(false), advancedFilters = ref(null)
const listError = ref(''), listErrorSummary = ref(null)
const errorSummary = ref(null), editor = ref(null), editorBody = ref(null), listRegion = ref(null), newButton = ref(null)
const dirty = computed(() => !!form.value && JSON.stringify(form.value) !== baseline.value)
const confirmDiscard = useUnsavedChanges(dirty, '活动修改')
const pathOf = item => calendarDisplay(item).path?.split(' · ').filter(part => part && part !== '无').join(' · ')
const fieldLabels = { game: '游戏', category: '展示分组', subtype: '细分类别', subtype_detail: '关联细目', title: '标题', start_date: '开始日期', end_date: '结束日期', start_time: '开始时间', end_time: '结束时间', description: '简短说明', source_url: '来源链接', source_note: '来源备注' }
const dateFields = [{ key: 'start_date', label: '开始日期' }, { key: 'end_date', label: '结束日期' }]
let generation = 0, readGeneration = 0, alive = true
const capture = () => ({ generation, identity: identity.value })
const current = token => alive && permitted.value && token.generation === generation && token.identity === identity.value
function modifiedLabel(value) {
  if (!value) return '暂无记录'
  const date = new Date(value)
  return Number.isFinite(date.getTime()) ? new Intl.DateTimeFormat('zh-CN', { timeZone: 'Asia/Shanghai', dateStyle: 'short', timeStyle: 'short' }).format(date) + '（服务器时间）' : '暂无记录'
}
async function showError(message) { error.value = message; await nextTick(); errorSummary.value?.focus() }
function focusField(key) { document.getElementById('calendar-' + key)?.focus() }
function selectEntry(entry, create = false) {
  editingEntry.value = entry || null
  form.value = null; baseline.value = ''
  fieldErrors.value = {}; error.value = ''; conflict.value = false
  if (!entry?.read_only && (entry || create)) setForm(entry)
  if (editorBody.value) editorBody.value.scrollTop = 0
}
function syncSelection() {
  if (dirty.value || isNew.value || conflict.value) return
  selectEntry(sortedEntries.value.find(entry => entry.item.id === selectedId.value) || sortedEntries.value[0])
  if (!editing.value) mobileDetail.value = false
}
async function restoreListScroll(id) {
  mobileDetail.value = false
  await nextTick()
  if (workspace.value !== 'directory') return
  if (listRegion.value) listRegion.value.scrollTop = listScrollTop
  if (isPhone.value) window.scrollTo({ top: listScrollY, behavior: 'instant' })
  const row = id && listRegion.value?.querySelector(`[data-calendar-id="${CSS.escape(id)}"]`)
  const target = row || newButton.value || listRegion.value
  target?.focus({ preventScroll: true })
}
function restoreDraft() {
  if (isNew.value) selectEntry(sortedEntries.value.find(entry => entry.item.id === previousId) || sortedEntries.value[0])
  else if (conflict.value) {
    selectEntry(null)
    mobileDetail.value = false
    void load()
  } else if (dirty.value || error.value) selectEntry(editingEntry.value)
}
async function requestClose() {
  if (busy.value) return
  const token = capture(), id = selectedId.value
  if (!await confirmDiscard() || !current(token) || busy.value) return
  restoreDraft()
  await restoreListScroll(id)
}
async function discardChanges() {
  if (busy.value) return
  const closeDetail = isNew.value || conflict.value
  restoreDraft()
  if (isPhone.value && closeDetail) await restoreListScroll()
}
async function switchWorkspace(value) {
  if (value === workspace.value || busy.value) return
  const token = capture()
  if (workspace.value === 'directory' && !await confirmDiscard()) return
  if (workspace.value === 'suggestions' && !await suggestionsReview.value?.requestClose()) return
  if (!current(token) || busy.value) return
  selectEntry(null)
  mobileDetail.value = false
  readGeneration++; loading.value = false
  workspace.value = value
  if (value === 'directory') await load()
}
function setForm(entry) {
  form.value = calendarForm(entry)
  if (!entry && filters.game) form.value.game = filters.game
  baseline.value = JSON.stringify(form.value)
  originalEnabled.value = entry?.enabled !== false
}
async function open(entry = null) {
  if (!permitted.value || busy.value || loading.value) return
  const token = capture()
  if (!entry || selectedId.value !== entry.item.id) {
    if (!await confirmDiscard() || !current(token) || busy.value || loading.value || workspace.value !== 'directory') return
    if (entry && !entries.value.includes(entry)) return
    if (!entry && !isNew.value) previousId = selectedId.value
    selectEntry(entry, !entry)
  }
  if (isPhone.value && !mobileDetail.value) {
    listScrollY = window.scrollY
    listScrollTop = listRegion.value?.scrollTop || 0
    mobileDetail.value = true
  }
  await nextTick()
  if (!current(token) || workspace.value !== 'directory') return
  if (isPhone.value) window.scrollTo({ top: 0, behavior: 'instant' })
  editor.value?.focus({ preventScroll: true })
}
async function applyFilters() {
  if (advancedFilters.value?.open) {
    const panel = advancedFilters.value
    if (panel.contains(document.activeElement)) panel.querySelector('summary')?.focus()
    panel.open = false
  }
  await load()
}
async function clearFilters() {
  Object.keys(filters).forEach(key => { filters[key] = '' })
  sortOrder.value = 'desc'; displayGroup.value = ''
  await applyFilters()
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
  if (advancedFilters.value?.open && !advancedFilters.value.contains(event.target)) advancedFilters.value.open = false
}
function openImport(kind) {
  closeMenu(true)
  if (kind === 'classification') classificationImporting.value = true
  else importing.value = true
}
async function exportAll() {
  if (!permitted.value || exporting.value) return
  closeMenu(true)
  const token = capture()
  exporting.value = true; listError.value = ''
  try {
    const result = await exportActivityCalendar()
    if (current(token)) downloadClassification(result)
  } catch (err) { if (current(token)) await showListError(err.message || '导出失败，请重试。', token) }
  finally { if (current(token)) exporting.value = false }
}
async function showListError(message, token, focus = true) {
  listError.value = message
  await nextTick()
  if (focus && current(token) && workspace.value === 'directory' && !mobileDetail.value) listErrorSummary.value?.focus()
}
function normalizeEntry(entry) {
  const item = normalizeCalendarItem(entry?.item)
  return item ? { ...entry, item, read_only: entry.read_only === true || item.source_type !== 'MANUAL' } : null
}
function readOnlySource(entry) {
  return entry.item.source_type === 'LEVEL' ? '来自关卡 · 只读' : '来自招募卡池 · 只读'
}
async function load(afterSave = false) {
  if (!permitted.value || (saving.value && !afterSave) || workspace.value !== 'directory') return
  const token = capture(), read = ++readGeneration
  listError.value = ''
  if ((filters.from && !isCalendarDate(filters.from)) || (filters.to && !isCalendarDate(filters.to)) || (filters.from && filters.to && filters.to < filters.from)) {
    loading.value = false
    if (!afterSave) { entries.value = []; syncSelection() }
    await showListError('请填写有效日期范围，终点不能早于起点。', token, !afterSave)
    return
  }
  loading.value = true
  try {
    const result = await listAdminActivityCalendar({ ...filters })
    if (!current(token) || read !== readGeneration) return
    entries.value = (result?.items || []).map(normalizeEntry).filter(Boolean)
    if (!afterSave) syncSelection()
    return entries.value
  } catch (err) {
    if (current(token) && read === readGeneration) {
      if (!afterSave) { entries.value = []; syncSelection() }
      await showListError(err.message || '活动目录读取失败，请筛选 / 刷新后重试。', token, !afterSave)
    }
  } finally { if (current(token) && read === readGeneration) loading.value = false }
}
async function readLatest() {
  if (busy.value || !conflict.value || !form.value?.id) return
  const token = capture(), draft = form.value, original = JSON.parse(baseline.value)
  reloading.value = true
  try {
    // Read independently of the active filters; a server edit may have moved the activity out of them.
    const result = await listAdminActivityCalendar()
    if (!current(token) || draft !== form.value) return
    const latest = normalizeEntry(result?.items?.find(entry => entry.item.id === draft.id))
    if (!latest || latest.read_only) { await showError('无法读取该活动的最新可编辑版本，本地修改仍保留。'); return }
    const listIndex = entries.value.findIndex(entry => entry.item.id === draft.id)
    if (listIndex !== -1) entries.value[listIndex] = latest
    selectEntry(latest)
    // Keep interdependent classification and time fields together when rebasing.
    const fieldGroups = [
      ['category', 'subtype', 'subtype_detail'],
      ['start_date', 'end_date', 'precise', 'start_time', 'end_time', 'time_zone'],
      ['game'], ['title'], ['description'], ['source_url'], ['source_note'], ['enabled'],
    ]
    for (const keys of fieldGroups) {
      if (keys.some(key => draft[key] !== original[key])) {
        for (const key of keys) form.value[key] = draft[key]
      }
    }
    showNotice('已读取最新版本，本地修改仍在表单中。')
  } catch (err) {
    if (current(token)) await showError(err.message || '读取最新版本失败，请重试。')
  } finally {
    if (current(token)) reloading.value = false
  }
}
async function save() {
  if (!permitted.value || !form.value || busy.value || conflict.value || (!isNew.value && !dirty.value)) return
  fieldErrors.value = validateCalendarForm(form.value)
  if (Object.keys(fieldErrors.value).length) { await showError('请检查以下字段后再保存。'); return }
  const token = capture(), draft = form.value
  saving.value = true; error.value = ''; notice.value = ''
  try {
    if (originalEnabled.value && !draft.enabled) {
      const confirmed = await dialog.confirm({ title: '停用这个活动？', message: '停用后公共日历将不再展示，活动和历史记录仍会保留。', type: 'danger', confirmText: '确认停用', cancelText: '继续编辑' })
      if (!confirmed || !current(token) || draft !== form.value) return
    }
    const body = calendarPayload(draft)
    const result = draft.id ? await updateActivityCalendar(draft.id, body) : await createActivityCalendar(body)
    if (!current(token)) return
    const id = draft.id || result?.item?.id || result?.id
    baseline.value = JSON.stringify(draft)
    const refreshed = await load(true)
    if (!current(token)) return
    // 保存后活动可能被当前筛选排除，仍可用服务器返回的新版本继续编辑。
    const savedEntry = id && (refreshed?.find(entry => entry.item.id === id) || normalizeEntry(result))
    selectEntry(savedEntry || sortedEntries.value[0])
    showNotice('活动已保存。')
    if (isPhone.value) {
      saving.value = false
      await restoreListScroll(id)
    }
  } catch (err) {
    if (!current(token)) return
    if (err.status === 409) { conflict.value = true; await showError('服务器版本已变更，本地修改仍保留。读取最新后请核对修改再保存。') }
    else await showError(err.message || '活动保存失败，请检查后重试。')
  } finally { if (current(token)) saving.value = false }
}
watch([identity, permitted], () => {
  importing.value = false; classificationImporting.value = false; exporting.value = false
  generation++; readGeneration++
  selectEntry(null); closeMenu()
  mobileDetail.value = false; notice.value = ''
  entries.value = []; loading.value = false; saving.value = false; reloading.value = false; listError.value = ''; listScrollY = 0; listScrollTop = 0
  if (permitted.value) void load()
}, { immediate: true })
watch(displayGroup, syncSelection)
onMounted(() => document.addEventListener('pointerdown', onOutsidePointer))
onBeforeUnmount(() => {
  alive = false; generation++; readGeneration++
  document.removeEventListener('pointerdown', onOutsidePointer)
  clearTimeout(noticeTimer)
})
</script>

<style src="./calendar.css"></style>
<style src="./calendarDesktop.css"></style>
<style src="./calendarMobile.css"></style>
<style scoped>
.adm-calendar-selects { display: flex; flex-wrap: wrap; gap: 8px; }
.adm-calendar-selects .adm-select { width: 96px; }
.adm-calendar-filters summary::-webkit-details-marker { display: none; }
.adm-calendar-filter-pop {
  position: absolute; right: 0; top: calc(100% + 6px); z-index: var(--z-popover); width: 240px;
  display: grid; gap: 10px; padding: 12px; border: 1px solid var(--line); border-radius: 10px;
  background: var(--surface); box-shadow: 0 10px 28px color-mix(in srgb, var(--ink) 14%, transparent);
}
.adm-calendar-filter-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; }
.adm-calendar-row-date { flex: none; margin-left: auto; font: 12px var(--font-d); }
.adm-calendar-heading { min-width: 0; }
.adm-calendar-heading h2 { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.adm-calendar-error { margin: 12px 16px 0; }
.adm-calendar-error-fields { flex-basis: 100%; padding-inline-start: 20px; }
.adm-calendar-error-fields a { color: var(--theme-danger-text, var(--rouge)); }
.adm-calendar-classification :deep(label:not(.adm-field)) {
  display: flex; flex-direction: column; gap: 6px; min-width: 0; font-size: 13px; font-weight: 600; color: var(--ink-60);
}
.adm-calendar-classification :deep(label:not(.adm-field) select) {
  width: 100%; min-width: 0; min-height: var(--control-h); padding: 0 10px;
  border: 1px solid var(--line); border-radius: 8px; background: var(--cream); color: var(--ink); font: 400 14px var(--font-b);
}
.adm-calendar-classification :deep(p) { grid-column: 1 / -1; font-size: 13px; color: var(--ink-60); overflow-wrap: anywhere; }
.adm-calendar-form :deep(small:not(.adm-calendar-hint)) { color: var(--theme-danger-text, var(--rouge)); }
.adm-calendar-form :deep([aria-invalid="true"]) { border-color: var(--theme-danger-text, var(--rouge)); }
.adm-calendar-check { display: inline-flex; align-items: center; gap: 8px; min-height: var(--control-h-sm); font-size: 14px; }
.adm-calendar-check input { flex: none; accent-color: var(--tea); }
.adm-calendar-hint, .adm-calendar-meta { font-size: 13px; color: var(--ink-60); overflow-wrap: anywhere; }
.adm-calendar-meta { display: grid; gap: 4px; }
.adm-calendar-read-only { display: grid; justify-items: start; gap: 12px; overflow-wrap: anywhere; }
.adm-calendar-description { white-space: pre-line; }
.adm-calendar-review { padding-bottom: 24px; }
</style>
<style scoped src="./calendarAdminDesktop.css"></style>
<style scoped src="./calendarAdminMobile.css"></style>
