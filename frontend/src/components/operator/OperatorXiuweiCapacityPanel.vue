<template>
  <section class="capacity-panel" aria-label="库存可养人数">
    <h3>库存还能再养几人</h3>
    <p v-if="loading" role="status">正在读取当前库存…</p>
    <p v-else-if="error" role="alert">{{ error }} <button type="button" @click="emit('refresh')">重新读取库存</button></p>
    <p v-else-if="!stock" role="status">{{ deduct && originalStock ? '清单占用暂不可用，关闭开关可查看原库存试算。' : '库存未确认，暂不可试算。' }}</p>
    <template v-if="original.groups.length">
      <div class="capacity-results">
        <button v-for="group in original.groups" :key="group.id" type="button" class="capacity-group" :aria-expanded="expandedGroup === group.id" @click="expandedGroup = expandedGroup === group.id ? '' : group.id">
          <span>{{ Array.from(group.name).join(' / ') }}</span>
          <span><strong>{{ format(groups[group.id]?.count) }}</strong> 人</span>
          <small v-if="deduct && groups[group.id]?.count !== group.count">不扣除时 {{ format(group.count) }} 人</small>
          <small v-else-if="!deduct">修为 {{ from }} → {{ to }}</small>
        </button>
      </div>

      <section v-if="selectedOriginal" class="capacity-detail" :aria-label="selectedOriginal.name + '用料'">
        <p v-if="selectedGroup" class="capacity-verdict">
          {{ selectedGroup.count ? '再养 1 人' : '养第 1 人' }}还差 <b>{{ gaps.length }} 种材料</b>{{ trainingPlan?.days == null ? '。' : '，约刷 ' + format(trainingPlan.runs) + ' 次 · ' + format(trainingPlan.days) + ' 天。' }}
        </p>
        <p v-else class="capacity-verdict">清单占用未知，暂不能判断还能养几人。</p>
        <div class="capacity-table">
          <table>
            <thead><tr><th scope="col">材料</th><th scope="col">单人需要</th><th scope="col">库存</th><th v-if="deduct" scope="col">清单占用后</th><th scope="col">再养缺口</th></tr></thead>
            <tbody><tr v-for="(item, index) in selectedOriginal.materials" :key="item.id">
              <th scope="row"><span><img :src="itemIcon(item.id)" alt="" @load="showItemIcon" @error="hideFailedItemIcon" />{{ itemName(item.id) }}</span></th>
              <td>{{ format(item.required) }}</td><td>{{ format(item.owned) }}</td>
              <td v-if="deduct">{{ format(selectedGroup?.materials[index].owned) }}</td>
              <td :class="{ shortage: selectedGroup?.materials[index].nextGap > 0 }">{{ selectedGroup?.materials[index].nextGap === 0 ? '够' : format(selectedGroup?.materials[index].nextGap) }}</td>
            </tr></tbody>
          </table>
        </div>
        <details v-if="trainingAdvice" class="capacity-advice">
          <summary>查看历练层数</summary><p>{{ trainingAdvice }}</p>
        </details>
      </section>
    </template>
    <p class="capacity-note">同组属性共用材料，人数为该组合计。只算修为材料；等级和五铢钱另计，历练次数仅计必得掉落。</p>
  </section>
</template>

<script setup>
import { computed, ref } from 'vue'
import { trainingSchedule } from '../../data/operatorTraining.js'
import { formatXiuweiTrainingAdvice } from '../../data/operatorTrainingAdvice.js'
import { calculateXiuweiCapacity } from '../../data/operatorXiuweiCapacity.js'
import { hideFailedItemIcon, itemIconUrl as itemIcon, itemName, showItemIcon } from '../../store/itemCatalog.js'

const props = defineProps({
  from: { type: Number, required: true },
  to: { type: Number, required: true },
  stock: { type: Object, default: null },
  originalStock: { type: Object, default: null },
  deduct: Boolean,
  trainingLevels: { type: Object, required: true },
  dailyLimit: { type: Number, required: true },
  loading: Boolean,
  error: String,
})
const emit = defineEmits(['refresh'])
const expandedGroup = ref('yy')
const original = computed(() => calculateXiuweiCapacity(props.from, props.to, props.originalStock))
const calculation = computed(() => props.deduct ? calculateXiuweiCapacity(props.from, props.to, props.stock) : original.value)
const groups = computed(() => Object.fromEntries(calculation.value.groups.map(group => [group.id, group])))
const selectedOriginal = computed(() => original.value.groups.find(group => group.id === expandedGroup.value))
const selectedGroup = computed(() => groups.value[expandedGroup.value])
const gaps = computed(() => selectedGroup.value?.materials.filter(item => item.nextGap > 0).map(item => ({ id: item.id, gap: item.nextGap })) || [])
const format = value => value == null ? '—' : value.toLocaleString('zh-CN')
const trainingPlan = computed(() => trainingSchedule(gaps.value, props.trainingLevels, props.dailyLimit).find(item => item.id === expandedGroup.value))
const trainingAdvice = computed(() => trainingPlan.value ? formatXiuweiTrainingAdvice(trainingPlan.value, false, props.dailyLimit) : '')
</script>

<style scoped>
.capacity-panel { min-width: 0; }
.capacity-panel h3 { margin: 0 0 10px; font: 900 20px/1.3 var(--font-s); }
.capacity-results { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
.capacity-group, .capacity-detail { border: 1px solid var(--line); border-radius: 16px; background: var(--theme-surface, var(--surface)); color: var(--ink); }
.capacity-group { display: grid; justify-items: start; gap: 4px; padding: 12px 14px; font: 700 14px var(--font-b); text-align: left; cursor: pointer; }
.capacity-group[aria-expanded="true"] { border-color: var(--accent); background: var(--cream); }
.capacity-group strong { font: 900 28px var(--font-d); }
.capacity-group small, .capacity-note { font-size: 12px; font-weight: 400; color: var(--ink-60); }
.capacity-detail { margin-top: 10px; padding: 12px; }
.capacity-verdict { margin: 0 0 8px; font-size: 14px; }
.capacity-verdict b, .shortage { color: var(--theme-danger-text, var(--rouge)); }
.capacity-table { overflow-x: auto; }
.capacity-advice { margin-top: 8px; font-size: 13px; color: var(--ink-60); }
.capacity-advice summary { cursor: pointer; }
table { width: 100%; border-collapse: collapse; font-size: 13px; }
th, td { padding: 8px 4px; border-bottom: 1px dashed var(--line); text-align: right; }
th:first-child { text-align: left; }
th span { display: flex; align-items: center; gap: 6px; }
td { font-family: var(--font-d); }
th img { flex: none; width: 26px; height: 26px; }
@media (max-width: 767px) {
  .capacity-group { padding: 10px 8px; }
  .capacity-group strong { font-size: 24px; }
  th img { width: 18px; height: 18px; }
}
</style>
