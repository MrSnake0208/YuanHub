<template>
  <section class="sh-card sh-report-panel hc-day-panel">
    <div class="sh-card-head">
      <h3 class="sh-card-title">{{ info.label }} {{ info.dow }}</h3>
      <button type="button" class="sh-btn-text" @click="emit('history')"><span>历史查看</span><ArrowUpRight :size="13" /></button>
    </div>
    <p class="hc-sum sh-num">
      <template v-if="row.kind === 'stale'">这天没有盘点<template v-if="row.previous">，沿用 {{ shortDate(row.previous) }} 的数</template></template>
      <template v-else-if="row.kind === 'base'">第一次盘点，之后的变化从这天算起</template>
      <template v-else-if="row.kind === 'zero' && !row.added.length">和 {{ shortDate(row.previous) }} 一样，没有变化</template>
      <template v-else-if="row.loggedOnly">盘点后记的获得</template>
      <template v-else-if="row.gapFrom">和 {{ shortDate(row.gapFrom) }} 比，中间几天没有盘点</template>
      <template v-else-if="row.previous">和 {{ shortDate(row.previous) }} 盘点时比</template>
      <span v-if="row.total != null">共持有 <b>{{ fmt(row.total) }}</b> 张</span>
    </p>
    <div class="hc-day-list sh-report-scroll" tabindex="0" role="region" aria-label="当天每位密探的变化">
      <template v-for="group in groups" :key="group.label">
        <h4><span>{{ group.label }}</span><b class="sh-num" :class="group.tone">{{ group.sign }}{{ fmt(group.sum) }}</b></h4>
        <button v-for="item in group.rows" :key="item.id" type="button" class="hc-day-row" @click="emit('open-agent', item.id)">
          <HeartIcon :id="item.id" class="is-sm" />
          <span class="hc-day-name"><strong>{{ AGENT_MAP[item.id]?.name || item.name }}</strong><small v-if="item.logged">盘点后记的{{ item.logged === item.amount ? '' : ' +' + fmt(item.logged) }}</small></span>
          <span class="hc-day-left sh-num"><template v-if="group.sign && row.stocks.get(item.id) != null">持有 {{ fmt(row.stocks.get(item.id)) }}</template></span>
          <b class="sh-num" :class="group.tone">{{ group.sign }}{{ fmt(item.amount) }}</b>
          <ChevronRight :size="13" class="sh-muted" />
        </button>
      </template>
    </div>
  </section>
</template>

<script setup>
import { computed } from 'vue'
import { ArrowUpRight, ChevronRight } from '@lucide/vue'
import { AGENT_MAP, dayInfo, fmt, shortDate } from './inventoryLedger.js'
import HeartIcon from './HeartIcon.vue'

const props = defineProps({ row: { type: Object, required: true } })
const emit = defineEmits(['open-agent', 'history'])
const info = computed(() => dayInfo(props.row.day))
const groups = computed(() => [
  { label: '用于养成', rows: props.row.uses, sign: '−', tone: 'sh-neg' },
  { label: '攒下', rows: props.row.gains, sign: '+', tone: 'sh-pos' },
  { label: '首次盘点到，不算攒下', rows: props.row.added, sign: '', tone: 'sh-muted' }
].filter(group => group.rows.length).map(group => ({ ...group, sum: group.rows.reduce((n, item) => n + item.amount, 0) })))
</script>

<style>
.hc-day-panel .hc-sum { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 2px 10px; margin: 0; padding: 8px 14px; color: var(--ink-60); font-size: 12px; }
.hc-sum b { color: var(--ink); font-size: 14px; }
.hc-day-list { padding-bottom: 8px; }
.hc-day-list h4 { display: flex; justify-content: space-between; margin: 0; padding: 7px 34px 3px 14px; border-top: 1px solid var(--line); color: var(--ink-60); font-size: 12px; font-weight: 700; }
.hc-day-row { display: grid; grid-template-columns: 28px minmax(0, 1fr) auto 42px 13px; align-items: center; gap: 8px; width: 100%; min-height: 38px; padding: 3px 13px 3px 14px; border: 0; background: transparent; color: var(--ink); font-size: 13px; text-align: left; cursor: pointer; }
.hc-day-row > b { text-align: right; font-size: 14px; }
.hc-day-name { display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px; min-width: 0; white-space: nowrap; }
.hc-day-name small, .hc-day-left { color: var(--ink-60); font-size: 12px; }
@media (hover: hover) { .hc-day-row:hover { background: var(--cream); } }
@media (max-width: 767px) { .hc-day-row { min-height: 44px; } }
</style>
