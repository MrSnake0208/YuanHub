<template>
  <section v-if="visible" :id="eventId ? undefined : 'today-redeem-codes'" ref="card" class="today-redeem"
    :class="{ 'is-all-redeemed': allRedeemed, 'is-event-detail': eventId }" :tabindex="eventId ? undefined : -1" aria-label="兑换码" :aria-busy="loading">
    <component :is="eventId ? 'h3' : 'h2'" class="redeem-heading"><Ticket :size="20" aria-hidden="true" />兑换码</component>
    <TodayCardLoading :loading="loading" :has-snapshot="loaded" :rows="0" label="正在读取兑换码…" />
    <p v-if="available.length && !accountId" class="redeem-sign-in">{{ eventId && userId ? '选择' + game + '账号后可记录' : '登录并选择游戏账号后可记录' }}</p>
    <div v-if="readError" class="redeem-actions" :class="{ 'today-card-feedback': available.length }" role="alert">
      <span>兑换码读取失败</span><button type="button" :class="{ 'is-busy': loading }" aria-label="重试" :aria-busy="loading" :disabled="loading" @click="load"><span class="btn-label">重试</span><Loader2 v-if="loading" class="btn-spinner" :size="14" aria-hidden="true" /></button>
    </div>
    <template v-for="group in groups" :key="group.redeemed">
      <button v-if="group.redeemed && group.items.length" ref="foldButton" type="button" class="redeem-fold"
        :aria-expanded="expanded" aria-controls="today-redeemed-codes" @click="expanded = !expanded">
        {{ allRedeemed ? '已全部兑换' : '已兑换 ' + group.items.length + ' 个' }}
        <span class="sr-only">{{ expanded ? '，收起已兑换的码' : '，展开已兑换的码' }}</span>
        <ChevronDown :size="16" aria-hidden="true" />
      </button>
      <ul v-if="group.items.length" v-show="!group.redeemed || expanded" :id="group.redeemed ? 'today-redeemed-codes' : undefined" class="redeem-list">
        <li v-for="item in group.items" :key="item.id">
          <div class="redeem-code-line">
            <code>{{ item.code }}</code>
            <button class="redeem-copy" type="button" :aria-label="'复制兑换码 ' + item.code" @click="copyCode(item.code)">
              <span><Copy :size="15" aria-hidden="true" />复制</span>
            </button>
          </div>
          <p v-if="item.rewards" class="redeem-rewards">{{ item.rewards }}</p>
          <div class="redeem-meta">
            <div>
              <p :class="{ 'redeem-urgent': item.expire_at && Date.parse(item.expire_at) - now <= CALENDAR_ENDING_WINDOW_MS }">
                <span v-if="!game">{{ item.game }} · </span>
                <template v-if="item.expire_at">
                  <span v-if="Date.parse(item.expire_at) - now <= CALENDAR_ENDING_WINDOW_MS">即将过期 · </span>
                  <time :datetime="item.expire_at">{{ expiryFormat.format(new Date(item.expire_at)) }}</time> 截止（北京时间）
                </template>
                <template v-else>过期时间未知</template>
              </p>
              <router-link v-if="!eventId && calendarEnabled && item.event_id && item.event_date" class="redeem-event-link"
                :to="{ path: '/calendar', query: { game: item.game, view: 'month', date: item.event_date, event: item.event_id } }">查看关联活动</router-link>
            </div>
            <label v-if="item.redeemed != null" class="redeem-check">
              <input type="checkbox" :checked="item.redeemed" :disabled="pending.has(item.id)"
                :aria-label="item.code + ' 已兑换'" @change="toggle(item, $event.target.checked)">
              已兑换
            </label>
          </div>
        </li>
      </ul>
    </template>
    <p :class="notice ? 'redeem-feedback today-card-feedback' : 'sr-only skeleton-status'" role="status">{{ notice }}</p>
    <p v-if="actionError" class="redeem-feedback today-card-feedback" role="alert">{{ actionError }}</p>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { ChevronDown, Copy, Loader2, Ticket } from '@lucide/vue'
import { confirmDisplayedReads } from '../../api/readCache.js'
import { listRedeemCodes, setRedeemCodeRedeemed } from '../../api/redeemCodes.js'
import { FEATURE_KEYS, isFeatureEnabled } from '../../config/features.js'
import { CALENDAR_ENDING_WINDOW_MS, SERVER_TIME_ZONE } from '../../data/activityCalendar.js'
import { refreshAndroidActivityTodoWidget } from '../../platform/androidWidgetBridge.js'
import { ACCOUNT_GAMES } from '../../store/activeAccount.js'
import { copyText } from '../../utils/copyText.js'
import TodayCardLoading from './TodayCardLoading.vue'

const props = defineProps({ game: String, accountId: String, userId: String, eventId: String })
const emit = defineEmits(['highlight-state'])
const calendarEnabled = isFeatureEnabled(FEATURE_KEYS.ACTIVITY_CALENDAR)
const card = ref(null), foldButton = ref([])
const items = ref([]), expanded = ref(false), loading = ref(true), loaded = ref(false), readError = ref(false)
const notice = ref(''), actionError = ref('')
const pending = reactive(new Set())
const now = ref(Date.now())
const expiryFormat = new Intl.DateTimeFormat('zh-CN', {
  timeZone: SERVER_TIME_ZONE, year: 'numeric', month: 'numeric', day: 'numeric',
  hour: '2-digit', minute: '2-digit', hourCycle: 'h23'
})
const available = computed(() => items.value.filter(item => !item.expire_at || Date.parse(item.expire_at) > now.value))
const visible = computed(() => available.value.length > 0 || readError.value)
const groups = computed(() => props.eventId
  ? [{ redeemed: false, items: available.value }]
  : [false, true].map(redeemed => ({
    redeemed, items: available.value.filter(item => Boolean(item.redeemed) === redeemed)
  })))
const allRedeemed = computed(() => !props.eventId && !groups.value[0].items.length && groups.value[1].items.length > 0)
let read, expiryTimer, noticeTimer
let alive = true

async function load() {
  now.value = Date.now()
  if (read || pending.size) return
  const controller = new AbortController()
  read = controller
  loading.value = true
  try {
    const games = props.game ? [props.game] : ACCOUNT_GAMES
    const responses = await Promise.all(games.map(game => listRedeemCodes(game, {
      accountId: props.accountId, userId: props.userId, eventId: props.eventId, signal: controller.signal,
      onRevalidated: props.accountId && !props.eventId ? () => { if (alive && !controller.signal.aborted) void load() } : undefined
    })))
    if (read !== controller) return
    items.value = responses.flatMap(result => result.items)
    loaded.value = true
    now.value = Date.now()
    readError.value = false
  } catch {
    if (read === controller) readError.value = true
  } finally {
    if (read === controller) { read = null; loading.value = false }
  }
}

async function toggle(item, checked) {
  if (!await confirmDisplayedReads(props.accountId, ['redeem']) || !alive || !items.value.includes(item)) return
  if (pending.has(item.id)) return
  read?.abort()
  read = null
  loading.value = false
  const focused = document.activeElement
  pending.add(item.id)
  item.redeemed = checked
  actionError.value = ''
  await nextTick()
  if (alive && focused !== document.body && document.activeElement === document.body) {
    (foldButton.value[0] || card.value?.querySelector('.redeem-copy'))?.focus()
  }
  try {
    await setRedeemCodeRedeemed(item.id, props.accountId, checked, props.userId)
    refreshAndroidActivityTodoWidget()
  } catch (error) {
    if (!alive) return
    item.redeemed = !checked
    actionError.value = error?.message || '兑换状态保存失败，请重试'
  } finally {
    pending.delete(item.id)
  }
}

async function copyCode(code) {
  clearTimeout(noticeTimer)
  notice.value = ''
  actionError.value = ''
  try {
    await copyText(code)
    if (!alive) return
    notice.value = '已复制兑换码'
    noticeTimer = setTimeout(() => { notice.value = '' }, 2000)
  } catch {
    if (alive) actionError.value = '复制失败，请选中兑换码手动复制'
  }
}

watch([available, now], ([list]) => {
  clearTimeout(expiryTimer)
  const next = Math.min(...list.flatMap(item => {
    const expiry = Date.parse(item.expire_at)
    return [expiry - CALENDAR_ENDING_WINDOW_MS, expiry].filter(time => time > now.value)
  }))
  if (Number.isFinite(next)) expiryTimer = setTimeout(() => { now.value = Date.now() }, Math.min(next - Date.now() + 20, 2147483647))
})

if (!props.eventId) {
  watch(() => ({
    game: props.game, accountId: props.accountId, userId: props.userId,
    items: groups.value[0].items, now: now.value, loading: loading.value, error: readError.value, visible: visible.value
  }), state => emit('highlight-state', state), { immediate: true })
}
defineExpose({ reload: load })

function onVisible(event) {
  if (document.visibilityState === 'visible' && (event.type !== 'pageshow' || event.persisted)) void load()
}

onMounted(() => {
  void load()
  document.addEventListener('visibilitychange', onVisible)
  window.addEventListener('pageshow', onVisible)
})
onBeforeUnmount(() => {
  alive = false
  read?.abort()
  read = null
  clearTimeout(expiryTimer)
  clearTimeout(noticeTimer)
  document.removeEventListener('visibilitychange', onVisible)
  window.removeEventListener('pageshow', onVisible)
})
</script>

<style scoped>
.today-redeem { position: relative; min-width: 0; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); color: var(--ink); }
.today-redeem:not(.is-event-detail) { scroll-margin-block-start: 16px; }
.redeem-heading { display: flex; align-items: center; gap: 8px; margin: 0; color: var(--theme-strong-text, var(--tea)); font: 800 19px/1.5 var(--font-s); }
.today-redeem.is-all-redeemed { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; column-gap: 8px; padding-block: 8px; }
.is-all-redeemed > .redeem-heading { grid-area: 1 / 1; }
.is-all-redeemed > .redeem-fold { grid-area: 1 / 2; }
.is-all-redeemed > .redeem-list { grid-column: 1 / -1; }
.today-redeem.is-event-detail { margin-top: 12px; padding: 12px 0 0; border-width: 1px 0 0; border-radius: 0; background: transparent; }
.is-event-detail .redeem-heading { font: 700 14px/1.5 var(--font-b); }
.redeem-list { margin: 0; padding: 0; list-style: none; }
.redeem-list li { border-bottom: 1px solid var(--line); padding-block: 8px; }
.redeem-list li:last-child { border-bottom: 0; }
.redeem-code-line, .redeem-meta, .redeem-actions { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 4px 12px; }
.redeem-code-line code { flex: 1 1 12ch; overflow-wrap: anywhere; user-select: text; font: 650 15px/1.5 ui-monospace, monospace; }
.redeem-meta p, .redeem-rewards, .redeem-sign-in, .redeem-feedback { margin: 0; font-size: 13px; overflow-wrap: anywhere; white-space: pre-line; }
.redeem-sign-in { margin-top: 6px; }
.redeem-meta { margin-top: 4px; color: var(--ink-60); }
.redeem-meta > div { min-width: 0; }
.redeem-event-link { display: inline-flex; align-items: center; min-height: var(--control-h-sm); color: var(--theme-strong-text, var(--tea)); font-size: 13px; }
.redeem-urgent { color: var(--theme-danger-text, var(--rouge)); font-weight: 700; }
.redeem-check { display: inline-flex; align-items: center; gap: 5px; min-height: var(--control-h-sm); color: var(--ink); font-size: 13px; }
.redeem-copy span, .redeem-fold, .redeem-actions button {
  display: inline-flex; align-items: center; gap: 5px; padding-inline: 10px;
  border: 1px solid var(--line); border-radius: 6px; background: var(--cream);
  color: var(--theme-strong-text, var(--tea)); cursor: pointer;
}
.redeem-copy { display: inline-grid; place-items: center; min-height: 44px; min-width: 44px; border: 0; padding: 0; background: transparent; cursor: pointer; }
.redeem-copy span { min-height: var(--control-h-sm); }
.redeem-fold { justify-content: space-between; width: 100%; min-height: var(--control-h); }
.redeem-list + .redeem-fold { margin-top: 4px; }
.redeem-fold[aria-expanded="true"] svg { transform: rotate(180deg); }
.redeem-actions { margin-top: 6px; font-size: 13px; }
.redeem-actions button { min-height: var(--control-h-sm); }
.redeem-feedback { margin-top: 6px; }
.redeem-feedback:empty { margin: 0; }
.redeem-feedback[role="alert"] { color: var(--theme-danger-text, var(--rouge)); }
</style>
<style scoped src="./todayRedeemDesktop.css"></style>
<style scoped src="./todayRedeemMobile.css"></style>
