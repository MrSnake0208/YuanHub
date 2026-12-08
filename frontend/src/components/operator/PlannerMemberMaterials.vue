<template>
  <p v-if="!ready" class="materials-clear">{{ loading ? '库存同步中…' : '库存未同步' }}</p>
  <details v-else-if="materials.length || incomplete" class="growth-row-materials">
    <summary><b>目标材料</b><span v-if="shortages.length">缺 {{ shortages.length }} 项</span><span v-else-if="!incomplete">已备齐</span></summary>
    <p v-if="incomplete" class="member-material-note">有些材料的需求还无法确认，以下只列已知部分。</p>
    <template v-for="group in groups" :key="group.title">
      <component :is="group.folded ? 'details' : 'div'" class="member-material-group">
        <summary v-if="group.folded"><b>{{ group.title }} {{ group.rows.length }} 项</b></summary>
        <table>
          <caption v-if="!group.folded" class="sr-only">{{ group.title }}</caption>
          <thead><tr><th scope="col">材料</th><th scope="col">需要</th><th scope="col">已有</th><th scope="col">缺少</th></tr></thead>
          <tbody>
            <tr v-for="row in group.rows" :key="row.id">
              <th scope="row"><div class="member-material-name"><img v-if="row.icon" :src="row.icon" alt="" width="24" height="24" loading="lazy" @error="hideFailedItemIcon" /><div>{{ row.name }}<small v-if="row.use">{{ row.use }}</small></div></div></th>
              <td>{{ format(row.required) }}</td><td>{{ format(row.owned) }}</td>
              <td :class="{ shortage: row.gap }">{{ format(row.gap) }}</td>
            </tr>
          </tbody>
        </table>
      </component>
    </template>
    <p v-if="materials.length" class="member-material-note">「已有」按养成清单分配共用库存。等级突破材料不计入体力排期。</p>
    <slot />
  </details>
  <p v-else class="materials-clear">当前目标材料已备齐</p>
</template>

<script setup>
import { computed } from 'vue'
import { hideFailedItemIcon } from '../../store/itemCatalog.js'

const props = defineProps({ materials: { type: Array, required: true }, ready: Boolean, loading: Boolean, incomplete: Boolean })
const shortages = computed(() => props.materials.filter(item => item.gap > 0))
const enough = computed(() => props.materials.filter(item => item.gap === 0))
const groups = computed(() => [
  { title: '材料缺口', rows: shortages.value, folded: false },
  { title: '已够', rows: enough.value, folded: true },
].filter(group => group.rows.length))
const format = value => value.toLocaleString('zh-CN')
</script>

<style scoped>
.growth-row-materials { min-width: 0; }
summary { display: flex; align-items: center; gap: 8px; min-height: var(--control-h-sm); color: var(--ink); font-weight: 700; cursor: pointer; }
summary::-webkit-details-marker { display: none; }
summary::before { content: ''; width: 6px; height: 6px; margin-inline: 2px; border-right: 1.5px solid; border-bottom: 1.5px solid; transform: rotate(-45deg); }
details[open] > summary::before { transform: translateY(-2px) rotate(45deg); }
summary span { margin-inline-start: auto; }
summary span, small, .member-material-note, .materials-clear { color: var(--ink-60); font-size: 13px; font-weight: 400; }
.member-material-group { margin: 6px 0; }
.member-material-group > summary { justify-content: flex-start; color: var(--ink-60); }
.member-material-name { display: flex; align-items: center; gap: 6px; min-width: 0; overflow-wrap: anywhere; }
.member-material-name img { flex: none; }
.member-material-name small { display: block; }
table { width: 100%; border-collapse: collapse; font-size: 14px; }
th, td { padding: 6px 8px; text-align: right; border-bottom: 1px solid var(--line); font-variant-numeric: tabular-nums; }
th:first-child { text-align: left; }
.shortage { color: var(--theme-danger-text, var(--rouge)); font-weight: 700; }
.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
@media (max-width: 767px) {
  th, td { padding-inline: 4px; }
  .member-material-name img { width: 18px; height: 18px; }
}
</style>
