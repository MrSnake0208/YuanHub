<template>
  <OperatorGrowthEditor :level="operator.level" :elite="operator.elite" :min="1" :max-elite="maxElite" revert-invalid
    :extra-presets="[[80, 13]]" @update:level="change('level', $event)"
    @update:elite="change('elite', $event)" @preset="applyPreset">
    <template #actions>
      <span class="mod-sub-badge" :title="nextLevelHint">{{ growthLabel }}</span>
    </template>
    <template #levelHint><small :title="nextLevelHint">1–100</small></template>
    <p v-if="invalidGrowth" class="editor-inline-warn" role="status">{{ invalidGrowth }}</p>
    <p v-if="over" class="editor-inline-warn" role="status">
      <CircleAlert :size="14" aria-hidden="true" />
      <span>修为 {{ operator.elite }}<template v-if="requiredLevel"> 需要 Lv.{{ requiredLevel }}，</template>当前上限为 {{ maxElite }}
        <button type="button" class="link-btn strong" @click="change('elite', maxElite)">改为修为 {{ maxElite }}</button>
      </span>
    </p>
  </OperatorGrowthEditor>
  <OperatorHuajiSelector :label="huaji ? operator.huaji : '未填写'" :group="awakened ? 'awaken' : huaji?.stars"
    :node="huaji?.nodes ?? 0" :max-stars="maxStars" :can-awaken="canAwaken"
    :show-nodes="Boolean(huaji && huaji.stars < maxStars && !sp)"
    :described-by="pendingAwakening ? 'battle-awakening-pending' : undefined"
    @star="pickStar" @node="setHuaji(huaji.stars, $event)">
    <template #actions>
      <button v-if="operator.huaji" type="button" class="link-btn" aria-label="清除化极" @click="emit('change', 'huaji', '')">清除</button>
    </template>
    <p v-if="pendingAwakening" id="battle-awakening-pending" class="editor-inline-warn" role="status">
      <CircleAlert :size="14" aria-hidden="true" />
      <span>账号记录未确认是否觉醒。{{ canAwaken ? '已觉醒选“觉醒”，否则' : '' }}选“{{ maxStars }} 星”可确认未觉醒。</span>
    </p>
    <p v-if="!huaji && operator.huaji" class="editor-review-note">原记录“{{ operator.huaji }}”无法识别为星级，重新选择后会替换。</p>
  </OperatorHuajiSelector>
</template>

<script setup>
import { computed } from 'vue'
import { CircleAlert } from '@lucide/vue'
import OperatorGrowthEditor from '@/components/operator/editor/OperatorGrowthEditor.vue'
import OperatorHuajiSelector from '@/components/operator/editor/OperatorHuajiSelector.vue'
import { battleHuajiProgress } from '../../utils/battleImages.js'
import { OPERATOR_ELITE_MAX, OPERATOR_ELITE_UNLOCK_LEVELS, OPERATOR_LEVEL_MAX, getMaxEliteForLevel } from '../../utils/operatorGrowthRules.js'
import { operatorAwakeningSupported, operatorHuajiMax } from '../../utils/operatorHuaji.js'
import { isMovieOperator } from '../../utils/operatorForms.js'
// agent 为图鉴条目（含稀有度 / SP 信息）；自定义密探没有图鉴时按常规五星规则放开选择。
const props = defineProps({ operator: { type: Object, required: true }, agent: { type: Object, default: null } })
const emit = defineEmits(['change'])

const positiveInteger = value => /^\d+$/.test(String(value ?? '').trim()) && Number(value) >= 1 ? Number(value) : null
const level = computed(() => positiveInteger(props.operator.level))
const elite = computed(() => positiveInteger(props.operator.elite))
const validLevel = computed(() => level.value !== null && level.value <= OPERATOR_LEVEL_MAX)
const maxElite = computed(() => validLevel.value ? getMaxEliteForLevel(level.value) : OPERATOR_ELITE_MAX)
const over = computed(() => elite.value > maxElite.value)
const requiredLevel = computed(() => OPERATOR_ELITE_UNLOCK_LEVELS[elite.value - 1])
const nextLevelHint = computed(() => {
  if (!validLevel.value) return '未填等级，修为可选 1–17'
  const next = OPERATOR_ELITE_UNLOCK_LEVELS[maxElite.value]
  return next ? `升到 Lv.${next} 可解锁修为 ${maxElite.value + 1}` : '已满级'
})
const growthLabel = computed(() => {
  if (!validLevel.value) return '等级待填写'
  if (props.operator.elite && !elite.value) return '修为待核对'
  if (level.value === OPERATOR_LEVEL_MAX && elite.value === OPERATOR_ELITE_MAX) return '已满级'
  return `Lv.${level.value} · ${props.operator.elite ? '+' + props.operator.elite : '修为待填写'}`
})
const invalidGrowth = computed(() => {
  if (props.operator.level && !validLevel.value) return `原等级“${props.operator.level}”不在 1–100 范围内，请重新填写。`
  if (props.operator.elite && !elite.value) return `原修为“${props.operator.elite}”无效，请重新填写。`
  return ''
})
function change(key, value) {
  if (String(value) !== props.operator[key]) emit('change', key, String(value))
}
function applyPreset(lv, elite) {
  change('level', lv)
  change('elite', elite)
}
function pickStar(group) {
  if (group === 'awaken') setHuaji(maxStars.value, null, '已觉醒')
  else setHuaji(group, huaji.value?.nodes)
}

// 化极文本沿用导入格式（“4 星 · 2 节点”“5 星 · 已觉醒”），出图解析与账号带入保持一致。
const sp = computed(() => isMovieOperator(props.agent))
const maxStage = computed(() => (props.agent ? operatorHuajiMax(props.agent) : 25))
const maxStars = computed(() => (sp.value ? 5 : Math.floor((maxStage.value - 1) / 6) + 1))
const canAwaken = computed(() => maxStage.value === 25 && (!props.agent || operatorAwakeningSupported(props.agent)))
const huaji = computed(() => {
  const parsed = battleHuajiProgress(props.operator.huaji)
  return parsed && parsed.stars <= maxStars.value ? parsed : null
})
const pendingAwakening = computed(() => huaji.value?.status === '觉醒待确认')
const awakened = computed(() => huaji.value?.stars === maxStars.value && huaji.value?.status === '已觉醒')
function setHuaji(stars, nodes, status) {
  if (stars < maxStars.value) return emit('change', 'huaji', sp.value ? `${stars} 星` : `${stars} 星 · ${Math.min(5, nodes ?? 0)} 节点`)
  emit('change', 'huaji', canAwaken.value ? `${stars} 星 · ${status || '未觉醒'}` : `${stars} 星`)
}
</script>
