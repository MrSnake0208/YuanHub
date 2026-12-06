<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-catalog adm-main adm-main-workspace operator-admin" :class="{ 'adm-show-detail': editing }">
      <div class="adm-wrap">
        <AdminPageHeader title="公共密探图鉴">
          <template v-if="!forbidden && !loading && !error" #context>
            共 <b>{{ rows.length }}</b> 位<span class="adm-context-sep">·</span>SP 形态 <b>{{ spCount }}</b><span class="adm-context-sep">·</span>奇闻待维护 <b>{{ missingOddityCount }}</b>
          </template>
          <template v-if="!forbidden" #actions>
            <button class="adm-icon touch-target" type="button" aria-label="刷新目录" title="刷新目录" :disabled="loading || busy || checkingLeave" @click="load()">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <button ref="newButton" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新增密探" :disabled="loading || busy || checkingLeave" @click="openNew">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新增密探</span>
            </button>
          </template>
        </AdminPageHeader>
        <p v-if="forbidden" class="adm-alert" role="alert"><span><b>仅管理员可访问</b>：{{ forbidden }} · 请用管理员账号登录后再试</span></p>

        <template v-else>
          <div class="adm-toolbar">
            <label class="adm-search"><Search :size="16" aria-hidden="true" /><input v-model.trim="search" type="search" aria-label="搜索密探图鉴" placeholder="搜索名称、别名、ID 或属性" /></label>
            <span class="adm-count" aria-live="polite">显示 <b>{{ loading || error ? '—' : filteredRows.length }}</b> / 共 {{ loading || error ? '—' : rows.length }}</span>
          </div>

          <div class="adm-split">
            <section class="adm-pane adm-pane-list" aria-label="公共密探目录列表">
              <div ref="listPanel" class="adm-pane-body" tabindex="-1">
                <div v-if="error" class="adm-alert operator-load-error" role="alert">
                  <TriangleAlert :size="16" aria-hidden="true" /><span>{{ error }}</span>
                  <button class="adm-btn adm-btn-sm" type="button" :disabled="loading || busy || checkingLeave" @click="load()">重试</button>
                </div>
                <template v-if="loading && !rows.length">
                  <p class="adm-sr-only" role="status">正在加载密探公共图鉴…</p>
                  <ul class="adm-catalog-list" aria-hidden="true">
                    <li v-for="n in 10" :key="n" class="adm-catalog-row operator-catalog-row adm-return-target"><i class="skeleton-fill operator-list-avatar" /><span class="operator-row-content adm-catalog-skeleton adm-catalog-skeleton-compact"><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /></span></li>
                  </ul>
                </template>
                <div v-else-if="!error && !filteredRows.length" class="adm-empty">
                  <SearchX :size="28" aria-hidden="true" /><strong>{{ search ? '没有匹配「' + search + '」的密探' : '公共图鉴暂无密探' }}</strong>
                  <button v-if="search" class="adm-btn adm-btn-sm" type="button" @click="search = ''">清除筛选</button>
                </div>
                <ul v-else-if="filteredRows.length" class="adm-catalog-list">
                  <li v-for="r in filteredRows" :key="r.id">
                    <button class="adm-catalog-row operator-catalog-row adm-return-target" type="button" :aria-pressed="editing && !isNew && selectedId === r.id" :disabled="loading || busy || checkingLeave" @click="openEdit(r)">
                      <img v-if="r.avatar && !failedAvatars.has(catalogAvatarSrc(r.avatar))" class="operator-list-avatar" :src="catalogAvatarSrc(r.avatar)" alt="" loading="lazy" width="40" height="40" @error="failedAvatars.add($event.target.getAttribute('src'))" />
                      <span v-else class="operator-list-avatar operator-list-placeholder" :class="'s' + Math.min(5, r.rarity || 5)" aria-hidden="true">{{ monogram(r) }}</span>
                      <span class="operator-row-content">
                        <span class="adm-catalog-title">
                          <strong class="adm-trunc" :title="r.name">{{ r.name || r.id }}</strong>
                          <span v-if="isMissingOddity(r)" class="adm-badge adm-badge-warn">奇闻待维护</span>
                          <span v-if="selectedId === r.id && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                        </span>
                        <span class="adm-catalog-meta adm-trunc" :title="rowMeta(r)">{{ rowMeta(r) }}</span>
                        <span class="adm-mono adm-catalog-id adm-trunc" :title="r.id">{{ r.id }}</span>
                      </span>
                    </button>
                  </li>
                </ul>
              </div>
            </section>
            <OperatorCatalogEditor v-if="editorReady" ref="editor" :rows="rows" :compact="isPhone" :loading="loading" :reload="load" :avatar-src="catalogAvatarSrc" :on-forbidden="leaveIfForbidden" @back="restoreListScroll" @avatar-updated="refreshAvatar" />
            <section v-if="!editing" class="adm-pane adm-pane-detail" aria-label="密探编辑">
              <div v-if="loading" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
                <i class="skeleton-fill skeleton-title" /><i v-for="n in 6" :key="n" class="skeleton-fill skeleton-control" />
              </div>
              <div v-else class="adm-empty"><MousePointerClick :size="28" aria-hidden="true" /><strong>选择一位密探，或新增密探</strong></div>
            </section>
          </div>
        </template>
      </div>
    </main>
  </div>
</template>

<script setup>
import { ref, computed, nextTick, watch, onBeforeUnmount, onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { MousePointerClick, Plus, RefreshCw, Search, SearchX, TriangleAlert } from '@lucide/vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import OperatorCatalogEditor from '../../components/operator/OperatorCatalogEditor.vue'
import { listAdminOperatorCatalog } from '../../api/operator.js'
import { avatarUrl } from '../../api/request.js'
import { adminCatalogEntries, compareOperatorIdDesc } from '../../utils/operatorAdmin.js'
import { normalizeOperatorOdditySchema } from '../../utils/operatorCombatStats.js'
import { useViewportTier } from '@/composables/useViewportTier.js'

const rows = ref([])
const router = useRouter()
const loading = ref(true)
const error = ref('')
const forbidden = ref('')
const search = ref('')
const editor = ref(null)
const editorReady = ref(false)
const listPanel = ref(null)
const newButton = ref(null)
const failedAvatars = ref(new Set())
const avatarVersions = ref(new Map())
const { isPhone } = useViewportTier()
const dirty = computed(() => editor.value?.dirty || false)
const editing = computed(function () { return editor.value?.editing || false })
const isNew = computed(function () { return editor.value?.isNew || false })
const selectedId = computed(function () { return editor.value?.selectedId || '' })
const busy = computed(function () { return editor.value?.busy || false })
const checkingLeave = computed(function () { return editor.value?.checkingLeave || false })
let listScrollY = 0
let listScrollTop = 0
let disposed = false
let permissionRedirect = false

// —— 列表面板 ——
function normalizeRow(r) {
  r = r || {}
  const rawSub = r.sub_prof || r.subProf || []
  const specialOddityName = r.special_oddity_name != null ? r.special_oddity_name : r.specialOddityName
  const odditySchema = normalizeOperatorOdditySchema(r.oddity_schema || r.odditySchema)
  return {
    id: r.id || r.operator_id || r.operatorId || '',
    name: r.name || '',
    alias: r.alias || '',
    rarity: r.rarity != null ? r.rarity : 5,
    prof: Array.isArray(r.prof) ? r.prof : [],
    subProf: Array.isArray(rawSub) ? rawSub : [],
    games: Array.isArray(r.games) ? r.games : [],
    discs: Array.isArray(r.discs) ? r.discs : [],
    starStones: Array.isArray(r.star_stones) ? r.star_stones : (Array.isArray(r.starStones) ? r.starStones : []),
    spOf: r.sp_of || r.spOf || null,
    specialOddityName: String(specialOddityName || '').trim(),
    odditySchema: odditySchema,
    incompleteFields: Array.isArray(r.incomplete_fields) ? r.incomplete_fields : (Array.isArray(r.incompleteFields) ? r.incompleteFields : []),
    avatar: r.avatar || '',
    xinzhi: r.xinzhi || '',
    xinzhiSha256: r.xinzhiSha256 || r.xinzhi_sha256 || '',
    portrait: r.portrait || '',
    portraitSha256: r.portraitSha256 || r.portrait_sha256 || '',
    catalogVersion: r.catalog_version || r.catalogVersion || '',
    createdAt: r.created_at || r.createdAt || null
  }
}

const spCount = computed(function () {
  return rows.value.filter(function (r) { return r.spOf }).length
})
const missingOddityCount = computed(function () {
  return rows.value.filter(isMissingOddity).length
})

const filteredRows = computed(function () {
  const q = search.value.toLowerCase()
  if (!q) return rows.value
  return rows.value.filter(function (r) {
    const hay = [r.name, r.alias, r.id, r.prof.join(''), r.subProf.join(''), r.specialOddityName, r.specialOddityName ? '' : '待维护'].filter(Boolean).join(' ').toLowerCase()
    return hay.indexOf(q) !== -1
  })
})

function monogram(r) {
  const s = String(r.name || r.id || '?')
  return Array.from(s)[0] || '?'
}

function catalogAvatarSrc(path) {
  const src = avatarUrl(path)
  const version = avatarVersions.value.get(path)
  return version ? src + (src.includes('?') ? '&' : '?') + 'v=' + version : src
}

function refreshAvatar(path) {
  failedAvatars.value.delete(catalogAvatarSrc(path))
  avatarVersions.value.set(path, Date.now())
}

function subProfLabel(value) {
  const text = String(value || '').trim()
  return { shenji: '神纪', guidao: '诡道', pojun: '破军', qihuang: '岐黄', longdun: '龙盾' }[text] || text
}

function isMissingOddity(row) {
  return !row.specialOddityName || row.incompleteFields.includes('special_oddity_name')
}

function rowMeta(row) {
  return [`${row.rarity || 5} 星`, row.subProf.map(subProfLabel).join('、'), row.games.join('、')].filter(Boolean).join(' · ')
}

function rememberListScroll() {
  if (!isPhone.value || editing.value) return
  listScrollY = window.scrollY
  listScrollTop = listPanel.value?.scrollTop || 0
}

async function openNew() {
  rememberListScroll()
  await editor.value?.openNew()
}

async function openEdit(row) {
  rememberListScroll()
  await editor.value?.openEdit(row)
}

async function restoreListScroll(id) {
  await nextTick()
  if (listPanel.value) listPanel.value.scrollTop = listScrollTop
  window.scrollTo({ top: listScrollY, behavior: 'instant' })
  const index = filteredRows.value.findIndex(function (row) { return row.id === id })
  const row = listPanel.value?.querySelectorAll('.operator-catalog-row')[index]
  row?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
  const focusTarget = row || (id ? listPanel.value : newButton.value)
  focusTarget?.focus({ preventScroll: true })
}

// —— 加载 ——
async function load() {
  loading.value = true
  error.value = ''
  forbidden.value = ''
  try {
    const data = await listAdminOperatorCatalog()
    if (disposed || permissionRedirect) return false
    const entries = adminCatalogEntries(data)
    if (entries === null) throw new Error('管理接口响应格式异常，请刷新后重试')
    rows.value = entries.map(normalizeRow).sort(compareOperatorIdDesc)
    await nextTick()
    if (!isPhone.value && !editing.value && filteredRows.value.length) await editor.value?.selectRow(filteredRows.value[0], { focus: false })
    return true
  } catch (err) {
    if (disposed || permissionRedirect) return false
    if (err?.status === 403) {
      if (editor.value) await editor.value.leaveIfForbidden(err)
      else await leaveIfForbidden(err)
      return false
    }
    const msg = err && err.message ? err.message : ''
    if (/forbidden|管理|administrator/i.test(msg)) {
      forbidden.value = msg
      rows.value = []
      editor.value?.clearEditor()
    } else {
      error.value = humanErr(err, '公共图鉴加载失败')
    }
    return false
  } finally {
    loading.value = false
  }
}

async function leaveIfForbidden(errorValue) {
  if (!errorValue || errorValue.status !== 403) return false
  permissionRedirect = true
  rows.value = []
  editor.value?.clearEditor()
  await router.replace({ path: '/forbidden', query: { from: '/operator/admin' } })
  return true
}

function humanErr(err, fallback) {
  if (!err) return fallback
  const msg = err.message
  if (!msg) return fallback
  if (/Failed to fetch|NetworkError|fetch/i.test(msg)) return '暂时无法连接 YuanHub，请检查网络后重试；仍失败时请反馈。'
  return msg
}

watch(isPhone, async function (value) {
  if (value) {
    listScrollY = window.scrollY
    listScrollTop = listPanel.value?.scrollTop || 0
  } else if (!editing.value && filteredRows.value.length) {
    await editor.value?.selectRow(filteredRows.value[0], { focus: false })
  }
})
onBeforeUnmount(function () {
  disposed = true
})

onMounted(() => {
  // The editor registers its route guard once the startup route is mounted.
  editorReady.value = true
  load()
})
</script>

<style scoped>
.operator-catalog-row { grid-template-columns: 40px minmax(0, 1fr); align-content: normal; align-items: center; gap: 10px; }
.operator-row-content { display: grid; gap: 2px; min-width: 0; }
.operator-row-content.adm-catalog-skeleton { --adm-skeleton-first: 55%; }
.operator-list-avatar { width: 40px; height: 40px; border-radius: 8px; background: var(--cream); object-fit: cover; }

.operator-list-placeholder { display: grid; place-items: center; background: var(--tea); color: var(--on-strong); font-weight: 800; }
.operator-list-placeholder.s3 { background: var(--yellow); color: var(--ink); }
.operator-list-placeholder.s4 { background: var(--accent); color: var(--ink); }
.operator-load-error { margin: 12px 16px; }

:deep(.editor-head-avatar) { display: grid; place-items: center; width: 44px; height: 44px; flex: none; border-radius: 8px; background: var(--tea); color: var(--on-strong); font-weight: 800; object-fit: cover; }
:deep(.editor-panel .muted) { color: var(--ink-35) }
:deep(.sp-picker-label) { color: var(--ink-60) }
:deep(.sp-picker-trigger) { border: 1px solid var(--line); border-radius: 8px; background: var(--paper); color: var(--ink); cursor: pointer }
:deep(.sp-picker-trigger.sp-missing) { border-color: var(--theme-danger-line, var(--rouge)); color: var(--theme-danger-text, var(--rouge)) }
:deep(.sp-picker-trigger:disabled) { opacity: .45; cursor: not-allowed }
:deep(.sp-picker-trigger:focus-visible) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px }
:deep(.sp-picker-empty) { color: var(--ink-35) }
:deep(.sp-picker-avatar), :global(.operator-sp-picker-popup .sp-picker-avatar) { border-radius: 7px; background: var(--paper) }
:deep(.sp-picker-placeholder), :global(.operator-sp-picker-popup .sp-picker-placeholder) { background: var(--tea); color: var(--on-strong) }
:deep(.sp-picker-identity small), :global(.operator-sp-picker-popup .sp-picker-identity small) { color: var(--ink-60) }
:global(.operator-sp-picker-popup) { border: 1px solid var(--line); border-radius: 10px; background: var(--surface); color: var(--ink); box-shadow: 0 8px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), .16) }
:global(.operator-sp-picker-search) { border: 1px solid var(--line); border-radius: 7px; background: var(--paper); color: var(--ink) }
:global(.operator-sp-picker-search::placeholder) { color: var(--ink-35); opacity: 1 }
:global(.operator-sp-picker-search:focus-visible) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 1px }
:global(.operator-sp-picker-option) { border-radius: 7px; cursor: pointer }
:global(.operator-sp-picker-option.active) { background: var(--cream) }
:global(.operator-sp-picker-option.active) { outline: 1px solid var(--theme-focus, var(--accent)); outline-offset: -1px }
:global(.operator-sp-picker-option[aria-selected='true']) { background: var(--cream); box-shadow: inset 3px 0 var(--accent) }
:global(.operator-sp-picker-rarity), :global(.operator-sp-picker-empty) { color: var(--ink-60) }
:deep(.editor-text-button) { border: 0; border-radius: 4px; background: transparent; color: var(--ink-60); cursor: pointer }
:deep(.editor-text-button:disabled) { opacity: .4; cursor: not-allowed }
:deep(.editor-text-button.danger) { color: var(--theme-danger-text, var(--rouge)) }
:deep(.aliases-toggle) { color: var(--ink) }
:deep(.aliases-toggle.muted) { color: var(--ink-35) }
:deep(.aliases-toggle[aria-expanded='true']) { background: var(--cream); text-decoration: underline; text-underline-offset: 4px }
:deep(.editor-label) { color: var(--ink) }
:deep(.fields-2col label), :deep(.disc-aliases), :deep(.compact-label) { color: var(--ink-60) }
:deep(.editor-body input:not([type='checkbox']):not([type='radio'])), :deep(.editor-body select), :deep(.editor-body textarea) { border: 1px solid var(--line); border-radius: 8px; color: var(--ink); background: var(--cream) }
:deep(.editor-body input::placeholder), :deep(.editor-body textarea::placeholder) { color: var(--ink-35); opacity: 1 }
:deep(.editor-body input:focus-visible), :deep(.editor-body select:focus-visible), :deep(.editor-body textarea:focus-visible) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px }
:deep(.editor-nav) { border-bottom: 1px solid var(--line) }
:deep(.editor-nav button) { border: 0; border-bottom: 2px solid transparent; border-radius: 0; background: transparent; color: var(--ink-60); cursor: pointer }
:deep(.editor-nav button[aria-current="true"]) { border-bottom-color: var(--accent); color: var(--ink) }
:deep(.fields-2col input[readonly]) { opacity: .55 }
:deep(.oddity-choice-field) { border: 0; color: var(--ink-60) }
:deep(.oddity-choice-field legend b) { color: var(--theme-danger-text, var(--rouge)) }
:deep(.oddity-choice-grid label) { border: 1.5px solid var(--line); border-radius: 10px; background: var(--paper); color: var(--ink-60); cursor: pointer; transition: border-color .2s, background-color .2s, color .2s }
:deep(.oddity-choice-grid label.on) { border-color: var(--yellow-deep); background: var(--yellow); color: var(--ink) }
:deep(.oddity-choice-grid label:focus-within) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px }
:deep(.oddity-choice-grid input) { accent-color: var(--accent) }
:deep(.oddity-custom-field input) { border: 1.5px solid var(--line); border-radius: 10px; outline: none; background: var(--paper); color: var(--ink); transition: border-color .25s, box-shadow .25s }
:deep(.oddity-custom-field input:focus) { border-color: var(--theme-focus, var(--accent)); box-shadow: 0 0 0 3px rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.14) }
:deep(.oddity-custom-field input[aria-invalid="true"]) { border-color: var(--rouge) }
:deep(.editor-panel .field-error) { color: var(--theme-danger-text, var(--rouge)) }
:deep(.oddity-schema-preview dt) { color: var(--ink) }
:deep(.oddity-schema-preview dd) { color: var(--ink-60) }
:deep(.multi-field) { border: 0 }
:deep(.multi-field legend) { color: var(--ink-60) }
:deep(.multi-pick label) { border: 1.5px solid var(--line); border-radius: 10px; background: var(--paper); color: var(--ink-60); cursor: pointer; transition: border-color .2s, background-color .2s, color .2s }
:deep(.multi-pick label.on) { border-color: var(--yellow-deep); background: var(--yellow); color: var(--ink) }
:deep(.multi-pick label:focus-within) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px }
:deep(.fields-2col .multi-pick input) { border: 0; background: transparent; accent-color: var(--accent) }
:deep(.multi-pick .prof-option) { border-color: var(--line); border-left: 3px solid var(--element-color, var(--yellow-deep)); background: var(--paper); color: var(--element-text-color, var(--ink)) }
:deep(.multi-pick .prof-option.on) { border-color: var(--line); border-left-color: var(--element-color, var(--yellow-deep)); background: var(--paper); color: var(--element-text-color, var(--ink)) }
:deep(.multi-pick .prof-option input) { accent-color: var(--element-color, var(--accent)) }
:deep(.games-pick label) { border: 1.5px solid var(--line); border-radius: 10px; color: var(--ink-60); cursor: pointer; transition: all .25s; background: var(--paper) }
:deep(.games-pick label.on) { background: var(--yellow); color: var(--ink); border-color: var(--yellow-deep) }
:deep(.games-pick input) { accent-color: var(--accent) }
:deep(.disc-editor-item) { border-bottom: 1px solid var(--line) }
:deep(.disc-color-choice[data-color='金']) { --disc-option-color: var(--theme-accent-text, #8a5a1f) }
:deep(.disc-color-choice[data-color='紫']) { --disc-option-color: var(--theme-purple-text, #6d56a0) }
:deep(.disc-color-choice[data-color='蓝']) { --disc-option-color: var(--theme-info-text, #4f6387) }
:deep(.disc-color-choice) { cursor: pointer }
:deep(.disc-color-swatch) { border: 1px solid var(--disc-option-color); border-radius: 6px; background: color-mix(in srgb, var(--disc-option-color) 10%, var(--paper)); color: var(--disc-option-color) }
:deep(.disc-color-input:checked + .disc-color-swatch) { background: var(--disc-option-color); color: var(--surface) }
:deep(.disc-color-input:focus-visible + .disc-color-swatch) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px }
:deep(.disc-color-input:disabled + .disc-color-swatch) { opacity: .45; cursor: not-allowed }
:deep(.disc-alias-panel) { background: var(--cream); border-radius: 8px }
:deep(.disc-columns), :deep(.stone-columns), :deep(.disc-number) { color: var(--ink-60) }
:deep(.sub-del) { border: none; border-radius: 8px; background: transparent; color: var(--ink-35); cursor: pointer }
:deep(.editor-panel .hint) { color: var(--ink-35) }

:deep(.avatar-notice) { color: var(--ink) }
:deep(.avatar-notice.err), .btn.danger, :deep(.editor-panel .btn.danger), :deep(.sub-del.danger) { color: var(--theme-danger-text, var(--rouge)) }

:deep(.editor-panel .btn) { border-radius: 8px; cursor: pointer; border: 0 }
:deep(.editor-panel .btn:disabled), :deep(.editor-body:disabled button) { opacity: .45; cursor: not-allowed }
:deep(.editor-panel .btn.ghost) { background: var(--paper); border: 1px solid var(--line); color: var(--ink) }
:deep(.editor-panel .btn.primary) { background: var(--tea); color: var(--on-strong) }
:deep(.editor-panel .hint), :deep(.editor-panel .field-error), :deep(.avatar-notice) { margin: 0; font-size: 12px; line-height: 1.65; overflow-wrap: anywhere }
:deep(.operator-editor-notice) { margin: 8px 16px; }
:deep(.adm-notice) { bottom: calc(90px + env(safe-area-inset-bottom)); }
</style>
<style scoped src="./operatorAdminDesktop.css"></style>
<style scoped src="./operatorAdminMobile.css"></style>
