<template>
  <section class="reward-picker" aria-label="选择密探心纸">
    <fieldset :disabled="disabled">
      <div class="ledger-picker-controls">
        <label class="search-field"><Search :size="16" aria-hidden="true" /><input ref="searchInput" v-model="search" type="text" enterkeyhint="done" @focus="$event.target.select()" aria-label="搜索密探姓名" placeholder="搜索密探…" /><button v-if="search" type="button" class="clear-search" aria-label="清空搜索" @click="clearSearch"><X :size="14" aria-hidden="true" /></button></label>
        <div class="rarity-options" role="group" aria-label="密探品质筛选">
          <button v-for="quality in qualities" :key="quality.id" type="button" :aria-pressed="rarity === quality.id" @click="rarity = quality.id">{{ quality.label }}</button>
        </div>
        <select v-model.number="rarity" class="rarity-select" aria-label="密探品质筛选"><option v-for="quality in qualities" :key="quality.id" :value="quality.id">{{ quality.id ? quality.label : '品质' }}</option></select>
        <label class="prof-filter"><span>属性</span><select v-model="prof" aria-label="密探属性筛选"><option value="">{{ isPhone ? '属性' : '全部' }}</option><option v-for="value in AGENT_PROFS" :key="value" :value="value">{{ value }}</option></select></label>
      </div>
      <div class="picker-results">
        <p v-if="error" class="picker-state" role="alert">{{ error }}<button type="button" class="btn ghost" @click="$emit('retry')">重新读取库存</button></p>
        <p v-else-if="!agents" class="picker-state" role="status">正在读取心纸库存…</p>
        <p v-else-if="!agents.length" class="picker-state" role="status">当前账号没有已盘点且有余额的密探心纸。</p>
        <p v-else-if="!visibleOptions.length" class="picker-state" role="status">没有匹配的密探。</p>
        <div v-else class="reward-grid agent-grid">
          <div v-for="agent in visibleOptions" :key="agent.id" class="reward-tile-wrap">
            <button type="button" class="reward-tile is-agent" :class="{ chosen: selectedById.has(agent.id) }" :aria-disabled="!mayAdd(agent)"
              :title="`现有 ${limitOf(agent).toLocaleString()} 张`" :aria-label="`添加${agent.name}，现有 ${limitOf(agent)} 张，已选 ${countOf(agent) || 0} 张`"
              @click="mayAdd(agent) && $emit('change', agent, Number(countOf(agent)) + 1)">
              <span class="tile-image">
                <img v-if="!failedImages.has(xinzhiIconUrl(agent.id))" class="xinzhi-icon" v-batch-image="xinzhiIconUrl(agent.id)" :data-rarity="xinzhiRarity(agent.id, agent.rarity)" alt=""
                  @load="onXinzhiLoad" @error="fallbackXinzhiIcon($event) || failedImages.add(xinzhiIconUrl(agent.id))" />
                <span v-else class="image-fallback">{{ agent.name.slice(0, 1) }}</span>
                <span class="tile-plus" aria-hidden="true"><Plus :size="12" /></span>
              </span>
              <span class="tile-name">{{ agent.name }}</span>
              <small class="tile-stock" aria-hidden="true">余 {{ limitOf(agent).toLocaleString() }}</small>
            </button>
            <template v-if="selectedById.has(agent.id)">
              <button type="button" class="tile-minus" :aria-label="`减少${agent.name}，已选 ${countOf(agent) || 0} 张`" @click="decrease(agent, $event)"><span><Minus :size="12" aria-hidden="true" /></span></button>
              <label class="tile-count tile-count-editor">
                <span aria-hidden="true">{{ countOf(agent) || '—' }}</span>
                <input :value="countOf(agent)" type="text" inputmode="numeric" enterkeyhint="done" :aria-label="`${agent.name}的数量，最多 ${limitOf(agent)} 张`"
                  @focus="$event.target.select()" @input="editCount(agent, $event.target)" @keydown.enter.prevent="$event.target.blur()" />
              </label>
            </template>
          </div>
        </div>
      </div>
      <p class="picker-caption">{{ agents?.length ?? 0 }} 位密探可选 · 当前显示 {{ visibleOptions.length }} 项<span v-if="selected.length >= MAX_HEART_PAPER_AGENTS"> · 本笔最多选 100 位</span></p>
    </fieldset>
  </section>
</template>

<script setup>
import { computed, nextTick, reactive, ref } from 'vue'
import { Minus, Plus, Search, X } from '@lucide/vue'
import { fallbackXinzhiIcon, onXinzhiLoad } from '../../api/images.js'
import { xinzhiIconUrl } from '../../store/operatorCatalog.js'
import { AGENT_PROFS } from '../../data/inventory/catalog.js'
import { MAX_HEART_PAPER_AGENTS } from '../../data/inventory/drawResources.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'
import { batchImageDirective as vBatchImage } from '../../utils/batchImage.js'

const props = defineProps({ agents: Array, selected: { type: Array, required: true }, balances: Object, error: String, disabled: Boolean })
const emit = defineEmits(['change', 'retry'])
const search = ref(''), searchInput = ref(null), rarity = ref(0), prof = ref('')
const qualities = [{ id: 0, label: '全部' }, { id: 5, label: '金' }, { id: 4, label: '紫' }, { id: 3, label: '蓝' }]
const { isPhone } = useViewportTier()
const failedImages = reactive(new Set())
const selectedById = computed(() => new Map(props.selected.map(entry => [entry.id, entry])))
const visibleOptions = computed(() => {
  const query = search.value.trim()
  return (props.agents || []).filter(agent =>
    (!rarity.value || agent.rarity === rarity.value) &&
    (!prof.value || (Array.isArray(agent.prof) ? agent.prof.includes(prof.value) : agent.prof === prof.value)) &&
    (!query || agent.name.includes(query) || agent.id.toLowerCase().includes(query.toLowerCase()))
  )
})
const countOf = agent => selectedById.value.get(agent.id)?.quantity ?? ''
const limitOf = agent => Object.hasOwn(props.balances || {}, agent.id) ? props.balances[agent.id] ?? 0 : agent.count
const mayAdd = agent => Number(countOf(agent)) < limitOf(agent) &&
  (selectedById.value.has(agent.id) || props.selected.length < MAX_HEART_PAPER_AGENTS)

function clearSearch() {
  search.value = ''
  searchInput.value?.focus()
}
function decrease(agent, event) {
  const addButton = event.currentTarget.previousElementSibling
  const next = Math.max(0, Number(countOf(agent)) - 1)
  emit('change', agent, next)
  if (!next) nextTick(() => addButton?.focus())
}
function editCount(agent, input) {
  const value = input.value
  const limit = limitOf(agent)
  if (!limit || !/^\d*$/.test(value)) {
    input.value = countOf(agent)
    return
  }
  const next = value === '' ? '' : String(Math.max(1, Math.min(limit, Number(value))))
  input.value = next
  emit('change', agent, next)
}
</script>

<style scoped>
/* Mirrors the compact ledger picker in RewardEntryWorkspace. The results scroll independently so filtering never moves the bill. */
.reward-picker { min-width: 0; margin-top: 16px; font-size: 14px; }
fieldset { min-width: 0; margin: 0; padding: 0; border: 0; }
button { padding: 0; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
button:is(:disabled, [aria-disabled="true"]) { cursor: not-allowed; }
:is(button, select):focus-visible, .search-field:focus-within, .tile-count-editor:focus-within { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.ledger-picker-controls { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-bottom: 12px; }
.search-field { flex: 1; display: flex; align-items: center; min-width: 120px; min-height: var(--control-h); padding-left: 10px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--ink-60); }
.search-field svg { flex: none; }
.search-field input { min-width: 0; width: 100%; padding: 10px; border: 0; outline: none; background: transparent; color: var(--ink); font: 400 14px var(--font-b); }
.clear-search { display: grid; place-items: center; width: 32px; height: 36px; flex-shrink: 0; }
.rarity-options { display: flex; gap: 3px; padding: 3px; border: 1px solid var(--line); border-radius: 8px; background: var(--cream); }
.rarity-options button { min-height: 32px; padding: 5px 10px; border-radius: 5px; font-size: 11px; }
.rarity-options [aria-pressed="true"] { background: var(--surface); color: var(--theme-strong-text, var(--tea)); box-shadow: 0 1px 4px rgba(var(--theme-shadow-rgb, 73, 59, 44), .1); font-weight: 800; }
.prof-filter { display: inline-flex; align-items: center; gap: 6px; font-size: 11px; font-weight: 700; white-space: nowrap; }
.prof-filter select { min-width: 44px; min-height: var(--control-h); padding: 0 var(--field-select-end) 0 8px; color: var(--ink); font-size: 16px; font-weight: 400; }
.picker-results { block-size: min(276px, 42dvh); overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--reward-gold-soft) transparent; }
.reward-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(80px, 1fr)); gap: 8px; padding: 4px; }
.reward-tile-wrap { position: relative; min-width: 0; --tile-size: 62px; --tile-half: 31px; --tile-padding: 8px; }
.reward-tile { position: relative; display: flex; flex-direction: column; align-items: center; gap: 9px; width: 100%; height: 100%; min-width: 0; padding: 8px 4px; border-radius: 12px; }
.reward-tile:hover:not([aria-disabled="true"]), .reward-tile.chosen { background: var(--cream); }
.reward-tile.chosen { box-shadow: inset 0 0 0 1.5px var(--theme-focus, var(--tea)); }
.tile-image { position: relative; display: grid; place-items: center; width: var(--tile-size); height: var(--tile-size); max-width: 100%; border-radius: 11px; background: radial-gradient(ellipse at center, var(--paper), transparent 72%); }
.tile-image img { width: 100%; height: 100%; object-fit: contain; }
.image-fallback { color: var(--reward-gold); font: 900 26px var(--font-s); }
.tile-name { font-size: 12px; font-weight: 600; line-height: 1.4; text-align: center; overflow-wrap: anywhere; }
.tile-stock { position: absolute; top: 4px; left: 4px; max-width: calc(100% - 8px); overflow: hidden; padding-inline: 3px; border-radius: 4px; background: var(--surface); color: var(--ink-60); font-size: 10px; font-variant-numeric: tabular-nums; text-overflow: ellipsis; white-space: nowrap; }
.chosen .tile-stock { max-width: calc(100% - 33px); }
.tile-plus, .tile-minus span { display: grid; place-items: center; width: 18px; height: 18px; border: 1px solid var(--line); border-radius: 50%; background: var(--surface); color: var(--ink-60); }
.tile-plus { position: absolute; right: -1px; bottom: -1px; }
[aria-disabled="true"] .tile-plus { opacity: .45; }
.tile-minus { position: absolute; top: calc(var(--tile-padding) + var(--tile-size) - 21px); left: calc(50% - var(--tile-half) - 4px); display: grid; place-items: center; width: 28px; height: 28px; }
.tile-minus span { border-color: var(--reward-gold); color: var(--theme-strong-text, var(--tea)); }
.tile-count { position: absolute; top: 4px; right: 4px; display: grid; place-items: center; min-width: 20px; max-width: 100%; height: 20px; padding-inline: 5px; border: 2px solid var(--surface); border-radius: 99px; background: var(--tea); color: var(--on-strong); font: 10px 'Archivo', var(--font-b); }
.tile-count > span { max-width: 100%; overflow: hidden; white-space: nowrap; }
.tile-count-editor input { position: absolute; inset: -8px; width: calc(100% + 16px); height: calc(100% + 16px); padding: 0; border: 0; border-radius: inherit; background: transparent; color: inherit; font-size: 16px; text-align: center; opacity: 0; }
.tile-count-editor:focus-within { width: min(88px, calc(100% - 8px)); height: var(--control-h-sm); }
.tile-count-editor:focus-within > span { visibility: hidden; }
.tile-count-editor input:focus { inset: 0; width: 100%; height: 100%; opacity: 1; }
.picker-caption { margin: 12px 0 0; color: var(--ink-60); font-size: 12px; }
.picker-state { padding: 26px; color: var(--ink-60); font-size: 12px; text-align: center; }
.picker-state .btn { min-height: var(--control-h); margin: 8px auto 0; padding: 5px 10px; }
@media (max-width: 767px) {
  .search-field input { font-size: 16px; }
  .picker-results { scrollbar-width: none; }
}
@media (max-width: 480px) {
  .rarity-options button { padding-inline: 8px; }
  .reward-tile-wrap { --tile-size: 54px; --tile-half: 27px; --tile-padding: 6px; }
}
.rarity-select { display: none; }
@media (max-width: 767px) {
  .ledger-picker-controls { flex-wrap: nowrap; margin-bottom: 8px; }
  .ledger-picker-controls .rarity-options, .prof-filter > span { display: none; }
  .ledger-picker-controls .search-field { flex: 1 1 120px; }
  .rarity-select { display: block; }
  .ledger-picker-controls :is(.rarity-select, .prof-filter select) { flex: none; width: 76px; --field-chevron-offset: 7px; min-height: var(--control-h); padding: 0 22px 0 10px; font-size: 14px; font-weight: 400; }
  .reward-grid.agent-grid { grid-template-columns: repeat(auto-fill, minmax(72px, 1fr)); gap: 4px 6px; }
  .tile-minus { left: calc(50% - var(--tile-half) - 9px); }
  .tile-minus::after { content: ""; position: absolute; inset: 0 0 -8px -8px; }
}
</style>
