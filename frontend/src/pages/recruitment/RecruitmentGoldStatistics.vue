<template>
  <section class="gold-statistics" :class="{ 'account-statistics': account }" :aria-label="account ? '当前账号六项核心统计' : '本池 UP 与保底统计'">
    <dl class="gold-metrics">
      <slot />
      <div v-for="metric in metrics" :key="metric.key" :class="metric.key + '-metric'">
        <dt><component :is="metric.key === 'total-up' ? BadgePercent : Trophy" v-if="account" class="metric-icon" :size="18" aria-hidden="true" /><span class="metric-label-full">{{ metric.label }}</span><span v-if="account" class="metric-label-short" aria-hidden="true">{{ metric.key === 'guaranteed-gold' ? '大保底' : metric.label }}</span></dt>
        <dd>
          <strong>{{ metric.value }}</strong>
          <small v-if="metric.unit" class="number-unit" :class="{ 'percentage-unit': metric.unit === '%' }">{{ metric.unit }}</small>
          <p v-if="metric.note && !(account && metric.key === 'total-up' && accountSamples)">{{ metric.note }}</p>
        </dd>
      </div>
    </dl>
    <p v-if="account && !accountSamples" class="mobile-sample-note">{{ metrics[0].note }}</p>
    <p v-if="account && metrics[1].note" class="mobile-pity-note">大保底：{{ metrics[1].note }}</p>
    <p v-if="!account" class="pity-assumption">按现有历史、首金小保底推断</p>
  </section>
</template>

<script setup>
import { computed } from 'vue'
import { BadgePercent, Trophy } from '@lucide/vue'
import { recruitmentGoldMetrics } from './recruitmentGoldStatistics.js'

const props = defineProps({ summary: Object, account: Boolean })
const metrics = computed(() => recruitmentGoldMetrics(props.summary, props.account))
const accountSamples = computed(() => {
  const s = props.summary
  return s?.pity_status !== 'not_applicable' && [s?.up_gold_count, s?.known_up_gold_count, s?.unknown_up_gold_count].every(value => value != null)
    ? [`UP ${s.up_gold_count}`, `归属已知 ${s.known_up_gold_count}`, `未知 ${s.unknown_up_gold_count}`]
    : null
})
</script>

<style scoped>
.metric-label-short, .mobile-sample-note, .mobile-pity-note { display: none; }
.gold-statistics { margin: 12px 0; padding: 12px 0; color: var(--ink); border-block: 1px solid var(--line); }
.gold-metrics { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 180px), 1fr)); gap: 12px 20px; margin: 0; }
.gold-metrics > div { min-width: 0; }
dt { font-size: 13px; line-height: 1.6; }
dd { margin: 4px 0 0; }
strong { display: inline-block; white-space: nowrap; font: 700 20px/1.4 var(--font-d); }
.number-unit { margin-left: 5px; color: var(--ink); font-size: 12px; line-height: 1.5; white-space: nowrap; }
.percentage-unit { margin-left: 2px; }
p { margin: 4px 0 0; font-size: 12px; line-height: 1.7; overflow-wrap: anywhere; }
.pity-assumption { margin-top: 10px; }
summary { width: fit-content; max-width: 100%; padding: 4px 0; cursor: pointer; }
summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.account-statistics { margin: 0; padding: 0; border: 0; }
.account-statistics .gold-metrics { grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
.account-statistics .gold-metrics > div, .account-statistics .gold-metrics > :slotted(.summary-item) { position: relative; padding: 12px 10px 10px 32px; border-radius: 8px; background: color-mix(in srgb, var(--cream) 65%, var(--surface)); }
.account-statistics .metric-icon { position: absolute; left: 9px; top: 15px; color: var(--theme-accent-text, var(--accent-strong)); }
.account-statistics dt { color: var(--ink-60); font-size: 12px; }
.account-statistics dd { margin-top: 4px; }
.account-statistics strong { color: var(--theme-strong-text, var(--tea)); font-size: 24px; line-height: 1.25; }
.account-statistics p { color: var(--ink-60); font-size: 11px; line-height: 1.5; }
@container (min-width: 900px) {
  .account-statistics .gold-metrics { grid-template-columns: repeat(6, minmax(0, 1fr)); }
}
@container (max-width: 520px) {
  .account-statistics .gold-metrics { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 12px; }
  .account-statistics .gold-metrics > div, .account-statistics .gold-metrics > :slotted(.summary-item) { padding: 10px 0; border-radius: 0; background: transparent; border-bottom: 1px solid var(--line); }
  .account-statistics .gold-metrics > div:nth-last-child(-n + 2), .account-statistics .gold-metrics > :slotted(.summary-item:nth-last-child(-n + 2)) { border-bottom: 0; }
  .account-statistics .metric-icon { position: static; display: inline-block; vertical-align: middle; margin-right: 5px; }
  .account-statistics strong { font-size: 22px; }
  .account-statistics dt { font-size: 12px; }
}
@media (max-width: 767px) {
  .account-statistics .gold-metrics { grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
  .account-statistics .gold-metrics > div, .account-statistics .gold-metrics > :slotted(.summary-item) { display: flex; flex-direction: column; padding: 4px 0; border: 0; border-radius: 0; background: transparent; }
  .account-statistics dd { order: -1; margin: 0 0 4px; }
  .account-statistics strong { font-size: 22px; }
  .account-statistics .metric-icon, .account-statistics .total-up-metric dd p, .account-statistics .guaranteed-gold-metric dd p { display: none; }
  .account-statistics .metric-label-short { display: inline; }
  .account-statistics .metric-label-full { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .account-statistics .mobile-sample-note { display: block; margin-top: 8px; }
  .account-statistics .mobile-pity-note { display: block; margin-top: 8px; }
}
</style>
