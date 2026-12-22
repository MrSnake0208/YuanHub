<template>
  <header class="today-lobby">
    <div class="wrap lobby-wrap">
      <div class="lobby-header">
        <div class="lobby-heading">
          <h1>{{ title }}</h1>
          <time :datetime="dateTime" title="日历日期以北京时间为准">{{ dateLabel }}</time>
        </div>
        <div v-if="$slots.default" class="lobby-context"><slot /></div>
        <div v-if="$slots.actions" class="lobby-actions"><slot name="actions" /></div>
        <div v-if="$slots.utilities" class="lobby-utilities"><slot name="utilities" /></div>
      </div>
      <div class="lobby-scene" :class="{ 'is-guest': !showDutyCompanion }">
        <div class="lobby-copy">
          <p class="lobby-greeting">{{ greeting }}，殿下</p>
          <p v-if="reserveStatusRow || status" class="lobby-status-row" role="status">
            <span v-if="statusLoading" class="lobby-status">
              <span class="skeleton-fill lobby-status-skeleton" aria-hidden="true"></span>
              <span class="sr-only skeleton-status">正在为你整理当前账号状态…</span>
            </span>
            <span v-else-if="status" class="lobby-status">{{ status }}</span>
          </p>
          <div v-if="showDutyCompanion" class="lobby-duty">
            <span v-if="companion"><strong>{{ companion.name }}</strong> · 值守中</span>
            <template v-else>
              <span class="skeleton-fill duty-placeholder" aria-hidden="true"></span>
              <span class="sr-only skeleton-status" role="status">正在读取值守密探…</span>
            </template>
            <button type="button" aria-haspopup="dialog" @click="openPicker">更换值守</button>
          </div>
          <p v-if="showDutyCompanion && saveNotice" class="lobby-save-notice today-card-feedback" role="status">{{ saveNotice }}</p>
        </div>
        <div v-if="showDutyCompanion && companion" class="lobby-portrait">
          <OperatorImage v-if="!imageFailed" :key="companion.id" portrait contain :position-y="0" :operator-id="companion.id" :src="resolveOperatorPortrait(companion.id, companion)" :alt="companion.name + '的值守立绘'" width="480" height="350" @error="imageFailed = true" />
          <p v-else class="lobby-art-error">立绘暂未加载<br />可以更换值守</p>
        </div>
      </div>
    </div>
  </header>

  <Teleport v-if="showDutyCompanion" to="body">
    <div v-if="pickerOpen" class="modal-mask" v-on="backdropClose">
      <section ref="panel" class="duty-picker" role="dialog" aria-modal="true" aria-labelledby="duty-picker-title" aria-describedby="duty-picker-note" :aria-busy="catalogLoading" tabindex="-1">
        <header class="duty-picker-heading">
          <h2 id="duty-picker-title">更换值守密探</h2>
          <button type="button" class="touch-target" aria-label="关闭值守选择" @click="closePicker"><X :size="20" aria-hidden="true" /></button>
        </header>
        <div class="duty-rotation">
          <button type="button" class="duty-switch touch-target" role="switch" :aria-checked="rotation.on" @click="saveRotation({ ...rotation, on: !rotation.on })">
            <span class="duty-switch-track" aria-hidden="true"></span>随机轮换
          </button>
          <span role="status">{{ rotation.on && (!game || catalog) ? '已选 ' + rotationPool.length + ' 位' : '' }}</span>
        </div>
        <p id="duty-picker-note">{{ rotation.on ? '每次进入随机选一位，没勾选就用固定值守。' : '选定一位陪你看今日事项，选择会保留在此浏览器。' }}</p>
        <label class="duty-search-label" for="duty-search-input">选择值守密探</label>
        <div class="duty-search">
          <Search :size="17" aria-hidden="true" />
          <input id="duty-search-input" ref="searchInput" v-model="query" type="search" placeholder="名字、拼音或首字母" autocomplete="off" />
        </div>
        <p v-if="catalogError && game" class="duty-result-count" role="alert">密探目录读取失败：{{ catalogError }} <button type="button" class="duty-retry" @click="loadCatalog">重试</button></p>
        <p v-else-if="rotationChanged && saveNotice" class="duty-result-count lobby-save-notice" role="status">{{ saveNotice }}</p>
        <p v-else class="duty-result-count" role="status">{{ game && !catalog ? '' : candidates.length + ' 位可选' }}</p>
        <TodayCardLoading :loading="catalogLoading" :has-snapshot="!!catalog" :rows="0" label="正在读取密探目录…" />
        <div v-if="catalogLoading && game && !catalog" class="skeleton-list" aria-hidden="true"><div v-for="row in 3" :key="row" class="skeleton-fill"></div></div>
        <div v-else class="duty-candidates">
          <button v-for="entry in candidates" :key="entry.id" type="button" :aria-label="'选择' + entry.name + '值守'" :aria-pressed="selectedIds.has(entry.id)" @click="selectCompanion(entry.id)">
            <span>{{ entry.name }}</span>
            <Check :size="16" aria-hidden="true" />
          </button>
          <p v-if="!candidates.length && !(game && (catalogLoading || catalogError))">没有找到密探，试试名字或拼音。</p>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import TodayCardLoading from './TodayCardLoading.vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Check, Search, X } from '@lucide/vue'
import { operatorAgents } from '../../store/operatorCatalog.js'
import { agentMatchesGame } from '../../data/inventory/agentManifest.js'
import { getOperatorCatalog } from '../../api/operator.js'
import OperatorImage from '@/components/operator/OperatorImage.vue'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'
import { matchesOperatorSearch } from '../../utils/operatorFilters.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { calendarDateLabel, serverToday } from '../../data/activityCalendar.js'

const props = defineProps({ title: { type: String, default: '今日一览' }, ownerId: { type: String, default: '' }, status: { type: String, required: true }, reserveStatusRow: Boolean, statusLoading: Boolean, game: { type: String, default: '' } })
// 展示与候选均以密探图鉴为准，本地目录只作首屏兜底；本页自己加载图鉴时，store 会同步同一份数据。
const localRoster = computed(() => operatorAgents.value.filter(entry => entry.portraitLink || resolveOperatorPortrait(entry.id, entry)))
const catalog = ref(null), catalogLoading = ref(false), catalogError = ref('')
const roster = computed(() => (catalog.value || (props.game ? [] : localRoster.value))
  .filter(entry => (entry.portraitLink || resolveOperatorPortrait(entry.id, entry)) && agentMatchesGame(entry, props.game)))
const defaultCompanion = computed(() => localRoster.value.find(entry => entry.id === 'char_014_achan') || { id: 'char_014_achan', name: '阿蝉' })
const showDutyCompanion = computed(() => !!props.ownerId)
const owner = computed(() => props.ownerId ? 'user:' + props.ownerId : 'guest')
const storageKey = computed(() => 'yh_today_companion:' + owner.value)
const rotationKey = computed(() => 'yh_today_companion_rotation:' + owner.value)
const rotationLastKey = computed(() => 'yh_today_companion_rotation_last:' + owner.value)
const fixedId = ref(null), rotatedId = ref(null), rotationPending = ref(false)
const rotation = ref({ on: false, ids: [] }), rotationChanged = ref(false)
let lastRotationId
const pickerOpen = ref(false), query = ref(''), saveNotice = ref(''), imageFailed = ref(false)
const panel = ref(null), searchInput = ref(null), now = ref(new Date())
const fixedCompanion = computed(() => roster.value.find(entry => entry.id === (fixedId.value || defaultCompanion.value.id)) || defaultCompanion.value)
const companion = computed(() => rotationPending.value && !catalogError.value
  ? null
  : roster.value.find(entry => entry.id === rotatedId.value) || fixedCompanion.value)
const selectedIds = computed(() => new Set(rotation.value.on ? rotation.value.ids : [fixedCompanion.value.id]))
const rotationPool = computed(() => roster.value.filter(entry => rotation.value.ids.includes(entry.id)))
const candidates = computed(() => roster.value.filter(entry => matchesOperatorSearch(entry, query.value)))
const greeting = computed(() => {
  const hour = now.value.getHours()
  return hour < 6 ? '夜深了' : hour < 11 ? '早上好' : hour < 14 ? '中午好' : hour < 18 ? '下午好' : '晚上好'
})
const dateTime = computed(() => serverToday(now.value))
const dateLabel = computed(() => calendarDateLabel(dateTime.value))

const beginOperators = useCatalogUpdates('operator', data => {
  if (!Array.isArray(data?.operators)) throw new Error('目录数据不完整')
  catalog.value = data.operators
})

watch(storageKey, () => {
  pickerOpen.value = false
  saveNotice.value = ''
  imageFailed.value = false
  fixedId.value = null
  rotatedId.value = null
  rotation.value = { on: false, ids: [] }
  rotationChanged.value = false
  lastRotationId = null
  try { fixedId.value = localStorage.getItem(storageKey.value) } catch { /* 无法读取时沿用默认值守。 */ }
  try {
    lastRotationId = localStorage.getItem(rotationLastKey.value)
    const saved = JSON.parse(localStorage.getItem(rotationKey.value))
    if (typeof saved?.on === 'boolean' && Array.isArray(saved.ids) && saved.ids.every(id => typeof id === 'string')) {
      rotation.value = { on: saved.on, ids: saved.ids }
    }
  } catch { /* 损坏或不可读的设置按未开启处理。 */ }
  applyRotation()
}, { immediate: true })
watch(() => props.game, game => { if (game && !catalog.value) loadCatalog() }, { immediate: true })
watch([catalog, () => props.game], () => {
  if (rotationPending.value && !rotationChanged.value) applyRotation()
})
watch(companion, () => { imageFailed.value = false })
useModalFocus(pickerOpen, panel, { initialFocus: () => searchInput.value, onEscape: closePicker })

async function loadCatalog() {
  if (catalogLoading.value) return
  const acceptOperators = beginOperators()
  catalogLoading.value = true
  catalogError.value = ''
  try {
    const data = await getOperatorCatalog()
    acceptOperators(data)
  } catch (error) {
    catalogError.value = error?.message || '请稍后重试'
  } finally {
    catalogLoading.value = false
  }
}
function openPicker() { query.value = ''; pickerOpen.value = true }
function closePicker() {
  pickerOpen.value = false
  if (!rotationChanged.value) return
  rotationChanged.value = false
  applyRotation(true)
}
function applyRotation(keepCurrent = false) {
  if (!rotation.value.on || !rotation.value.ids.length) {
    rotationPending.value = false
    rotatedId.value = null
    return
  }
  if (props.game && !catalog.value) {
    // 等可用目录再抽，避免先显示默认立绘。
    rotationPending.value = true
    return
  }
  const currentId = keepCurrent ? companion.value?.id : null
  rotationPending.value = false
  const pool = rotationPool.value
  if (keepCurrent && pool.some(entry => entry.id === currentId)) {
    rotatedId.value = currentId
  } else {
    const previousId = keepCurrent ? currentId : lastRotationId
    const choices = pool.length > 1 ? pool.filter(entry => entry.id !== previousId) : pool
    rotatedId.value = choices.length ? choices[Math.floor(Math.random() * choices.length)].id : null
  }
  if (!rotatedId.value || rotatedId.value === lastRotationId) return
  lastRotationId = rotatedId.value
  try {
    localStorage.setItem(rotationLastKey.value, lastRotationId)
  } catch {
    saveNotice.value ||= '本次轮换记录暂时无法保存。'
  }
}
function saveRotation(next) {
  rotation.value = next
  rotationChanged.value = true
  try {
    localStorage.setItem(rotationKey.value, JSON.stringify(next))
    saveNotice.value = ''
  } catch {
    saveNotice.value = '轮换设置本次有效，暂时无法保存。'
  }
}
function selectCompanion(id) {
  if (!roster.value.some(entry => entry.id === id)) return
  if (rotation.value.on) {
    const ids = selectedIds.value.has(id) ? rotation.value.ids.filter(value => value !== id) : [...rotation.value.ids, id]
    saveRotation({ on: true, ids })
    return
  }
  fixedId.value = id
  imageFailed.value = false
  try {
    localStorage.setItem(storageKey.value, id)
    saveNotice.value = ''
  } catch {
    saveNotice.value = '已更换，本次选择暂时无法保存。'
  }
  closePicker()
}
let clock = null
function updateTime() { now.value = new Date() }
function onVisible() { if (document.visibilityState === 'visible') updateTime() }
onMounted(() => {
  clock = setInterval(updateTime, 60000)
  document.addEventListener('visibilitychange', onVisible)
  window.addEventListener('pageshow', updateTime)
})
onBeforeUnmount(() => {
  clearInterval(clock)
  document.removeEventListener('visibilitychange', onVisible)
  window.removeEventListener('pageshow', updateTime)
})
const backdropClose = useBackdropClose(closePicker)
</script>

<style scoped>
/* 刻意共享的字段外观，不持有双端布局。 */

.today-lobby { border-bottom: 1px solid var(--line); background: linear-gradient(110deg, var(--surface), color-mix(in srgb, var(--cream) 90%, transparent)); color: var(--ink); }
.lobby-heading h1 { color: var(--theme-strong-text, var(--tea)); font: 900 14px/1.5 var(--font-s); letter-spacing: .08em; }
.lobby-heading time { color: var(--ink-60); line-height: 1.5; }
.lobby-greeting { color: var(--theme-strong-text, var(--tea)); font: 900 clamp(21px, 5.5vw, 26px)/1.5 var(--font-s); }
.lobby-status-row { margin-top: 3px; min-block-size: 1.7em; font-size: 12px; line-height: 1.7; overflow-wrap: anywhere; }
.lobby-status-skeleton { display: inline-block; inline-size: min(8em, 100%); block-size: 1em; vertical-align: middle; }
.lobby-duty { line-height: 1.6; }
.duty-placeholder { width: min(100%, 6em); height: 1em; }
.lobby-duty strong { font-weight: 750; }
.lobby-duty button { border: 0; border-bottom: 1px solid var(--line); background: transparent; color: var(--theme-strong-text, var(--tea)); font: 700 12px/1.5 var(--font-b); cursor: pointer; }
.lobby-duty button:hover { color: var(--theme-accent-text, var(--accent-strong)); border-color: currentColor; }
.lobby-save-notice { color: var(--theme-danger-text, var(--rouge)); line-height: 1.6; }
.lobby-portrait { pointer-events: none; }
/* 遮罩相交只淡化边缘，人物中心保持清晰。 */
.lobby-portrait:has(img) {
  -webkit-mask-image: linear-gradient(to right, transparent, #000 14%, #000 90%, transparent), linear-gradient(to bottom, #000 82%, transparent);
  mask-image: linear-gradient(to right, transparent, #000 14%, #000 90%, transparent), linear-gradient(to bottom, #000 82%, transparent);
  -webkit-mask-composite: source-in;
  mask-composite: intersect;
}
.lobby-art-error { color: var(--ink-60); line-height: 1.8; }
.duty-picker { border: 1px solid var(--line); background: var(--surface); color: var(--ink); }
.duty-picker-heading h2 { font: 900 22px/1.5 var(--font-s); }
.duty-picker-heading button { border: 0; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.duty-switch { border: 0; background: transparent; color: var(--theme-strong-text, var(--tea)); font: 700 14px/1.5 var(--font-b); cursor: pointer; }
.duty-switch-track { display: flex; align-items: center; width: 32px; height: 18px; padding: 2px; border: 1px solid currentColor; border-radius: 999px; }
.duty-switch-track::before { content: ""; width: 12px; height: 12px; border-radius: 50%; background: currentColor; }
.duty-switch[aria-checked="true"] .duty-switch-track { justify-content: flex-end; background: var(--tea); color: var(--on-strong); border-color: var(--tea); }
#duty-picker-note, .duty-result-count { color: var(--ink-60); line-height: 1.7; }
.duty-result-count.lobby-save-notice { color: var(--theme-danger-text, var(--rouge)); }
.duty-result-count { min-block-size: 1.6em; }
.duty-picker { position: relative; }
.duty-search { border: 1px solid var(--line); background: var(--cream); }
.duty-search-label { color: var(--theme-strong-text, var(--tea)); font: 700 13px/1.5 var(--font-b); }
.duty-search input { border: 0; background: transparent; color: var(--ink); font: 14px var(--font-b); }
.duty-retry { border: 0; background: transparent; color: var(--theme-strong-text, var(--tea)); text-decoration: underline; cursor: pointer; }
.duty-candidates button { border: 1px solid var(--line); background: var(--surface); color: var(--theme-strong-text, var(--tea)); font: 700 14px/1.5 var(--font-b); cursor: pointer; }
.duty-candidates button:hover, .duty-candidates button[aria-pressed="true"] { background: var(--cream); border-color: var(--tea); }
.duty-candidates button[aria-pressed="false"] svg { visibility: hidden; }
.duty-candidates > p { line-height: 1.7; }
button:focus-visible { outline: 2px solid var(--accent-strong); outline-offset: 3px; }
</style>
<style scoped src="./todayLobbyDesktop.css"></style>
<style scoped src="./todayLobbyMobile.css"></style>
