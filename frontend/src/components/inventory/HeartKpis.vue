<template>
  <section class="sh-kpi-strip" aria-label="心纸汇总指标">
    <div class="sh-kpi-cell">
      <span class="sh-kpi-label">本期攒下</span>
      <strong class="sh-kpi-val sh-pos">
        <template v-if="summary.comparable || summary.gain > 0">{{ fmt(summary.gain) }}<small>张</small></template>
        <template v-else>—</template>
      </strong>
      <span class="sh-kpi-sub">{{ scopeLabel }}</span>
    </div>
    <div class="sh-kpi-cell">
      <span class="sh-kpi-label">用于养成</span>
      <strong class="sh-kpi-val">
        <template v-if="summary.comparable">{{ fmt(summary.used) }}<small>张</small></template>
        <template v-else>—</template>
      </strong>
      <span class="sh-kpi-sub">{{ summary.usedAgents }} 位密探</span>
    </div>
    <div class="sh-kpi-cell">
      <span class="sh-kpi-label">当前持有</span>
      <strong class="sh-kpi-val">{{ fmt(summary.holding) }}<small>张</small></strong>
      <span class="sh-kpi-sub">{{ summary.knownHoldings }} 位有持有数</span>
    </div>
    <div class="sh-kpi-cell">
      <template v-if="singleDay">
        <span class="sh-kpi-label">对比基准</span>
        <strong class="sh-kpi-val">{{ baselineDate || '—' }}</strong>
        <span class="sh-kpi-sub">{{ baselineDate ? '与该次扫描比较' : '此前没有扫描' }}</span>
      </template>
      <template v-else>
        <span class="sh-kpi-label">扫描天数</span>
        <strong class="sh-kpi-val">{{ scanDays }}<small>/ {{ periodDays }} 天</small></strong>
        <span class="sh-kpi-sub">{{ changedCount }} 位有变化</span>
      </template>
    </div>
  </section>
</template>

<script setup>
import { fmt } from './inventoryLedger.js'
defineProps({ summary: Object, scopeLabel: String, singleDay: Boolean, baselineDate: String, scanDays: Number, periodDays: Number, changedCount: Number })
</script>
