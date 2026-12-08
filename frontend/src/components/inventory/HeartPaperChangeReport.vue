<template>
  <div>
    <!-- 顶部范围 + 粒度 + 口径提示按钮 -->
    <div class="sh-heart-top">
      <div class="sh-heart-filters">
        <div class="sh-seg" role="group" aria-label="密探范围">
          <button
            type="button"
            class="sh-seg-btn"
            :class="{ 'is-active': scope === 'all' }"
            @click="setScope('all')"
          >
            全部 <span class="sh-seg-count">{{ allRows.length }}</span>
          </button>
          <button
            type="button"
            class="sh-seg-btn"
            :class="{ 'is-active': scope === 'fav' }"
            @click="setScope('fav')"
          >
            特别关注 <span class="sh-seg-count">{{ favCount }}</span>
          </button>
          <button
            type="button"
            class="sh-seg-btn"
            :class="{ 'is-active': scope === 'gold' }"
            @click="setScope('gold')"
          >
            金卡 <span class="sh-seg-count">{{ goldCount }}</span>
          </button>
        </div>

        <div class="sh-granularity-controls">
          <div class="sh-seg" role="group" aria-label="统计粒度">
            <button type="button" class="sh-seg-btn" :class="{ 'is-active': granularity === 'day' }"
              :aria-pressed="granularity === 'day'" @click="granularity = 'day'">按日</button>
            <button type="button" class="sh-seg-btn" :class="{ 'is-active': granularity === 'week' }"
              :aria-pressed="granularity === 'week'" @click="granularity = 'week'">按周</button>
          </div>
          <div class="sh-tip-wrap sh-heart-tip" @keydown.esc="showTip = false">
            <button type="button" class="sh-tip-btn" aria-label="心纸统计口径" :aria-expanded="showTip"
              @click="showTip = !showTip"><CircleHelp :size="15" /></button>
            <div v-if="showTip" class="sh-tip-box">
              比较相邻两次盘点：增加计入「本期攒下」，减少计入「用于养成」。未扫描日期不按零处理，可在详情修正单次持有数。
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- 4 指标统一条 -->
    <section class="sh-kpi-strip" aria-label="心纸汇总指标">
      <div class="sh-kpi-cell">
        <span class="sh-kpi-label">本期攒下</span>
        <strong class="sh-kpi-val sh-pos">{{ summary.comparable ? '+' + fmt(summary.gain) : '—' }}<small>张</small></strong>
        <span class="sh-kpi-sub">{{ scopeLabel }}</span>
      </div>
      <div class="sh-kpi-cell">
        <span class="sh-kpi-label">用于养成</span>
        <strong class="sh-kpi-val" :class="summary.used > 0 ? 'sh-neg' : ''">
          {{ !summary.comparable ? '—' : summary.used > 0 ? '−' + fmt(summary.used) : '0' }}<small>张</small>
        </strong>
        <span class="sh-kpi-sub">{{ summary.usedAgents }} 位密探</span>
      </div>
      <div class="sh-kpi-cell">
        <span class="sh-kpi-label">当前持有</span>
        <strong class="sh-kpi-val">{{ fmt(summary.holding) }}<small>张</small></strong>
        <span class="sh-kpi-sub">{{ summary.knownHoldings }} 位有持有数</span>
      </div>
      <div class="sh-kpi-cell">
        <span class="sh-kpi-label">扫描天数</span>
        <strong class="sh-kpi-val">{{ heart.scanDays }}<small>/ {{ periodDays }} 天</small></strong>
        <span class="sh-kpi-sub">{{ changedCount }} 位有变化</span>
      </div>
    </section>

    <!-- 紧凑按日 / 按周节奏条 -->
    <section class="sh-card" style="margin-top: 12px;">
      <div class="sh-card-head" style="padding: 8px 14px;">
        <span class="sh-card-title" style="font-size: 13px;">
          {{ granularity === 'day' ? '按扫描日变动' : '按周攒下与养成' }}
        </span>
        <div style="display: flex; align-items: center; gap: 10px; font-size: 11px; color: var(--ink-60);">
          <span style="display: inline-flex; align-items: center; gap: 4px;">
            <i class="sh-dot-frenzy" /> 攒下
          </span>
          <span style="display: inline-flex; align-items: center; gap: 4px;">
            <i class="sh-dot-lucky" /> 养成
          </span>
        </div>
      </div>
      <div class="sh-rhythm-plot">
        <svg class="sh-svg" :style="{ minWidth: chartW > 860 || (isPhone && chartW > 320) ? chartW + 'px' : undefined }" :viewBox="`0 0 ${chartW} 88`" role="img" aria-label="心纸变化节奏图">
          <line x1="20" :x2="chartW - 20" y1="62" y2="62" stroke="var(--line)" />
          <g v-for="(b, idx) in rhythmBuckets" :key="b.label">
            <rect
              v-if="b.gain > 0"
              :x="bucketX(idx) - pairGap / 2 - bucketW / 2"
              :y="62 - Math.max(3, b.gainH)"
              :width="bucketW"
              :height="Math.max(3, b.gainH)"
              rx="3"
              fill="var(--accent)"
            />
            <text
              v-if="b.gain > 0"
              :x="bucketX(idx) - pairGap / 2"
              :y="58 - Math.max(3, b.gainH)"
              text-anchor="middle"
              fill="var(--theme-accent-text, var(--accent-strong))"
              font-size="10.5"
              font-family="var(--font-d)"
              font-weight="800"
            >
              +{{ b.gain }}
            </text>
            <rect
              v-if="b.used > 0"
              :x="bucketX(idx) + pairGap / 2 - bucketW / 2"
              :y="62 - Math.max(3, b.usedH)"
              :width="bucketW"
              :height="Math.max(3, b.usedH)"
              rx="3"
              fill="var(--rouge)"
            />
            <text
              :x="bucketX(idx)"
              y="78"
              text-anchor="middle"
              fill="var(--ink-60)"
              font-size="10.5"
              font-family="var(--font-d)"
              font-weight="700"
            >
              {{ b.label }}
            </text>
            <text v-if="b.used > 0" :x="bucketX(idx) + pairGap / 2" :y="58 - Math.max(3, b.usedH)"
              fill="var(--theme-danger-text, var(--rouge))" text-anchor="middle" font-size="10.5" font-family="var(--font-d)" font-weight="800">
              −{{ b.used }}
            </text>
          </g>
        </svg>
      </div>
    </section>

    <!-- 同页左右分栏：左 密探变化排行（默认仅列有变化 + 另有 N 位），右 密探详情与原位修正 -->
    <div class="sh-split" :class="{ 'is-mobile-detail': mobileDetail }">
      <section class="sh-card sh-split-master">
        <div class="sh-card-head">
          <div style="display: flex; align-items: center; gap: 6px; flex-wrap: wrap;">
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': sortBy === 'gain' }"
              @click="sortBy = 'gain'"
            >
              攒下最多
            </button>
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': sortBy === 'used' }"
              @click="sortBy = 'used'"
            >
              用于养成
            </button>
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': sortBy === 'holding' }"
              @click="sortBy = 'holding'"
            >
              持有最多
            </button>
          </div>
          <div class="sh-search-box sh-heart-search">
            <Search :size="13" class="sh-muted" />
            <input v-model.trim="searchText" type="search" placeholder="找密探…" aria-label="找密探" />
          </div>
        </div>

        <div class="sh-agent-list" role="listbox" aria-label="密探心纸列表">
          <button
            v-for="row in visibleRows"
            :key="row.id"
            type="button"
            role="option"
            class="sh-agent-row"
            :class="{
              'is-selected': selectedAgentId === row.id,
              'is-still': row.gain === 0 && row.used === 0
            }"
            :aria-selected="selectedAgentId === row.id"
            @click="selectAgent(row.id)"
          >
            <span class="sh-ava is-sm" :data-q="row.agent.q">
              <img :src="portrait(row.agent)" :alt="row.agent.name" />
            </span>
            <div style="min-width: 0;">
              <div style="display: flex; align-items: center; gap: 5px;">
                <strong style="font-size: 13px;">{{ row.agent.name }}</strong>
                <Star v-if="row.isFav" :size="12" class="sh-fav-star" />
                <span class="sh-mini-tag">{{ row.agent.el }}</span>
              </div>
            </div>
            <div class="sh-agent-nums">
              <span v-if="row.gain > 0" class="sh-pos">+{{ row.gain }}</span>
              <span v-if="row.used > 0" class="sh-neg">−{{ row.used }}</span>
              <span v-if="row.gain === 0 && row.used === 0" class="sh-muted">0</span>
              <span class="sh-muted" style="min-width: 44px; text-align: right;">
                {{ fmt(row.holding) }}
              </span>
            </div>
          </button>

          <button
            v-if="hiddenStillCount > 0"
            type="button"
            class="sh-still-more"
            @click="showStill = true"
          >
            <span>另有 {{ hiddenStillCount }} 位本期没有变化，显示</span>
            <ChevronDown :size="14" />
          </button>

          <div v-if="!visibleRows.length && hiddenStillCount === 0" class="sh-muted" style="padding: 24px; text-align: center;">
            无匹配密探
          </div>
        </div>
      </section>

      <!-- 右侧详情：密探持有趋势 + 扫描日原位修正 -->
      <section v-if="selectedRow" class="sh-card sh-split-detail sh-split-sticky">
        <button
          type="button"
          class="sh-mobile-back"
          ref="detailBack"
          @click="backToAgents"
        >
          <ArrowLeft :size="15" />
          <span>返回密探列表</span>
        </button>

        <div class="sh-card-head">
          <div style="display: flex; align-items: center; gap: 10px;">
            <span class="sh-ava is-lg" :data-q="selectedRow.agent.q">
              <img :src="portrait(selectedRow.agent)" :alt="selectedRow.agent.name" />
            </span>
            <div>
              <div style="display: flex; align-items: center; gap: 6px;">
                <strong style="font-family: var(--font-s); font-size: 16px;">
                  {{ selectedRow.agent.name }}
                </strong>
                <span v-if="selectedRow.agent.q === 5" class="sh-mini-tag is-gold">金卡</span>
                <span class="sh-mini-tag">{{ selectedRow.agent.el }}</span>
                <Star v-if="selectedRow.isFav" :size="13" class="sh-fav-star" />
              </div>
              <div class="sh-num" style="font-size: 12px; margin-top: 3px; display: flex; gap: 10px;">
                <span>攒下 <b class="sh-pos">+{{ selectedRow.gain }}</b></span>
                <span>养成 <b :class="selectedRow.used ? 'sh-neg' : 'sh-muted'">{{ selectedRow.used ? '−' + selectedRow.used : '0' }}</b></span>
                <span>当前 <b>{{ fmt(selectedRow.holding) }}</b></span>
              </div>
            </div>
          </div>
          <button
            type="button"
            class="sh-btn-text"
            @click="$emit('jump-history', { item: selectedRow.id, query: selectedRow.agent.name, entityType: 'agent' })"
          >
            <span>查记录</span>
            <ArrowUpRight :size="13" />
          </button>
        </div>

        <!-- 密探个人扫描走势微图 -->
        <div style="padding: 10px 12px 6px;">
          <svg class="sh-svg" viewBox="0 0 420 90" role="img" :aria-label="`${selectedRow.agent.name}心纸走势`">
            <line x1="34" x2="408" y1="14" y2="14" stroke="var(--line)" stroke-dasharray="3 3" />
            <line x1="34" x2="408" y1="68" y2="68" stroke="var(--line)" stroke-dasharray="3 3" />
            <text x="30" y="18" text-anchor="end" fill="var(--ink-60)" font-size="10" font-family="var(--font-d)" font-weight="700">
              {{ sparkMeta.max }}
            </text>
            <text x="30" y="71" text-anchor="end" fill="var(--ink-60)" font-size="10" font-family="var(--font-d)" font-weight="700">
              {{ sparkMeta.min }}
            </text>
            <path
              :d="sparkMeta.path"
              fill="none"
              stroke="var(--tea)"
              stroke-width="2"
              stroke-linejoin="round"
            />
            <g v-for="pt in sparkMeta.points" :key="pt.date">
              <circle
                :cx="pt.x"
                :cy="pt.y"
                r="3.2"
                :fill="pt.delta < 0 ? 'var(--rouge)' : 'var(--accent-strong)'"
                stroke="var(--surface)"
                stroke-width="1.2"
              />
            </g>
            <text x="38" y="84" fill="var(--ink-60)" font-size="10" font-family="var(--font-d)">
              {{ sparkMeta.points[0]?.short }}
            </text>
            <text x="406" y="84" text-anchor="end" fill="var(--ink-60)" font-size="10" font-family="var(--font-d)">
              {{ sparkMeta.points[sparkMeta.points.length - 1]?.short }}
            </text>
          </svg>
        </div>

        <!-- 扫描日持有数表格 + 原位修正 -->
        <div class="sh-scan-table">
          <div
            v-for="pt in reversedAgentHistory"
            :key="pt.recordId"
            class="sh-scan-row"
          >
            <span class="sh-num sh-no-wrap" style="font-weight: 700;">
              {{ pt.short }} <small class="sh-muted">{{ pt.dow }}</small>
            </span>

            <div>
              <span v-if="editingDate === pt.recordId" class="sh-inline-edit">
                <input
                  v-model.number="editDraft" :disabled="saving" ref="editInput"
                  type="number" inputmode="numeric"
                  min="0" max="2147483647"
                  class="sh-inline-num"
                  aria-label="修正当日持有数"
                  @keydown.enter="saveEdit(pt)"
                  @keydown.esc="!saving && (editingDate = '')"
                />
                <button
                  type="button"
                  class="sh-btn-primary"
                  style="height: 28px; padding: 0 9px; font-size: 11.5px;"
                  @click="saveEdit(pt)" :disabled="saving"
                >
                  保存
                </button>
                <button
                  type="button"
                  class="sh-btn-ghost"
                  style="height: 28px; padding: 0 7px; font-size: 11.5px;"
                  @click="editingDate = ''" :disabled="saving"
                >
                  取消
                </button>
              </span>
              <span v-else class="sh-num" style="font-weight: 800;">
                持有 {{ fmt(pt.holding) }}
                <span v-if="pt.corrected" class="sh-mini-tag is-gold" style="margin-left: 5px;">已修正</span>
              </span>
            </div>

            <span
              class="sh-num"
              style="font-weight: 800; text-align: right;"
              :class="pt.delta > 0 ? 'sh-pos' : pt.delta < 0 ? 'sh-neg' : 'sh-muted'"
            >
              {{ pt.delta == null ? '期初' : pt.delta === 0 ? '0' : signed(pt.delta) }}
            </span>

            <button
              v-if="editingDate !== pt.recordId"
              type="button"
              class="sh-btn-text"
              style="justify-self: end;"
              @click="startEdit(pt)"
            >
              <Pencil :size="12" />
              <span>修正</span>
            </button>
            <span v-else />
            <button v-if="pt.corrected && editingDate !== pt.recordId" type="button" class="sh-btn-text sh-undo-correction"
              :disabled="saving" @click="saveEdit(pt, true)">撤销修正</button>
          </div>
          <p v-if="saveError" class="sh-edit-error" role="alert">{{ saveError }}</p>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, ref, watch } from 'vue'
import { ArrowLeft, ArrowUpRight, ChevronDown, CircleHelp, Pencil, Search, Star } from '@lucide/vue'
import { AGENT_MAP, dayInfo, fmt, portrait, shortDate, signed } from './inventoryLedger.js'
import { buildHeartPaperHistory, summarizeHeartPaperDays, summarizeHeartPaperWeeks } from '../../data/inventory/heartPaperChange.js'
import { useViewportTier } from '../../composables/useViewportTier.js'

const props = defineProps({
  records: { type: Array, required: true },
  from: { type: String, required: true },
  to: { type: String, required: true },
  favorites: { type: Set, required: true },
  changeCount: { type: Function, required: true },
  periodDays: { type: Number, required: true }
})
const emit = defineEmits(['jump-history'])
const scope = ref('all')
const granularity = ref('day')
const sortBy = ref('gain')
const searchText = ref('')
const showStill = ref(false)
const showTip = ref(false)
const mobileDetail = ref(false)
const detailBack = ref(null)
const selectedAgentId = ref('')
const editingDate = ref('')
const editDraft = ref(null)
const editInput = ref([])
const expectedCount = ref(null)
const saving = ref(false)
const saveError = ref('')

const history = computed(() => buildHeartPaperHistory(props.records, props.from, props.to))
const heart = computed(() => ({ scanDays: history.value.scanned.size }))

function setScope(next) {
  scope.value = next
  showStill.value = false
}

const allRows = computed(() => history.value.agents.map(item => ({
  id: item.id,
  agent: AGENT_MAP[item.id] || { id: item.id, name: item.name, q: item.rarity },
  gain: item.saved,
  used: item.used,
  holding: item.holding,
  isFav: props.favorites.has(item.id),
  series: item.series
})))

const favCount = computed(() => allRows.value.filter(r => r.isFav).length)
const goldCount = computed(() => allRows.value.filter(r => r.agent.q === 5).length)

const scopedRows = computed(() =>
  allRows.value.filter(r => {
    if (scope.value === 'fav') return r.isFav
    if (scope.value === 'gold') return r.agent.q === 5
    return true
  })
)

const changedCount = computed(
  () => scopedRows.value.filter(r => r.gain > 0 || r.used > 0).length
)

const scopeLabel = computed(() => {
  if (scope.value === 'fav') return '特别关注'
  if (scope.value === 'gold') return '金卡密探'
  return '全部密探'
})

const summary = computed(() => {
  let gain = 0
  let used = 0
  let usedAgents = 0
  let holding = 0
  let knownHoldings = 0
  for (const r of scopedRows.value) {
    gain += r.gain
    used += r.used
    if (r.used > 0) usedAgents++
    if (r.holding != null) { holding += r.holding; knownHoldings++ }
  }
  return {
    gain,
    used,
    usedAgents,
    holding: knownHoldings ? holding : null,
    knownHoldings,
    comparable: scopedRows.value.some(row => row.series.length > 1)
  }
})

const sortedScopedRows = computed(() => {
  const q = searchText.value.toLowerCase()
  return [...scopedRows.value]
    .filter(r => !q || r.agent.name.toLowerCase().includes(q))
    .sort((a, b) => {
      if (sortBy.value === 'used') return b.used - a.used || b.gain - a.gain
      if (sortBy.value === 'holding') return (b.holding ?? -1) - (a.holding ?? -1)
      return b.gain - a.gain || b.used - a.used || (b.holding ?? -1) - (a.holding ?? -1)
    })
})

const shouldShowAll = computed(
  () => showStill.value || sortBy.value === 'holding' || !!searchText.value
)

const visibleRows = computed(() =>
  shouldShowAll.value
    ? sortedScopedRows.value
    : sortedScopedRows.value.filter(r => r.gain > 0 || r.used > 0)
)

const hiddenStillCount = computed(() =>
  shouldShowAll.value ? 0 : sortedScopedRows.value.length - visibleRows.value.length
)

const selectedRow = computed(
  () => visibleRows.value.find(r => r.id === selectedAgentId.value) || visibleRows.value[0]
)

const selectedAgentHistory = computed(() => (selectedRow.value?.series || []).map(point => ({
  ...dayInfo(point.day), recordId: point.id, holding: point.stock, delta: point.delta,
  corrected: point.originalCount != null
})))
const reversedAgentHistory = computed(() => [...selectedAgentHistory.value].reverse())

const rhythmBuckets = computed(() => {
  const ids = new Set(scopedRows.value.map(row => row.id))
  const days = summarizeHeartPaperDays(history.value.agents.filter(agent => ids.has(agent.id)),
    history.value.scanned, history.value.hasPriorScan, props.from, props.to)
  const rows = granularity.value === 'day'
    ? days.filter(day => day.kind !== 'stale').map(day => ({ label: shortDate(day.day), gain: day.saved ?? 0, used: day.used ?? 0 }))
    : summarizeHeartPaperWeeks(days).filter(week => week.scanned).reverse()
      .map(week => ({ label: shortDate(week.start), gain: week.saved, used: week.used }))
  const maxV = Math.max(1, ...rows.map(row => Math.max(row.gain, row.used)))
  return rows.map(row => ({ ...row, gainH: row.gain / maxV * 40, usedH: row.used / maxV * 40 }))
})

const { isPhone } = useViewportTier()
const pairGap = computed(() => Math.max(isPhone.value ? 24 : 32, ...rhythmBuckets.value.map(row =>
  (String(Math.max(row.gain, row.used)).length + 1) * 7 + 4
)))
const chartW = computed(() => Math.max(isPhone.value ? 320 : 860, rhythmBuckets.value.length * (pairGap.value * 2 + 4) + 24))
const bucketW = computed(() => isPhone.value ? 12 : 24)
function bucketX(idx) {
  return 12 + (chartW.value - 24) * (idx + 0.5) / Math.max(1, rhythmBuckets.value.length)
}

const sparkMeta = computed(() => {
  const pts = selectedAgentHistory.value
  if (!pts.length) return { min: 0, max: 0, path: '', points: [] }
  const vals = pts.map(p => p.holding)
  const min = Math.min(...vals)
  const max = Math.max(...vals)
  const span = Math.max(1, max - min)
  const step = pts.length > 1 ? 364 / (pts.length - 1) : 0
  const mapped = pts.map((p, i) => ({
    ...p,
    x: Math.round((40 + i * step) * 10) / 10,
    y: Math.round((14 + ((max - p.holding) / span) * 54) * 10) / 10
  }))
  const path = mapped.map((p, i) => `${i === 0 ? 'M' : 'L'} ${p.x} ${p.y}`).join(' ')
  return { min, max, path, points: mapped }
})

function selectAgent(id) {
  selectedAgentId.value = id
  mobileDetail.value = true
  if (isPhone.value) nextTick(() => detailBack.value?.focus())
}

function backToAgents() {
  const list = detailBack.value?.closest('.sh-split')
  mobileDetail.value = false
  nextTick(() => list?.querySelector('.sh-agent-row[aria-selected="true"]')?.focus())
}

watch(() => [selectedRow.value?.id, props.from, props.to], () => {
  editingDate.value = ''
  saveError.value = ''
})

function startEdit(pt) {
  editingDate.value = pt.recordId
  expectedCount.value = pt.holding
  editDraft.value = pt.holding
  saveError.value = ''
  nextTick(() => {
    const input = editInput.value[0]
    input?.focus()
    if (isPhone.value) input?.scrollIntoView({ block: 'center' })
  })
}

async function saveEdit(point, undo = false) {
  if (saving.value || !selectedRow.value) return
  const value = undo ? null : editDraft.value
  if (!undo && (!Number.isInteger(value) || value < 0 || value > 2147483647)) {
    saveError.value = '持有数须为 0 至 2,147,483,647 之间的整数。'
    return
  }
  if (!undo && value === expectedCount.value) {
    editingDate.value = ''
    return
  }
  saving.value = true
  saveError.value = ''
  try {
    await props.changeCount({
      recordId: point.recordId, agentId: selectedRow.value.id, value,
      expectedCount: undo ? point.holding : expectedCount.value
    })
    editingDate.value = ''
  } catch (error) {
    saveError.value = error?.message || (undo ? '撤销失败，请重试' : '保存失败，请重试')
  } finally {
    saving.value = false
  }
}
</script>
