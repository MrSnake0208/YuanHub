<template>
  <PlannerGrowthOverlay :busy="busy" :title="name + ' · 抽到几次'" :anchor="anchor" @close="requestClose()">
    <p class="dp-note">一共拿到 {{ info.total }} 片。第一次和自选都算，从第二次起每次送 80 片。<template v-if="info.manual?.since">手填 {{ info.manual.total + 1 }} 次，之后招募新记 {{ info.manual.since }} 次。</template></p>
    <div class="dp-list" role="radiogroup" aria-label="抽到几次">
      <button v-for="item in options" :key="item.count" type="button" :disabled="busy" role="radio" class="dp-item sh-num" :aria-checked="!other && draft === item.count"
        @click="other = false; draft = item.count">
        <strong>{{ item.count + 1 }} 次</strong>
        <span>平时捡到 {{ item.picked }} 片<small>{{ shortPace(item.daysPerPiece) }}</small></span>
        <i v-if="item.count === info.duplicates">现在</i><i v-else-if="item.count === guess.best" class="is-best">最像</i>
      </button>
      <div class="dp-item is-other" :class="{ 'is-on': other }">
        <button type="button" :disabled="busy" role="radio" :aria-checked="other" @click="other = true; draft ??= 0">其他次数</button>
        <OperatorStepper v-if="other" :inert="busy" label="抽到次数" :min="1" :max="2147483648"
          :model-value="draft + 1" @update:model-value="draft = $event - 1" />
      </div>
    </div>
    <label v-if="info.pending" class="de-pending">
      <input :disabled="busy" type="checkbox" :checked="included" @change="toggle" />
      <span>{{ day }}盘点时，新记的 {{ info.pending }} 次已包含在合计里
        <small>{{ info.undated_choices ? '自选没有领取时间，请核对合计' : '不勾选就等下次盘点再算' }}</small>
      </span>
    </label>
    <p v-if="error" class="sh-edit-error" role="alert">{{ error }}</p>
    <div class="dp-foot">
      <button v-if="rest" type="button" class="sh-btn-text" :disabled="busy" @click="requestClose('batch')">还有 {{ rest }} 位没填，一起补</button>
      <button :disabled="busy" v-else-if="(info.manual || (info.recorded != null && draft !== info.recorded)) && !included" type="button" class="sh-btn-text"
        @click="$emit('save', { auto: true })">{{ info.recorded == null ? '恢复自动' : '改回招募记录的 ' + (info.recorded + 1) + ' 次' }}</button>
      <span />
      <button :disabled="busy" type="button" class="sh-btn-ghost" @click="requestClose()">取消</button>
      <button :disabled="busy || !Number.isInteger(draft) || draft < 0 || draft > 2147483647" type="button" class="sh-btn-primary" @click="save">{{ busy ? '保存中…' : '保存' }}</button>
    </div>
  </PlannerGrowthOverlay>
</template>

<script setup>
import { computed, ref } from 'vue'
import PlannerGrowthOverlay from '../operator/PlannerGrowthOverlay.vue'
import OperatorStepper from '../operator/editor/OperatorStepper.vue'
import { dayParts } from '../../data/inventory/heartPickup.js'
import { dialog } from '../../utils/dialog.js'
import { candidates, commonPace, missingDraws, shortPace } from '../../data/inventory/duplicateEstimate.js'

const props = defineProps({
  busy: Boolean, error: String, name: String, anchor: Object, info: Object, items: Object, today: String
})
const emit = defineEmits(['close', 'save', 'batch'])
const { info, items } = props
const rest = missingDraws(info) ? Object.values(items).filter(missingDraws).length - 1 : 0
const guess = candidates(info, commonPace(items))
const options = [...guess.near]
if (info.duplicates != null && !options.some(item => item.count === info.duplicates)) {
  options.push(guess.option(info.duplicates))
}
const value = info.stale_total ?? info.duplicates
const prefill = info.pending > 0 && info.suggested > (value ?? 0)
const initial = prefill ? info.suggested : value ?? (info.pending ? 0 : guess.best)
const draft = ref(initial)
const other = ref(initial != null && !options.some(item => item.count === initial))
const included = ref(prefill)
const { prefix, day: date } = dayParts(info.as_of, props.today)
const day = prefix + date
function toggle() {
  included.value = !included.value
  const add = Math.max(0, info.included_total - (value ?? 0))
  draft.value = Math.max(0, draft.value + (included.value ? add : -add))
  other.value = !options.some(item => item.count === draft.value)
}
function save() {
  if (!props.busy) emit('save', { total: draft.value, included: included.value })
}
const dirty = computed(() => included.value !== prefill || draft.value !== initial)
async function requestClose(action = 'close') {
  if (props.busy) return
  if (!dirty.value || await dialog.confirm({ title: '放弃未保存的修改？', message: '这次填写的内容会丢失。', confirmText: '放弃修改', cancelText: '继续编辑' })) emit(action)
}
</script>

<style scoped>
.de-pending { display: flex; align-items: flex-start; gap: 8px; margin-top: 10px; padding: 9px 10px; border-radius: 8px; background: color-mix(in srgb, var(--yellow) 22%, var(--surface)); font-size: 12.5px; cursor: pointer; }
.de-pending input { flex: none; width: 16px; height: 16px; min-height: 0; margin: 1px 0 0; }
.de-pending small { display: block; margin-top: 2px; color: var(--ink-60); font-size: 11.5px; }
.dp-note { margin: 0 0 10px; color: var(--ink-60); font-size: 12px; }
.dp-list { border: 1px solid var(--line); border-radius: 10px; overflow: hidden; }
.dp-item { display: grid; grid-template-columns: 44px minmax(0, 1fr) auto; align-items: center; gap: 8px; width: 100%; min-height: 42px; padding: 0 12px; border: 0; border-bottom: 1px solid var(--line); border-radius: 0; background: var(--surface); color: var(--ink); font-size: 13px; text-align: left; cursor: pointer; }
.dp-item strong { font-size: 15px; }
.dp-item small { margin-left: 8px; color: var(--ink-60); font-size: 12px; }
.dp-item i { padding: 2px 7px; border: 1px solid var(--line); border-radius: 6px; color: var(--ink-60); font-size: 11.5px; font-style: normal; font-weight: 800; }
.dp-item i.is-best { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
.dp-item[aria-checked='true'], .dp-item.is-on { background: var(--yellow); }
.dp-item[aria-checked='true'] small { color: var(--ink); }
.dp-item.is-other { display: flex; justify-content: space-between; min-height: 44px; border-bottom: 0; cursor: default; }
.dp-item.is-other > button { flex: 1; align-self: stretch; padding: 0; border: 0; background: transparent; color: inherit; font-size: 13px; text-align: left; cursor: pointer; }
.dp-item .num-stepper { width: 136px; }
.dp-foot { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin-top: 14px; }
.dp-foot span { flex: 1; }
.dp-foot .sh-btn-text { padding-inline: 0; font-size: 12px; }
.dp-foot :is(.sh-btn-ghost, .sh-btn-primary) { height: 32px; }
</style>
