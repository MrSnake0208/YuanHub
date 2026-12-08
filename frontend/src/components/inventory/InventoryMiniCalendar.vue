<template>
  <div class="sh-cal" role="dialog" :aria-label="mode === 'range' ? '选择统计时段' : '选择日期'">
    <!-- 范围模式：顶部显示起止日期（中文短格式），点选切换起/止焦点 -->
    <div v-if="mode === 'range'" class="sh-cal-range-head">
      <button
        type="button"
        class="sh-cal-bound"
        :class="{ 'is-active': picking === 'from' }"
        @click="picking = 'from'; jumpMonthTo(draftFrom)"
      >
        <small>开始</small>
        <strong>{{ formatCnDate(draftFrom) }}</strong>
      </button>
      <span class="sh-muted" style="font-size: 12px;">至</span>
      <button
        type="button"
        class="sh-cal-bound"
        :class="{ 'is-active': picking === 'to' }"
        @click="picking = 'to'; jumpMonthTo(draftTo)"
      >
        <small>结束</small>
        <strong>{{ formatCnDate(draftTo) }}</strong>
      </button>
    </div>

    <!-- 月份切换头 -->
    <div class="sh-cal-nav">
      <button
        type="button"
        class="sh-cal-nav-btn"
        aria-label="上个月"
        @click="shiftMonth(-1)"
      >
        <ChevronLeft :size="15" />
      </button>
      <strong class="sh-cal-month sh-num">{{ viewYear }}年{{ viewMonth }}月</strong>
      <button
        type="button"
        class="sh-cal-nav-btn"
        aria-label="下个月"
        @click="shiftMonth(1)"
      >
        <ChevronRight :size="15" />
      </button>
    </div>

    <!-- 星期行 -->
    <div class="sh-cal-grid sh-cal-weeks" aria-hidden="true">
      <span v-for="w in WEEKDAYS" :key="w">{{ w }}</span>
    </div>

    <!-- 日期格 -->
    <div class="sh-cal-grid">
      <span v-for="n in leadingBlanks" :key="'b-' + n" class="sh-cal-blank" />
      <button
        v-for="cell in monthCells"
        :key="cell.iso"
        type="button"
        class="sh-cal-day sh-num"
        :class="dayClass(cell)"
        :aria-pressed="isDaySelected(cell.iso)"
        :aria-label="formatCnDate(cell.iso)"
        @click="onPickDay(cell.iso)"
      >
        {{ cell.day }}
      </button>
    </div>

    <div v-if="mode === 'range'" class="sh-cal-foot">
      <button type="button" class="sh-btn-primary sh-cal-done" @click="$emit('update-range', { from: draftFrom, to: draftTo })">
        完成
      </button>
    </div>
  </div>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { ChevronLeft, ChevronRight } from '@lucide/vue'
import { businessDate } from '../../utils/businessDay.js'
import { formatCnDate } from './inventoryLedger.js'

const WEEKDAYS = ['一', '二', '三', '四', '五', '六', '日']

const props = defineProps({
  mode: { type: String, default: 'single' }, // 'single' | 'range'
  selectedDate: { type: String, default: '' },
  from: { type: String, default: businessDate },
  to: { type: String, default: businessDate },
  activeDates: { type: Object, default: null }, // Set<string>
  initialMonth: { type: String, default: () => businessDate().slice(0, 7) } // YYYY-MM
})

const emit = defineEmits(['select-date', 'update-range', 'view-month'])

function parseYearMonth(str) {
  const m = (str || '').match(/^(\d{4})-(\d{2})/)
  if (m) return { y: Number(m[1]), m: Number(m[2]) }
  return { y: new Date().getFullYear(), m: new Date().getMonth() + 1 }
}

const initYM = parseYearMonth(
  props.mode === 'range'
    ? props.from || props.initialMonth
    : props.selectedDate || props.initialMonth
)
const viewYear = ref(initYM.y)
const viewMonth = ref(initYM.m)
const picking = ref('from')
const draftFrom = ref(props.from)
const draftTo = ref(props.to)
watch([viewYear, viewMonth], ([year, month]) => emit('view-month', `${year}-${String(month).padStart(2, '0')}`), { immediate: true })

watch(
  () => props.selectedDate,
  val => {
    if (props.mode === 'single' && val) jumpMonthTo(val)
  }
)

function jumpMonthTo(iso) {
  if (!iso) return
  const ym = parseYearMonth(iso)
  viewYear.value = ym.y
  viewMonth.value = ym.m
}

function shiftMonth(delta) {
  let m = viewMonth.value + delta
  let y = viewYear.value
  if (m < 1) {
    m = 12
    y -= 1
  } else if (m > 12) {
    m = 1
    y += 1
  }
  viewYear.value = y
  viewMonth.value = m
}

const leadingBlanks = computed(() => {
  const firstDow = new Date(viewYear.value, viewMonth.value - 1, 1).getDay()
  return (firstDow + 6) % 7
})

const monthCells = computed(() => {
  const daysInMonth = new Date(viewYear.value, viewMonth.value, 0).getDate()
  const ym = `${viewYear.value}-${String(viewMonth.value).padStart(2, '0')}`
  const list = []
  for (let d = 1; d <= daysInMonth; d++) {
    const iso = `${ym}-${String(d).padStart(2, '0')}`
    list.push({
      day: d,
      iso,
      hasRecord: props.activeDates?.has(iso)
    })
  }
  return list
})

function isDaySelected(iso) {
  if (props.mode === 'single') return props.selectedDate === iso
  return iso === draftFrom.value || iso === draftTo.value
}

function dayClass(cell) {
  if (props.mode === 'single') {
    return {
      'is-has': cell.hasRecord,
      'is-dim': props.activeDates && !cell.hasRecord,
      'is-selected': props.selectedDate === cell.iso
    }
  }
  const inRange = cell.iso > draftFrom.value && cell.iso < draftTo.value
  return {
    'is-has': true,
    'is-in-range': inRange,
    'is-selected': cell.iso === draftFrom.value || cell.iso === draftTo.value
  }
}

function onPickDay(iso) {
  if (props.mode === 'single') {
    emit('select-date', iso)
    return
  }
  let nextFrom = draftFrom.value
  let nextTo = draftTo.value
  if (picking.value === 'from') {
    nextFrom = iso
    if (nextTo && nextFrom > nextTo) {
      nextTo = nextFrom
    }
    picking.value = 'to'
  } else {
    nextTo = iso
    if (nextFrom && nextTo < nextFrom) {
      const tmp = nextFrom
      nextFrom = nextTo
      nextTo = tmp
    }
    picking.value = 'from'
  }
  draftFrom.value = nextFrom
  draftTo.value = nextTo
}
</script>
