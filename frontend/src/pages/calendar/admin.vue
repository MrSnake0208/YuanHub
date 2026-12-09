<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-catalog adm-main" :class="{ 'adm-main-workspace': workspace === 'directory', 'adm-show-detail': mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="活动日历管理">
          <template v-if="permitted && workspace === 'directory'" #context>活动 <b>{{ loading || listError ? '—' : groups.length }}</b> 条</template>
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
              <span class="adm-count" aria-live="polite">显示 <b>{{ loading || listError ? '—' : sortedGroups.length }}</b> / 共 {{ loading || listError ? '—' : groups.length }}</span>
            </template>
          </form>

          <div v-if="workspace === 'suggestions'" class="calendar-page adm-calendar-review">
            <CalendarSuggestionsReview ref="suggestionsReview" />
          </div>
          <div v-else class="adm-split">
            <section class="adm-pane adm-pane-list" aria-label="活动目录列表">
              <div ref="listRegion" class="adm-pane-body" tabindex="-1">
                <p v-if="loading && !sortedGroups.length" class="adm-sr-only" role="status">正在读取活动目录…</p>
                <ul v-if="loading && !sortedGroups.length" class="adm-catalog-list" aria-hidden="true">
                  <li v-for="n in 10" :key="n" class="adm-catalog-row adm-catalog-skeleton"><i v-for="line in 3" :key="line" class="skeleton-fill skeleton-line" /></li>
                </ul>
                <div v-else-if="listError" ref="listErrorSummary" class="adm-alert adm-calendar-error" role="alert" tabindex="-1">
                  <TriangleAlert :size="16" aria-hidden="true" /><span>{{ listError }}</span>
                </div>
                <div v-if="!loading && !sortedGroups.length && !listError" class="adm-empty">
                  <SearchX :size="28" aria-hidden="true" /><strong>{{ hasFilters ? '没有符合条件的活动' : '目录中暂无活动' }}</strong>
                  <button v-if="hasFilters" class="adm-btn adm-btn-sm" type="button" @click="clearFilters">清空筛选</button>
                </div>
                <ul v-if="sortedGroups.length" class="adm-catalog-list">
                  <li v-for="group in sortedGroups" :key="group.key">
                    <button type="button" class="adm-catalog-row" :data-calendar-id="group.id" :data-calendar-group="groupIds(group)" :aria-pressed="selectedId === group.id" :disabled="loading || busy" @click="open(group)">
                      <span class="adm-catalog-title">
                        <strong class="adm-trunc" :title="group.title">{{ group.title }}</strong>
                        <span v-if="group.enabled === 'none'" class="adm-badge">已停用</span>
                        <span v-else-if="group.enabled === 'some'" class="adm-badge adm-badge-line">部分停用</span>
                        <span v-else-if="group.read_only" class="adm-badge adm-badge-line" :title="readOnlySourceOf(group)">只读</span>
                        <span v-if="selectedId === group.id && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                      </span>
                      <span class="adm-catalog-meta adm-catalog-path">
                        <span v-for="game in group.games" :key="game" class="adm-catalog-game">{{ game }}</span><span class="adm-trunc" :title="pathOf(group.entries[0].item)">{{ pathOf(group.entries[0].item) }}</span>
                        <time class="adm-trunc adm-calendar-row-date" :datetime="group.start_date" :title="calendarRangeLabel(group.entries[0].item) + ' · ' + group.entries[0].item.time_zone">{{ group.start_date }}</time>
                      </span>
                      <span class="adm-mono adm-trunc adm-catalog-id" :title="group.id">{{ group.id }}</span>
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
                      <span>{{ isNew ? '新建活动' : form?.title || readOnlyGroup?.title || '未命名活动' }}</span>
                      <span v-if="!isNew && editingGroup" class="adm-badge" :class="editingEnabled === 'all' ? 'adm-badge-info' : 'adm-badge-line'">{{ ENABLED_LABELS[editingEnabled] }}</span>
                    </h2>
                    <p v-if="!isNew" class="adm-pane-sub">
                      {{ headingGames }}<template v-if="headingPath"> · {{ headingPath }}</template><template v-if="readOnlyGroup"> · {{ readOnlySourceOf(readOnlyGroup) }}</template>
                    </p>
                  </div>
                </div>
                <div ref="editorBody" class="adm-pane-body">
                  <div v-if="error" ref="errorSummary" class="adm-alert adm-calendar-error" role="alert" tabindex="-1">
                    <TriangleAlert :size="16" aria-hidden="true" />
                    <span>{{ conflict && draftRevisions ? '本地修改基于 ' + draftRevisions + '。' : '' }}{{ error }}</span>
                    <ul v-if="Object.keys(fieldErrors).length" class="adm-calendar-error-fields">
                      <li v-for="(message, key) in fieldErrors" :key="key"><a v-if="key !== 'version'" :href="'#' + fieldAnchor(key)" @click.prevent="focusField(key)">{{ fieldLabelOf(key) }}：{{ message }}</a><span v-else>{{ message }}</span></li>
                    </ul>
                    <button v-if="conflict" class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="readLatest">{{ reloading ? '读取中…' : '读取最新' }}</button>
                  </div>
                  <form v-if="form" id="adm-calendar-form" class="adm-form adm-calendar-form" :class="{ 'adm-form-busy': busy }" novalidate @submit.prevent="save">
                    <fieldset class="adm-fieldset" :disabled="busy">
                      <legend>活动与分类</legend>
                      <p v-if="inconsistencyHint" class="adm-calendar-hint adm-calendar-inconsistency" role="status">{{ inconsistencyHint }}</p>
                      <label class="adm-field">
                        <span>标题</span><input id="calendar-title" v-model="form.title" type="text" maxlength="120" :aria-invalid="!!fieldErrors.title" :aria-describedby="fieldErrors.title ? 'error-title' : undefined" required>
                        <small v-if="fieldErrors.title" id="error-title">{{ fieldErrors.title }}</small>
                      </label>
                      <div class="adm-grid-2 adm-calendar-classification">
                        <CalendarClassificationFields :form="form" :errors="fieldErrors" />
                      </div>
                    </fieldset>
                    <fieldset class="adm-fieldset" :disabled="busy">
                      <legend>日历时间</legend>
                      <label class="adm-calendar-check"><input v-model="form.precise" type="checkbox">填写精确时间</label>
                      <fieldset v-for="game in CALENDAR_GAMES" :key="game" class="adm-fieldset adm-calendar-schedule" :class="{ 'adm-calendar-schedule-off': form.times[game].id && !form.times[game].enabled }">
                        <legend>{{ game }}</legend>
                        <div v-if="form.times[game].id" class="adm-calendar-schedule-public">
                          <label class="adm-calendar-check"><input v-model="form.times[game].enabled" type="checkbox">在{{ game }}公开</label>
                          <small v-if="!form.times[game].enabled" class="adm-calendar-hint">停用后不在公共日历展示，记录保留</small>
                        </div>
                        <div class="adm-grid-2">
                          <label v-for="field in dateFields" :key="field.key" class="adm-field">
                            <span>{{ field.label }}</span>
                            <input :id="timeFieldId(game, field.key)" v-model="form.times[game][field.key]" type="date" :aria-invalid="!!timeError(game, field.key)" :aria-describedby="timeError(game, field.key) ? timeErrorId(game, field.key) : field.key === 'end_date' ? 'calendar-end-date-hint' : undefined" :required="field.key === 'start_date'">
                            <small v-if="timeError(game, field.key)" :id="timeErrorId(game, field.key)">{{ timeError(game, field.key) }}</small>
                          </label>
                        </div>
                        <div v-if="form.precise" class="adm-grid-2">
                          <label v-for="field in clockFields(form.times[game])" :key="field.key" class="adm-field">
                            <span>{{ field.label }}</span>
                            <input :id="timeFieldId(game, field.key)" v-model="form.times[game][field.key]" type="time" :aria-invalid="!!timeError(game, field.key)" :aria-describedby="timeError(game, field.key) ? timeErrorId(game, field.key) : undefined">
                            <small v-if="timeError(game, field.key)" :id="timeErrorId(game, field.key)">{{ timeError(game, field.key) }}</small>
                          </label>
                        </div>
                      </fieldset>
                      <p id="calendar-end-date-hint" class="adm-calendar-hint">结束日期留空表示持续进行，后续可补填；按 {{ form.time_zone }} 记录，不填时间则只记录日期。</p>
                    </fieldset>
                    <fieldset class="adm-fieldset" :disabled="busy">
                      <legend>说明与来源</legend>
                      <label class="adm-field"><span>简短说明</span><textarea id="calendar-description" v-model="form.description" rows="3" maxlength="1000" :aria-invalid="!!fieldErrors.description" :aria-describedby="fieldErrors.description ? 'error-description' : undefined"></textarea><small v-if="fieldErrors.description" id="error-description">{{ fieldErrors.description }}</small></label>
                      <label class="adm-field"><span>来源链接</span><input id="calendar-source_url" v-model.trim="form.source_url" type="url" maxlength="2048" placeholder="https://…" :aria-invalid="!!fieldErrors.source_url" :aria-describedby="fieldErrors.source_url ? 'error-source_url' : undefined"><small v-if="fieldErrors.source_url" id="error-source_url">{{ fieldErrors.source_url }}</small></label>
                      <label class="adm-field"><span>来源备注（仅管理端）</span><textarea id="calendar-source_note" v-model="form.source_note" rows="2" maxlength="1000" :aria-invalid="!!fieldErrors.source_note" :aria-describedby="fieldErrors.source_note ? 'error-source_note' : undefined"></textarea><small v-if="fieldErrors.source_note" id="error-source_note">{{ fieldErrors.source_note }}</small></label>
                    </fieldset>
                    <div v-if="!isNew && editingMembers.length" class="adm-calendar-meta">
                      <p v-for="entry in editingMembers" :key="entry.item.id">{{ entry.item.game }} · 最近修改：{{ modifiedLabel(entry.updated_at) }} · r{{ entry.version }}</p>
                      <p class="adm-mono">{{ editingMembers.map(entry => entry.item.id).join(' · ') }}</p>
                    </div>
                  </form>
                  <div v-else class="adm-form">
                    <section class="adm-calendar-read-only" aria-label="活动时间与来源">
                      <ul class="adm-calendar-read-only-times">
                        <li v-for="entry in editingMembers" :key="entry.item.id">
                          <strong>{{ entry.item.game }}</strong>
                          <span>{{ calendarRangeLabel(entry.item) }} · {{ entry.item.time_zone }}</span>
                        </li>
                      </ul>
                      <p v-if="readOnlyGroup.entries[0].item.description" class="adm-calendar-description">{{ readOnlyGroup.entries[0].item.description }}</p>
                      <p class="adm-calendar-hint">最近修改：{{ modifiedLabel(readOnlyGroup.entries[0].updated_at) }}</p>
                      <p v-if="readOnlyGroup.entries[0].source_note" class="adm-calendar-hint">来源备注：{{ readOnlyGroup.entries[0].source_note }}</p>
                      <p class="adm-mono">{{ editingMembers.map(entry => entry.item.id).join(' · ') }}</p>
                      <template v-if="readOnlyGroup.source_type === 'LEVEL'">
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
                    {{ saving ? '正在保存…' : dirty || conflict ? '有未保存修改' : isNew ? '尚未创建' : '已保存' }}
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
const entries = ref([]), form = ref(null), baselineForm = ref(null)
const editingGroup = ref(null), editingMembers = ref([]), inconsistencyHint = ref('')
const readOnlyGroup = computed(() => editingGroup.value?.read_only ? editingGroup.value : null)
const isNew = computed(() => !!form.value && !form.value.id)
const selectedId = computed(() => editingGroup.value?.id)
const editing = computed(() => !!(form.value || readOnlyGroup.value))
const { isPhone } = useViewportTier()
const mobileDetail = ref(false)
let listScrollY = 0, listScrollTop = 0, previousId, noticeTimer
const sortOrder = ref('desc')
const loading = ref(false), saving = ref(false), reloading = ref(false), error = ref(''), notice = ref(''), fieldErrors = ref({}), conflict = ref(false)
const busy = computed(() => saving.value || reloading.value)
const hasFilters = computed(() => Object.values(filters).some(Boolean) || displayGroup.value || sortOrder.value !== 'desc')
const menuAnchor = ref(null), menuTrigger = ref(null), showMenu = ref(false), advancedFilters = ref(null)
const listError = ref(''), listErrorSummary = ref(null)
const errorSummary = ref(null), editor = ref(null), editorBody = ref(null), listRegion = ref(null), newButton = ref(null)
const dirty = computed(() => !!form.value && !!baselineForm.value && JSON.stringify(form.value) !== JSON.stringify(baselineForm.value))
const confirmDiscard = useUnsavedChanges(dirty, '活动修改')
const pathOf = item => calendarDisplay(item).path?.split(' · ').filter(part => part && part !== '无').join(' · ')
const fieldLabels = { game: '游戏', category: '展示分组', subtype: '细分类别', subtype_detail: '关联细目', title: '标题', start_date: '开始日期', end_date: '结束日期', start_time: '开始时间', end_time: '结束时间', description: '简短说明', source_url: '来源链接', source_note: '来源备注' }
const dateFields = [{ key: 'start_date', label: '开始日期' }, { key: 'end_date', label: '结束日期' }]
const CLOCK_FIELDS = [{ key: 'start_time', label: '开始时间' }, { key: 'end_time', label: '结束时间' }]
// 该游戏没有结束日期时不显示结束时间，与提交时丢弃 end_time 的行为一致。
const clockFields = time => time.end_date ? CLOCK_FIELDS : CLOCK_FIELDS.slice(0, 1)
const TIME_KEYS = ['start_date', 'end_date', 'start_time', 'end_time']
const SHARED_KEYS = ['title', 'category', 'subtype', 'subtype_detail', 'time_zone', 'description', 'source_url', 'source_note', 'precise']
const sharedLabels = { title: '标题', category: '一级分类', subtype: '二级分类', subtype_detail: '关联细目', time_zone: '时区', description: '简短说明', source_url: '来源链接', source_note: '来源备注' }
const ENABLED_LABELS = { all: '已启用', some: '部分停用', none: '已停用' }
let generation = 0, readGeneration = 0, alive = true
// 同名活动跨游戏合并：缓存见过的同组条目，按游戏筛选时仍能编辑另一个游戏。
const groupCache = new Map()
const capture = () => ({ generation, identity: identity.value })
const current = token => alive && permitted.value && token.generation === generation && token.identity === identity.value
const clone = value => JSON.parse(JSON.stringify(value))
function modifiedLabel(value) {
  if (!value) return '暂无记录'
  const date = new Date(value)
  return Number.isFinite(date.getTime()) ? new Intl.DateTimeFormat('zh-CN', { timeZone: 'Asia/Shanghai', dateStyle: 'short', timeStyle: 'short' }).format(date) + '（服务器时间）' : '暂无记录'
}
async function showError(message) { error.value = message; await nextTick(); errorSummary.value?.focus() }
const fieldAnchor = key => key.includes(':') ? 'calendar-' + key.replace(':', '-') : 'calendar-' + key
const fieldLabelOf = key => key.includes(':') ? key.slice(0, key.indexOf(':')) + ' ' + (fieldLabels[key.slice(key.indexOf(':') + 1)] || '') : fieldLabels[key] || key
const timeFieldId = (game, key) => 'calendar-' + game + '-' + key
const timeErrorId = (game, key) => 'error-' + game + '-' + key
const timeError = (game, key) => fieldErrors.value[game + ':' + key]
function focusField(key) { document.getElementById(fieldAnchor(key))?.focus() }

const groupKeyOf = item => item.source_type + '\u0000' + item.title
const groupIds = group => group.entries.map(entry => entry.item.id).join(' ')
function gameRank(game) { const index = CALENDAR_GAMES.indexOf(game); return index < 0 ? CALENDAR_GAMES.length : index }
const orderedMembers = list => list.slice().sort((a, b) => gameRank(a.item.game) - gameRank(b.item.game) || a.item.id.localeCompare(b.item.id))
function enabledSummary(entries) {
  const active = entries.filter(entry => entry.enabled !== false).length
  return active === entries.length ? 'all' : active ? 'some' : 'none'
}
function buildGroup(key, members) {
  const ordered = orderedMembers(members)
  const first = ordered[0]
  const start = ordered.reduce((value, entry) => entry.item.start_date < value ? entry.item.start_date : value, first.item.start_date)
  return {
    key, title: first.item.title, source_type: first.item.source_type, entries: ordered,
    games: [...new Set(ordered.map(entry => entry.item.game))], id: first.item.id, start_date: start,
    enabled: enabledSummary(ordered), read_only: first.read_only,
  }
}
const groups = computed(() => {
  const buckets = new Map()
  for (const entry of entries.value) {
    const key = groupKeyOf(entry.item)
    if (!buckets.has(key)) buckets.set(key, [])
    buckets.get(key).push(entry)
  }
  return [...buckets].map(([key, members]) => buildGroup(key, members))
})
const sortedGroups = computed(() => groups.value
  .filter(group => !displayGroup.value || group.entries.some(entry => calendarDisplay(entry.item).group === displayGroup.value))
  .sort((a, b) => {
    const order = a.start_date.localeCompare(b.start_date)
    return order * (sortOrder.value === 'asc' ? 1 : -1) || a.id.localeCompare(b.id)
  }))
const groupForId = id => groups.value.find(group => group.entries.some(entry => entry.item.id === id))
const headingGames = computed(() => [...new Set(editingMembers.value.map(entry => entry.item.game))].join(' / '))
// 编辑区徽标跟随草稿里的公开状态；只读组退回目录里的汇总。
const editingEnabled = computed(() => {
  if (!form.value) return editingGroup.value?.enabled || 'all'
  // 只有已保存的记录才有公开状态，新块先按默认启用处理。
  const blocks = CALENDAR_GAMES.filter(game => form.value.times[game].id).map(game => ({ enabled: form.value.times[game].enabled !== false }))
  return blocks.length ? enabledSummary(blocks) : 'all'
})
const draftRevisions = computed(() => {
  const times = baselineForm.value?.times
  if (!times) return ''
  return CALENDAR_GAMES.filter(game => times[game].id).map(game => `${game} r${times[game].version}`).join(' / ')
})
const headingPath = computed(() => {
  const source = form.value || readOnlyGroup.value?.entries[0]?.item
  return source ? pathOf(source) : ''
})
function readOnlySourceOf(group) {
  return group.source_type === 'LEVEL' ? '来自关卡 · 只读' : '来自招募卡池 · 只读'
}
// 一个 id 只属于最近一次写入的分组；标题改掉后不能在旧分组下残留。
function cacheGroupEntry(entry) {
  if (!entry) return
  const key = groupKeyOf(entry.item)
  for (const [existingKey, bucket] of groupCache) {
    if (existingKey === key) continue
    bucket.delete(entry.item.id)
    if (!bucket.size) groupCache.delete(existingKey)
  }
  if (!groupCache.has(key)) groupCache.set(key, new Map())
  groupCache.get(key).set(entry.item.id, entry)
}
function cacheGroupEntries(list) {
  for (const entry of list) cacheGroupEntry(entry)
}
function groupMembers(group) {
  const members = new Map()
  const cached = groupCache.get(group.key)
  if (cached) for (const [id, entry] of cached) members.set(id, entry)
  for (const entry of group.entries) members.set(entry.item.id, entry)
  return orderedMembers([...members.values()])
}
function emptyTime() { return { id: '', version: null, start_date: '', end_date: '', start_time: '', end_time: '', enabled: true } }
function timeOf(entry) {
  const item = entry.item
  return { id: item.id, version: entry.version, start_date: item.start_date, end_date: item.end_date || '', start_time: item.start_time || '', end_time: item.end_time || '', enabled: entry.enabled !== false }
}
// 公开状态按游戏各自保存，随该游戏的时间块一起走；新建块保存后才出现开关。
function groupForm(members) {
  const times = Object.fromEntries(CALENDAR_GAMES.map(game => [game, emptyTime()]))
  for (const entry of members) if (CALENDAR_GAMES.includes(entry.item.game)) times[entry.item.game] = timeOf(entry)
  const base = calendarForm(members[0])
  return {
    id: members[0].item.id, title: base.title, category: base.category, subtype: base.subtype, subtype_detail: base.subtype_detail,
    time_zone: base.time_zone, description: base.description, source_url: base.source_url, source_note: base.source_note,
    precise: members.some(entry => !!(entry.item.start_time || entry.item.end_time)), times
  }
}
function blankForm() {
  const base = calendarForm(null)
  return {
    id: '', title: '', category: base.category, subtype: base.subtype, subtype_detail: '', time_zone: base.time_zone,
    description: '', source_url: '', source_note: '', precise: false,
    times: Object.fromEntries(CALENDAR_GAMES.map(game => [game, emptyTime()]))
  }
}
// 单个游戏的提交形态：共享字段来自表单，时间与公开状态来自该游戏自己的块。
function gameValues(source, game) {
  const time = source.times[game]
  return {
    title: source.title, category: source.category, subtype: source.subtype, subtype_detail: source.subtype_detail,
    time_zone: source.time_zone, description: source.description, source_url: source.source_url,
    source_note: source.source_note, enabled: time.enabled !== false, precise: source.precise,
    game, start_date: time.start_date, end_date: time.end_date, start_time: time.start_time, end_time: time.end_time,
    id: time.id, version: time.version
  }
}
function changedGame(source, game) {
  if (!source || !baselineForm.value) return false
  return JSON.stringify(gameValues(source, game)) !== JSON.stringify(gameValues(baselineForm.value, game))
}
function inconsistencyOf(members) {
  if (members.length < 2) return ''
  const forms = members.map(entry => calendarForm(entry))
  const keys = Object.keys(sharedLabels).filter(key => forms.some(item => item[key] !== forms[0][key]))
  return keys.length ? `两服的 ${keys.map(key => sharedLabels[key]).join('、')} 不一致，保存后统一为当前填写的内容。` : ''
}

function selectGroup(group, create = false) {
  editingGroup.value = group || null
  editingMembers.value = group ? groupMembers(group) : []
  form.value = null
  baselineForm.value = null
  fieldErrors.value = {}; error.value = ''; conflict.value = false; inconsistencyHint.value = ''
  if (!group && create) {
    const blank = blankForm()
    form.value = blank
    baselineForm.value = clone(blank)
  } else if (group && !group.read_only) {
    const source = groupForm(editingMembers.value)
    inconsistencyHint.value = inconsistencyOf(editingMembers.value)
    form.value = source
    baselineForm.value = clone(source)
  }
  if (editorBody.value) editorBody.value.scrollTop = 0
}
function syncSelection() {
  if (dirty.value || isNew.value || conflict.value) return
  selectGroup(groupForId(selectedId.value) || sortedGroups.value[0])
  if (!editing.value) mobileDetail.value = false
}
async function restoreListScroll(id) {
  mobileDetail.value = false
  await nextTick()
  if (workspace.value !== 'directory') return
  if (listRegion.value) listRegion.value.scrollTop = listScrollTop
  if (isPhone.value) window.scrollTo({ top: listScrollY, behavior: 'instant' })
  const row = findRow(id)
  const target = row || newButton.value || listRegion.value
  target?.focus({ preventScroll: true })
}
function findRow(id) {
  if (!id || !listRegion.value) return null
  return [...listRegion.value.querySelectorAll('[data-calendar-group]')]
    .find(node => node.dataset.calendarGroup.split(' ').includes(id)) || null
}
function restoreDraft() {
  if (isNew.value) selectGroup(groupForId(previousId) || sortedGroups.value[0])
  else if (conflict.value) {
    selectGroup(null)
    mobileDetail.value = false
    void load()
  } else if (dirty.value || error.value) selectGroup(editingGroup.value)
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
  selectGroup(null)
  mobileDetail.value = false
  readGeneration++; loading.value = false
  workspace.value = value
  if (value === 'directory') await load()
}
async function open(group = null) {
  if (!permitted.value || busy.value || loading.value) return
  const token = capture()
  if (!group || selectedId.value !== group.id) {
    if (!await confirmDiscard() || !current(token) || busy.value || loading.value || workspace.value !== 'directory') return
    if (group && !groups.value.includes(group)) return
    if (!group && !isNew.value) previousId = selectedId.value
    selectGroup(group, !group)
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
    cacheGroupEntries(entries.value)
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
  if (busy.value || !conflict.value || !form.value || !baselineForm.value) return
  const token = capture(), draft = form.value
  const ids = CALENDAR_GAMES.map(game => draft.times[game].id).filter(Boolean)
  reloading.value = true
  try {
    // Read independently of the active filters; a server edit may have moved the activity out of them.
    const result = await listAdminActivityCalendar()
    if (!current(token) || draft !== form.value) return
    const fresh = (result?.items || []).map(normalizeEntry).filter(Boolean)
    cacheGroupEntries(fresh)
    const members = orderedMembers(fresh.filter(entry => ids.includes(entry.item.id)))
    if (!members.length || members.some(entry => entry.read_only)) { await showError('无法读取该活动的最新可编辑版本，本地修改仍保留。'); return }
    for (const entry of members) {
      const index = entries.value.findIndex(candidate => candidate.item.id === entry.item.id)
      if (index !== -1) entries.value[index] = entry
    }
    const server = groupForm(members)
    const rebased = clone(server)
    for (const key of SHARED_KEYS) if (draft[key] !== baselineForm.value[key]) rebased[key] = draft[key]
    // 逐字段保留本地改动（时间与公开状态同属该游戏块），并沿用服务器当前的 id 与版本。
    for (const game of CALENDAR_GAMES) {
      if (!changedGame(draft, game)) continue
      const draftTime = draft.times[game], serverTime = server.times[game], baseTime = baselineForm.value.times[game]
      const merged = { ...serverTime }
      for (const key of TIME_KEYS) if (draftTime[key] !== baseTime[key]) merged[key] = draftTime[key]
      if (draftTime.enabled !== baseTime.enabled) merged.enabled = draftTime.enabled
      merged.id = serverTime.id || draftTime.id
      merged.version = serverTime.id ? serverTime.version : draftTime.version
      rebased.times[game] = merged
    }
    editingGroup.value = groupForId(members[0].item.id) || editingGroup.value
    editingMembers.value = members
    inconsistencyHint.value = inconsistencyOf(members)
    form.value = rebased
    baselineForm.value = server
    conflict.value = false
    showNotice('已读取最新版本，本地修改仍在表单中。')
  } catch (err) {
    if (current(token)) await showError(err.message || '读取最新版本失败，请重试。')
  } finally {
    if (current(token)) reloading.value = false
  }
}
function validateGroup() {
  const errors = {}
  let filled = 0
  for (const game of CALENDAR_GAMES) {
    const time = form.value.times[game]
    if (!time || (!time.id && !time.start_date && !time.end_date)) continue
    filled++
    for (const [key, message] of Object.entries(validateCalendarForm(gameValues(form.value, game)))) {
      if (TIME_KEYS.includes(key)) errors[game + ':' + key] = message
      else if (!errors[key]) errors[key] = message
    }
  }
  return { errors, filled }
}
const partialMessage = (savedGames, failure) =>
  `${savedGames.length ? savedGames.join('、') + '已保存，' : ''}${failure.game}保存失败：${failure.err?.message || '请检查后重试'}。已保存的记录不回滚。`
// 部分游戏已保存时，用服务器版本重建基准，未保存的游戏保留本地草稿。
async function rebaseAfterPartialSave(draft, savedGames, savedIds, message) {
  const groupId = savedIds.find(Boolean) || draft.id
  await load(true)
  const group = groupId ? groupForId(groupId) : null
  if (!group) { await showError(message); return }
  const fresh = groupForm(groupMembers(group))
  for (const key of SHARED_KEYS) fresh[key] = draft[key]
  for (const game of CALENDAR_GAMES) if (!savedGames.includes(game)) fresh.times[game] = { ...draft.times[game] }
  editingGroup.value = group
  editingMembers.value = groupMembers(group)
  inconsistencyHint.value = inconsistencyOf(editingMembers.value)
  form.value = fresh
  baselineForm.value = groupForm(editingMembers.value)
  conflict.value = false
  fieldErrors.value = {}
  await showError(message)
}
async function save() {
  if (!permitted.value || !form.value || busy.value || conflict.value || (!isNew.value && !dirty.value)) return
  const token = capture(), draft = form.value
  const { errors, filled } = validateGroup()
  fieldErrors.value = errors
  if (!filled) { await showError('请至少为一个游戏填写开始日期。'); return }
  if (Object.keys(errors).length) { await showError('请检查以下字段后再保存。'); return }
  // 没有记录、也没有填开始日期的游戏不参与保存，避免创建空记录。
  const pending = CALENDAR_GAMES.filter(game => {
    const time = draft.times[game]
    return (time.id || time.start_date) && changedGame(draft, game)
  })
  if (!pending.length) return
  // 公开状态按游戏确认：只对本次要保存、原本启用、现在取消勾选的游戏提示。
  const stopping = pending.filter(game => draft.times[game].enabled === false && baselineForm.value.times[game].enabled !== false)
  saving.value = true; error.value = ''; notice.value = ''
  try {
    if (stopping.length) {
      const names = stopping.join('、')
      const confirmed = await dialog.confirm({
        title: stopping.length === 1 ? `停用${names}的这个活动？` : `停用${names}的活动？`,
        message: stopping.length === 1 ? `停用后${names}公共日历将不再展示，活动和历史记录仍会保留。` : `停用后${names}的公共日历将不再展示，活动和历史记录仍会保留。`,
        type: 'danger', confirmText: '确认停用', cancelText: '继续编辑'
      })
      if (!confirmed || !current(token) || draft !== form.value) return
    }
    // 逐条保存，任何一条失败就停下；已成功的记录不回滚。
    const savedGames = [], savedIds = []
    let failure = null
    for (const game of pending) {
      const values = gameValues(draft, game)
      try {
        const result = values.id
          ? await updateActivityCalendar(values.id, calendarPayload(values))
          : await createActivityCalendar(calendarPayload(values))
        savedGames.push(game)
        const savedId = values.id || result?.item?.id || result?.id
        savedIds.push(savedId)
        // 立刻用接口返回的条目刷新缓存，筛选后的列表只返回部分游戏时也不会读到旧版本。
        cacheGroupEntries([normalizeEntry(result)].filter(Boolean))
        // 新建成功后把 id 和版本写回草稿，后续重试或读取最新能定位到同一条记录。
        if (!draft.times[game].id && savedId) {
          draft.times[game].id = savedId
          draft.times[game].version = result?.item?.version ?? result?.version ?? 0
        }
      } catch (err) {
        failure = { game, err }
        break
      }
    }
    if (!current(token)) return
    if (failure) {
      if (failure.err?.status === 409) {
        conflict.value = true
        await showError(partialMessage(savedGames, failure) + ' 服务器版本已变更，读取最新后请核对修改再保存。')
      } else {
        await rebaseAfterPartialSave(draft, savedGames, savedIds, partialMessage(savedGames, failure))
      }
      return
    }
    const savedId = savedIds.find(Boolean) || draft.id
    baselineForm.value = clone(draft)
    await load(true)
    if (!current(token)) return
    // 保存后活动可能被当前筛选排除，仍保留刚保存的表单内容继续编辑。
    const target = savedId ? groupForId(savedId) : null
    if (target) selectGroup(target)
    showNotice(target ? '活动已保存。' : '活动已保存，但被当前筛选排除，暂未显示在列表中。')
    if (isPhone.value) {
      saving.value = false
      await restoreListScroll(savedId)
    }
  } catch (err) {
    if (!current(token)) return
    await showError(err.message || '活动保存失败，请检查后重试。')
  } finally { if (current(token)) saving.value = false }
}
watch([identity, permitted], () => {
  importing.value = false; classificationImporting.value = false; exporting.value = false
  generation++; readGeneration++
  selectGroup(null); closeMenu()
  groupCache.clear()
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
.adm-calendar-classification { --field-fill: var(--field-bg-form); }
.adm-calendar-classification :deep(label:not(.adm-field) select) {
  width: 100%; min-width: 0; min-height: var(--control-h); padding: 0 var(--field-select-end) 0 10px; color: var(--ink); font: 400 14px var(--font-b);
}
.adm-calendar-classification :deep(p) { grid-column: 1 / -1; font-size: 13px; color: var(--ink-60); overflow-wrap: anywhere; }
.adm-calendar-form :deep(small:not(.adm-calendar-hint)) { color: var(--theme-danger-text, var(--rouge)); }
.adm-calendar-form :deep([aria-invalid="true"]) { border-color: var(--theme-danger-text, var(--rouge)); }
.adm-calendar-check { display: inline-flex; align-items: center; gap: 8px; min-height: var(--control-h-sm); font-size: 14px; }
.adm-calendar-check input { flex: none; }
.adm-calendar-hint, .adm-calendar-meta { font-size: 13px; color: var(--ink-60); overflow-wrap: anywhere; }
.adm-calendar-meta { display: grid; gap: 4px; }
.adm-calendar-inconsistency {
  padding: 8px 10px; border-inline-start: 3px solid var(--line); border-radius: 0 8px 8px 0;
  background: color-mix(in srgb, var(--ink) 4%, transparent);
}
.adm-calendar-schedule > legend { margin-bottom: 8px; }
.adm-calendar-schedule-public { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 10px; }
/* 停用的游戏块只变淡，仍可编辑、不隐藏、不重排。 */
.adm-calendar-schedule-off .adm-grid-2 { opacity: 0.55; }
.adm-calendar-read-only { display: grid; justify-items: start; gap: 12px; overflow-wrap: anywhere; }
.adm-calendar-read-only-times { display: grid; gap: 6px; list-style: none; padding: 0; }
.adm-calendar-read-only-times li { display: flex; flex-wrap: wrap; align-items: baseline; gap: 8px; }
.adm-calendar-description { white-space: pre-line; }
.adm-calendar-review { padding-bottom: 24px; }
</style>
<style scoped src="./calendarAdminDesktop.css"></style>
<style scoped src="./calendarAdminMobile.css"></style>
