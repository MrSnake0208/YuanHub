<template>
  <section class="star-loadout-editor" :class="{ 'is-inline': inline }" aria-label="星石装配编辑器">
    <template v-if="inline">
      <header class="star-mod-head">
        <h3 id="editor-heading-stars">星石<span>主 {{ filledCount('main') }}/3 · 辅 {{ filledCount('support') }}/3</span></h3>
        <details ref="presetMenu" class="star-preset-menu" data-editor-popover
          @focusout="!$event.currentTarget.contains($event.relatedTarget) && ($event.currentTarget.open = false)">
          <summary class="star-mini-chip">预设<ChevronDown :size="13" aria-hidden="true" /></summary>
          <div class="star-preset-menu-list">
            <template v-for="kind in kinds" :key="kind.id">
              <p>{{ kind.label }}预设</p>
              <button v-for="preset in presetState[kind.id]" :key="preset.id" type="button"
                @click="choosePreset(kind.id, preset.id)">{{ preset.name }}<small>{{ preset.names.join(' · ') }}</small></button>
              <p v-if="!presetState[kind.id].length">{{ presetState.loading ? '正在读取…' : '暂无预设' }}</p>
            </template>
            <button type="button" :disabled="presetState.loading" @click="manageInlinePresets"><Settings2 :size="15" aria-hidden="true" />管理预设</button>
          </div>
        </details>
      </header>
      <div class="editor-star-groups">
        <section v-for="kind in kinds" :key="kind.id" class="editor-star-group" :aria-label="kind.label + '槽位'">
          <span class="slot-kind">{{ kind.label }}</span>
          <div class="slot-grid">
            <div v-for="slot in kind.slots" :key="slot" class="st-slot"
              :data-q="slotEntry(slot)?.quality" :class="{ 'is-empty': !slotEntry(slot), active: pickerOpen && targetSlot === slot }">
              <button type="button" class="slot-hit" :aria-label="'选择' + slotLabel(slot) + '：' + (slotEntry(slot)?.name || '空')" @click="openPicker(slot)">
                <template v-if="slotEntry(slot)"><b>{{ slotEntry(slot).name }}</b><small>Lv{{ slotEntry(slot).level }}</small></template>
                <span v-else class="slot-add"><Plus :size="15" aria-hidden="true" />{{ slotLabel(slot) }}</span>
              </button>
              <button v-if="slotEntry(slot)" type="button" class="slot-x" :aria-label="'卸下' + slotLabel(slot)" @click="clear(slot)"><X :size="13" aria-hidden="true" /></button>
              <button v-if="starBreakthroughOptions(slotEntry(slot)).length === 2" type="button" class="bt-badge"
                :data-state="breakthroughState(slotEntry(slot))"
                :aria-label="slotLabel(slot) + '突破状态：' + breakthroughLabel(slotEntry(slot)) + '，点击切换'"
                @click="toggleBreakthrough(slotEntry(slot))">{{ breakthroughLabel(slotEntry(slot)) }}</button>
            </div>
          </div>
        </section>
      </div>
      <p v-if="unknownBreakthrough" class="bt-hint">整十级的星石要确认突破：点卡片上的「突破?」切换</p>
      <p v-if="notice || manualAddNotice" class="editor-star-notice" role="status">{{ notice || manualAddNotice }}</p>
    </template>

    <div v-else class="star-loadout-controls">
      <div class="star-preset-row">
        <div v-for="kind in kinds" :key="kind.id" class="star-preset-field">
          <span>{{ kind.label }}预设</span>
          <PlannerSelect v-model="selectedPreset[kind.id]" :options="presetOptions[kind.id]"
            :disabled="presetState.loading" :label="kind.label + '预设'" :menu-width="250"
            soft show-descriptions manual-commit @change="applySelectedPreset(kind.id, $event)" />
        </div>
        <button type="button" class="star-subtle-button star-preset-manage" aria-label="管理预设"
          :disabled="presetState.loading" :aria-busy="presetState.loading || undefined" @click="presetManaging = true">
          {{ inline ? '管理' : '管理预设' }}
        </button>
      </div>
      <p v-if="notice" class="star-loadout-notice" role="status">{{ notice }}</p>

      <div class="star-slot-groups">
        <section v-for="kind in kinds" :key="kind.id" class="star-slot-group" :data-star-kind="kind.id" :class="{ active: activeKind === kind.id }" @click="activateKind(kind.id)">
          <button type="button" class="star-group-heading" :aria-pressed="activeKind === kind.id" @click.stop="activateKind(kind.id)">{{ kind.label }} <small>{{ filledCount(kind.id) }}/3</small></button>
          <div class="star-slot-grid" :aria-label="kind.label + '槽位'">
            <article v-for="slot in kind.slots" :key="slot" class="star-loadout-slot" :class="{ replacement: replacementSlot === slot, 'is-target': targetSlot === slot, 'is-unequipped': !slotEntry(slot) }">
              <button type="button" class="star-slot-pick" :aria-label="'选择' + slotLabel(slot) + '，' + (slotEntry(slot)?.name || '未装配')" :aria-pressed="targetSlot === slot" @click.stop="chooseReplacement(slot)">
                <template v-if="slotEntry(slot)">
                  <span class="star-slot-label">{{ slotLabel(slot) }}</span>
                  <strong class="star-slot-value">{{ slotEntry(slot).name }}</strong>
                  <small class="star-slot-level">Lv{{ slotEntry(slot).level || 0 }}</small>
                </template>
                <span v-else class="star-slot-add" aria-hidden="true"><Plus :size="16" /></span>
              </button>
              <button v-if="slotEntry(slot)" type="button" class="star-slot-clear" :aria-label="'卸下' + slotLabel(slot)" @click.stop="clear(slot)"><X :size="16" aria-hidden="true" /></button>
              <span v-if="replacementSlot === slot && slotEntry(slot)" class="star-replacement-mark">替换</span>
            </article>
          </div>
        </section>
      </div>

      <div class="star-filter-row">
        <div class="star-filter-purpose">
          <span>用途</span>
          <PlannerSelect v-model="usage" :options="usageSelectOptions" label="星石用途" soft manual-commit />
        </div>
        <label class="star-query"><span>筛选</span><input v-model="query" placeholder="天府 武曲 天机" /></label>
        <p class="star-active-slot" role="status">{{ selectionLabel }}</p>
        <label class="star-hide"><input v-model="hideEquipped" type="checkbox" />隐藏已佩戴星石</label>
      </div>
    </div>

    <Teleport to="body" :disabled="!inline">
      <div v-if="!inline || pickerOpen" :class="inline ? 'sheet-mask' : 'star-picker-flow'" :style="inline ? pickerViewportStyle : undefined" @click.self="inline && !manualAddOpen && closePicker()">
        <div ref="pickerPanel" :class="inline ? 'sheet' : 'star-picker-flow'"
          :role="inline ? 'dialog' : undefined" :aria-modal="inline || undefined" :aria-labelledby="inline ? 'star-picker-title' : undefined">
          <template v-if="inline">
            <span class="sheet-grip" aria-hidden="true"></span>
            <div class="sheet-slots" role="group" aria-label="装配槽位">
              <button v-for="slot in allSlots" :key="slot" type="button" class="sheet-slot" :data-q="slotEntry(slot)?.quality"
                :class="{ active: targetSlot === slot }" :aria-label="slotLabel(slot) + '：' + (slotEntry(slot)?.name || '空')"
                :aria-pressed="targetSlot === slot" :disabled="manualAddSaving" @click="pickSlot(slot)">
                <small>{{ slotKind(slot) === 'main' ? '主' : '辅' }}{{ slot.slice(-1) }}</small><b>{{ slotEntry(slot)?.name || '空' }}</b>
              </button>
            </div>
          </template>
          <div ref="pickerBody" :class="inline ? 'sheet-body' : 'star-picker-flow'" @focusin="inline && revealPickerControl()">
            <div v-if="inline" class="picker-head">
              <div class="picker-title">
                <strong id="star-picker-title">选择{{ slotKind(targetSlot) === 'main' ? '主星' : '辅星' }} {{ targetSlot?.slice(-1) }}</strong><span>点一下就装上，自动跳到下一个空槽</span>
              </div>
              <button ref="pickerDone" type="button" class="text-btn strong" :disabled="manualAddSaving" @click="closePicker">完成</button>
            </div>
            <div v-if="inline && pickedEntry" class="picker-current">
              <span class="q-bar" :data-q="pickedEntry.quality" aria-hidden="true"></span>
              当前 <b>{{ pickedEntry.name }}</b> Lv{{ pickedEntry.level }}
              <label v-if="starBreakthroughOptions(pickedEntry).length === 2" class="picker-check">
                <input type="checkbox" :disabled="manualAddSaving" :checked="breakthroughState(pickedEntry) === 'yes'"
                  :indeterminate="breakthroughState(pickedEntry) === 'unknown'" @change="toggleBreakthrough(pickedEntry)" />已突破
              </label>
              <button type="button" class="text-btn" :disabled="manualAddSaving" @click="clear(targetSlot)">卸下</button>
            </div>
            <div v-if="inline" class="picker-filter">
              <div class="usage" role="group" aria-label="星石用途">
                <button v-for="tag in usageSelectOptions" :key="tag.value" type="button" :class="{ on: usage === tag.value }"
                  :aria-pressed="usage === tag.value" @click="usage = tag.value">{{ tag.label }}</button>
              </div>
              <label class="pk-search"><Search :size="15" aria-hidden="true" /><input v-model="query" aria-label="搜索星石名称" placeholder="搜星石名，如 天府" /></label>
              <label class="picker-check"><input v-model="hideEquipped" type="checkbox" />隐藏已佩戴</label>
            </div>
            <div :class="inline ? 'cand-scroll' : 'star-candidate-scroll'" :tabindex="inline ? 0 : undefined"
                  :role="inline ? 'region' : undefined" :aria-label="inline ? '候选星石' : undefined">
              <p v-if="inline && !filteredCandidates.length" class="picker-empty" role="status">{{ inventoryEntries.length ? '没有符合条件的星石' : '暂无星石库存' }}</p>
              <div v-else-if="!inline && !filteredCandidates.length" class="star-empty-state" role="status">
                <component :is="inventoryEntries.length ? SearchX : PackageOpen" :size="40" aria-hidden="true" />
                <strong>{{ inventoryEntries.length ? '没有符合条件的星石。' : '暂无星石库存' }}</strong>
                <p v-if="!inventoryEntries.length && !manualAddEnabled">先到星石背包添加星石，再回来装配。</p>
              </div>
              <div v-if="filteredCandidates.length" :class="inline ? 'cand-grid' : 'star-candidate-grid'">
                <template v-if="inline">
                  <button v-for="candidate in decoratedCandidates" :key="candidate.instanceId" type="button" class="cand"
                    :data-q="candidate.quality" :class="{ mine: candidate.occupiedBy?.operatorId === targetOperator?.id, worn: candidate.occupiedBy && candidate.occupiedBy.operatorId !== targetOperator?.id }"
                    :disabled="candidate.disabled || manualAddSaving" :title="candidate.disabledReason" @click="select(candidate)">
                    <span class="cand-top"><b>{{ candidate.name }}</b><span>Lv{{ candidate.level }}</span></span>
                    <span class="cand-meta"><small>{{ ownerLabel(candidate) }}</small><em v-if="isBrokenAtCurrentLevel(candidate)">已突破</em></span>
                  </button>
                </template>
                <template v-else>
                <button v-for="candidate in decoratedCandidates" :key="candidate.instanceId" type="button" class="star-candidate" :class="['quality-' + (candidate.quality || 'neutral'), { disabled: candidate.disabled }]" :disabled="candidate.disabled" :title="candidate.disabledReason" @click="select(candidate)">
                  <span>{{ candidate.name }}</span><strong>Lv{{ candidate.level || 0 }}</strong>
                  <small class="star-candidate-meta">
                    <span class="star-candidate-owner">{{ ownerLabel(candidate) }}</span>
                    <span v-if="isBrokenAtCurrentLevel(candidate)" class="star-candidate-breakthrough">
                      <span class="star-breakthrough-text">已突破</span><span class="star-breakthrough-tick" aria-hidden="true">√</span>
                    </span>
                  </small>
                </button>
                </template>
              </div>
                <template v-if="manualAddEnabled">
                  <button v-if="!manualAddOpen" ref="manualAddButton" type="button" class="manual-open" @click="openManualAdd">
                    <Plus :size="15" aria-hidden="true" />库存里没有？手动添加一颗{{ activeKind === 'main' ? '主星' : '辅星' }}
                  </button>
                  <form v-else ref="manualAddForm" class="star-manual-form" :aria-busy="manualAddSaving || undefined" @submit.prevent="submitManualAdd">
                    <div class="star-manual-fields">
                      <div class="star-manual-field">
                        <span>星石名称</span>
                        <PlannerSelect v-model="manualName" :options="manualNameOptions" label="星石名称" soft manual-commit />
                      </div>
                      <div class="star-manual-field">
                        <span>品质</span>
                        <PlannerSelect v-model="manualQuality" :options="manualQualityOptions" label="品质" soft manual-commit />
                      </div>
                      <label class="star-manual-field star-query">
                        <span>等级（1–{{ manualLevelMax }}）</span>
                        <input :value="manualLevel" type="text" inputmode="numeric" @input="inputManualLevel" @blur="clampManualLevel" />
                      </label>
                    </div>
                    <div class="star-manual-levels" role="group" aria-label="快捷等级">
                      <button v-for="level in manualLevelChoices" :key="level" type="button" class="chip touch-target"
                        :class="{ on: Number(manualLevel) === level }" :aria-pressed="Number(manualLevel) === level"
                        :disabled="manualAddSaving" @click="manualLevel = String(level)">
                        {{ level === manualLevelMax ? '满级 ' + level : level }}
                      </button>
                    </div>
                    <p class="star-manual-hint">添加后立即存入星石背包。</p>
                    <p v-if="manualAddError" class="star-manual-error" role="alert">{{ manualAddError }}</p>
                    <div class="star-manual-actions">
                      <button type="button" class="btn ghost touch-target" :disabled="manualAddSaving" @click="closeManualAdd">取消</button>
                      <button type="submit" class="btn primary touch-target" :disabled="manualAddSaving">
                        {{ manualAddSaving ? '正在添加…' : '添加并装上' }}
                      </button>
                    </div>
                  </form>
                  <p v-if="manualAddNotice" class="star-manual-feedback" role="status">{{ manualAddNotice }}</p>
                </template>

            </div>

          </div>
        </div>
      </div>
    </Teleport>

    <StarPresetManager ref="presetManager" :open="presetManaging" :presets="presetSnapshot" :saving="presetState.saving" :cloud-error="presetState.error" :save-handler="savePresets" @close="presetManaging = false" />
  </section>
</template>

<script setup>
import { ChevronDown, X, Plus, PackageOpen, Search, SearchX, Settings2 } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
import { MAIN_STAR_OPTIONS, ASSIST_STAR_OPTIONS, isStarStoneAllowedForOperator } from '../../data/starStones.js'
import { STAR_QUALITY_LABELS } from '../../data/starDiscs.js'
import { assignInstanceToDraft, buildStarLoadoutCandidates, canAssignStarInstance, clearDraftSlot, emptyLoadout, groupContainsStarName, groupSlots, nextGroupSlot, slotKind } from '../../domain/starLoadout.js'
import { starBreakthroughOptions, starMaximumLevel } from '../../domain/starBreakthrough.js'
import { applySessionPreset, filterStarCandidates } from '../../domain/starLoadoutUi.js'
import { starLoadoutPresetStore } from '../../domain/starLoadoutPresets.js'
import PlannerSelect from './PlannerSelect.vue'
import StarPresetManager from './StarPresetManager.vue'

const props = defineProps({ targetOperator: Object, inventoryEntries: { type: Array, default: function () { return [] } }, draftLoadouts: { type: Object, default: function () { return {} } }, initialSlot: String, initialReplacement: Boolean, inline: Boolean, allowManualAdd: Boolean, breakthroughDraft: { type: Object, default: () => ({}) }, operatorDisplayNameMap: { type: Object, default: function () { return {} } } })
const emit = defineEmits(['update:draftLoadouts', 'add-star', 'change-breakthrough'])
const kinds = [{ id: 'main', label: '主星', slots: groupSlots('main') }, { id: 'support', label: '辅星', slots: groupSlots('support') }]
const allSlots = kinds.flatMap(kind => kind.slots)
const pickerOpen = ref(false)
const pickerPanel = ref(null)
const pickerBody = ref(null)
const pickerDone = ref(null)
const presetMenu = ref(null)
const { viewportStyle: pickerViewportStyle, revealFocusedControl: revealPickerControl } = useModalViewport(pickerOpen, pickerBody, pickerBody)
useModalFocus(pickerOpen, pickerPanel, {
  initialFocus: () => pickerDone.value,
  onEscape: () => {
    const menu = pickerPanel.value?.querySelector(':popover-open')
    if (menu) menu.hidePopover()
    else if (manualAddOpen.value && !manualAddSaving.value) void closeManualAdd()
    else closePicker()
  },
  afterFocus: revealPickerControl,
  preventRestoreScroll: true,
})
const activeKind = ref('main')
const replacementSlot = ref(null)
const usage = ref('')
const query = ref('')
const hideEquipped = ref(false)
const notice = ref('')
const selectedPreset = ref({ main: '', support: '' })
const presetManaging = ref(false)
const presetManager = ref(null)
const presetPanel = ref(null)
watch(presetManaging, open => { presetPanel.value = open ? presetManager.value?.$refs.panel : null }, { flush: 'post' })
useModalFocus(() => props.inline && presetManaging.value, presetPanel, {
  initialFocus: () => presetPanel.value?.querySelector('button'),
  onEscape: () => { if (!presetState.saving) presetManaging.value = false },
  preventRestoreScroll: true,
})
const presetState = starLoadoutPresetStore.state
const presetSnapshot = computed(function () { return { main: presetState.main, support: presetState.support } })
function optionsForPresets(presets) {
  return [
    { value: '', label: '自定义' },
    ...presets.map(preset => ({ value: preset.id, label: preset.name, description: preset.names.join(' · ') })),
  ]
}
const presetOptions = computed(() => ({
  main: optionsForPresets(presetState.main),
  support: optionsForPresets(presetState.support),
}))
const loadout = computed(function () { return props.draftLoadouts?.[props.targetOperator?.id] || emptyLoadout() })
const instanceMap = computed(function () { return Object.fromEntries(props.inventoryEntries.map(function (item) { return [item.instance_id || item.instanceId || item.id, item] })) })
const selectedRepresentativeSlot = computed(function () { return activeKind.value === 'main' ? 'main1' : 'support1' })
const candidates = computed(function () { return buildStarLoadoutCandidates({ inventoryEntries: props.inventoryEntries, loadouts: props.draftLoadouts, targetOperator: props.targetOperator, selectedSlot: selectedRepresentativeSlot.value, hideEquipped: hideEquipped.value, operatorDisplayNameMap: props.operatorDisplayNameMap, resolveOperatorName: function () { return '其他密探' } }) })
const filteredCandidates = computed(function () { return filterStarCandidates(candidates.value, { usage: usage.value, query: query.value }) })
const usageOptions = computed(function () { return activeKind.value === 'main' ? ['攻击', '生命', '其它'] : ['增伤', '抗性', '治疗', '免伤'] })
const usageSelectOptions = computed(() => [{ value: '', label: '全部' }, ...usageOptions.value.map(tag => ({ value: tag, label: tag }))])
const targetSlot = computed(function () { return props.inline ? replacementSlot.value : nextGroupSlot({ loadout: loadout.value, kind: activeKind.value, replacementSlot: replacementSlot.value }) })
const decoratedCandidates = computed(function () {
  return filteredCandidates.value.map(function (candidate) {
    if (!targetSlot.value) {
      const duplicateSlot = groupSlots(activeKind.value).find(function (slot) { return slotEntry(slot)?.name === candidate.name })
      const duplicateReason = (activeKind.value === 'main' ? '当前主星' : '当前辅星') + '已选择「' + candidate.name + '」'
      return Object.assign({}, candidate, { disabled: Boolean(duplicateSlot), disabledReason: duplicateSlot ? duplicateReason : '' })
    }
    const result = canAssignStarInstance({ loadouts: props.draftLoadouts, targetOperatorId: props.targetOperator?.id, targetSlot: targetSlot.value, instanceId: candidate.instanceId, inventoryEntries: props.inventoryEntries })
    return Object.assign({}, candidate, { disabled: !result.allowed, disabledReason: result.reason })
  })
})
const pickedEntry = computed(() => targetSlot.value ? slotEntry(targetSlot.value) : null)
const unknownBreakthrough = computed(() => allSlots.some(slot => starBreakthroughOptions(slotEntry(slot)).length === 2 && breakthroughState(slotEntry(slot)) === 'unknown'))
function breakthroughState(star) {
  const [lower, upper] = starBreakthroughOptions(star)
  const id = star.instance_id || star.instanceId || star.id
  const stage = props.breakthroughDraft[id] ?? star.breakthrough_stage ?? star.breakthroughStage
  return stage === upper ? 'yes' : stage === lower ? 'no' : 'unknown'
}
function breakthroughLabel(star) {
  return { yes: '已破', no: '未破', unknown: '突破?' }[breakthroughState(star)]
}
function toggleBreakthrough(star) {
  const [lower, upper] = starBreakthroughOptions(star)
  emit('change-breakthrough', star.instance_id || star.instanceId || star.id, breakthroughState(star) === 'yes' ? lower : upper)
}
function openPicker(slot) {
  pickSlot(slot)
  pickerOpen.value = true
}
function pickSlot(slot) {
  activeKind.value = slotKind(slot)
  replacementSlot.value = slot
  notice.value = ''
  manualAddOpen.value = false
}
function closePicker() {
  if (manualAddSaving.value) return
  pickerOpen.value = false
  replacementSlot.value = null
}
function choosePreset(kind, id) {
  applySelectedPreset(kind, id)
  presetMenu.value.open = false
  presetMenu.value.querySelector('summary').focus()
}
function manageInlinePresets() {
  presetMenu.value.querySelector('summary').focus()
  presetMenu.value.open = false
  presetManaging.value = true
}

const selectionLabel = computed(function () { return targetSlot.value ? (slotEntry(targetSlot.value) ? '正在替换：' : '正在选择：') + slotLabel(targetSlot.value) : (activeKind.value === 'main' ? '主星' : '辅星') + '已选满，请选择要替换的槽位' })

const manualAddEnabled = computed(() => props.inline && props.allowManualAdd)
const manualAddButton = ref(null)
const manualAddForm = ref(null)
const manualAddOpen = ref(false)
const manualAddSaving = ref(false)
const manualAddError = ref('')
const manualAddNotice = ref('')
const manualName = ref('')
const manualQuality = ref('orange')
const manualLevel = ref('1')
const manualNameOptions = computed(() => (activeKind.value === 'main' ? MAIN_STAR_OPTIONS : ASSIST_STAR_OPTIONS)
  .map(name => ({ value: name, label: name })))
const manualQualityOptions = Object.entries(STAR_QUALITY_LABELS).map(([value, label]) => ({ value, label }))
const manualLevelMax = computed(() => starMaximumLevel(manualQuality.value))
const manualLevelChoices = computed(() => [1, ...Array.from({ length: manualLevelMax.value / 10 }, (_, index) => (index + 1) * 10)])
let manualAddNoticeTimer
let manualAddDisposed = false

watch(activeKind, () => { manualName.value = ''; manualAddError.value = '' })
watch(manualLevelMax, max => {
  if (Number(manualLevel.value) > max) clampManualLevel()
})
onBeforeUnmount(() => {
  manualAddDisposed = true
  clearTimeout(manualAddNoticeTimer)
})

async function openManualAdd() {
  manualName.value = ''
  manualQuality.value = 'orange'
  manualLevel.value = '1'
  manualAddError.value = ''
  manualAddNotice.value = ''
  manualAddOpen.value = true
  await nextTick()
  manualAddForm.value?.scrollIntoView({ block: 'nearest' })
  manualAddForm.value?.querySelector('[role="combobox"]')?.focus({ preventScroll: true })
}

async function closeManualAdd() {
  const restoreFocus = manualAddForm.value?.contains(document.activeElement)
  manualAddOpen.value = false
  await nextTick()
  if (restoreFocus) manualAddButton.value?.focus()
}

function inputManualLevel(event) {
  const input = event.target
  const digits = input.value.replace(/\D/g, '')
  if (digits !== input.value) input.value = digits
  manualLevel.value = digits
}

function clampManualLevel() {
  const level = Math.min(manualLevelMax.value, Math.max(1, Number(manualLevel.value)))
  manualLevel.value = String(level)
  return level
}

function submitManualAdd() {
  if (manualAddSaving.value) return
  const level = clampManualLevel()
  const slot = targetSlot.value
  const kind = slotKind(slot)
  const name = manualName.value
  const targetOperatorId = props.targetOperator?.id
  if (!kind) { manualAddError.value = '请先选择要装上的槽位'; return }
  if (!manualNameOptions.value.some(option => option.value === name)) { manualAddError.value = '请选择星石名称'; return }
  if (!isStarStoneAllowedForOperator(name, props.targetOperator)) { manualAddError.value = '这颗星石无法装到当前密探'; return }
  if (groupContainsStarName({ loadouts: props.draftLoadouts, targetOperatorId, targetSlot: slot, name, inventoryEntries: props.inventoryEntries })) {
    manualAddError.value = '当前已装备同名星石，请选择其他星石或替换原槽位'
    return
  }
  manualAddError.value = ''
  manualAddSaving.value = true
  emit('add-star', { slot, kind, name, quality: manualQuality.value, level }, ({ error, equipped }) => {
    if (manualAddDisposed) return
    manualAddSaving.value = false
    if (error) { manualAddError.value = error; return }
    if (equipped) selectedPreset.value[kind] = ''
    void closeManualAdd()
    if (props.inline && equipped) nextTick(() => advancePicker(props.draftLoadouts, kind, slot))
    manualAddNotice.value = equipped ? '已加入星石背包' : '已加入星石背包，请重新选择槽位装上'
    clearTimeout(manualAddNoticeTimer)
    manualAddNoticeTimer = setTimeout(() => { manualAddNotice.value = '' }, 3500)
  })
}

watch(function () { return [props.targetOperator?.id, props.initialSlot] }, function () {
  const kind = slotKind(props.initialSlot)
  activeKind.value = kind || 'main'
  replacementSlot.value = kind && props.initialReplacement ? props.initialSlot : null
  usage.value = ''
  query.value = ''
  hideEquipped.value = false
  notice.value = ''
  selectedPreset.value = { main: '', support: '' }
}, { immediate: true })
watch(activeKind, () => { usage.value = '' })

function slotEntry(slot) { return instanceMap.value[loadout.value[slot]] || null }
function slotLabel(slot) { return (slotKind(slot) === 'main' ? '主星' : '辅星') + slot.slice(-1) }
function filledCount(kind) { return groupSlots(kind).filter(function (slot) { return Boolean(slotEntry(slot)) }).length }
function activateKind(kind) { activeKind.value = kind; replacementSlot.value = null; notice.value = '' }
function chooseReplacement(slot) { activeKind.value = slotKind(slot); replacementSlot.value = replacementSlot.value === slot ? null : slot; notice.value = '' }
function publish(next) { emit('update:draftLoadouts', next) }
function clear(slot) { if (!props.targetOperator?.id) return; publish(clearDraftSlot({ loadouts: props.draftLoadouts, targetOperatorId: props.targetOperator.id, targetSlot: slot })); if (!props.inline) replacementSlot.value = null; selectedPreset.value[slotKind(slot)] = '' }
function select(candidate) {
  if (!props.targetOperator?.id) return
  if (!targetSlot.value) { notice.value = (activeKind.value === 'main' ? '主星' : '辅星') + '已选满，请先点上方星石选择要替换的位置'; return }
  if (candidate.disabled) { notice.value = candidate.disabledReason; return }
  const next = assignInstanceToDraft({ loadouts: props.draftLoadouts, targetOperatorId: props.targetOperator.id, targetSlot: targetSlot.value, instanceId: candidate.instanceId, inventoryEntries: props.inventoryEntries })
  const slot = targetSlot.value
  publish(next)
  if (props.inline) advancePicker(next, activeKind.value, slot)
  else replacementSlot.value = null
  selectedPreset.value[activeKind.value] = ''
  notice.value = ''
}
function advancePicker(next, kind, slot) {
  const slots = groupSlots(kind)
  const index = slots.indexOf(slot)
  const selected = next[props.targetOperator.id]
  const empty = [...slots.slice(index + 1), ...slots.slice(0, index)].find(item => !selected[item])
  if (empty) {
    pickSlot(empty)
    nextTick(() => pickerDone.value?.focus({ preventScroll: true }))
  } else closePicker()
}
function isBrokenAtCurrentLevel(candidate) {
  const options = starBreakthroughOptions(candidate)
  return options.length === 2 && breakthroughState(candidate) === 'yes'
}
function ownerLabel(candidate) { if (!candidate.occupiedBy) return '未佩戴'; return candidate.occupiedBy.operatorId === props.targetOperator?.id ? '当前 · ' + slotLabel(candidate.occupiedBy.slot) : (candidate.occupiedBy.operatorName || '其他密探') + (props.inline ? ' 佩戴中' : ' · ' + slotLabel(candidate.occupiedBy.slot)) }
function applySelectedPreset(kind, presetId) {
  const preset = presetState[kind].find(function (item) { return item.id === presetId })
  if (!preset || !props.targetOperator) return
  const result = applySessionPreset({ names: preset.names, kind, draftLoadouts: props.draftLoadouts, targetOperator: props.targetOperator, inventoryEntries: props.inventoryEntries, hideEquipped: hideEquipped.value })
  publish(result.loadouts)
  activeKind.value = kind
  replacementSlot.value = null
  notice.value = result.message
}
async function savePresets(next) {
  await starLoadoutPresetStore.save(next)
  selectedPreset.value = { main: '', support: '' }
}
</script>

<style scoped src="./starLoadoutEditorRevamp.css"></style>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
/* C2S: the editor surface intentionally merges into its host instead of adding another card shell. */
.star-slot-group { min-width: 0; }
.is-inline .star-slot-group + .star-slot-group { padding-top: 0; }
.star-loadout-editor:not(.is-inline) .star-slot-group + .star-slot-group { border-top: 1.5px dashed var(--line, #decdb8); }
.star-loadout-slot {
  position: relative;
  min-width: 0;
  container: star-slot / inline-size;
  --star-slot-clear-width: clamp(20px, 15cqi, 28px);
}
.star-slot-pick {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-content: center;
  align-items: center;
  gap: 2px 4px;
  width: 100%;
  min-width: 0;
  min-height: 40px;
  padding: 3px 6px;
  border: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.star-slot-label, .star-slot-value, .star-slot-level {
  min-width: 0;
  overflow: hidden;
  font: 800 12px/1.2 var(--font-b, inherit);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.star-slot-label { grid-column: 1 / -1; padding-inline-end: 22px; }
.star-slot-level { text-align: right; }
.star-slot-clear {
  position: absolute;
  inset: 0 0 auto auto;
  display: grid;
  place-items: center;
  width: 22px;
  height: 23px;
  padding: 0;
}
@container star-slot (min-width: 112px) {
  .star-loadout-slot:not(.is-unequipped) .star-slot-pick {
    grid-template-columns: max-content minmax(0, 1fr) max-content;
    column-gap: 2px;
    padding-inline: clamp(4px, 3.5cqi, 8px) var(--star-slot-clear-width);
  }
  .star-slot-label { grid-column: auto; padding-inline-end: 0; }
  .star-slot-value { text-align: center; }
  .star-slot-clear { inset-block: 0; width: var(--star-slot-clear-width); height: auto; }
}
.star-slot-pick:focus-visible, .star-group-heading:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 3px; }
.star-candidate-meta { display: flex; align-items: baseline; justify-content: space-between; gap: 4px; }
.star-candidate-owner { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.star-candidate-breakthrough { flex: none; color: var(--theme-success-text, var(--ink)); font-weight: 700; }
.star-breakthrough-tick { display: none; }
.star-slot-add { grid-column: 1 / -1; display: grid; place-items: center; justify-self: center; width: 26px; height: 26px; border-radius: 50%; background: var(--paper); color: var(--ink-60); }
.star-loadout-slot.is-target { border-color: var(--accent-strong); }
.star-empty-state { display: grid; justify-items: center; gap: 8px; padding: 28px 16px; border-radius: 10px; background: var(--cream); color: var(--ink-60); text-align: center; }
.star-empty-state > svg { color: var(--ink-60); }
.star-empty-state > strong { color: var(--ink); font-size: 15px; }
.star-empty-state > p { margin: 0; font-size: 12px; line-height: 1.6; }
.star-loadout-editor{background:var(--theme-surface, #fffcf7);color:var(--ink,#493b2c)}.star-loadout-editor.is-inline{background:transparent}.star-preset-row{border-bottom:1.5px dashed var(--line,#decdb8)}.star-preset-field{color:var(--ink,#493b2c)}.star-filter-purpose,.star-filter-row label{color:var(--ink-60,#897666)}.star-subtle-button{border:1px solid var(--line-strong,#b89568);border-radius:10px;background:transparent;color:var(--ink,#493b2c);cursor:pointer}.star-subtle-button:hover:not(:disabled){background:var(--theme-surface, #f4e7d5)}.star-subtle-button:disabled{cursor:not-allowed;opacity:.55}.star-loadout-notice{color:var(--theme-danger-text,var(--rouge,#a6514a))}.star-group-heading{border:0;background:transparent;color:var(--ink,#493b2c);cursor:pointer}.star-slot-group.active .star-group-heading{color:var(--theme-text, #6b4a31)}.star-slot-group.active .star-group-heading::before{border-radius:3px;background:var(--theme-accent-bg, #c78a46);content:''}.star-group-heading small{color:var(--theme-muted,var(--ink-50,#897666))}.star-loadout-slot{border:1px solid var(--theme-line, #decdb8);border-radius:8px;background:var(--theme-surface, #fffcf7);cursor:pointer;transition:border-color .18s,background-color .18s,box-shadow .18s}.star-loadout-slot:hover{border-color:var(--theme-line, #caa77f);background:var(--theme-surface, #fff8ee)}.star-loadout-slot.replacement{border-color:var(--theme-line, rgba(199,138,70,.78));background:var(--theme-surface, #fff9f1);box-shadow:0 2px 8px rgba(var(--theme-shadow-rgb, 89, 61, 36), 0.1)}.star-replacement-mark{opacity:.78;border:1px solid var(--theme-line, rgba(199,138,70,.45));border-radius:7px;background:var(--theme-surface, #fff5e7);color:var(--theme-text, #7a5435)}.star-slot-label{color:var(--ink-60,#897666)}.star-slot-value{color:var(--ink,#493b2c)}.star-slot-level{color:var(--theme-muted,var(--ink-50,#897666))}.star-loadout-slot.is-unequipped{background:var(--theme-surface, #f8f3ea)}.star-slot-clear{border:0;background:transparent;color:var(--theme-muted,var(--ink-50,#897666));cursor:pointer}.star-filter-row{border-top:1.5px dashed var(--line,#decdb8);border-bottom:1.5px dashed var(--line,#decdb8);background:transparent}.star-active-slot{color:var(--ink-60,#897666)}.star-hide{color:var(--ink,#493b2c)!important}.star-query input{border:1.5px solid var(--theme-line, #decdb8);border-radius:10px;background:var(--surface,#fffdf6);color:var(--ink,#493b2c);outline:none}.star-query input:focus{border-color:var(--accent,#d78935);box-shadow:0 0 0 3px rgba(var(--theme-shadow-rgb, 199, 138, 70), 0.12)}.star-hide input{accent-color:#c78a46}.star-candidate{border:1px solid var(--theme-line, #decdb8);border-radius:7px;background:var(--theme-surface, #f4f2ee);color:var(--ink,#493b2c);cursor:pointer;transition:transform .18s,border-color .18s,box-shadow .18s}.star-candidate::before{border-radius:6px 0 0 6px;background:var(--theme-highlight, #b8b0a5);content:''}.star-candidate:hover:not(:disabled){border-color:var(--theme-line, #c78a46);box-shadow:0 3px 9px rgba(var(--theme-shadow-rgb, 89, 61, 36), 0.1)}.star-candidate small{color:var(--theme-muted,var(--ink-50,#897666))}.star-candidate.disabled{cursor:not-allowed;opacity:.5}.quality-orange{background:var(--theme-surface, #fff1e3)}.quality-orange::before{background:var(--theme-accent-bg, #d99a55)}.quality-purple{background:var(--theme-purple-bg, #f4edfa)}.quality-purple::before{background:var(--theme-purple-bg, #a98bc3)}.quality-blue{background:var(--theme-info-bg, #eef4fa)}.quality-blue::before{background:var(--theme-info-bg, #86a7be)}.quality-green{background:var(--theme-success-bg, #f0f5ec)}.quality-green::before{background:var(--theme-success-bg, #8fa57c)}.quality-white,.quality-gray,.quality-grey,.quality-neutral{background:var(--theme-surface, #f4f2ee)}.quality-white::before,.quality-gray::before,.quality-grey::before,.quality-neutral::before{background:var(--theme-highlight, #b8b0a5)}
</style>
<style scoped src="./starLoadoutEditorDesktop.css"></style>
<style scoped src="./starLoadoutEditorMobile.css"></style>
<style scoped>
.star-candidate.star-manual-add {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 3px;
  padding-inline: 4px;
  border-style: dashed;
}
.star-manual-add::before { content: none; }
.star-manual-add > svg { flex: none; }
.star-manual-add > span { white-space: normal; }
.star-manual-form {
  grid-column: 1 / -1;
  display: grid;
  gap: 10px;
  padding: 10px;
  border: 1px solid var(--theme-line);
  border-radius: 8px;
  background: var(--theme-surface);
}
.star-manual-fields {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}
.star-manual-field {
  display: grid;
  min-width: 0;
  gap: 4px;
  color: var(--ink);
  font: 700 12px var(--font-b, inherit);
}
.is-inline .star-manual-field.star-query {
  grid-template-columns: minmax(0, 1fr);
  grid-template-rows: auto auto;
}
.star-manual-field input,
.star-manual-field :deep(.planner-select-trigger) { min-height: var(--control-h); }
.star-manual-field input { height: auto; }
.star-manual-levels { display: flex; flex-wrap: wrap; gap: 8px; }
.star-manual-levels .chip { min-width: 36px; min-height: 26px; padding: 2px 7px; font-size: 12px; }
.star-manual-levels .chip:disabled { opacity: .55; cursor: not-allowed; }
@media (hover: none), (pointer: coarse) {
  .star-manual-levels .chip::after { height: calc(100% + 8px); }
}
.star-manual-hint, .star-manual-feedback, .star-manual-error { margin: 0; font-size: 12px; }
.star-manual-hint { color: var(--ink-60); }
.star-manual-error { color: var(--theme-danger-text); }
.star-manual-feedback { grid-column: 1 / -1; color: var(--theme-success-text); }
.star-manual-actions { display: flex; flex-wrap: wrap; gap: 10px; justify-content: flex-end; }
.star-manual-actions > .btn { flex: none; }
@media (max-width: 767px) {
  .star-manual-fields { grid-template-columns: minmax(0, 1.2fr) minmax(0, .8fr) minmax(0, 1fr); }
}
</style>
