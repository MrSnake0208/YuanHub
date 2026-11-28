<template>
  <div ref="editor" class="battle-disc-editor">
    <div class="battle-section-heading"><h3>命盘</h3><span>携带 {{ carried.length }} / {{ DISC_SELECTION_LIMIT }}{{ full ? '（已满）' : '' }} · 必须 {{ required.length }} · 禁用 {{ forbidden.length }}</span></div>
    <!-- 图标含义常驻显示，不只放在悬浮提示里。 -->
    <p class="battle-disc-legend"><span v-for="[state, text, icon] in STATES" :key="state" :class="state"><component :is="icon" :size="14" aria-hidden="true" />{{ text }}</span><span>再次点击可取消</span></p>
    <p v-if="validation" role="alert" class="battle-error">{{ validation }}</p>
    <p v-if="conflicts.length" role="alert" class="battle-error">{{ conflicts.join('；') }}。可在下方重新标记或移除。</p>
    <div v-for="[field, label, values] in groups" :key="field" class="battle-selected-terms" :aria-label="`已选${label}`">
      <span class="battle-term-group">{{ label }}</span>
      <button v-for="(name, index) in values" :key="index" type="button" :class="field" :aria-label="`移除${label}第${index + 1}项：${name}`" @click="remove(field, name)">{{ name }}<small v-if="field === 'discs' && required.includes(name)">必须</small><X :size="14" aria-hidden="true" /></button>
    </div>
    <template v-for="section in sections" :key="section.key">
      <h4 v-if="section.key === 'rest' && sections.length > 1" class="battle-disc-group-title">其余命盘</h4>
      <ul class="battle-catalog-terms" :aria-label="section.title">
        <li v-for="term in section.terms" :key="term.name" :class="stateOf(term.name)">
          <div class="battle-disc-term-head">
            <strong>{{ term.name }}</strong>
            <div class="battle-disc-states" role="group" :aria-label="`${term.name}的状态`">
              <button v-for="[state, text, icon] in STATES" :key="state" type="button" :class="state" :aria-pressed="stateOf(term.name) === state" :disabled="blocked(term.name, state)" :aria-label="`${text}命盘：${term.name}`" :title="text" @click="toggle(term.name, state)"><component :is="icon" :size="16" aria-hidden="true" /></button>
            </div>
          </div>
          <button v-if="term.description && isPhone && clipped.has(term.name)" type="button" class="battle-disc-desc" :aria-expanded="expanded.has(term.name)" :aria-label="`${expanded.has(term.name) ? '收起' : '展开'}说明：${term.name}`" @click="flip(term.name)">
            <small :data-disc-desc="term.name">{{ term.description }}</small><ChevronDown :size="14" aria-hidden="true" />
          </button>
          <small v-else-if="term.description" :data-disc-desc="term.name" :class="{ 'is-clamped': isPhone }">{{ term.description }}</small>
        </li>
      </ul>
    </template>
    <p v-if="!sections.length" class="battle-hint">当前目录暂无该密探的命盘词条。</p>
    <p class="battle-hint">必须命盘一定在携带的三项之中；禁用命盘提示读者不要携带，不计入三项。</p>
    <p v-if="error" role="alert" class="battle-error">{{ error }}</p>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch } from 'vue'
import { Ban, Check, ChevronDown, Star, X } from '@lucide/vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { battleDiscNames, battleDiscError } from '../../utils/battleImages.js'
import { DISC_SELECTION_LIMIT, discNameOf } from '../../utils/operatorDiscLoadouts.js'
const props = defineProps({ operator: { type: Object, required: true }, slot: { type: Number, required: true }, catalog: { type: Array, default: () => [] } })
const emit = defineEmits(['change'])
// 一个命盘只有一种状态：携带、必须（携带且要求读者携带）或禁用；三种状态仍写回原来的三个草稿字段。
const STATES = [['carry', '携带', Check], ['required', '必须', Star], ['forbidden', '禁用', Ban]]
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
const terms = computed(() => [...new Map(props.catalog.map(term => [discNameOf(term), { name: discNameOf(term), description: typeof term === 'string' ? '' : String(term?.desp || term?.description || term?.desc || '').trim() }])).values()].filter(term => term.name))
const catalogNames = computed(() => new Set(terms.value.map(term => term.name)))
const groups = computed(() => {
  const offCatalog = name => !catalogNames.value.has(name)
  return [
    ['discs', '图鉴外携带', carried.value.filter(offCatalog)],
    ['requiredDiscs', '必须未携带', required.value.filter(name => !carried.value.includes(name))],
    ['forbiddenDiscs', '图鉴外禁用', forbidden.value.filter(offCatalog)],
  ].filter(([, , values]) => values.length)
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
  if (value !== emittedDiscs) pinnedRanks.value = snapshotRanks()
  emittedDiscs = undefined
})
const sections = computed(() => {
  const ranks = pinnedRanks.value
  const top = terms.value.filter(term => ranks.has(term.name)).sort((a, b) => ranks.get(a.name) - ranks.get(b.name))
  const rest = terms.value.filter(term => !ranks.has(term.name))
  return [
    { key: 'pinned', title: '已标记命盘', terms: top },
    { key: 'rest', title: '其余命盘', terms: rest },
  ].filter(section => section.terms.length)
})

const { isPhone } = useViewportTier()
const editor = ref(null)
const expanded = reactive(new Set())
const clipped = shallowRef(new Set())
function flip(name) {
  if (!expanded.delete(name)) expanded.add(name)
}
function measureDescriptions() {
  if (!isPhone.value || !editor.value) return
  const descriptions = editor.value.querySelectorAll('small[data-disc-desc]')
  const next = new Set()
  // 展开的说明也按单行宽度判断，测量时用整行空间，避免箭头本身制造截断。
  editor.value.classList.add('is-measuring-descriptions')
  for (const el of descriptions) {
    const row = el.closest('.battle-disc-desc') || el
    if (el.scrollWidth > row.clientWidth) next.add(el.dataset.discDesc)
  }
  editor.value.classList.remove('is-measuring-descriptions')
  clipped.value = next
}
watch([isPhone, sections], measureDescriptions, { flush: 'post' })
let observer
let editorWidth
onMounted(() => {
  measureDescriptions()
  if (typeof ResizeObserver === 'undefined') return
  observer = new ResizeObserver(([entry]) => {
    const width = entry.contentRect.width
    if (width === editorWidth) return
    editorWidth = width
    measureDescriptions()
  })
  observer.observe(editor.value)
})
onBeforeUnmount(() => observer?.disconnect())

const error = ref('')
watch(() => props.operator, () => { error.value = '' })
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
  if (blocked(name, state)) return
  const current = stateOf(name), target = current === state ? (state === 'required' ? 'carry' : '') : state
  save({
    discs: ['carry', 'required'].includes(target) ? withName(carried.value, name) : without(carried.value, name),
    requiredDiscs: target === 'required' ? withName(required.value, name) : without(required.value, name),
    forbiddenDiscs: target === 'forbidden' ? withName(forbidden.value, name) : without(forbidden.value, name),
  })
}
// 移除携带项时一并取消其必须要求，保持“必须属于携带”。
function remove(field, name) {
  const list = { discs: carried.value, requiredDiscs: required.value, forbiddenDiscs: forbidden.value }[field]
  const index = list.indexOf(name), next = { [field]: list.filter((_, item) => item !== index) }
  if (field === 'discs' && !next.discs.includes(name)) next.requiredDiscs = without(required.value, name)
  save(next)
}
</script>
