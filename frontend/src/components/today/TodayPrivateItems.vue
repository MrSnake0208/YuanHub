<template>
  <section v-if="visible && (!hideEmpty || !identity || !accountId || error || items.length)" class="today-private-items" aria-labelledby="today-private-title" :aria-busy="loading">
    <header class="private-heading">
      <h2 id="today-private-title"><NotebookPen :size="18" aria-hidden="true" /> 私人安排</h2>
      <router-link :to="calendarTo()">{{ empty ? '去添加' : '查看全部' }}</router-link>
    </header>
    <p class="private-hint private-scope" title="进行中及未来 7 天的私人安排"><span v-if="items.length">{{ items.length }} 项事项 · </span>仅当前账号可见</p>
    <p v-if="!identity || !accountId">登录并选择游戏账号后，可查看自己的事项与备注。</p>
    <template v-else>
      <TodayCardLoading :loading="loading" :has-snapshot="loaded" :rows="0" label="正在读取私人事项…" />
      <p v-if="loading && !loaded && !error" class="skeleton-fill" aria-hidden="true">&nbsp;</p>
      <div v-if="error" class="private-error" :class="{ 'today-card-feedback': items.length }" role="alert">
        <p>{{ error }}</p>
        <p v-if="items.length" class="private-hint">下方保留上次读取内容。</p>
        <button v-if="!denied" type="button" :disabled="loading" @click="load(true)">重试读取</button>
      </div>
      <p v-if="empty">还没有私人事项。</p>
      <ul v-if="items.length" class="private-list">
        <li v-for="item in items.slice(0, 2)" :key="item.id">
          <time class="private-date" :datetime="item.start_date"><strong>{{ item.start_date.slice(5).replace('-', '/') }}</strong><span>{{ item.start_time || '全天' }}</span></time>
          <div class="private-body">
            <router-link class="private-title" :to="calendarTo(item)">{{ item.title }}</router-link>
            <p v-if="item.end_date !== item.start_date" class="private-hint">{{ calendarRangeLabel(item) }}</p>
            <p v-if="item.note" class="private-note">{{ item.note.length > 80 ? item.note.slice(0, 80) + '…' : item.note }}</p>
          </div>
        </li>
      </ul>
      <p v-if="items.length > 2" class="private-hint">还有 {{ items.length - 2 }} 项。</p>
    </template>
  </section>
</template>

<script setup>
import { calendarResumeDue, revalidatePrivateCalendar, useCalendarRefresh } from '@/composables/useCalendarRefresh.js'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { NotebookPen } from '@lucide/vue'
import { auth } from '../../store/auth.js'
import { listTodayPrivateItems } from '../../api/calendarPrivateItems.js'
import { CALENDAR_PRIVATE_ITEMS_UPDATED, privateCalendarItem } from '../../data/calendarPrivateItems.js'
import { addCalendarDays, calendarRangeLabel, millisecondsUntilServerMidnight, serverToday } from '../../data/activityCalendar.js'
import TodayCardLoading from './TodayCardLoading.vue'

const props = defineProps({ readEnabled: { type: Boolean, default: true }, accountId: { type: String, default: '' }, game: { type: String, default: '' }, hideEmpty: Boolean, visible: { type: Boolean, default: true } })
const emit = defineEmits(['highlight-state'])
const identity = computed(() => auth.isLoggedIn ? auth.userInfo?.id || '' : '')
const key = computed(() => JSON.stringify([identity.value, props.accountId, props.game]))
const items = ref([]), loading = ref(false), error = ref(''), denied = ref(false)
const loaded = ref(false)
const empty = computed(() => loaded.value && !error.value && !items.value.length)
let generation = 0, timer = null, lastVisible = 0, lastLoadedDay = ''
function calendarTo(item) {
  return { path: '/calendar', query: { scope: 'mine', task: 'todo', game: props.game, view: 'list', date: item && item.start_date > serverToday() ? item.start_date : serverToday(), ...(item ? { event: item.id } : {}) } }
}
let readDeferred = false
async function load(fresh = false) {
  if (!props.readEnabled) { readDeferred = true; return }
  readDeferred = false
  if (!identity.value || !props.accountId || denied.value) return
  const token = ++generation, account = { id: props.accountId, game: props.game }
  const from = serverToday(), to = addCalendarDays(from, 7)
  lastVisible = Date.now()
  lastLoadedDay = from
  clearTimeout(timer)
  loading.value = true
  try {
    const result = await listTodayPrivateItems(account.id, from, identity.value, fresh ? undefined : () => { if (token === generation) void load() }, fresh)
    if (token !== generation) return
    const values = Array.isArray(result?.items) ? result.items.map(value => privateCalendarItem(value, account)) : null
    if (!values || values.some(value => !value)) throw new Error('私人事项读取结果不完整，请重试。')
    items.value = values.filter(item => item.end_date >= from && item.start_date <= to)
      .sort((a, b) => a.start_date.localeCompare(b.start_date) || (a.start_time || '').localeCompare(b.start_time || '') || a.id.localeCompare(b.id))
    loaded.value = true
    error.value = ''
  } catch (err) {
    if (token !== generation) return
    if ([401, 403].includes(err?.status) || err?.status === 404 && err?.code === 'account_not_found') {
      items.value = []; denied.value = true
      error.value = '身份、权限或账号已失效，请重新登录或选择账号。'
    } else error.value = err?.message || '私人事项暂时无法读取，请重试。'
  } finally {
    if (token === generation) {
      loading.value = false
      if (!denied.value) timer = setTimeout(load, serverToday() === from ? millisecondsUntilServerMidnight() + 100 : 0)
    }
  }
}
watch(() => props.readEnabled, needed => {
  if (needed && (readDeferred || Date.now() - lastVisible >= 30_000)) void load()
})
watch(key, () => {
  generation++; clearTimeout(timer)
  items.value = []; loaded.value = false; loading.value = false; error.value = ''; denied.value = false; lastLoadedDay = ''
  void load()
}, { immediate: true, flush: 'sync' })
watch(() => ({ context: key.value, items: items.value, loading: loading.value, error: error.value, denied: denied.value }), state => emit('highlight-state', state), { immediate: true, deep: true, flush: 'sync' })
defineExpose({ reload: load })
const flushChanged = useCalendarRefresh('calendar_private_items_changed', CALENDAR_PRIVATE_ITEMS_UPDATED,
  () => identity.value, () => props.accountId, () => key.value,
  () => { generation++; clearTimeout(timer) }, load)
function refresh(event) {
  if (document.visibilityState === 'hidden' || flushChanged()) return
  if (!props.readEnabled) { readDeferred = true; return }
  const crossedDay = Boolean(lastLoadedDay && lastLoadedDay !== serverToday())
  if (!calendarResumeDue(props.accountId, lastVisible, crossedDay)) return
  revalidatePrivateCalendar(event, identity.value, props.accountId)
  void load()
}
onMounted(() => { document.addEventListener('visibilitychange', refresh); window.addEventListener('pageshow', refresh) })
onBeforeUnmount(() => {
  generation++; clearTimeout(timer)
  document.removeEventListener('visibilitychange', refresh); window.removeEventListener('pageshow', refresh)
})
</script>

<style scoped>
.today-private-items { position: relative; border: 1px solid var(--line); background: var(--cream); color: var(--ink); }
h2 { color: var(--theme-strong-text, var(--tea)); font: 900 20px/1.5 var(--font-s); }
p { line-height: 1.7; }
.private-hint { color: var(--ink-60); }
.private-list { list-style: none; }
.private-list li { border-top: 1px solid var(--line); }
.private-note { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
a, button { color: var(--theme-strong-text, var(--tea)); font-weight: 700; }
.private-heading a { font-size: 12px; font-weight: 500; text-decoration: none; }
.private-heading a:hover { text-decoration: underline; }
.private-error { color: var(--theme-danger-text, var(--rouge)); }
button { border: 1px solid var(--line); background: var(--cream); cursor: pointer; }
button:disabled { opacity: .6; cursor: wait; }
a:focus-visible, button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
</style>
<style scoped src="./todayPrivateItemsDesktop.css"></style>
<style scoped src="./todayPrivateItemsMobile.css"></style>
