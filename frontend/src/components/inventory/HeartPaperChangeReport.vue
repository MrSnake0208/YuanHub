<template>
  <section class="hp-report" aria-labelledby="hp-title">
    <header class="report-heading">
      <div class="report-heading-copy"><span>周期获得账簿</span><h2 id="hp-title">心纸变化</h2></div>
      <slot name="actions" />
    </header>

    <div v-if="loading" class="report-state report-loading" role="status" aria-live="polite">
      <span class="loading-seal" aria-hidden="true">簿</span><span>正在读取心纸库存记录…</span>
    </div>
    <div v-else-if="error" class="report-state" role="alert">
      <p>{{ error }}</p>
      <p>心纸库存记录读取失败，请重试；读取失败不代表没有扫描。</p>
      <button type="button" class="act-btn" @click="$emit('retry')">重试读取</button>
    </div>
    <div v-else-if="!truncated && !scannedDays" class="report-state report-empty" role="status">
      <strong>本期没有心纸库存记录</strong>
      <p>心纸变化比较 MaaYuan 背包扫描或手动盘点的前后两次持有数。只录入奖励不会出现在这里，按奖励来源看请到「据点收获统计」。</p>
      <div class="report-empty-actions">
        <slot name="empty-actions" />
      </div>
    </div>

    <template v-else>
      <p v-if="truncated" class="report-state" role="status">流水超过 5,000 条，以下仅统计已加载记录，基准和变化可能不完整。</p>
      <p v-if="!scannedDays" class="report-state" role="status">已加载流水中没有本期心纸库存记录。</p>
      <template v-else>
        <div class="scope-bar" role="group" aria-label="统计范围">
          <button v-for="option in scopes" :key="option.id" type="button" :aria-pressed="scope === option.id" @click="setScope(option.id)">
            {{ option.label }}<small>{{ option.id === 'favorites' && (favoriteLoading || favoriteError) ? '—' : option.count }}</small>
          </button>
        </div>

        <div v-if="scope === 'favorites' && favoriteLoading" class="report-state" role="status">正在读取特别关注…</div>
        <div v-else-if="scope === 'favorites' && favoriteError" class="report-state" role="alert">
          <p>{{ favoriteError }}</p>
          <button type="button" class="act-btn" @click="$emit('retry-favorites')">重试读取</button>
        </div>
        <p v-else-if="scope !== 'all' && !agentStats.length" class="report-state" role="status">该范围内没有密探的心纸记录。</p>
        <template v-else>
          <div class="hp-summary">
            <article class="summary-main">
              <h3>本期攒下</h3>
              <strong :class="{ 'is-saved': totals.comparable }">{{ totals.comparable ? '+' + number(totals.saved) : '—' }}<i v-if="totals.comparable">张</i></strong>
              <small v-if="!totals.comparable">需要至少两次记录才能比较</small>
              <small v-else-if="totals.used" class="is-used"><span class="star" aria-hidden="true">✦</span> 用于养成 {{ number(totals.used) }} 张 · {{ totals.usedAgents }} 位密探</small>
              <small v-else>本期没有用掉心纸</small>
            </article>
            <article>
              <h3>当前持有</h3>
              <strong>{{ totals.holdingAgents ? number(totals.holding) : '—' }}<i v-if="totals.holdingAgents">张</i></strong>
              <small>{{ totals.holdingAgents }} 位密探 · 记录于 {{ md(latestDay) }}</small>
            </article>
            <article>
              <h3>扫描记录</h3>
              <strong>{{ scannedDays }}<i>/ {{ dayRows.length }} 天</i></strong>
              <small>{{ dayRows.length - scannedDays ? (dayRows.length - scannedDays) + ' 天未更新，不按零处理' : '每天都有记录' }}</small>
            </article>
          </div>

          <p v-if="coverageNotes.length" class="hp-notice" role="status">
            <template v-for="(note, i) in coverageNotes" :key="note">{{ i ? '；' : '' }}{{ note }}</template>。
          </p>
          <details class="explanation">
            <summary>统计口径</summary>
            <p>每位密探每天只取最后一次记录到的心纸数量，再比较相邻记录日：变多计入「攒下」，变少计入「用于养成」，两者分开累计、不相互抵扣。心纸减少多为升星、觉醒等养成，但系统只看到数量变化，无法确认具体用途。每一次比较只看两次记录间的差值；期间若既攒下又用掉，无法分开辨认。来源（派遣、行囊、活动等）无法区分，按来源看请到「据点收获统计」。</p>
            <p v-if="totals.comparable">对账：本期库存净变化 {{ signed(totals.saved - totals.used) }} 张 = 攒下 {{ number(totals.saved) }} − 用掉 {{ number(totals.used) }}。</p>
          </details>

          <div class="view-heading">
            <h3 class="range-title">{{ md(range.from) }} 至 {{ md(range.to) }}</h3>
            <div class="view-switch" role="group" aria-label="心纸变化展示方式">
              <button v-for="option in views" :key="option.id" type="button" :aria-pressed="view === option.id" @click="view = option.id">{{ option.label }}</button>
            </div>
          </div>

          <template v-if="view === 'day'">
            <div class="calendar-wrap">
              <div class="weekdays"><span v-for="d in ['日', '一', '二', '三', '四', '五', '六']" :key="d">{{ d }}</span></div>
              <div class="calendar">
                <div v-for="n in calendarOffset" :key="'b' + n" class="day blank" aria-hidden="true"></div>
                <button v-for="d in dayRows" :key="d.day" type="button" class="day" :class="['is-' + d.kind, { 'is-range-start': d.day === range.from, 'has-used': d.used }]" :aria-pressed="selectedDay === d.day" :aria-label="d.aria" @click="selectedDay = d.day">
                  <time :datetime="d.day">{{ d.label }}</time>
                  <template v-if="d.kind === 'change'">
                    <b v-if="d.saved" class="is-saved">+{{ d.saved }}</b>
                    <small v-if="d.used" class="day-used"><span aria-hidden="true">✦</span><span class="used-word">用掉 </span>{{ d.used }}</small>
                    <span v-if="d.stickers.length" class="day-top" aria-hidden="true">
                      <span v-for="a in d.stickers" :key="a.id" class="sticker" :class="{ 'is-used': a.used }">
                        <img class="xinzhi-icon" :data-rarity="a.rarity" :src="xinzhiIconUrl(a.id)" alt="" width="20" height="20" loading="lazy" />
                      </span>
                    </span>
                  </template>
                  <span v-else class="day-state">{{ d.stateText }}</span>
                  <small v-if="d.gapFrom" class="day-gap">较 {{ md(d.gapFrom) }}</small>
                </button>
              </div>
            </div>
            <div v-if="selectedDayRow" class="day-detail" aria-live="polite">
              <h4>{{ md(selectedDayRow.day) }} · {{ selectedDayRow.kind === 'change' || selectedDayRow.kind === 'zero' ? dayComparisonLabel : selectedDayRow.kind === 'stale' ? '未更新' : selectedDayRow.stateText }}</h4>
              <p v-if="selectedDayRow.kind === 'stale'">当天没有心纸库存记录，变化会算在下一次记录日。</p>
              <p v-else-if="selectedDayRow.kind === 'base'">当天记录作为后续比较的基准，暂无可比较的前次记录。</p>
              <p v-else-if="selectedDayRow.kind === 'zero'">当天可比较的心纸记录没有变化。</p>
              <template v-else>
                <p v-if="selectedDayRow.saved >= 10000 || selectedDayRow.used >= 10000">
                  攒下 {{ number(selectedDayRow.saved) }} 张 · 用掉 {{ number(selectedDayRow.used) }} 张
                </p>
                <ul v-if="selectedDayRow.uses.length" class="day-changes">
                  <li v-for="c in selectedDayRow.uses" :key="c.id" class="is-used">
                    <img class="xinzhi-icon" :data-rarity="c.rarity" :src="xinzhiIconUrl(c.id)" alt="" width="24" height="24" loading="lazy" />
                    <span>{{ c.name }}<small v-if="c.gapFrom && selectedDayRow.previousDays.length > 1"> · 较 {{ md(c.gapFrom) }}</small></span><b><span aria-hidden="true">✦ </span>用掉 {{ c.amount }}</b>
                  </li>
                </ul>
                <ul v-if="selectedDayRow.gains.length" class="day-changes">
                  <li v-for="c in selectedDayRow.gains" :key="c.id">
                    <img class="xinzhi-icon" :data-rarity="c.rarity" :src="xinzhiIconUrl(c.id)" alt="" width="24" height="24" loading="lazy" />
                    <span>{{ c.name }}<small v-if="c.gapFrom && selectedDayRow.previousDays.length > 1"> · 较 {{ md(c.gapFrom) }}</small></span><b class="is-saved">+{{ c.amount }}</b>
                  </li>
                </ul>
              </template>
              <p v-if="selectedDayRow.source" class="detail-source">记录来源：{{ selectedDayRow.source }}</p>
            </div>
            <div class="calendar-legend" aria-label="记录状态说明"><span><b class="is-saved">+12</b> 当天攒下</span><span><b class="is-used">✦ 用掉</b> 用于养成，金框为当天用掉心纸的密探</span><span>未更新：当天没有记录，不代表零变化</span><span>较 x/x：跨越未更新日期的变化</span></div>
          </template>

          <ol v-else class="week-list">
            <li v-for="w in weekRows" :key="w.start">
              <div class="week-label"><b>{{ md(w.start) }} – {{ md(w.end) }}</b><small>记录 {{ w.scanned }}/{{ w.days }} 天{{ w.partial ? ' · 本期内' : '' }}</small></div>
              <div class="week-bar" aria-hidden="true"><span class="bar-saved" :style="{ width: barWidth(w.saved) }"></span></div>
              <div class="week-values">
                <b :class="{ 'is-saved': w.saved }">{{ w.comparable ? '+' + w.saved : '—' }}</b>
                <small v-if="w.used" class="is-used"><span aria-hidden="true">✦</span> 用掉 {{ w.used }}</small>
                <small v-else-if="!w.scanned">本周无记录</small>
                <small v-else-if="!w.comparable">仅有基准</small>
              </div>
              <span class="week-top" aria-hidden="true">
                <span v-for="a in w.stickers" :key="a.id" class="sticker" :class="{ 'is-used': a.used }"><img class="xinzhi-icon" :data-rarity="a.rarity" :src="xinzhiIconUrl(a.id)" alt="" width="22" height="22" loading="lazy" /></span>
              </span>
            </li>
          </ol>

          <section class="agents" aria-labelledby="agents-title">
            <div class="agents-head">
              <h3 id="agents-title">各密探变化</h3>
              <div class="agents-tools">
                <label class="search-field"><span class="sr-only">搜索密探</span><input v-model.trim="query" type="search" placeholder="搜索密探" /></label>
                <label class="sort-field"><span>排序</span>
                  <select v-model="sortKey">
                    <option value="saved">攒下最多</option>
                    <option value="used">用掉最多</option>
                    <option value="holding">当前持有</option>
                    <option value="name">名称顺序</option>
                  </select>
                </label>
              </div>
            </div>
            <div class="agents-layout">
              <div class="agent-list-wrap">
                <p v-if="!sortedAgents.length" class="list-empty">{{ query ? '没有找到「' + query + '」' : '快照未列出密探心纸' }}</p>
                <ol v-else class="agent-list">
                  <li v-for="(a, i) in visibleAgents" :key="a.id" :class="{ 'is-unknown': !a.comparable }">
                    <button type="button" :aria-pressed="!mobile ? selectedAgent?.id === a.id : undefined" :aria-haspopup="mobile ? 'dialog' : undefined" @click="openAgent(a.id, $event.currentTarget)">
                      <span class="agent-rank">{{ a.comparable ? i + 1 : '' }}</span>
                      <img class="xinzhi-icon" :data-rarity="a.rarity" :src="xinzhiIconUrl(a.id)" alt="" width="36" height="36" loading="lazy" />
                      <span class="agent-name">
                        <b>{{ a.name }}</b><em v-if="a.favorite">关注</em><em v-if="a.suspect" class="suspect">疑似扫错</em>
                        <small v-if="a.comparable">{{ a.startStock }} → {{ a.endStock }} 张 · 最近 {{ md(a.lastDay) }}</small>
                        <small v-else>只有一条可用记录，下次扫描后开始比较</small>
                      </span>
                      <span class="agent-bar" aria-hidden="true"><span :style="{ width: agentBarWidth(a.saved) }"></span></span>
                      <span class="agent-net">
                        <b v-if="a.saved" class="is-saved">+{{ a.saved }}</b>
                        <b v-else-if="a.used" class="is-used"><span aria-hidden="true">✦</span> 用掉 {{ a.used }}</b>
                        <b v-else class="is-zero">{{ a.comparable ? '0' : '基准' }}</b>
                        <small v-if="a.saved && a.used" class="is-used"><span aria-hidden="true">✦</span> 用掉 {{ a.used }}</small>
                      </span>
                    </button>
                  </li>
                </ol>
                <button v-if="!query && sortedAgents.length > listLimit" :aria-expanded="showAll" type="button" class="list-more" @click="showAll = !showAll">{{ showAll ? '收起' : '展开全部 ' + sortedAgents.length + ' 位' }}</button>
              </div>
              <aside v-if="!mobile && selectedAgent" class="agent-detail" aria-live="polite">
                <AgentDetail />
              </aside>
            </div>
          </section>
        </template>
      </template>
    </template>
  </section>
  <Teleport to="body">
    <div v-if="sheetOpen && selectedAgent" class="sheet-mask" @click.self="!editing && !saving && (sheetOpen = false)">
      <div ref="sheetPanel" class="sheet" role="dialog" aria-modal="true" :aria-label="selectedAgent.name + ' 的心纸变化'" tabindex="-1">
        <div class="sheet-head">
          <span class="sheet-grip" aria-hidden="true"></span>
          <button ref="sheetClose" type="button" class="sheet-close" :disabled="saving" @click="cancelEdit(); sheetOpen = false">关闭</button>
        </div>
        <div class="sheet-body agent-detail"><AgentDetail /></div>
      </div>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, defineComponent, h, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Pencil } from '@lucide/vue'
import { xinzhiIconUrl } from '@/api/request.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import {
  buildHeartPaperHistory,
  crossesMissingDays,
  formatHeartPaperDay as md,
  summarizeHeartPaperDays,
  summarizeHeartPaperWeeks
} from '@/data/inventory/heartPaperChange.js'
import { resourceDayNumber } from '@/data/inventory/resourceBalance.js'

const props = defineProps({
  records: { type: Array, required: true },
  from: { type: String, required: true },
  to: { type: String, required: true },
  favoriteIds: { type: Set, required: true },
  favoriteLoading: Boolean,
  favoriteError: String,
  loading: Boolean,
  truncated: Boolean,
  error: String,
  changeCount: { type: Function, required: true }
})
defineEmits(['retry', 'retry-favorites'])

const range = computed(() => ({ from: props.from, to: props.to }))
const history = computed(() => buildHeartPaperHistory(props.records, props.from, props.to))
const latestDay = computed(() => history.value.latestDay)
const scannedDays = computed(() => history.value.scanned.size)

const scope = ref('all')
const agents = computed(() => history.value.agents.map(agent => ({
  ...agent,
  favorite: props.favoriteIds.has(agent.id),
  endNote: agent.holding === null ? '最近 ' + md(agent.lastDay) + '，最新一次扫描未列出' : ''
})))
const scopes = computed(() => [
  { id: 'all', label: '全部密探', count: agents.value.length },
  { id: 'favorites', label: '特别关注', count: agents.value.filter(agent => agent.favorite).length },
  { id: 'gold', label: '金卡', count: agents.value.filter(agent => agent.rarity === 5).length }
])
const agentStats = computed(() => agents.value.filter(agent =>
  scope.value === 'all' || (scope.value === 'favorites' ? agent.favorite : agent.rarity === 5)
))
function setScope(id) {
  scope.value = id
  selectedAgentId.value = ''
  selectedPoint.value = ''
  showAll.value = false
}

const totals = computed(() => {
  const list = agentStats.value
  const holders = list.filter(agent => agent.holding !== null)
  return {
    saved: list.reduce((sum, agent) => sum + agent.saved, 0),
    used: list.reduce((sum, agent) => sum + agent.used, 0),
    usedAgents: list.filter(agent => agent.used).length,
    comparable: list.some(agent => agent.comparable),
    holding: holders.reduce((sum, agent) => sum + agent.holding, 0),
    holdingAgents: holders.length
  }
})
const coverageNotes = computed(() => {
  const notes = []
  const missing = agentStats.value.filter(agent => agent.holding === null)
  if (missing.length) {
    const names = missing.map(agent => agent.name + '（' + md(agent.lastDay) + '）').join('、')
    notes.push('最新一次扫描未列出 ' + names + '，持有不计入合计')
  }
  const started = agentStats.value.filter(agent => agent.series[0].day > props.from && agent.comparable)
  if (started.length) {
    const label = started.length <= 3 ? started.map(agent => agent.name).join('、') : started.length + ' 位密探'
    notes.push(label + '在本期中途才有记录，从首次记录开始比较')
  }
  return notes
})

const calendarOffset = computed(() => new Date(props.from + 'T00:00:00Z').getUTCDay())
const dayRows = computed(() => summarizeHeartPaperDays(agentStats.value, history.value.scanned, history.value.hasPriorScan, props.from, props.to))
const selectedDay = ref('')
const selectedDayRow = computed(() => dayRows.value.find(row => row.day === selectedDay.value))
const dayComparisonLabel = computed(() => {
  const days = selectedDayRow.value.previousDays
  return days.length === 1 ? '较 ' + md(days[0]) : '各密探与前次记录相比'
})
const weekRows = computed(() => summarizeHeartPaperWeeks(dayRows.value))
const weekMax = computed(() => Math.max(1, ...weekRows.value.map(week => week.saved)))
const barWidth = value => value / weekMax.value * 100 + '%'
const views = [{ id: 'day', label: '按日' }, { id: 'week', label: '按周' }]
const view = ref('day')

const query = ref('')
const sortKey = ref('saved')
const listLimit = 10
const showAll = ref(false)
const sortedAgents = computed(() => {
  const list = agentStats.value.filter(agent => agent.name.includes(query.value))
  const byName = (a, b) => a.name.localeCompare(b.name, 'zh-Hans-CN')
  const key = sortKey.value
  if (key === 'name') return list.sort(byName)

  const hasChanged = agent => Number(agent.saved > 0 || agent.used > 0)
  const byFavoriteThenName = (a, b) => Number(b.favorite) - Number(a.favorite) || byName(a, b)
  return list.sort((a, b) => {
    if (a.comparable !== b.comparable) return Number(b.comparable) - Number(a.comparable)
    if (!a.comparable) return byFavoriteThenName(a, b)
    const changeOrder = hasChanged(b) - hasChanged(a)
    if (key === 'holding') {
      return (b.holding ?? -1) - (a.holding ?? -1) || changeOrder || byFavoriteThenName(a, b)
    }
    if (changeOrder) return changeOrder
    if (!hasChanged(a)) return byFavoriteThenName(a, b)
    const secondary = key === 'saved' ? 'used' : 'saved'
    return b[key] - a[key] || b[secondary] - a[secondary] || byName(a, b)
  })
})
const visibleAgents = computed(() => showAll.value || query.value ? sortedAgents.value : sortedAgents.value.slice(0, listLimit))
const agentMax = computed(() => Math.max(1, ...agentStats.value.map(agent => agent.saved)))
const agentBarWidth = value => value / agentMax.value * 100 + '%'

const selectedAgentId = ref('')
const selectedPoint = ref('')
const mobile = ref(false)
const selectedAgent = computed(() => sortedAgents.value.find(agent => agent.id === selectedAgentId.value)
  || (mobile.value ? null : visibleAgents.value[0]))
const sheetOpen = ref(false)
const sheetPanel = ref(null)
const sheetClose = ref(null)
const media = window.matchMedia('(max-width: 767px)')

useModalFocus(sheetOpen, sheetPanel, {
  initialFocus: () => sheetClose.value,
  onEscape: () => { if (editing.value) cancelEdit(true); else if (!saving.value) sheetOpen.value = false },
  preventRestoreScroll: true
})
useBodyScrollLock(sheetOpen)

function openAgent(id, trigger) {
  selectedAgentId.value = id
  selectedPoint.value = ''
  if (mobile.value) {
    trigger.focus({ preventScroll: true })
    sheetOpen.value = true
  }
}
function syncViewport() {
  mobile.value = media.matches
  if (!mobile.value) sheetOpen.value = false
}
onMounted(() => {
  syncViewport()
  media.addEventListener('change', syncViewport)
})
onBeforeUnmount(() => media.removeEventListener('change', syncViewport))
watch(() => [props.from, props.to], () => {
  selectedDay.value = ''
  selectedAgentId.value = ''
  selectedPoint.value = ''
  sheetOpen.value = false
})
watch(() => selectedAgent.value?.id, id => {
  selectedPoint.value = ''
  editing.value = ''
  saveError.value = ''
  if (!id) sheetOpen.value = false
})
watch(() => props.loading || !!props.error || !scannedDays.value, unavailable => {
  if (unavailable) sheetOpen.value = false
})

const expectedCount = ref(null)
const editing = ref('')
const draft = ref('')
const saving = ref(false)
const saveError = ref('')
const editInput = ref(null)
const editButton = ref(null)
const draftValue = computed(() => /^\d{1,6}$/.test(draft.value) ? Number(draft.value) : null)

function startEdit(point) {
  selectedAgentId.value = selectedAgent.value.id
  expectedCount.value = point.stock
  selectedPoint.value = point.id
  editing.value = point.id
  draft.value = String(point.stock)
  saveError.value = ''
  nextTick(() => {
    editInput.value?.focus()
    editInput.value?.select()
    if (mobile.value) editInput.value?.scrollIntoView({ block: 'center' })
  })
}
function cancelEdit(restoreFocus = false) {
  if (saving.value) return
  editing.value = ''
  saveError.value = ''
  if (restoreFocus) nextTick(() => editButton.value?.focus({ preventScroll: true }))
}
async function submitCount(agent, point, undo = false) {
  const value = undo ? null : draftValue.value
  if (saving.value || (!undo && (value === null || value === point.stock))) return
  selectedAgentId.value = agent.id
  selectedPoint.value = point.id
  saving.value = true
  saveError.value = ''
  try {
    await props.changeCount({ recordId: point.id, agentId: agent.id, expectedCount: undo ? point.stock : expectedCount.value, value })
    if (selectedAgent.value?.id === agent.id && selectedPoint.value === point.id) {
      editing.value = ''
      nextTick(() => editButton.value?.focus({ preventScroll: true }))
    }
  } catch (error) {
    if (selectedAgent.value?.id === agent.id && selectedPoint.value === point.id) {
      saveError.value = error?.message || (undo ? '撤销失败，请重试' : '保存失败，请重试')
    }
  } finally {
    saving.value = false
  }
}

const AgentDetail = defineComponent({
  setup() {
    return () => {
      const a = selectedAgent.value
      if (!a) return null
      const pts = a.series
      const W = 320, H = 132, padX = 14, padY = 16
      const minDay = resourceDayNumber(props.from) - 1, maxDay = resourceDayNumber(props.to)
      const stocks = pts.map(p => p.stock)
      const lo = Math.min(...stocks), hi = Math.max(...stocks)
      const x = point => padX + (Math.max(minDay, resourceDayNumber(point.day)) - minDay) / (maxDay - minDay) * (W - padX * 2)
      const y = stock => hi === lo ? H / 2 : padY + (hi - stock) / (hi - lo) * (H - padY * 2)
      const active = pts.find(p => p.id === selectedPoint.value) || pts.at(-1)
      const activeIndex = pts.indexOf(active)
      const prev = activeIndex > 0 ? pts[activeIndex - 1] : null
      const next = pts[activeIndex + 1] || null
      const fixCount = pts.filter(p => p.originalCount != null).length
      const activeDelta = active.delta
      const activeFix = active.originalCount != null
      const isEditing = editing.value === active.id
      const odd = active.suspect && next
      const log = a.steps.filter(s => s.delta || s.originalCount != null).slice().reverse()
      const sub = [a.rarity === 5 ? '金卡' : a.rarity === 4 ? '紫卡' : a.rarity === 3 ? '蓝卡' : '', a.favorite ? '特别关注' : ''].filter(Boolean).join(' · ')
      const select = p => {
        if (saving.value) return
        selectedPoint.value = p.id
        if (editing.value !== p.id) cancelEdit()
      }

      const deltaText = activeDelta === null ? h('span', ' · 本期基准')
        : activeDelta < 0 ? h('span', { class: 'is-used' }, ' · 较 ' + md(prev.day) + ' 用掉 ' + (-activeDelta))
          : h('span', { class: activeDelta ? 'is-saved' : 'is-zero' }, ' · 较 ' + md(prev.day) + ' ' + (activeDelta ? '+' + activeDelta : '无变化'))

      const inputError = saveError.value ? saveError.value + '（填写的数字已保留）'
        : draft.value && draftValue.value === null ? '请输入 0 到 999999 之间的整数。' : ''
      const pointPanel = isEditing
        ? h('form', { class: 'point-panel is-editing', onKeydown: e => {
          if (e.key === 'Escape') { e.stopPropagation(); cancelEdit(true) }
        }, onSubmit: e => { e.preventDefault(); submitCount(a, active) } }, [
          h('div', { class: 'point-row' }, [
            h('label', { class: 'point-edit' }, [
              h('b', md(active.day)), h('span', ' 持有'),
              h('input', {
                ref: editInput, value: draft.value, inputmode: 'numeric', autocomplete: 'off', disabled: saving.value,
                'aria-label': md(active.day) + ' ' + a.name + ' 实际持有心纸',
                'aria-invalid': inputError ? 'true' : undefined, 'aria-describedby': 'heart-paper-edit-hint',
                onInput: e => {
                  const digits = e.target.value.replace(/\D/g, '').slice(0, 6)
                  if (e.target.value !== digits) e.target.value = digits
                  draft.value = digits
                  saveError.value = ''
                }
              }),
              h('span', '张')
            ]),
            h('span', { class: 'point-actions' }, [
              h('button', { type: 'button', class: 'text-btn', disabled: saving.value, onClick: () => cancelEdit(true) }, '取消'),
              h('button', { type: 'submit', class: 'save-btn', disabled: saving.value || draftValue.value === null || draftValue.value === active.stock }, saving.value ? '保存中…' : '保存')
            ])
          ]),
          h('p', { id: 'heart-paper-edit-hint', class: ['point-hint', { 'is-error': inputError }], role: inputError ? 'alert' : undefined },
            inputError || [prev && '前次 ' + md(prev.day) + ' 持有 ' + prev.stock, next && '下次 ' + md(next.day) + ' 持有 ' + next.stock, activeFix && '扫描原为 ' + active.originalCount].filter(Boolean).join(' · ') || '填这天实际持有的数量。')
        ])
        : h('div', { class: 'point-panel' }, [
          h('div', { class: 'point-row' }, [
            h('p', { class: 'point-line', 'aria-live': 'polite' }, [h('b', md(active.day)), ' 持有 ' + number(active.stock), deltaText, active.source ? h('span', { class: 'nowrap' }, ' · ' + active.source) : null]),
            h('button', { ref: editButton, type: 'button', class: ['fix-btn', { 'is-urgent': odd }], disabled: saving.value, onClick: () => startEdit(active) }, [h(Pencil, { size: 13, 'aria-hidden': 'true' }), odd ? '修正这天' : '改数量'])
          ]),
          activeFix
            ? h('p', { class: 'point-hint' }, [
              h('span', { class: 'fix-tag' }, '已修正'), ' 扫描原为 ' + active.originalCount + ' 张 · ',
              h('button', { type: 'button', class: 'link-btn', disabled: saving.value, onClick: () => submitCount(a, active, true) }, saving.value ? '撤销中…' : '撤销修正'),
              saveError.value ? h('span', { class: 'is-error', role: 'alert' }, ' ' + saveError.value) : null
            ])
            : odd
              ? h('p', { class: 'point-hint is-odd' }, md(odd.day) + ' 又' + (odd.delta > 0 ? '回到 ' : '降到 ') + odd.stock + ' 张，可能是这次扫错了。')
              : h('p', { class: 'point-hint' }, activeDelta !== null && activeDelta < 0 ? '心纸变少多为升星、觉醒等养成。' : '数字不对可以改，只影响这位密探这一天。')
        ])

      return h('div', { class: 'detail-inner' }, [
        h('header', { class: 'detail-head' }, [
          h('img', { class: 'xinzhi-icon', 'data-rarity': a.rarity, src: xinzhiIconUrl(a.id), alt: '', width: 48, height: 48 }),
          h('div', [h('h4', a.name), h('small', [sub, fixCount ? h('span', { class: 'fix-count' }, ' · 已修正 ' + fixCount + ' 处') : null])])
        ]),
        h('dl', { class: 'detail-stats' }, [
          h('div', [h('dt', '本期攒下'), h('dd', { class: a.saved ? 'is-saved' : 'is-zero' }, a.comparable ? '+' + a.saved : '基准')]),
          h('div', [h('dt', '用于养成'), h('dd', { class: a.used ? 'is-used' : 'is-zero' }, a.used ? '✦ ' + a.used : a.comparable ? '0' : '—')]),
          h('div', [h('dt', a.endNote ? '最后记录' : '持有'), h('dd', a.comparable ? a.startStock + ' → ' + a.endStock : number(a.endStock))])
        ]),
        pts.length ? h('div', { class: 'detail-chart' }, [
          h('svg', { viewBox: `0 0 ${W} ${H}`, role: 'group', 'aria-label': a.name + ' 本期心纸持有变化，虚线表示跨越未更新日期，金色段表示用于养成，蓝圈表示已修正' }, [
            ...[padY, H / 2, H - padY].map(gy => h('line', { class: 'grid-line', x1: padX, x2: W - padX, y1: gy, y2: gy })),
            ...pts.slice(1).map((p, i) => h('line', {
              class: { 'series-line': true, 'is-used': p.stock < pts[i].stock },
              x1: x(pts[i]), y1: y(pts[i].stock), x2: x(p), y2: y(p.stock),
              'stroke-dasharray': crossesMissingDays(p.day, pts[i].day) ? '5 4' : undefined
            })),
            ...pts.flatMap((p, i) => {
              const usedHere = i > 0 && p.stock < pts[i - 1].stock
              const fixed = p.originalCount != null
              const attrs = {
                cx: x(p), cy: y(p.stock), tabindex: 0, role: 'button',
                'aria-label': md(p.day) + ' 持有 ' + p.stock + (usedHere ? '，用掉 ' + (pts[i - 1].stock - p.stock) : '') + (fixed ? '，已修正' : ''),
                onClick: () => select(p),
                onKeydown: e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); select(p) } }
              }
              const hit = h('circle', { class: 'series-hit', cx: x(p), cy: y(p.stock), r: 12, 'aria-hidden': 'true', onClick: () => select(p) })
              if (usedHere && !fixed) return [hit, h('text', { ...attrs, class: { 'series-star': true, 'is-active': p === active }, x: x(p), y: y(p.stock) + 5, 'text-anchor': 'middle' }, '✦')]
              return [hit, h('circle', { ...attrs, class: { 'series-point': true, 'is-active': p === active, 'is-corrected': fixed }, r: p === active ? 5 : 3.5 })]
            })
          ]),
          h('div', { class: 'chart-axis' }, [h('span', md(props.from)), h('span', md(props.to))]),
          pointPanel
        ]) : null,
        a.endNote ? h('p', { class: 'detail-note' }, a.endNote + '，之后的变化未知。') : null,
        h('h5', '变化记录'),
        log.length
          ? h('ol', { class: 'change-log' }, log.map(s => {
            const fixed = s.originalCount != null
            const suspect = s.suspect
            return h('li', { key: s.id, class: { 'is-used': s.delta < 0, 'is-active': s.id === active.id, 'is-suspect': suspect } }, [
              h('button', { type: 'button', class: 'log-row', 'aria-pressed': s.id === active.id, onClick: () => select(s) }, [
                h('time', md(s.day)),
                h('span', [crossesMissingDays(s.day, s.previousDay) ? '较 ' + md(s.previousDay) : '较前一天',
                  fixed ? h('em', { class: 'fix-tag' }, '已修正') : suspect ? h('em', { class: 'suspect-tag' }, '疑似扫错') : null]),
                h('b', { class: s.delta < 0 ? 'is-used' : s.delta ? 'is-saved' : 'is-zero' }, s.delta < 0 ? '✦ 用掉 ' + (-s.delta) : s.delta ? '+' + s.delta : '无变化')
              ]),
              h('button', {
                type: 'button', class: ['log-edit', { 'is-urgent': suspect }], disabled: saving.value,
                'aria-label': '修改 ' + md(s.day) + ' 的持有数', title: '修改这天的持有数',
                onClick: () => startEdit(s)
              }, suspect ? [h(Pencil, { size: 12, 'aria-hidden': 'true' }), '修正'] : [h(Pencil, { size: 14, 'aria-hidden': 'true' })])
            ])
          }))
          : h('p', { class: 'detail-note' }, a.comparable ? '本期记录之间没有变化。' : '只有一条可用记录，下次扫描后开始比较。')
      ])
    }
  }
})

function number(value) { return value === null || value === undefined ? '—' : Number(value).toLocaleString('zh-CN') }
function signed(value) { return value > 0 ? '+' + number(value) : value < 0 ? '−' + number(-value) : '0' }
</script>

<style scoped>
/* —— 账簿 —— */
button { color: var(--ink); font: inherit; cursor: pointer }
button:focus-visible { outline: 2px solid var(--accent-strong); outline-offset: 2px }
.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap }
.hp-report { margin-top: 16px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface) }
.report-heading { display: flex; align-items: flex-start; justify-content: space-between; flex-wrap: wrap; gap: 12px; padding: 16px 20px 13px; border-bottom: 1px solid var(--line) }
.report-heading-copy > span { display: block; color: var(--theme-accent-text, var(--accent-strong)); font-size: 10px; font-weight: 900 }
h2, h3, h4 { margin: 0; font-family: var(--font-s); font-weight: 900 }
.report-heading-copy h2 { margin-top: 2px; font-size: 20px }

.report-state { margin: 12px 20px 0; padding: 14px; background: var(--cream); color: var(--ink-60); font-size: 12px; line-height: 1.7 }
.report-state p { margin: 0 0 8px }
.hp-notice { margin: 0; padding: 10px 20px; border-bottom: 1px solid var(--line); background: var(--cream); color: var(--ink-60); font-size: 12px; line-height: 1.7 }
.report-loading { display: flex; align-items: center; gap: 10px; margin-bottom: 20px }
.loading-seal { display: grid; width: 28px; height: 28px; place-items: center; border: 1px solid var(--accent); border-radius: 6px; color: var(--accent-strong); font: 900 14px var(--font-s) }
.hp-report > .report-state:last-child, .report-empty { margin-bottom: 20px }
.report-empty-actions :slotted(a) { display: inline-flex; align-items: center }
.report-empty strong { display: block; color: var(--ink); font-size: 14px }
.report-empty p { margin: 8px 0 0 }
.report-empty-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 12px }
.act-btn { min-height: var(--control-h-sm, 32px); padding: 6px 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); font-size: 12px; font-weight: 700 }

.scope-bar { display: flex; flex-wrap: wrap; gap: 8px; padding: 12px 20px }
.scope-bar button { display: inline-flex; align-items: baseline; gap: 6px; min-height: var(--control-h-sm, 32px); padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); font-size: 12px; font-weight: 700 }
.scope-bar button small { color: var(--ink-60); font: 700 11px var(--font-d) }
.scope-bar button[aria-pressed=true] { background: var(--tea); color: var(--on-strong) }
.scope-bar button[aria-pressed=true] small { color: inherit; opacity: .8 }

/* 两种语义色：攒下用绿，用于养成用暖金；不使用危险红。 */
.is-saved { color: var(--theme-success-text, #527658) }
.is-used { color: var(--theme-accent-text, var(--accent-strong)) }
.is-zero { color: var(--ink-60) }

.hp-summary { display: grid; grid-template-columns: 1.3fr 1fr 1fr; border-block: 1px solid var(--line); background: var(--cream) }
.hp-summary article { min-width: 0; padding: 12px 16px 11px; background: var(--surface) }
.hp-summary article:first-child { padding-left: 20px }
.hp-summary article + article { border-left: 1px solid var(--line) }
.hp-summary h3 { color: var(--ink-60); font-size: 12px }
.hp-summary strong { display: block; margin-top: 6px; color: var(--ink); font: 900 26px/1.15 var(--font-d) }
.hp-summary strong.is-saved { color: var(--theme-success-text, #527658) }
.hp-summary strong i { margin-left: 3px; color: var(--ink-60); font: 700 12px var(--font-b); font-style: normal }
.hp-summary small { display: block; margin-top: 4px; color: var(--ink-60); font-size: 12px; line-height: 1.6 }
.hp-summary small.is-used { color: var(--theme-accent-text, var(--accent-strong)); font-weight: 700 }

.explanation { margin: 12px 20px 0; color: var(--ink-60); font-size: 12px; line-height: 1.7 }
.explanation summary { width: fit-content; cursor: pointer; font-weight: 700 }
.explanation p { margin: 6px 0 0 }

.view-heading { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; padding: 17px 20px 0 }
.range-title { font-size: 15px }
.view-switch { display: flex; padding: 3px; border: 1px solid var(--line); border-radius: 8px; background: var(--paper) }
.view-switch button { min-height: 32px; padding: 6px 18px; border: 0; border-radius: 5px; background: transparent; font-size: 12px; font-weight: 800 }
.view-switch button[aria-pressed=true] { background: var(--tea); color: var(--on-strong) }

/* 按日 */
.calendar-wrap { margin: 14px 20px 0; overflow: hidden; border: 1px solid var(--line); border-radius: 18px; background: var(--surface) }
.weekdays, .calendar { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)) }
.weekdays { background: var(--cream) }
.weekdays span { padding: 10px 8px; color: var(--ink-60); text-align: center; font: 900 12px var(--font-s) }
.weekdays span:first-child, .weekdays span:last-child { color: var(--theme-accent-text, var(--accent-strong)) }
.calendar { border-top: 1px solid var(--line) }
.day { position: relative; display: flex; min-width: 0; min-height: 100px; flex-direction: column; align-items: flex-start; gap: 3px; padding: 10px 12px; border: 0; border-right: 1px solid var(--line); border-bottom: 1px solid var(--line); background: var(--surface); text-align: left }
.calendar > :nth-child(7n) { border-right: 0 }
.day.blank { background: var(--cream) }
.day time { font: 800 13px/1.3 var(--font-d) }
.day.is-range-start time { color: var(--theme-accent-text, var(--accent-strong)) }
.day > b { font: 900 17px/1.2 var(--font-d) }
.day-used { display: inline-flex; align-items: center; gap: 3px; padding: 1px 7px; border-radius: 999px; background: color-mix(in srgb, var(--yellow) 45%, var(--surface)); color: var(--theme-accent-text, var(--accent-strong)); font: 800 11px var(--font-d); white-space: nowrap }
.used-word { font-family: var(--font-b) }
.day-state { margin-top: 2px; color: var(--ink-60); font-size: 11px }
.day.is-base .day-state { color: var(--brand-blue); font-weight: 700 }
.day.is-zero .day-state { font: 800 15px var(--font-d) }
.day-gap { position: absolute; top: 11px; right: 10px; color: var(--ink-35); font-size: 10px }
.day-top { display: flex; gap: 3px; margin-top: auto }
.sticker { position: relative; display: inline-flex; border-radius: 5px }
.sticker img { display: block; border-radius: 5px }
.sticker.is-used { box-shadow: 0 0 0 2px var(--accent) }
.sticker.is-used::after { content: '✦'; position: absolute; right: -5px; bottom: -6px; color: var(--accent-strong); font-size: 10px; line-height: 1 }
.day[aria-pressed=true] { background: var(--paper); box-shadow: inset 0 0 0 2px var(--accent) }
@media (hover: hover) {
  .day:not(.blank):hover { background: color-mix(in srgb, var(--yellow) 10%, var(--surface)) }
}
.day-detail { margin: 14px 20px 0; padding: 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--cream); font-size: 12px; line-height: 1.7 }
.day-changes small { color: var(--ink-60); font-size: 11px }
.day-detail h4 { font-size: 14px }
.day-detail p { margin: 6px 0 0; color: var(--ink-60) }
.day-changes { display: flex; flex-wrap: wrap; gap: 6px; margin: 10px 0 0; padding: 0; list-style: none }
.day-changes li { display: inline-flex; align-items: center; gap: 6px; padding: 3px 10px 3px 3px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface) }
.day-changes li.is-used { border-color: var(--accent); background: color-mix(in srgb, var(--yellow) 30%, var(--surface)) }
.day-changes li.is-used b { color: var(--theme-accent-text, var(--accent-strong)) }
.day-changes img { border-radius: 50% }
.day-changes b { font: 800 12px var(--font-d) }
.detail-source { font-size: 11px }
.calendar-legend { display: flex; flex-wrap: wrap; gap: 6px 16px; margin: 12px 20px 0; color: var(--ink-60); font-size: 11px; line-height: 1.6 }
.calendar-legend b { font-family: var(--font-d) }

/* 按周 */
.week-list { margin: 14px 20px 0; padding: 0; border: 1px solid var(--line); border-radius: 12px; list-style: none; overflow: hidden }
.week-list li { display: grid; grid-template-columns: 150px minmax(0, 1fr) 120px 90px; align-items: center; gap: 16px; padding: 12px 16px }
.week-list li + li { border-top: 1px solid var(--line) }
.week-label b { display: block; font: 800 14px var(--font-d) }
.week-label small, .week-values small { display: block; color: var(--ink-60); font-size: 11px }
.week-values small.is-used { color: var(--theme-accent-text, var(--accent-strong)); font-weight: 700 }
.week-bar { display: block; height: 8px; border-radius: 4px; background: var(--cream) }
.bar-saved { display: block; height: 100%; border-radius: 4px; background: var(--theme-success-text, #527658); opacity: .7 }
.week-values { text-align: right }
.week-values b { font: 900 18px var(--font-d) }
.week-top { display: flex; justify-content: flex-end; gap: 4px }

/* 各密探 */
.agents { margin: 22px 20px 20px; padding-top: 18px; border-top: 1px solid var(--line) }
.agents-head { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px 12px; margin-bottom: 10px }
.agents-head h3 { font-size: 15px }
.agents-tools { display: flex; align-items: center; gap: 10px }
.search-field input { width: 160px; min-height: 30px; padding: 4px 10px; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); color: var(--ink); font: inherit; font-size: 12px }
.sort-field { display: inline-flex; align-items: center; gap: 6px; color: var(--ink-60); font-size: 12px }
.sort-field select { min-height: 30px; padding: 4px var(--field-select-end) 4px 8px; color: var(--ink); font: inherit }
.agents-layout { display: grid; grid-template-columns: minmax(0, 1fr) 360px; align-items: start; gap: 16px }
.list-empty { margin: 0; padding: 20px; border: 1px dashed var(--line); border-radius: 12px; color: var(--ink-60); font-size: 12px; text-align: center }
.agent-list { margin: 0; padding: 0; border: 1px solid var(--line); border-radius: 12px; list-style: none; overflow: hidden }
.agent-list li + li { border-top: 1px solid var(--line) }
.agent-list button { display: grid; width: 100%; grid-template-columns: 22px 36px minmax(0, 1fr) minmax(60px, 180px) 90px; align-items: center; gap: 10px; padding: 8px 14px 8px 10px; border: 0; background: var(--surface); text-align: left }
.agent-list li.is-unknown button { background: var(--cream) }
.agent-list li.is-unknown img { opacity: .6 }
.agent-list button[aria-pressed=true] { background: var(--paper); box-shadow: inset 3px 0 0 var(--accent) }
@media (hover: hover) { .agent-list button:hover { background: color-mix(in srgb, var(--yellow) 10%, var(--surface)) } }
.agent-rank { color: var(--ink-35); text-align: center; font: 800 12px var(--font-d) }
.agent-list img { border-radius: 6px }
.agent-name { display: flex; min-width: 0; flex-wrap: wrap; align-items: baseline; gap: 2px 6px }
.agent-name b { font-size: 14px }
.agent-name em.suspect { border: 1px solid var(--accent); background: transparent }
.agent-name em { padding: 0 5px; border-radius: 4px; background: var(--theme-wash, var(--cream)); color: var(--theme-accent-text, var(--accent-strong)); font-size: 10px; font-style: normal; font-weight: 800 }
.agent-name small { flex-basis: 100%; color: var(--ink-60); font: 600 11px var(--font-d) }
.agent-bar { display: block; height: 6px; border-radius: 3px; background: var(--cream) }
.agent-bar span { display: block; height: 100%; border-radius: 3px; background: var(--theme-success-text, #527658); opacity: .6 }
.agent-net { text-align: right }
.agent-net b { display: block; font: 900 16px var(--font-d) }
.agent-net b.is-zero { font-size: 13px }
.agent-net b.is-used { white-space: nowrap }
.agent-net small { font: 700 11px var(--font-d); white-space: nowrap }
.list-more { width: 100%; margin-top: 8px; min-height: 32px; border: 1px dashed var(--line); border-radius: 8px; background: transparent; color: var(--ink-60); font-size: 12px; font-weight: 700 }

.agent-detail { position: sticky; top: calc(var(--mobile-shell-follow-top, 0px) + 16px); padding: 16px; border: 1px solid var(--line); border-radius: 12px; background: var(--cream) }
.agent-detail :deep(.detail-head) { display: flex; align-items: center; gap: 12px }
.agent-detail :deep(.detail-head img) { border-radius: 8px }
.agent-detail :deep(.detail-head h4) { margin: 0; font: 900 17px var(--font-s) }
.agent-detail :deep(.detail-head small) { color: var(--ink-60); font-size: 12px }
.agent-detail :deep(.detail-stats) { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; margin: 14px 0 0 }
.agent-detail :deep(.detail-stats div) { min-width: 0 }
.agent-detail :deep(.detail-stats dt) { color: var(--ink-60); font-size: 11px }
.agent-detail :deep(.detail-stats dd) { margin: 2px 0 0; font: 900 16px var(--font-d); white-space: nowrap }
.agent-detail :deep(.detail-chart) { margin-top: 14px; padding: 8px 8px 6px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface) }
.agent-detail :deep(.detail-chart > svg) { display: block; width: 100%; height: auto; overflow: visible }
.agent-detail :deep(.fix-btn svg), .agent-detail :deep(.log-edit svg) { flex: none }
.agent-detail :deep(.grid-line) { stroke: var(--line) }
.agent-detail :deep(.series-line) { stroke: var(--theme-success-text, #527658); stroke-width: 2; opacity: .75 }
.agent-detail :deep(.series-line.is-used) { stroke: var(--accent); opacity: 1 }
.agent-detail :deep(.series-point) { fill: var(--theme-success-text, #527658); stroke: var(--surface); stroke-width: 2; cursor: pointer }
.agent-detail :deep(.series-point.is-active) { fill: var(--ink) }
.agent-detail :deep(.series-star) { fill: var(--accent-strong); font-size: 16px; cursor: pointer }
.agent-detail :deep(svg [tabindex]:focus-visible) { outline: 2px solid var(--accent-strong); outline-offset: 2px }
.agent-detail :deep(.series-star.is-active) { font-size: 20px }
.agent-detail :deep(.chart-axis) { display: flex; justify-content: space-between; color: var(--ink-35); font: 11px var(--font-d) }
.agent-detail :deep(.point-panel) { margin-top: 6px; padding-top: 8px; border-top: 1px dashed var(--line) }
.agent-detail :deep(.point-row) { display: flex; min-height: 32px; align-items: center; justify-content: space-between; gap: 8px }
.agent-detail :deep(.point-line) { min-width: 0; margin: 0; font-size: 12px; line-height: 1.5 }
.agent-detail :deep(.point-edit) { display: inline-flex; align-items: center; gap: 6px; font-size: 12px }
.agent-detail :deep(.point-edit input) { width: 72px; min-height: 30px; padding: 3px 8px; border: 1px solid var(--accent); border-radius: 6px; background: var(--surface); color: var(--ink); font: 800 14px var(--font-d); text-align: right }
.agent-detail :deep(.point-edit input[aria-invalid=true]) { border-color: var(--theme-danger-text) }
.agent-detail :deep(.point-actions) { display: inline-flex; flex: none; align-items: center; gap: 4px }
.agent-detail :deep(.text-btn) { position: relative; flex: none; min-height: 28px; padding: 3px 10px; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); font-size: 12px; font-weight: 700 }
.agent-detail :deep(.text-btn::after), .agent-detail :deep(.save-btn::after), .agent-detail :deep(.link-btn::after) { content: ''; position: absolute; inset: -6px -2px }
.agent-detail :deep(.save-btn) { position: relative; min-height: 28px; padding: 3px 12px; border: 0; border-radius: 6px; background: var(--tea); color: var(--on-strong); font-size: 12px; font-weight: 800 }
.agent-detail :deep(.save-btn:disabled), .agent-detail :deep(.text-btn:disabled) { opacity: .5; cursor: default }
.agent-detail :deep(.point-hint) { min-height: 18px; margin: 4px 0 0; color: var(--ink-60); font-size: 11px; line-height: 1.6 }
.agent-detail :deep(.point-hint.is-error), .agent-detail :deep(.is-error) { color: var(--theme-danger-text); font-weight: 700 }
.agent-detail :deep(.link-btn) { position: relative; padding: 0; border: 0; background: none; color: var(--theme-accent-text, var(--accent-strong)); font-size: 11px; font-weight: 800; text-decoration: underline; text-underline-offset: 2px }
.agent-detail :deep(.fix-tag) { display: inline-block; margin-left: 4px; padding: 0 5px; border: 1px solid var(--theme-info-line, var(--brand-blue)); border-radius: 4px; color: var(--theme-info-text, var(--brand-blue)); font-size: 10px; font-style: normal; font-weight: 800 }
.agent-detail :deep(.fix-count) { color: var(--theme-info-text, var(--brand-blue)); font-weight: 700 }
.agent-detail :deep(.series-hit) { fill: transparent; cursor: pointer }
.agent-detail :deep(.point-hint .fix-tag) { margin-left: 0 }
.agent-detail :deep(.series-point.is-corrected) { fill: var(--surface); stroke: var(--theme-info-text, var(--brand-blue)); stroke-width: 2 }
.agent-detail :deep(.series-point.is-corrected.is-active) { fill: var(--theme-info-text, var(--brand-blue)); stroke: var(--surface) }
.agent-detail :deep(.point-line b) { font-family: var(--font-d) }
.agent-detail :deep(h5) { margin: 14px 0 0; font: 900 13px var(--font-s) }
.agent-detail :deep(.change-log) { max-height: 220px; margin: 6px 0 0; padding: 0; overflow: auto; list-style: none; font-size: 12px }
.agent-detail :deep(.change-log li) { display: flex; align-items: center; gap: 4px; border-bottom: 1px dashed var(--line) }
.agent-detail :deep(.log-row) { display: grid; min-width: 0; flex: 1; grid-template-columns: 44px minmax(0, 1fr) auto; align-items: center; gap: 8px; padding: 6px; border: 0; border-radius: 6px; background: transparent; text-align: left; font-size: 12px }
.agent-detail :deep(.change-log li.is-active .log-row) { box-shadow: inset 0 0 0 1px var(--accent) }
@media (hover: hover) { .agent-detail :deep(.log-row:hover) { background: color-mix(in srgb, var(--yellow) 10%, transparent) } }
.agent-detail :deep(.log-edit) { position: relative; display: inline-flex; flex: none; min-width: 28px; height: 26px; align-items: center; justify-content: center; gap: 3px; padding: 0 6px; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); color: var(--ink-60); font-size: 12px; font-weight: 800 }
.agent-detail :deep(.log-edit::after) { content: ''; position: absolute; inset: -6px -3px }
@media (hover: hover) { .agent-detail :deep(.log-edit:hover) { border-color: var(--accent); color: var(--ink) } }
.agent-detail :deep(.log-edit.is-urgent), .agent-detail :deep(.fix-btn.is-urgent) { border-color: var(--tea); background: var(--tea); color: var(--on-strong) }
.agent-detail :deep(.suspect-tag) { display: inline-block; margin-left: 4px; padding: 0 5px; border: 1px solid var(--accent); border-radius: 4px; color: var(--theme-accent-text, var(--accent-strong)); font-size: 10px; font-style: normal; font-weight: 800 }
.agent-detail :deep(.fix-btn) { position: relative; display: inline-flex; flex: none; align-items: center; gap: 4px; min-height: 30px; padding: 4px 11px; border: 1px solid var(--accent); border-radius: 6px; background: var(--surface); color: var(--theme-accent-text, var(--accent-strong)); font-size: 12px; font-weight: 800 }
.agent-detail :deep(.fix-btn::after) { content: ''; position: absolute; inset: -6px -2px }
.agent-detail :deep(.fix-btn:disabled) { opacity: .5; cursor: default }
.agent-detail :deep(.nowrap) { white-space: nowrap }
.agent-detail :deep(.point-hint.is-odd) { color: var(--theme-accent-text, var(--accent-strong)); font-weight: 700 }
.agent-detail :deep(.change-log li.is-used) { border-radius: 6px; background: color-mix(in srgb, var(--yellow) 30%, transparent) }
.agent-detail :deep(.change-log time) { font: 700 12px var(--font-d) }
.agent-detail :deep(.change-log span) { color: var(--ink-60) }
.agent-detail :deep(.change-log b) { font: 800 13px var(--font-d) }
.agent-detail :deep(.is-saved) { color: var(--theme-success-text, #527658) }
.agent-detail :deep(.is-used) { color: var(--theme-accent-text, var(--accent-strong)) }
.agent-detail :deep(.is-zero) { color: var(--ink-60) }
.agent-detail :deep(.detail-note) { margin: 8px 0 0; color: var(--ink-60); font-size: 12px; line-height: 1.6 }

.sheet-mask { position: fixed; z-index: var(--z-overlay-panel); inset: 0; display: flex; align-items: flex-end; background: rgba(var(--theme-shadow-rgb, 73, 59, 44), .35) }
.sheet { display: flex; width: 100%; max-height: 80dvh; flex-direction: column; border-radius: 16px 16px 0 0; background: var(--cream) }
.sheet-head { position: relative; display: flex; justify-content: flex-end; padding: 10px 12px 0 }
.sheet-grip { position: absolute; top: 8px; left: 50%; width: 36px; height: 4px; border-radius: 2px; background: var(--line); transform: translateX(-50%) }
.sheet-close { position: relative; min-height: 28px; padding: 4px 10px; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); font-size: 12px; font-weight: 700 }
.sheet-close::after { content: ''; position: absolute; inset: -8px }
.sheet-body { position: static; overflow: auto; overscroll-behavior: contain; min-height: 0; border: 0; border-radius: 0; padding: 6px 16px max(16px, env(safe-area-inset-bottom)) }

/* 平板：列表与详情仍并排，详情变窄 */
@media (max-width: 1199px) {
  .agents-layout { grid-template-columns: minmax(0, 1fr) 300px }
  .agent-list button { grid-template-columns: 22px 36px minmax(0, 1fr) 80px }
  .agent-bar { display: none }
  .week-list li { grid-template-columns: 130px minmax(0, 1fr) 110px }
  .week-top { display: none }
}

/* 手机 */
@media (max-width: 767px) {
  .report-heading { align-items: center; gap: 8px; padding: 14px }
  .report-heading-copy { min-width: 0 }
  .report-heading-copy h2 { font-size: 18px; white-space: nowrap }
  .scope-bar { gap: 6px; padding: 10px 14px }
  .scope-bar button { flex: 1 1 0; justify-content: center; padding-inline: 6px }
  .hp-summary { grid-template-columns: 1fr 1fr }
  .hp-summary article:first-child { grid-column: 1 / -1; padding-left: 14px; border-bottom: 1px solid var(--line) }
  .hp-summary article { padding: 10px 14px }
  .hp-summary article:nth-child(2) { border-left: 0 }
  .hp-summary strong { font-size: 22px }
  .hp-notice { padding-inline: 14px }
  .report-state, .explanation, .calendar-legend { margin-inline: 14px }
  .view-heading { padding: 14px 14px 0 }
  .calendar-wrap { margin-inline: 10px; border-radius: 12px }
  .weekdays span { padding: 8px 0 }
  .day { min-height: 76px; gap: 2px; padding: 6px 2px; align-items: center; text-align: center }
  .day time { font-size: 11px }
  .day > b { font-size: 12px; font-weight: 700 }
  .day-used { display: block; max-width: 100%; overflow: hidden; padding: 0 3px; font-size: 10px; text-overflow: ellipsis }
  .day > b { max-width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
  .used-word { display: none }
  .day-state { font-size: 10px }
  .day.is-zero .day-state { font-size: 12px }
  /* 手机只贴 1 枚：有用掉时优先贴用掉心纸的密探 */
  .day-top .sticker:not(:first-child) { display: none }
  .day-top img { width: 18px; height: 18px }
  .day-gap { position: static; font-size: 9px; line-height: 1.2 }
  .day-detail { margin-inline: 10px }
  .week-list { margin-inline: 10px }
  .week-list li { grid-template-columns: minmax(0, 1fr) auto; grid-template-areas: 'label values' 'bar bar'; gap: 6px 12px; padding: 10px 12px }
  .week-label { grid-area: label }
  .week-values { grid-area: values }
  .week-bar { grid-area: bar }
  .agents { margin: 18px 10px 14px }
  .agents-tools { width: 100%; flex-wrap: wrap }
  .search-field { flex: 1 1 100%; min-width: 0 }
  .search-field input { width: 100% }
  .agents-layout { display: block }
  .agent-list button { grid-template-columns: 18px 36px minmax(0, 1fr) auto; gap: 8px; padding: 8px 10px 8px 6px }
  /* iOS 输入框小于 16px 会放大页面 */
  .agent-detail :deep(.point-edit input) { font-size: 16px }
  /* 抽屉内只保留一层滚动 */
  .sheet-body.agent-detail :deep(.change-log) { max-height: none; overflow: visible }
  .agent-detail :deep(.text-btn), .agent-detail :deep(.save-btn), .agent-detail :deep(.fix-btn) { min-height: 32px }
  .agent-detail :deep(.log-edit) { min-width: 32px; height: 32px }
}
</style>
