<template>
  <section id="operator-editor-discs" class="mod mod-discs" aria-labelledby="editor-heading-discs" tabindex="-1">
    <header class="mod-head">
      <h3 id="editor-heading-discs">命盘<span class="mod-value">携带 {{ carried.length }}/{{ DISC_SELECTION_LIMIT }} · 必须 {{ required.length }} · 禁用 {{ forbidden.length }}</span></h3>
      <slot />
    </header>
    <p v-if="validation" role="alert" class="editor-inline-warn">{{ validation }}</p>
    <p v-if="conflicts.length" role="alert" class="editor-inline-warn">{{ conflicts.join('；') }}。可重新标记或移除。</p>
    <div class="disc-rows">
      <div v-for="{ field, label, values, hint } in groups" :key="field" class="disc-row"
        :class="{ active: field === 'discs' ? brush !== 'forbidden' : field === 'forbiddenDiscs' && brush === 'forbidden', forbidden: field === 'forbiddenDiscs' }">
        <span class="row-label">{{ label }} <small>{{ values.length }}{{ field === 'discs' ? '/3' : '' }}</small></span>
        <div class="row-chips">
          <span v-for="(name, index) in values" :key="index" class="disc-chip" :title="name"
            :class="{ required: required.includes(name) }" :data-color="byName.get(name)?.color">
            <i v-if="field === 'discs'">{{ index + 1 }}</i>
            <Ban v-else-if="field === 'forbiddenDiscs'" :size="12" aria-hidden="true" />
            <span>{{ byName.get(name)?.abbreviation || name }}</span>
            <button v-if="field === 'discs'" type="button" class="chip-star" :aria-label="pinLabel(name)"
              :aria-pressed="required.includes(name)" :title="pinLabel(name)" @click="toggle(name, 'required')">
              <Star :size="12" :fill="required.includes(name) ? 'currentColor' : 'none'" aria-hidden="true" />
            </button>
            <button type="button" :aria-label="'移除' + label + '第' + (index + 1) + '项：' + name" @click="remove(field, name)"><X :size="12" aria-hidden="true" /></button>
          </span>
          <span v-if="!values.length" class="row-empty">{{ hint }}</span>
        </div>
      </div>
    </div>
    <div class="disc-tools">
      <div class="seg disc-brush" role="group" aria-label="点击词条标记状态">
        <button v-for="[state, label, icon] in STATES" :key="state" type="button" :class="{ on: brush === state }"
          :aria-pressed="brush === state" @click="brush = state; error = ''"><component :is="icon" :size="13" aria-hidden="true" />{{ label }}</button>
      </div>
      <OperatorDiscPresets :key="presetKey" :operator-id="operatorId" :catalog="catalog" :model-value="carried"
        destination="本攻略的携带命盘" @update:model-value="applyPreset" />
      <label class="check"><input v-model="showDescription" type="checkbox" />说明</label>
    </div>
    <p v-if="error" role="alert" class="editor-inline-warn">{{ error }}</p>
    <div v-if="terms.length" class="disc-grid" :class="{ 'with-desc': showDescription }">
      <div v-for="term in terms" :key="term.name" class="editor-disc-wrap" :class="{ carried: carried.includes(term.name) }">
        <OperatorDiscCard :disc="term.disc" :order="carried.indexOf(term.name) + 1" :show-description="showDescription"
          :class="{ forbidden: forbidden.includes(term.name) }" :full="blocked(term.name, brush) && !forbidden.includes(term.name)"
          :title="term.description" :aria-label="[term.name, stateLabels[stateOf(term.name)], term.description].filter(Boolean).join('，')"
          :aria-pressed="stateOf(term.name) !== ''" @click="toggle(term.name, brush)">
          <template v-if="forbidden.includes(term.name)"><Ban :size="12" /></template>
        </OperatorDiscCard>
        <button v-if="carried.includes(term.name)" type="button" class="disc-req-pin" :aria-label="pinLabel(term.name)"
          :aria-pressed="required.includes(term.name)" :title="pinLabel(term.name)" @click="toggle(term.name, 'required')">
          <Star :size="13" :fill="required.includes(term.name) ? 'currentColor' : 'none'" aria-hidden="true" />
        </button>
      </div>
    </div>
    <p v-else class="editor-review-note"><Info :size="15" aria-hidden="true" />暂无该密探的命盘词条目录，已有记录可在上方移除。</p>
  </section>
</template>

<script setup>
import { computed, ref, shallowRef, watch } from 'vue'
import { Ban, Check, Info, Star, X } from '@lucide/vue'
import OperatorDiscCard from '@/components/operator/editor/OperatorDiscCard.vue'
import OperatorDiscPresets from '@/components/operator/OperatorDiscPresets.vue'
import { battleDiscNames, battleDiscError } from '../../utils/battleImages.js'
import { DISC_SELECTION_LIMIT, discNameOf } from '../../utils/operatorDiscLoadouts.js'
const props = defineProps({ operator: { type: Object, required: true }, operatorId: { type: String, required: true }, catalog: { type: Array, default: () => [] } })
const emit = defineEmits(['change'])
// 一个命盘只有一种状态：携带、必须（携带且要求读者携带）或禁用；三种状态仍写回原来的三个草稿字段。
const STATES = [['carry', '携带', Check], ['required', '必须', Star], ['forbidden', '禁用', Ban]]
const stateLabels = Object.fromEntries(STATES)
const carried = computed(() => battleDiscNames(props.operator.discs))
const required = computed(() => battleDiscNames(props.operator.requiredDiscs))
const forbidden = computed(() => battleDiscNames(props.operator.forbiddenDiscs))
const full = computed(() => carried.value.length >= DISC_SELECTION_LIMIT)
const validation = computed(() => battleDiscError(props.operator.discs))
// 旧草稿可能存在“必须但未携带”或“禁用却仍携带”，只提示不自动改写，由作者决定保留哪一种。
const conflicts = computed(() => [
  ...required.value.filter(name => !carried.value.includes(name)).map(name => `「${name}」标为必须但未携带`),
  ...forbidden.value.filter(name => carried.value.includes(name)).map(name => `「${name}」标为禁用却仍在携带`),
])
const brush = ref('carry'), showDescription = ref(false)
const pinLabel = name => (required.value.includes(name) ? '取消必须：' : '标为必须：') + name
const byName = computed(() => new Map(props.catalog.map(disc => [discNameOf(disc), disc])))
const groups = computed(() => {
  const orphaned = required.value.filter(name => !carried.value.includes(name))
  return [
    { field: 'discs', label: '携带', values: carried.value, hint: '点下方词条加入携带（最多 3 项）' },
    ...(orphaned.length ? [{ field: 'requiredDiscs', label: '必须未携带', values: orphaned }] : []),
    ...(forbidden.value.length || brush.value === 'forbidden'
      ? [{ field: 'forbiddenDiscs', label: '禁用', values: forbidden.value, hint: '提示读者不要携带，不占 3 项名额' }] : []),
  ]
})
function snapshotRanks() {
  return new Map([
    ...carried.value.map(name => [name, 1]),
    ...required.value.map(name => [name, 0]),
    ...forbidden.value.map(name => [name, 2]),
  ])
}
const pinnedRanks = shallowRef(snapshotRanks())
let emittedDiscs
// 等父级写完携带、必须和禁用字段，再更新组合的排序快照。
watch(() => props.operator.discs, value => {
  if (value !== emittedDiscs) {
    resetPreset()
    pinnedRanks.value = snapshotRanks()
  }
  emittedDiscs = undefined
})
const terms = computed(() => [...byName.value].filter(([name]) => name).map(([name, disc]) => ({
  name, disc, description: String(disc.desp || disc.description || disc.desc || '').trim(),
})).sort((a, b) => (pinnedRanks.value.get(a.name) ?? 3) - (pinnedRanks.value.get(b.name) ?? 3)))

const presetKey = ref(0)
let undo
function resetPreset() {
  if (undo) presetKey.value++
  undo = null
}
function applyPreset(names, action) {
  // 预设会同步调整必须和禁用，撤销应一起恢复三个字段。
  if (action === 'undo') {
    if (undo) save(undo)
    resetPreset()
    return
  }
  undo = { discs: carried.value, requiredDiscs: required.value, forbiddenDiscs: forbidden.value }
  save({
    discs: names,
    requiredDiscs: required.value.filter(name => names.includes(name)),
    forbiddenDiscs: forbidden.value.filter(name => !names.includes(name)),
  })
  if (error.value) resetPreset()
}
const error = ref('')
watch([() => props.operator, () => props.operator.discIndex], () => {
  resetPreset()
  pinnedRanks.value = snapshotRanks()
  error.value = ''
})
function stateOf(name) {
  if (forbidden.value.includes(name)) return 'forbidden'
  if (required.value.includes(name)) return 'required'
  return carried.value.includes(name) ? 'carry' : ''
}
const blocked = (name, state) => state !== 'forbidden' && full.value && !carried.value.includes(name)
function save(next) {
  const values = Object.fromEntries(Object.entries(next).map(([field, names]) => [field, names.join('\n')]))
  error.value = Object.values(values).some(value => value.length > 300) ? '该字段最多 300 字，请先移除部分词条。' : ''
  if (error.value) return
  for (const [field, value] of Object.entries(values)) {
    if (value === String(props.operator[field] ?? '')) continue
    if (field === 'discs') emittedDiscs = value
    emit('change', field, value)
  }
}
const without = (list, name) => list.filter(item => item !== name)
const withName = (list, name) => (list.includes(name) ? list : [...list, name])
// 再次点亮起的状态即取消：必须退回携带，携带与禁用退回未选。
function toggle(name, state) {
  if (blocked(name, state)) {
    error.value = '携带命盘已满 3 项，请先移除一项。必须命盘也占用携带名额。'
    return
  }
  resetPreset()
  if (state === 'carry' && carried.value.includes(name)) return remove('discs', name)
  const target = state === 'required' && required.value.includes(name) ? 'carry'
    : state === 'forbidden' && forbidden.value.includes(name) ? '' : state
  save({
    discs: ['carry', 'required'].includes(target) ? withName(carried.value, name) : without(carried.value, name),
    requiredDiscs: target === 'required' ? withName(required.value, name) : without(required.value, name),
    forbiddenDiscs: target === 'forbidden' ? withName(forbidden.value, name) : without(forbidden.value, name),
  })
}
// 移除携带项时一并取消其必须要求，保持“必须属于携带”。
function remove(field, name) {
  resetPreset()
  const list = { discs: carried.value, requiredDiscs: required.value, forbiddenDiscs: forbidden.value }[field]
  const index = list.indexOf(name), next = { [field]: list.filter((_, item) => item !== index) }
  if (field === 'discs' && !next.discs.includes(name)) next.requiredDiscs = without(required.value, name)
  save(next)
}
</script>

<style scoped>
.mod-discs .mod-head { flex-wrap: wrap; }
.mod-discs .mod-head h3 { flex-wrap: wrap; gap: 4px 10px; white-space: normal; }
.mod-discs .disc-row { cursor: default; }
.mod-discs .disc-chip { border: 1px solid color-mix(in srgb, var(--line) 65%, transparent); }
.mod-discs .disc-chip.required { border-color: var(--accent); }
.mod-discs .disc-chip button::after { inset: -5px -2px; }
.disc-chip .chip-star[aria-pressed=true] { color: var(--theme-accent-text, var(--accent)); }
.mod-discs .disc-tools { flex-wrap: wrap; gap: 8px 12px; }
.disc-brush { margin-right: auto; }
.disc-brush button { display: inline-flex; align-items: center; justify-content: center; gap: 4px; height: 28px; padding: 0 11px; font-size: var(--fs-caption); }
.editor-disc-wrap { position: relative; min-width: 0; display: grid; }
.editor-disc-wrap.carried .editor-disc { padding-right: 30px; }
.mod-discs .editor-disc-wrap .editor-disc.on :deep(.disc-order) { background: var(--surface); }
.mod-discs .forbidden.active, .mod-discs .forbidden .disc-chip, .editor-disc-wrap .editor-disc.forbidden {
  border-color: var(--theme-danger-line, var(--rouge)); background: var(--theme-danger-wash, color-mix(in srgb, var(--rouge) 10%, var(--surface)));
  color: var(--theme-danger-text, var(--rouge));
}
.forbidden .disc-chip, .editor-disc.forbidden { border-style: dashed; }
.mod-discs .editor-disc-wrap .editor-disc.forbidden :deep(.disc-order) { border: 0; background: transparent; opacity: 1; color: inherit; }
.editor-disc.forbidden :deep(b) { text-decoration: line-through; }
.disc-req-pin {
  position: absolute; top: 50%; right: 6px; transform: translateY(-50%);
  display: grid; place-items: center; width: 22px; height: 22px;
  border: 0; border-radius: 50%; background: color-mix(in srgb, var(--on-strong) 18%, transparent); color: var(--on-strong); cursor: pointer;
}
.disc-req-pin::after { position: absolute; inset: -6px -4px; content: ""; }
.disc-req-pin[aria-pressed=true] { background: var(--yellow); color: var(--ink); }

</style>
