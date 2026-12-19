<template>
  <section class="cultivation-progress" aria-label="材料进度">
    <div class="progress-heading"><h3>{{ today ? '今天刷完后' : '这天刷完后' }}</h3><div v-if="visibleRows.length" class="material-legend"><span><i class="legend-before" aria-hidden="true"></i>开始时已有</span><span><i class="legend-today" aria-hidden="true"></i>{{ today ? '今天新增' : '当日新增' }}</span></div></div>
    <div class="resource-list" aria-live="polite">
      <article v-for="item in visibleRows" :key="item.id" class="resource" :class="{ complete: item.required > 0 && item.remaining <= 0 }">
        <span class="resource-icon" aria-hidden="true"><img v-if="item.icon && !failedIcons.has(item.icon)" :src="item.icon" alt="" width="42" height="42" loading="lazy" draggable="false" @error="fallbackItemIcon($event) || failedIcons.add(item.icon)" /><span v-else>{{ (item.name || item.id).slice(0, 1) }}</span></span>
        <div class="resource-body">
        <div class="resource-head"><div class="resource-title"><b>{{ item.name }}</b><div class="resource-summary">产出 <strong>+{{ number(item.produced) }}</strong><span> · 还差 <b>{{ number(item.remaining) }}</b></span><span v-if="item.surplus > 0"> · 富余 {{ number(item.surplus) }}</span></div></div><span class="resource-percent">{{ item.percent == null ? '伴随产出' : item.percent + '%' }}</span></div>
        <div v-if="item.required" class="track" role="progressbar" :aria-label="item.name + '目标满足度'" :aria-valuenow="item.percent" aria-valuemin="0" aria-valuemax="100">
          <i class="before" :style="{ width: item.beforePercent + '%' }"></i>
          <i class="today" :style="{ left: item.beforePercent + '%', width: item.todayPercent + '%' }"></i>
        </div>
        </div>
      </article>
      <p v-if="!visibleRows.length" class="resource-empty">{{ inventoryReady ? '暂无可展示的材料进度。' : '库存未确认，暂不能计算进度。' }}</p>
    </div>
    <button v-if="rows.length > 6" type="button" class="materials-toggle" :aria-expanded="showAll" @click="showAll = !showAll">{{ showAll ? '收起材料' : '查看全部 ' + rows.length + ' 项材料' }}</button>
  </section>
</template>

<script setup>
import { fallbackItemIcon } from '../../store/itemCatalog.js'
import { computed, reactive, ref } from 'vue'
const props = defineProps({ rows: { type: Array, required: true }, today: Boolean, inventoryReady: Boolean })
const failedIcons = reactive(new Set())
const showAll = ref(false)
const visibleRows = computed(() => showAll.value ? props.rows : props.rows.slice(0, 6))
function number(value) { return Number(value || 0).toLocaleString('zh-CN', { maximumFractionDigits: 1 }) }
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.cultivation-progress { border: 1px solid var(--line); border-radius: 18px; background: var(--surface); color: var(--ink); }
.materials-toggle { min-height: var(--control-h-sm); max-width: 100%; padding: 6px 0; border: 0; background: transparent; color: var(--theme-accent-text, var(--accent-strong)); font: 13px/1.5 var(--font-b); cursor: pointer; }
.resource { border-top: 1px dashed var(--line); }
.progress-heading h3 { margin: 0; font: 800 18px/1.4 var(--font-s); }
.material-legend { color: var(--ink-60); }
.material-legend i { display: inline-block; width: 16px; height: 7px; border-radius: 4px; }
.legend-before { background: var(--theme-accent-bg, #c48b4d); }
.legend-today { background: var(--theme-highlight, #e8bc6c); }
.resource-icon { border-radius: 8px; color: var(--theme-strong-text, var(--tea)); }
.resource-percent { color: var(--ink-60); }
.resource-summary { color: var(--ink-60); }
.resource-summary strong { color: var(--theme-success-text, #517654); }.resource-summary b { color: var(--ink); }
.complete .resource-percent { color: var(--theme-success-text, #517654); }.resource-empty { color: var(--ink-60); }
.track { border-radius: 999px; background: var(--paper); }.before { background: var(--theme-accent-bg, #c48b4d); }.today { background: var(--theme-highlight, #e8bc6c); }
</style>
<style scoped src="./cultivationProgressDesktop.css"></style>
<style scoped src="./cultivationProgressMobile.css"></style>
