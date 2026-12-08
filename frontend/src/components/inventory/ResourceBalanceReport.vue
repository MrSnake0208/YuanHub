<template>
  <div>
    <!-- 顶部三资源高密度概览（白金币 +邮件/+茱萸 默认不勾） -->
    <div class="sh-draw-summary">
      <article
        v-for="res in draw.resources"
        :key="res.id"
        class="sh-res-card"
        :class="{ 'is-selected': activeResId === res.id }"
        @click="activeResId = res.id"
      >
        <div class="sh-res-top">
          <button type="button" class="sh-res-id sh-btn-text" :aria-pressed="activeResId === res.id" @click="activeResId = res.id">
            <img :src="icon(res.id)" alt="" />
            <span>{{ res.name }}</span>
          </button>
          <span
            class="sh-delta-badge"
            :class="res.delta > 0 ? 'is-pos' : res.delta < 0 ? 'is-neg' : ''"
          >
            {{ signed(res.delta) }}
          </span>
        </div>

        <div class="sh-res-main">
          <strong class="sh-res-val">{{ fmt(res.n) }}</strong>
          <span class="sh-res-meta sh-muted sh-num">
            <span>{{ res.firstCount ? '首笔盘点' : '期初' }} {{ fmt(res.start) }}</span>
            <span>入 <b class="sh-pos">+{{ fmt(res.totalIncome) }}</b></span>
            <span v-if="res.totalExpense < 0">出 <b class="sh-neg">{{ signed(res.totalExpense) }}</b></span>
            <span v-if="res.adjustment">盘点 <b :class="res.adjustment > 0 ? 'sh-pos' : 'sh-neg'">{{ signed(res.adjustment) }}</b></span>
          </span>
        </div>

        <!-- 白金币可勾小块：默认不勾，未勾时弱化显示「全部算上 14,549」，勾后加粗「已选合计」 -->
        <div v-if="res.id === 'baijinbi'" class="sh-coin-eq" @click.stop>
          <button
            type="button"
            class="sh-eq-chip"
            :class="{ 'is-on': includeMail }"
            :aria-pressed="includeMail"
            @click="includeMail = !includeMail; activeResId = 'baijinbi'"
          >
            <Check v-if="includeMail" :size="12" />
            <Mail v-else :size="12" />
            <span>+邮件 {{ fmt(draw.mail) }}</span>
          </button>
          <button
            type="button"
            class="sh-eq-chip"
            :class="{ 'is-on': includeZhuyu }"
            :aria-pressed="includeZhuyu"
            @click="includeZhuyu = !includeZhuyu; activeResId = 'baijinbi'"
          >
            <Check v-if="includeZhuyu" :size="12" />
            <Sparkles v-else :size="12" />
            <span>+茱萸 {{ fmt(zhuyuCoinValue) }}</span>
          </button>

          <span v-if="hasCoinAddition" class="sh-eq-total is-strong">
            <span>已选合计</span>
            <strong>{{ fmt(coinEffectiveTotal) }}</strong>
          </span>
          <span v-else class="sh-eq-total is-subtle">
            <span>全部算上</span>
            <span class="sh-num">{{ fmt(coinAllTotal) }}</span>
          </span>
        </div>

        <!-- 符传 / 天机符传底行 -->
        <div v-else class="sh-res-foot" @click.stop>
          <span v-if="res.id === 'fuchuan'" class="sh-res-foot-info">
            <span>待领邮件 {{ fmt(draw.mailTickets) }}</span>
            <span>盘点 {{ res.lastCount || '—' }}</span>
          </span>
          <span v-else class="sh-res-foot-info">
            <span>盘点 {{ res.lastCount || '—' }}</span>
            <span>日均 {{ dailyAvg(res) }}</span>
          </span>
          <button
            type="button"
            class="sh-btn-text"
            @click="$emit('jump-history', { item: res.id, query: res.name, entityType: 'item' })"
          >
            <span>查流水</span>
            <ArrowUpRight :size="13" />
          </button>
        </div>
      </article>
    </div>

    <!-- 主体两栏：左 走势+带数字的彩色深浅日格，右 当日明细+收支去向 -->
    <div class="sh-draw-grid">
      <section class="sh-card">
        <div class="sh-card-head">
          <div style="display: flex; align-items: center; gap: 8px; flex-wrap: wrap;">
            <h3 class="sh-card-title">
              {{ activeRes.name }}走势与逐日变动
            </h3>
            <span v-if="activeRes.id === 'baijinbi' && hasCoinAddition" class="sh-mini-tag is-gold">
              已选合计
            </span>
          </div>
          <div style="display: flex; align-items: center; gap: 6px;">
            <div class="sh-seg" role="group" aria-label="切换资源">
              <button
                v-for="r in draw.resources"
                :key="r.id"
                type="button"
                class="sh-seg-btn"
                :class="{ 'is-active': activeResId === r.id }"
                @click="activeResId = r.id"
              >
                {{ r.name }}
              </button>
            </div>
            <div class="sh-tip-wrap">
              <button
                type="button"
                class="sh-tip-btn"
                aria-label="统计口径说明"
                @click="showTip = !showTip"
              >
                <CircleHelp :size="15" />
              </button>
              <div v-if="showTip" class="sh-tip-box">
                折线默认展示实际背包余额，下方日格展示当日净增减；点击任意日期在右侧查看当天对应流水。勾选「+邮件」或「+茱萸（每份折合 50 白金币）」后，走势图同步切换为已选合计口径。
              </div>
            </div>
          </div>
        </div>

        <div class="sh-chart-box">
          <p v-if="mailError" role="alert">{{ mailError }} <button class="sh-btn-text" type="button" @click="loadMail">重新读取</button></p>
          <p v-else-if="mailLoading" role="status">正在读取邮件历史…</p>
          <svg
            class="sh-svg"
            :viewBox="`0 0 ${W} ${H}`"
            role="img"
            :aria-label="`${activeRes.name}库存走势与逐日变动`"
          >
            <!-- 纵轴网格与刻度 -->
            <g v-for="t in yTicks" :key="t.y">
              <line
                :x1="PAD.l"
                :x2="W - PAD.r"
                :y1="t.y"
                :y2="t.y"
                stroke="var(--line)"
                stroke-dasharray="3 3"
              />
              <text
                :x="PAD.l - 8"
                :y="t.y + 4"
                text-anchor="end"
                fill="var(--ink-60)"
                font-size="11"
                font-family="var(--font-d)"
                font-weight="700"
              >
                {{ fmt(t.val) }}
              </text>
            </g>

            <!-- 选中日竖线 -->
            <line
              v-if="selectedPoint"
              :x1="selectedPoint.x"
              :x2="selectedPoint.x"
              :y1="PAD.t"
              :y2="H - 22"
              stroke="var(--accent)"
              stroke-width="1.5"
              stroke-dasharray="3 2"
            />

            <!-- 面积填充 -->
            <path
              v-if="areaPath"
              :d="areaPath"
              fill="var(--yellow)"
              fill-opacity="0.22"
            />

            <!-- 折线 -->
            <path
              v-if="linePath"
              :d="linePath"
              fill="none"
              stroke="var(--tea)"
              stroke-width="2.2"
              stroke-linejoin="round"
              stroke-linecap="round"
            />

            <!-- 折线数据点 -->
            <g v-for="(pt, idx) in chartPoints" v-show="pt.val != null" :key="pt.date">
              <title>{{ pt.label }} · 余额 {{ fmt(pt.val) }}</title>
              <circle
                v-if="idx === selectedIdx"
                :cx="pt.x"
                :cy="pt.y"
                r="8"
                fill="var(--yellow)"
                fill-opacity="0.7"
              />
              <circle
                :cx="pt.x"
                :cy="pt.y"
                :r="idx === selectedIdx ? 4.5 : pt.delta !== 0 ? 3 : 2"
                :fill="idx === selectedIdx ? 'var(--tea)' : pt.delta < 0 ? 'var(--rouge)' : 'var(--accent-strong)'"
                stroke="var(--surface)"
                stroke-width="1.5"
                style="cursor: pointer;"
                @click="selectedIdx = idx"
              />
            </g>
            <text v-if="firstPoint" :x="firstPoint.x + 6" :y="Math.max(PAD.t + 10, firstPoint.y - 7)"
              fill="var(--ink)" stroke="var(--surface)" stroke-width="3" paint-order="stroke"
              font-size="14" font-family="var(--font-d)" font-weight="800">
              {{ fmt(firstPoint.val) }}
            </text>

            <!-- 下部逐日净变基准线 -->
            <line
              :x1="PAD.l"
              :x2="W - PAD.r"
              :y1="BAR_ZERO"
              :y2="BAR_ZERO"
              stroke="var(--line)"
            />
            <text
              :x="PAD.l - 8"
              :y="BAR_ZERO + 3"
              text-anchor="end"
              fill="var(--ink-35)"
              font-size="10"
              font-family="var(--font-b)"
              font-weight="700"
            >
              日变
            </text>

            <!-- 逐日净变柱条 -->
            <g v-for="(pt, idx) in chartPoints" :key="'b-' + pt.date">
              <rect
                v-if="pt.delta != null && pt.delta !== 0"
                :x="pt.x - barWidth / 2"
                :y="pt.delta > 0 ? BAR_ZERO - pt.barH : BAR_ZERO"
                :width="barWidth"
                :height="Math.max(2, pt.barH)"
                :rx="2"
                :fill="pt.delta > 0 ? 'var(--accent)' : 'var(--rouge)'"
                :opacity="idx === selectedIdx ? 1 : 0.72"
                style="cursor: pointer;"
                @click="selectedIdx = idx"
              />
              <circle
                v-else
                :cx="pt.x"
                :cy="BAR_ZERO"
                r="1.5"
                fill="var(--line)"
              />
              <!-- 扩大点击列热区 -->
              <rect
                :x="pt.x - stepX / 2"
                :y="PAD.t"
                :width="stepX"
                :height="H - PAD.t - 20"
                fill="transparent"
                style="cursor: pointer;"
                @click="selectedIdx = idx"
              />
            </g>

            <!-- 横轴日期标签 -->
            <text
              v-for="tick in xAxisTicks"
              :key="tick.date"
              :x="tick.x"
              :y="H - 5"
              text-anchor="middle"
              fill="var(--ink-60)"
              font-size="11"
              font-family="var(--font-d)"
              font-weight="700"
            >
              {{ tick.short }}
            </text>
          </svg>

          <!-- 10×3 带数字日格：color-mix 混 --yellow-deep / --rouge 深浅上色，零变化虚线弱化 -->
          <div class="sh-day-strip" role="listbox" aria-label="按日净变化">
            <button
              v-for="(pt, idx) in chartPoints"
              :key="'c-' + pt.date"
              type="button"
              role="option"
              class="sh-day-cell"
              :class="{
                'is-pos': pt.delta > 0,
                'is-neg': pt.delta < 0,
                'is-quiet': pt.delta == null || pt.delta === 0,
                'is-selected': idx === selectedIdx
              }"
              :style="dayCellStyle(pt)"
              :aria-selected="idx === selectedIdx"
              :aria-label="`${pt.label}，余额 ${fmt(pt.val)}，净变 ${signed(pt.delta)}`"
              @click="selectedIdx = idx"
            >
              <span class="sh-day-cell-d">{{ pt.short }}</span>
              <span
                class="sh-day-cell-v"
                :class="pt.delta > 0 ? 'sh-pos' : pt.delta < 0 ? 'sh-neg' : 'sh-muted'"
              >
                {{ pt.delta === 0 ? '0' : compactSigned(pt.delta) }}
              </span>
            </button>
          </div>
        </div>
      </section>

      <!-- 右侧：上半 当天明细，下半 收支去向 -->
      <div class="sh-side-stack">
        <section class="sh-card">
          <div class="sh-card-head">
            <h3 class="sh-card-title">
              <CalendarDays :size="15" />
              <span>{{ selectedDayObj.label }} {{ selectedDayObj.dow }}</span>
            </h3>
            <button
              type="button"
              class="sh-btn-text"
              @click="$emit('jump-history', { date: selectedDayObj.date, item: activeRes.id, query: activeRes.name, entityType: 'item' })"
            >
              <span>历史查看</span>
              <ArrowUpRight :size="13" />
            </button>
          </div>
          <div class="sh-card-body">
            <div class="sh-day-kpi">
              <div>
                <span class="sh-muted" style="font-size: 11.5px;">当日{{ activeRes.name }}余额</span>
                <div class="sh-num" style="font-size: 20px; font-weight: 900;">
                  {{ fmt(selectedPoint?.val) }}
                </div>
              </div>
              <div style="text-align: right;">
                <span class="sh-muted" style="font-size: 11.5px;">当日净变</span>
                <div
                  class="sh-num"
                  style="font-size: 17px; font-weight: 900;"
                  :class="selectedDelta > 0 ? 'sh-pos' : selectedDelta < 0 ? 'sh-neg' : 'sh-muted'"
                >
                  {{ selectedDelta === 0 ? '0' : signed(selectedDelta) }}
                </div>
              </div>
            </div>

            <div class="sh-day-rec-list">
              <template v-if="selectedDayRecords.length">
                <div
                  v-for="rec in selectedDayRecords"
                  :key="rec.id"
                  class="sh-day-rec-row"
                >
                  <div style="min-width: 0;">
                    <div style="display: flex; align-items: center; gap: 6px;">
                      <span class="sh-num sh-muted" style="font-size: 11px;">{{ rec.time }}</span>
                      <span class="sh-kind-badge" :class="kindLabelColor(rec.kind)">{{ rec.title }}</span>
                      <span style="font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">
                        {{ rec.source }}
                      </span>
                    </div>
                  </div>
                  <div class="sh-num" style="font-weight: 800; white-space: nowrap;">
                    <span
                      v-for="(ln, i) in rec.matchedLines"
                      :key="ln[0]"
                      :class="ln[2] > 0 ? 'sh-pos' : 'sh-neg'"
                      :style="{ marginLeft: i ? '8px' : '0' }"
                    >
                      {{ ln[1] }} {{ signed(ln[2]) }}
                    </span>
                  </div>
                </div>
              </template>
              <div
                v-else
                class="sh-muted"
                style="padding: 18px 8px; text-align: center; font-size: 12px;"
              >
                当日无{{ activeRes.name }}变动记录
              </div>
            </div>
          </div>
        </section>

        <section class="sh-card">
          <div class="sh-card-head">
            <h3 class="sh-card-title">{{ activeRes.name }}收支去向</h3>
          </div>
          <div class="sh-card-body" style="display: flex; flex-direction: column; gap: 12px;">
            <div>
              <div class="sh-bar-row" style="margin-bottom: 6px;">
                <span class="sh-muted">本期收入</span>
                <strong class="sh-num sh-pos">+{{ fmt(activeRes.totalIncome) }}</strong>
              </div>
              <div v-if="activeRes.income.length" class="sh-bar-list">
                <button
                  v-for="row in activeRes.income"
                  :key="row.source"
                  type="button"
                  class="sh-bar-item"
                  @click="$emit('jump-history', { source: row.channel, item: activeRes.id, query: activeRes.name, entityType: 'item' })"
                >
                  <div class="sh-bar-item-body">
                    <div class="sh-bar-row">
                      <span>{{ row.source }}</span>
                      <span class="sh-num sh-pos">
                        +{{ fmt(row.n) }}
                        <small class="sh-muted" style="margin-left: 4px;">
                          {{ pct(row.n, activeRes.totalIncome) }}%
                        </small>
                      </span>
                    </div>
                    <div class="sh-bar-track">
                      <div
                        class="sh-bar-fill"
                        :style="{ width: pct(row.n, activeRes.totalIncome) + '%' }"
                      />
                    </div>
                  </div>
                  <ChevronRight :size="14" class="sh-bar-arrow" />
                </button>
              </div>
              <div v-else class="sh-muted" style="font-size: 12px;">本期无收入记录</div>
              <div v-if="activeRes.adjustment > 0" class="sh-bar-row sh-snapshot-adjustment">
                <span>盘点调整</span><strong class="sh-num sh-pos">{{ signed(activeRes.adjustment) }}</strong>
              </div>
            </div>

            <div style="border-top: 1px dashed var(--line); padding-top: 10px;">
              <div class="sh-bar-row" style="margin-bottom: 6px;">
                <span class="sh-muted">本期支出</span>
                <strong class="sh-num" :class="activeRes.totalExpense < 0 ? 'sh-neg' : 'sh-muted'">
                  {{ activeRes.totalExpense < 0 ? signed(activeRes.totalExpense) : '0' }}
                </strong>
              </div>
              <div v-if="activeRes.expense.length" class="sh-bar-list">
                <button
                  v-for="row in activeRes.expense"
                  :key="row.source"
                  type="button"
                  class="sh-bar-item"
                  @click="$emit('jump-history', { source: row.channel, item: activeRes.id, query: activeRes.name, entityType: 'item' })"
                >
                  <div class="sh-bar-item-body">
                    <div class="sh-bar-row">
                      <span>{{ row.source }}</span>
                      <span class="sh-num sh-neg">
                        {{ signed(row.n) }}
                        <small class="sh-muted" style="margin-left: 4px;">
                          {{ pct(Math.abs(row.n), Math.abs(activeRes.totalExpense)) }}%
                        </small>
                      </span>
                    </div>
                    <div class="sh-bar-track">
                      <div
                        class="sh-bar-fill is-exp"
                        :style="{ width: pct(Math.abs(row.n), Math.abs(activeRes.totalExpense)) + '%' }"
                      />
                    </div>
                  </div>
                  <ChevronRight :size="14" class="sh-bar-arrow" />
                </button>
              </div>
              <div v-else class="sh-muted" style="font-size: 12px;">本期无支出记录</div>
              <div v-if="activeRes.adjustment < 0" class="sh-bar-row sh-snapshot-adjustment">
                <span>盘点调整</span><strong class="sh-num sh-neg">{{ signed(activeRes.adjustment) }}</strong>
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { ArrowUpRight, CalendarDays, Check, ChevronRight, CircleHelp, Mail, Sparkles } from '@lucide/vue'
import { drawLedger, fmt, signed, icon, kindLabelColor } from './inventoryLedger.js'
import { localDayKey } from '../../data/inventory/acquiredStats.js'
import { businessDate } from '../../utils/businessDay.js'

const props = defineProps({
  records: { type: Array, required: true },
  from: { type: String, required: true },
  to: { type: String, required: true },
  readMailbox: { type: Function, required: true },
  loadMailbox: { type: Function, required: true },
  mailboxRevision: Number
})
defineEmits(['jump-history'])

const activeResId = ref('baijinbi')
const includeMail = ref(false)
const includeZhuyu = ref(false)
const showTip = ref(false)
const selectedIdx = ref(0)
const mailbox = ref(null)
const mailData = ref(null)
const mailError = ref('')
const mailLoading = ref(false)
let mailSeq = 0
let summarySeq = 0
const basis = computed(() => includeMail.value ? (includeZhuyu.value ? 'all' : 'mailbox') : includeZhuyu.value ? 'zhuyu' : 'actual')
const draw = computed(() => drawLedger(
  includeMail.value && mailData.value ? mailData.value.records : props.records,
  props.from, props.to, mailData.value?.history.at(-1) || (props.to === businessDate() ? mailbox.value : null),
  mailData.value?.history || [], basis.value
))

async function loadMail() {
  const seq = ++mailSeq
  mailData.value = null
  mailError.value = ''
  mailLoading.value = includeMail.value
  if (!includeMail.value) return
  const from = localDayKey(props.records.at(-1)?.effective_at) || props.from
  try {
    const result = await props.loadMailbox(from < props.from ? from : props.from, props.to)
    if (seq === mailSeq) mailData.value = result
  } catch (err) {
    if (seq === mailSeq) mailError.value = err?.message || '邮件历史读取失败'
  } finally {
    if (seq === mailSeq) mailLoading.value = false
  }
}

watch(() => [props.mailboxRevision, props.records], async () => {
  const seq = ++summarySeq
  try {
    const result = await props.readMailbox()
    if (seq === summarySeq) mailbox.value = result
  } catch {
    if (seq === summarySeq) mailbox.value = null
  }
}, { immediate: true })
watch(() => [includeMail.value, props.mailboxRevision, props.from, props.to, props.records], loadMail)
onBeforeUnmount(() => { mailSeq++; summarySeq++ })

watch(() => [props.from, props.to], () => {
  selectedIdx.value = Math.max(0, draw.value.days.length - 1)
}, { immediate: true })

const zhuyuCoinValue = computed(() => draw.value.zhuyu == null ? null : draw.value.zhuyu * 50)
const hasCoinAddition = computed(() => includeMail.value || includeZhuyu.value)
const coinRes = computed(() => draw.value.resources[0])
const coinEffectiveTotal = computed(() => {
  const counts = [coinRes.value.n, includeMail.value ? draw.value.mail : 0, includeZhuyu.value ? zhuyuCoinValue.value : 0]
  return counts.some(count => count == null) ? null : counts.reduce((sum, count) => sum + count, 0)
})
const coinAllTotal = computed(() => [coinRes.value.n, draw.value.mail, zhuyuCoinValue.value].some(x => x == null)
  ? null : coinRes.value.n + draw.value.mail + zhuyuCoinValue.value)
const activeRes = computed(() => draw.value.resources.find(r => r.id === activeResId.value))

const W = 680
const H = 266
const PAD = { t: 18, r: 16, b: 86, l: 54 }
const LINE_H = H - PAD.t - PAD.b
const BAR_ZERO = H - 46
const BAR_MAX_H = 22

const yBounds = computed(() => {
  const vals = activeRes.value.series.filter(v => v != null)
  if (!vals.length) return { min: 0, max: 1 }
  let min = Math.min(...vals)
  let max = Math.max(...vals)
  if (min === max) {
    min = Math.max(0, min - 10)
    max = max + 10
  } else {
    const pad = Math.ceil((max - min) * 0.14)
    min = Math.floor((min - pad) / 10) * 10
    max = Math.ceil((max + pad) / 10) * 10
    if (min < 0 && Math.min(...vals) >= 0) min = 0
  }
  return { min, max }
})

const yTicks = computed(() => {
  const { min, max } = yBounds.value
  const steps = 3
  const list = []
  for (let i = 0; i <= steps; i++) {
    const ratio = i / steps
    const val = Math.round(max - (max - min) * ratio)
    const y = Math.round(PAD.t + LINE_H * ratio)
    list.push({ val, y })
  }
  return list
})

const maxAbsDaily = computed(() => {
  const m = Math.max(...activeRes.value.daily.map(d => Math.abs(d)), 1)
  return m
})

const stepX = computed(() => {
  const n = Math.max(1, draw.value.days.length - 1)
  return (W - PAD.l - PAD.r) / n
})

const barWidth = computed(() => Math.min(14, Math.max(4, stepX.value * 0.56)))

const chartPoints = computed(() => {
  const { min, max } = yBounds.value
  const span = Math.max(1, max - min)
  const len = draw.value.days.length
  return draw.value.days.map((d, i) => {
    const val = activeRes.value.series[i]
    const delta = activeRes.value.daily[i]
    const x = len === 1 ? (PAD.l + W - PAD.r) / 2 : PAD.l + i * stepX.value
    const y = val == null ? null : PAD.t + ((max - val) / span) * LINE_H
    const barH = (Math.abs(delta) / maxAbsDaily.value) * BAR_MAX_H
    return {
      ...d,
      val,
      delta,
      x: Math.round(x * 10) / 10,
      y: y == null ? null : Math.round(y * 10) / 10,
      barH: Math.round(barH * 10) / 10
    }
  })
})
const firstPoint = computed(() => chartPoints.value.find(point => point.val != null))

function dayCellStyle(pt) {
  if (!pt.delta) return {}
  const k = Math.max(0.18, Math.abs(pt.delta) / maxAbsDaily.value)
  return { '--k': k.toFixed(3) }
}

const linePath = computed(() => {
  return chartPoints.value
    .map((p, i, points) => p.y == null ? '' : `${points[i - 1]?.y == null ? 'M' : 'L'} ${p.x} ${p.y}`)
    .join(' ')
})

const areaPath = computed(() => {
  const points = chartPoints.value.filter(p => p.y != null)
  if (points.length < 2 || linePath.value.split('M').length !== 2) return ''
  const first = points[0]
  const last = points.at(-1)
  const bottomY = PAD.t + LINE_H
  return `${linePath.value} L ${last.x} ${bottomY} L ${first.x} ${bottomY} Z`
})

const xAxisTicks = computed(() => {
  const pts = chartPoints.value
  if (pts.length <= 7) return pts
  const stride = Math.max(1, Math.floor((pts.length - 1) / 5))
  const ticks = []
  for (let i = 0; i < pts.length; i += stride) {
    ticks.push(pts[i])
  }
  if (ticks[ticks.length - 1]?.date !== pts[pts.length - 1]?.date) {
    ticks.push(pts[pts.length - 1])
  }
  return ticks
})

const selectedPoint = computed(() => chartPoints.value[selectedIdx.value] || chartPoints.value[0])
const selectedDayObj = computed(
  () => draw.value.days[selectedIdx.value] || draw.value.days[0] || { date: '', label: '', dow: '' }
)
const selectedDelta = computed(() => activeRes.value.daily[selectedIdx.value])

const selectedDayRecords = computed(() => {
  const date = selectedDayObj.value.date
  if (!date) return []
  return draw.value.rows.filter(r => r.date === date && r.lines)
    .map(r => {
      const matchedLines = r.lines.filter(ln => ln[0] === activeRes.value.id)
      return { ...r, matchedLines }
    })
    .filter(r => r.matchedLines.length > 0)
})

function pct(part, total) {
  if (!total) return 0
  return Math.max(2, Math.round((part / total) * 100))
}

function dailyAvg(res) {
  const d = Math.max(1, draw.value.days.length)
  return res.delta == null ? '—' : (res.delta / d).toFixed(1)
}

function compactSigned(n) {
  if (Math.abs(n) >= 1000) {
    return (n > 0 ? '+' : '−') + (Math.abs(n) / 1000).toFixed(1) + 'k'
  }
  return signed(n)
}

</script>
