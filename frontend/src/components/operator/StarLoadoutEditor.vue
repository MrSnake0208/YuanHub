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
      <p v-if="wearConflicts.length" class="star-loadout-notice" role="status">旧佩戴待修正：{{ wearConflicts.join('；') }}</p>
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
      <p v-if="wearConflicts.length" class="star-loadout-notice" role="status">旧佩戴待修正：{{ wearConflicts.join('；') }}</p>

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
      <div v-if="!inline || pickerOpen" :class="inline ? 'sheet-mask' : 'star-picker-flow'" :style="inline ? pickerViewportStyle : undefined" @click.self="inline && !manualAddOpen && !pickerConfirm && closePicker()">
        <div ref="pickerPanel" :class="inline ? 'sheet' : 'star-picker-flow'" :inert="manualAddOpen"
          :role="inline ? 'dialog' : undefined" :aria-modal="inline && !manualAddOpen && !pickerConfirm || undefined" :aria-labelledby="inline ? 'star-picker-title' : undefined">
          <template v-if="inline">
            <span class="sheet-grip" aria-hidden="true"></span>
            <div class="sheet-slots" role="group" aria-label="装配槽位" :inert="Boolean(pickerConfirm)">
              <button v-for="slot in allSlots" :key="slot" type="button" class="sheet-slot" :data-q="slotEntry(slot)?.quality"
                :class="{ active: targetSlot === slot }" :aria-label="slotLabel(slot) + '：' + (slotEntry(slot)?.name || '空')"
                :aria-pressed="targetSlot === slot" :disabled="manualAddSaving" @click="pickSlot(slot)">
                <small>{{ slotLabel(slot) }}</small><b>{{ slotEntry(slot)?.name || '空' }}</b>
              </button>
            </div>
          </template>
          <div ref="pickerBody" :class="inline ? 'sheet-body' : 'star-picker-flow'" :inert="Boolean(pickerConfirm)" @focusin="onPickerFocus" @scroll.self="inline && repositionPickerMenu()">
            <div v-if="inline" class="picker-head">
              <div class="picker-title">
                <strong id="star-picker-title">选择{{ targetSlot ? slotLabel(targetSlot) : '星石' }}</strong><span>{{ summaryView ? '点名称查看同名星石' : '点星石装上，再点一次卸下' }}</span>
              </div>
              <button ref="pickerDone" type="button" class="text-btn strong" :disabled="manualAddSaving" @click="closePicker">完成</button>
            </div>
            <p v-if="inline && pickedWearReason" class="star-loadout-notice" role="status">当前星石不符合佩戴规则：{{ pickedWearReason }}</p>
            <div v-if="inline" class="picker-filter" @click.capture="preparePickerMenu" @keydown.capture="preparePickerMenu">
              <div class="picker-filter-top">
                <div class="usage" role="group" aria-label="星石用途">
                  <button v-for="tag in usageSelectOptions" :key="tag.value" type="button" :class="{ on: usage === tag.value }"
                    :aria-pressed="usage === tag.value" @click="usage = tag.value">{{ tag.label }}</button>
                </div>
                <SoftSelect v-model="pickerDisplay" class="picker-display" :options="pickerDisplayOptions" aria-label="星石视图" />
              </div>
              <div class="picker-filter-fields">
                <label class="pk-search">
                  <Search :size="15" aria-hidden="true" />
                  <input v-model="query" type="search" aria-label="搜索星石名称" placeholder="搜星石名，空格或逗号分隔" @input="drillDownName = ''" />
                </label>
                <div class="picker-field picker-quality">
                  <span>品质</span>
                  <SoftSelect v-model="pickerQuality" :options="pickerQualityOptions" aria-label="品质" />
                </div>
                <div class="picker-field picker-view">
                  <span>视图</span>
                  <SoftSelect :model-value="pickerView" :options="pickerViewOptions" aria-label="视图" @update:model-value="changePickerView" />
                </div>
                <div class="picker-field picker-sort">
                  <span>排序</span>
                  <SoftSelect :model-value="summaryView ? 'name' : pickerSort" :options="STAR_SHARE_SORTS" aria-label="排序"
                    :disabled="summaryView" :title="summaryView ? '名称汇总固定使用名称排序' : undefined" @update:model-value="pickerSort = $event" />
                </div>
                <label class="picker-check"><input v-model="hideEquipped" type="checkbox" />隐藏其他密探佩戴的</label>
              </div>
            </div>
            <p v-if="inline && notice || pickerRestrictionNotice" class="star-loadout-notice" role="status">{{ (inline && notice) || pickerRestrictionNotice }}</p>
            <div :class="inline ? 'star-picker-flow' : 'star-candidate-scroll'">
              <p v-if="inline && !filteredCandidates.length" class="picker-empty" role="status">{{ inventoryEntries.length ? '没有符合条件的星石' : '暂无星石库存' }}</p>
              <div v-else-if="!inline && !filteredCandidates.length" class="star-empty-state" role="status">
                <component :is="inventoryEntries.length ? SearchX : PackageOpen" :size="40" aria-hidden="true" />
                <strong>{{ inventoryEntries.length ? '没有符合条件的星石。' : '暂无星石库存' }}</strong>
                <p v-if="!inventoryEntries.length && !manualAddEnabled">先到星石背包添加星石，再回来装配。</p>
              </div>
              <template v-if="inline && filteredCandidates.length">
                <div v-if="pickerDisplay === 'images'" class="cand-grid">
                  <button v-for="row in pickerRows" :key="summaryView ? row.name : row.instanceId" type="button" class="cand"
                    :data-state="row.state?.kind" :aria-pressed="summaryView ? undefined : row.state.kind === 'here'"
                    @click="activatePickerRow(row, $event.currentTarget)">
                    <span class="cand-disc" :style="{ '--disc-bottom-inset': starDiscBottomInset(row) }">
                      <img v-if="starDiscPath(row.kind, row.quality)" :src="starDiscPath(row.kind, row.quality)"
                        :alt="STAR_QUALITY_LABELS[row.quality] + '色'" width="80" height="80" loading="lazy" decoding="async" />
                      <span v-else class="cand-disc-fallback">未知品质</span>
                      <span v-if="row.level != null" class="cand-level">Lv.{{ row.level }}</span>
                    </span>
                    <b>{{ row.name }}</b>
                    <span v-if="summaryView" class="cand-meta"><small>×{{ row.count }}</small></span>
                    <span v-else class="cand-meta"><small>{{ row.state.text }}</small><em v-if="isBrokenAtCurrentLevel(row)">已突破</em></span>
                  </button>
                </div>
                <table v-else class="cand-table" :class="{ 'is-summary': summaryView }" :aria-label="summaryView ? '星石名称汇总' : '星石明细'">
                  <colgroup><col /><col /><col /><col /></colgroup>
                  <thead>
                    <tr><th scope="col">名称</th><th scope="col">{{ summaryView ? '数量' : '等级' }}</th>
                      <th scope="col">{{ summaryView ? '最高等级' : '品质' }}</th><th scope="col">{{ summaryView ? '未佩戴数' : '状态' }}</th></tr>
                  </thead>
                  <tbody>
                    <tr v-for="row in pickerRows" :key="summaryView ? row.name : row.instanceId" :data-state="row.state?.kind"
                      @click="activatePickerRow(row, $event.currentTarget.querySelector('button'))">
                      <th scope="row">
                        <button type="button" :aria-pressed="summaryView ? undefined : row.state.kind === 'here'"
                          :aria-label="summaryView ? '查看同名星石：' + row.name : row.name + '，' + row.state.text">{{ row.name }}</button>
                      </th>
                      <td>{{ summaryView ? '×' + row.count : row.level ?? '—' }}</td>
                      <td>{{ summaryView ? row.level ?? '—' : STAR_QUALITY_LABELS[row.quality] || '未知' }}</td>
                      <td v-if="summaryView">{{ row.unworn }}</td>
                      <td v-else class="cand-meta"><small>{{ row.state.text }}</small><em v-if="isBrokenAtCurrentLevel(row)">已突破</em></td>
                    </tr>
                  </tbody>
                </table>
              </template>
              <div v-else-if="!inline && filteredCandidates.length" class="star-candidate-grid">
                <button v-for="candidate in decoratedCandidates" :key="candidate.instanceId" type="button" class="star-candidate" :class="['quality-' + (candidate.quality || 'neutral'), { disabled: candidate.disabled }]" :disabled="candidate.disabled" :title="candidate.disabledReason" @click="select(candidate)">
                  <span>{{ candidate.name }}</span><strong>Lv{{ candidate.level || 0 }}</strong>
                  <small class="star-candidate-meta">
                    <span class="star-candidate-owner">{{ ownerLabel(candidate) }}</span>
                    <span v-if="isBrokenAtCurrentLevel(candidate)" class="star-candidate-breakthrough">
                      <span class="star-breakthrough-text">已突破</span><span class="star-breakthrough-tick" aria-hidden="true">√</span>
                    </span>
                  </small>
                </button>
              </div>
                <template v-if="manualAddEnabled">
                  <button ref="manualAddButton" type="button" class="manual-open" aria-haspopup="dialog" @click="openManualAdd">
                    <Plus :size="15" aria-hidden="true" />库存里没有？手动添加一颗{{ activeKind === 'main' ? '主星' : '辅星' }}
                  </button>
                  <p v-if="manualAddNotice" class="star-manual-feedback" role="status">{{ manualAddNotice }}</p>
                </template>

            </div>

          </div>
          <div v-if="pickerConfirm" class="picker-confirm-scrim">
            <div ref="pickerConfirmPanel" class="picker-confirm" role="alertdialog" aria-modal="true"
              aria-labelledby="star-picker-confirm-title" aria-describedby="star-picker-confirm-desc">
              <strong id="star-picker-confirm-title">{{ pickerConfirm.title }}</strong>
              <p id="star-picker-confirm-desc">{{ pickerConfirm.desc }}</p>
              <div class="picker-confirm-actions">
                <button type="button" class="picker-confirm-cancel" @click="dismissPickerConfirm">取消</button>
                <button type="button" class="picker-confirm-submit" @click="confirmCandidate">{{ pickerConfirm.ok }}</button>
              </div>
            </div>
          </div>
        </div>
        <p v-if="inline && pickerToast" class="picker-toast" role="status">{{ pickerToast }}</p>
      </div>
      <div v-if="manualAddOpen" class="star-manual-mask" :style="manualViewportStyle"
        @pointerdown.capture="manualBackdrop.pointerdownCapture" @pointermove.capture="manualBackdrop.pointermoveCapture"
        @pointerup.capture="manualBackdrop.pointerupCapture" @pointercancel.capture="manualBackdrop.pointercancelCapture"
        @click.self="manualBackdrop.click">
        <form ref="manualAddForm" class="star-manual-form" :class="{ 'is-short': manualShortViewport }" role="dialog"
          aria-modal="true" aria-labelledby="star-manual-title" aria-describedby="star-manual-hint" tabindex="-1"
          :aria-busy="manualAddSaving || undefined" @focusin="revealManualControl" @submit.prevent="submitManualAdd">
          <header class="star-manual-head">
            <h2 id="star-manual-title">手动添加 · {{ manualKindLabel }} {{ targetSlot?.slice(-1) }}</h2>
            <p id="star-manual-hint">添加后立即存入星石背包</p>
          </header>
          <fieldset ref="manualAddBody" class="star-manual-body" :disabled="manualAddSaving">
            <section class="star-manual-section">
              <h3 id="star-manual-name">名称</h3>
              <p v-if="manualMissingReason" class="star-manual-error" role="status">{{ manualMissingReason }}</p>
              <div class="star-manual-names" role="group" aria-labelledby="star-manual-name">
                <button v-for="option in manualNameOptions" :key="option.value" type="button" class="star-manual-name"
                  :class="{ 'is-unavailable': option.status }" :aria-pressed="manualName === option.value"
                  :disabled="Boolean(option.status)" :title="option.reason" @click="manualName = option.value">
                  <span>{{ option.label }}</span><small v-if="option.status">{{ option.status }}</small>
                </button>
              </div>
            </section>
            <section class="star-manual-section">
              <h3 id="star-manual-quality">品质</h3>
              <div class="star-manual-qualities" role="group" aria-labelledby="star-manual-quality">
                <button v-for="quality in manualQualityOptions" :key="quality.value" type="button" :data-quality="quality.value"
                  :aria-pressed="manualQuality === quality.value" @click="setManualQuality(quality.value)">
                  <i aria-hidden="true"></i>{{ quality.label }}
                </button>
              </div>
            </section>
            <section class="star-manual-section">
              <div class="star-manual-level-head">
                <h3>等级</h3>
                <OperatorStepper :model-value="manualLevel" class="star-manual-stepper" :min="1" :max="manualLevelMax"
                  label="等级" @update:model-value="setManualLevel" />
              </div>
              <div class="star-manual-levels" role="group" aria-label="快捷等级">
                <button v-for="level in manualLevelChoices" :key="level" type="button" :class="{ 'is-max': level === manualLevelMax }"
                  :aria-pressed="manualLevel === level" @click="setManualLevel(level)">
                  {{ level === manualLevelMax ? '满级 ' + level : level }}
                </button>
              </div>
            </section>
          </fieldset>
          <p v-if="manualAddError" class="star-manual-error" role="alert">{{ manualAddError }}</p>
          <footer class="star-manual-actions">
            <button type="button" class="star-manual-cancel" :disabled="manualAddSaving" @click="closeManualAdd">取消</button>
            <button type="submit" class="star-manual-submit" :disabled="!manualName || manualAddSaving">
              {{ manualAddSaving ? '正在添加…' : manualName ? `添加 ${manualName} Lv${manualLevel} 并装上` : '先选一颗' + manualKindLabel }}
            </button>
          </footer>
        </form>
      </div>
    </Teleport>

    <StarPresetManager ref="presetManager" :open="presetManaging" :presets="presetSnapshot" :saving="presetState.saving" :cloud-error="presetState.error" :save-handler="savePresets" @close="presetManaging = false" />
  </section>
</template>

<script setup>
import { ChevronDown, X, Plus, PackageOpen, Search, SearchX, Settings2 } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
import { MAIN_STAR_OPTIONS, ASSIST_STAR_OPTIONS, starWearRestrictionReason } from '../../data/starStones.js'
import { STAR_QUALITIES, STAR_QUALITY_LABELS, starDiscBottomInset, starDiscPath } from '../../data/starDiscs.js'
import { assignInstanceToDraft, buildStarLoadoutCandidates, canAssignStarInstance, clearDraftSlot, emptyLoadout, groupContainsStarName, groupSlots, nextGroupSlot, slotKind } from '../../domain/starLoadout.js'
import { starBreakthroughOptions, starMaximumLevel } from '../../domain/starBreakthrough.js'
import { applySessionPreset, filterStarCandidates, splitStarTokens } from '../../domain/starLoadoutUi.js'
import { starLoadoutPresetStore } from '../../domain/starLoadoutPresets.js'
import { compareSharedStars, STAR_SHARE_SORTS } from '../../domain/starShare.js'
import { usePersistedTab } from '../../utils/persistedTab.js'
import SoftSelect from '../ui/SoftSelect.vue'
import PlannerSelect from './PlannerSelect.vue'
import StarPresetManager from './StarPresetManager.vue'
import OperatorStepper from './editor/OperatorStepper.vue'

const props = defineProps({ targetOperator: Object, inventoryEntries: { type: Array, default: function () { return [] } }, draftLoadouts: { type: Object, default: function () { return {} } }, initialSlot: String, initialReplacement: Boolean, inline: Boolean, allowManualAdd: Boolean, breakthroughDraft: { type: Object, default: () => ({}) }, operatorDisplayNameMap: { type: Object, default: function () { return {} } } })
const emit = defineEmits(['update:draftLoadouts', 'add-star', 'change-breakthrough'])
const kinds = [{ id: 'main', label: '主星', slots: groupSlots('main') }, { id: 'support', label: '辅星', slots: groupSlots('support') }]
const allSlots = kinds.flatMap(kind => kind.slots)
const pickerOpen = ref(false)
const pickerPanel = ref(null)
const pickerBody = ref(null)
const pickerDone = ref(null)
const pickerConfirm = shallowRef(null)
const pickerConfirmPanel = ref(null)
const pickerToast = ref('')
const pinnedId = ref(null)
let pickerToastTimer
const presetMenu = ref(null)
const { viewportStyle: pickerViewportStyle, revealFocusedControl: revealPickerControl } = useModalViewport(pickerOpen, pickerBody, pickerBody)
useModalFocus(pickerOpen, pickerPanel, {
  initialFocus: () => pickerDone.value,
  onEscape: () => {
    if (manualAddOpen.value) return
    const selectTrigger = pickerPanel.value?.querySelector('.soft-select.is-open .soft-select-trigger')
    if (selectTrigger) {
      selectTrigger.click()
      selectTrigger.focus({ preventScroll: true })
      return
    }
    const menu = pickerPanel.value?.querySelector(':popover-open')
    if (menu) menu.hidePopover()
    else closePicker()
  },
  afterFocus: revealPickerControl,
  preventRestoreScroll: true,
})
useModalFocus(() => Boolean(pickerConfirm.value), pickerConfirmPanel, {
  initialFocus: () => pickerConfirmPanel.value?.querySelector('.picker-confirm-cancel'),
  onEscape: dismissPickerConfirm,
  blocking: true,
  preventRestoreScroll: true,
})
watch(pickerViewportStyle, repositionPickerMenu, { flush: 'post' })

function onPickerFocus(event) {
  if (props.inline && !event.target.closest('.soft-select-listbox')) revealPickerControl()
}

function preparePickerMenu(event) {
  const trigger = event.target.closest('.soft-select-trigger')
  if (trigger && (event.type === 'click' || ['ArrowDown', 'ArrowUp'].includes(event.key))) positionPickerMenu(trigger)
}

function repositionPickerMenu() {
  const trigger = pickerPanel.value?.querySelector('.soft-select.is-open .soft-select-trigger')
  if (!trigger) return
  const rect = trigger.getBoundingClientRect(), body = pickerBody.value.getBoundingClientRect()
  if (rect.bottom <= body.top || rect.top >= body.bottom) {
    trigger.click()
    pickerPanel.value.querySelector('.sheet-slot.active')?.focus({ preventScroll: true })
  } else positionPickerMenu(trigger, rect)
}

function positionPickerMenu(trigger, rect = trigger.getBoundingClientRect()) {
  const viewport = window.visualViewport
  const top = (viewport?.offsetTop || 0) + 8
  const left = (viewport?.offsetLeft || 0) + 8
  const height = viewport?.height || window.innerHeight
  const availableWidth = (viewport?.width || document.documentElement.clientWidth) - 16
  const width = Math.min(Math.max(rect.width, 132), availableWidth)
  const above = rect.top - top - 5
  const below = top + height - 16 - rect.bottom - 5
  const preferredHeight = Math.min(220, height * 0.4)
  const upwards = below < preferredHeight && above > below
  const style = trigger.parentElement.style
  style.setProperty('--picker-menu-left', `${Math.min(Math.max(rect.left, left), left + availableWidth - width)}px`)
  style.setProperty('--picker-menu-width', `${width}px`)
  style.setProperty('--picker-menu-y', `${upwards ? rect.top - 5 : rect.bottom + 5}px`)
  style.setProperty('--picker-menu-shift', upwards ? '-100%' : '0')
  style.setProperty('--picker-menu-height', `${Math.max(0, Math.min(preferredHeight, upwards ? above : below))}px`)
}

const activeKind = ref('main')
const replacementSlot = ref(null)
const usage = ref('')
const query = ref('')
const hideEquipped = ref(false)
const pickerQuality = ref('')
const pickerQualityOptions = [{ value: '', label: '全部' }, ...STAR_QUALITIES.map(value => ({ value, label: STAR_QUALITY_LABELS[value] }))]
const pickerDisplayOptions = [{ value: 'images', label: '图片视图' }, { value: 'table', label: '表格视图' }]
const pickerDisplay = props.inline ? usePersistedTab('star-picker-display', 'images', ['images', 'table']) : ref('images')
const pickerView = props.inline ? usePersistedTab('star-picker-view', 'detail', ['detail', 'summary']) : ref('detail')
const pickerSort = props.inline ? usePersistedTab('star-picker-sort', 'catalog', STAR_SHARE_SORTS.map(option => option.value)) : ref('catalog')
const summaryView = computed(() => pickerView.value === 'summary')
const drillDownOrigin = ref(null)
const drillDownName = ref('')
const pickerViewOptions = computed(() => [
  { value: 'detail', label: '星石明细' },
  { value: 'summary', label: drillDownOrigin.value === null ? '名称汇总' : '返回名称汇总' },
])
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
const filteredCandidates = computed(() => {
  if (!props.inline) return filterStarCandidates(candidates.value, { usage: usage.value, query: query.value })
  const exactName = drillDownName.value
  const shown = new Set(filterStarCandidates(candidates.value, {
    usage: usage.value, query: query.value, tokenLimit: Infinity, quality: pickerQuality.value, exactName,
  }))
  // A drill-down must still reach the equipped stone if its group appeared through this exception.
  const protectCurrent = exactName ? pickedEntry.value?.name?.trim() === exactName : !splitStarTokens(query.value, Infinity).length
  const keep = protectCurrent ? loadout.value[targetSlot.value] : null
  return candidates.value.filter(candidate => candidate.instanceId === keep || shown.has(candidate))
    .sort((a, b) => Number(b.instanceId === pinnedId.value) - Number(a.instanceId === pinnedId.value) || compareSharedStars(a, b, pickerSort.value))
})
const usageOptions = computed(function () { return activeKind.value === 'main' ? ['攻击', '生命', '其它'] : ['增伤', '抗性', '治疗', '免伤'] })
const usageSelectOptions = computed(() => [{ value: '', label: '全部' }, ...usageOptions.value.map(tag => ({ value: tag, label: tag }))])
const targetSlot = computed(function () { return props.inline ? replacementSlot.value : nextGroupSlot({ loadout: loadout.value, kind: activeKind.value, replacementSlot: replacementSlot.value }) })
const decoratedCandidates = computed(function () {
  return filteredCandidates.value.map(function (candidate) {
    if (props.inline) return { ...candidate, state: candidateState(candidate) }
    if (!targetSlot.value) {
      const duplicateSlot = groupSlots(activeKind.value).find(function (slot) { return slotEntry(slot)?.name === candidate.name })
      const duplicateReason = (activeKind.value === 'main' ? '当前主星' : '当前辅星') + '已选择「' + candidate.name + '」'
      return Object.assign({}, candidate, { disabled: Boolean(duplicateSlot), disabledReason: duplicateSlot ? duplicateReason : '' })
    }
    const result = canAssignStarInstance({ loadouts: props.draftLoadouts, targetOperator: props.targetOperator, targetOperatorId: props.targetOperator?.id, targetSlot: targetSlot.value, instanceId: candidate.instanceId, inventoryEntries: props.inventoryEntries })
    return Object.assign({}, candidate, { disabled: !result.allowed, disabledReason: result.reason })
  })
})
const pickerRows = computed(() => {
  if (!summaryView.value) return decoratedCandidates.value
  const groups = new Map()
  for (const { name, kind, quality, level, occupiedBy } of filteredCandidates.value) {
    if (!groups.has(name)) groups.set(name, { name, kind, quality, level, count: 0, unworn: 0 })
    const group = groups.get(name)
    group.count++
    if (!occupiedBy) group.unworn++
    if (level != null && (group.level == null || level > group.level)) group.level = level
    const rank = STAR_QUALITIES.indexOf(quality)
    if (rank !== -1 && (!STAR_QUALITIES.includes(group.quality) || rank < STAR_QUALITIES.indexOf(group.quality))) group.quality = quality
  }
  return [...groups.values()].sort((a, b) => compareSharedStars(a, b, 'name'))
})
const pickedEntry = computed(() => targetSlot.value ? slotEntry(targetSlot.value) : null)
const wearReason = name => starWearRestrictionReason(name, props.targetOperator)
const pickedWearReason = computed(() => pickedEntry.value ? wearReason(pickedEntry.value.name) : '')
const wearConflicts = computed(() => allSlots.flatMap(slot => {
  const name = slotEntry(slot)?.name
  const reason = wearReason(name)
  return reason ? [`${slotLabel(slot)}「${name}」：${reason}`] : []
}))
const pickerRestrictionNotice = computed(() => {
  const names = splitStarTokens(query.value, props.inline ? Infinity : 3)
  const found = props.inventoryEntries.find(star => names.includes(star.name) && manualNameCatalog.value.includes(star.name) && wearReason(star.name))
  return found ? `「${found.name}」：${wearReason(found.name)}` : manualMissingReason.value
})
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
  if (!pickerOpen.value || slot !== targetSlot.value) pinnedId.value = loadout.value[slot]
  activeKind.value = slotKind(slot)
  replacementSlot.value = slot
  notice.value = ''
  manualAddOpen.value = false
}
function closePicker() {
  if (manualAddSaving.value) return
  clearTimeout(pickerToastTimer)
  pickerToast.value = ''
  pickerOpen.value = false
  replacementSlot.value = null
}
function changePickerView(view) {
  if (view === 'summary' && drillDownOrigin.value !== null) {
    query.value = drillDownOrigin.value
    drillDownOrigin.value = null
    drillDownName.value = ''
  }
  pickerView.value = view
}
function activatePickerRow(row, trigger) {
  if (!summaryView.value) {
    pickCandidate(row, trigger)
    return
  }
  drillDownOrigin.value = query.value
  drillDownName.value = row.name
  query.value = row.name
  pickerView.value = 'detail'
  nextTick(() => pickerPanel.value?.querySelector('.picker-view .soft-select-trigger')?.focus({ preventScroll: true }))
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
const manualAddBody = ref(null)
const manualAddOpen = ref(false)
const manualAddSaving = ref(false)
const manualAddError = ref('')
const manualAddNotice = ref('')
const manualName = ref('')
const manualQuality = ref('orange')
const manualLevel = ref(1)
const manualKindLabel = computed(() => activeKind.value === 'main' ? '主星' : '辅星')
const manualNameCatalog = computed(() => activeKind.value === 'main' ? MAIN_STAR_OPTIONS : ASSIST_STAR_OPTIONS)
const manualMissingReason = computed(() => {
  const missing = manualNameCatalog.value.map(wearReason).find(reason => reason.startsWith('缺少'))
  return missing ? missing.split('，')[0] + '，暂不能选择有限制的星石。' : ''
})
const manualNameOptions = computed(() => manualNameCatalog.value.filter(name => !wearReason(name)).map(name =>
  hasManualStarName(name, targetSlot.value)
    ? { value: name, label: name, status: '已装', reason: '当前密探的其他槽位已装备同名星石' }
    : { value: name, label: name }
))
const manualQualityOptions = Object.entries(STAR_QUALITY_LABELS).map(([value, label]) => ({ value, label }))
const manualLevelMax = computed(() => starMaximumLevel(manualQuality.value))
const manualLevelChoices = computed(() => [1, ...Array.from({ length: manualLevelMax.value / 10 }, (_, index) => (index + 1) * 10)])
const { viewportStyle: manualViewportStyle, shortViewport: manualShortViewport, revealFocusedControl: revealManualControl } =
  useModalViewport(manualAddOpen, manualAddBody, manualAddForm)
const manualBackdrop = useBackdropClose(closeManualAdd, { busy: manualAddSaving })
useModalFocus(manualAddOpen, manualAddForm, {
  initialFocus: () => manualAddForm.value?.querySelector('.star-manual-name:not(:disabled)'),
  onEscape: closeManualAdd,
  blocking: true,
  preventRestoreScroll: true,
})
let manualLevelTouched = false
let manualAddNoticeTimer
let manualAddDisposed = false

watch(activeKind, () => { manualName.value = ''; manualAddError.value = '' })
onBeforeUnmount(() => {
  manualAddDisposed = true
  clearTimeout(manualAddNoticeTimer)
  clearTimeout(pickerToastTimer)
})

function openManualAdd() {
  manualName.value = ''
  manualQuality.value = 'orange'
  manualLevel.value = manualLevelMax.value
  manualLevelTouched = false
  manualAddError.value = ''
  manualAddNotice.value = ''
  manualAddButton.value?.focus({ preventScroll: true })
  manualAddOpen.value = true
}

function closeManualAdd() {
  if (!manualAddSaving.value) manualAddOpen.value = false
}

function setManualLevel(level) {
  manualLevel.value = level
  manualLevelTouched = true
}

function setManualQuality(quality) {
  manualQuality.value = quality
  if (manualLevelTouched) clampManualLevel()
  else manualLevel.value = manualLevelMax.value
}

function clampManualLevel() {
  const level = Math.min(manualLevelMax.value, Math.max(1, Number(manualLevel.value)))
  manualLevel.value = level
  return level
}

function hasManualStarName(name, slot) {
  return groupContainsStarName({ loadouts: props.draftLoadouts, targetOperatorId: props.targetOperator?.id, targetSlot: slot, name, inventoryEntries: props.inventoryEntries })
}

function submitManualAdd() {
  if (manualAddSaving.value) return
  const level = clampManualLevel()
  const slot = targetSlot.value
  const kind = slotKind(slot)
  const name = manualName.value
  if (!kind) { manualAddError.value = '请先选择要装上的槽位'; return }
  if (!manualNameCatalog.value.includes(name)) { manualAddError.value = '请选择星石名称'; return }
  const reason = wearReason(name)
  if (reason) { manualAddError.value = `「${name}」：${reason}`; return }
  if (hasManualStarName(name, slot)) {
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
    closeManualAdd()
    if (equipped) flashPicker(`已装到${slotLabel(slot)}`)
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
  pickerQuality.value = ''
  drillDownOrigin.value = null
  drillDownName.value = ''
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
function assignmentFor(candidate) {
  return {
    loadouts: props.draftLoadouts, targetOperator: props.targetOperator, targetOperatorId: props.targetOperator.id,
    targetSlot: targetSlot.value, instanceId: candidate.instanceId, inventoryEntries: props.inventoryEntries,
  }
}
function select(candidate) {
  if (!props.targetOperator?.id) return
  if (!targetSlot.value) { notice.value = (activeKind.value === 'main' ? '主星' : '辅星') + '已选满，请先点上方星石选择要替换的位置'; return }
  const assignment = assignmentFor(candidate)
  const result = canAssignStarInstance(assignment)
  if (!result.allowed) { notice.value = result.reason; return }
  publish(assignInstanceToDraft(assignment))
  replacementSlot.value = null
  selectedPreset.value[activeKind.value] = ''
  notice.value = ''
}

function sameNameSlots(candidate) {
  return groupSlots(candidate.kind).filter(slot => slot !== targetSlot.value &&
    loadout.value[slot] !== candidate.instanceId && slotEntry(slot)?.name?.trim() === candidate.name)
}

function candidateState(candidate) {
  if (loadout.value[targetSlot.value] === candidate.instanceId) return { kind: 'here', text: '已装 · 再点卸下' }
  const owner = candidate.occupiedBy
  if (owner && owner.operatorId === props.targetOperator?.id) return { kind: 'mine', text: '装在' + slotLabel(owner.slot) }
  if (owner) return { kind: 'other', text: ownerLabel(candidate) }
  const [dup] = sameNameSlots(candidate)
  if (dup) return { kind: 'dup', text: slotLabel(dup).replace('星', '') + '有同名' }
  return { kind: 'free', text: '未佩戴' }
}

function pickCandidate(candidate, trigger) {
  const slot = targetSlot.value
  if (!props.targetOperator?.id || !slot || manualAddSaving.value || pickerConfirm.value) return
  const here = slotLabel(slot)
  const { kind } = candidate.state
  notice.value = ''
  if (kind === 'here') {
    clear(slot)
    flashPicker(`已卸下${here}`)
    nextTick(() => { if (!trigger.isConnected) pickerDone.value?.focus({ preventScroll: true }) })
    return
  }
  if (kind === 'free') {
    equipCandidate(candidate, [], null)
    return
  }

  const from = kind === 'mine' ? candidate.occupiedBy.slot : null
  const duplicates = sameNameSlots(candidate)
  const prev = slotEntry(slot)
  const moving = `${candidate.name} Lv${candidate.level}`
  const duplicateNames = duplicates.map(item => {
    const old = slotEntry(item)
    return `${slotLabel(item)}的${old.name} Lv${old.level}`
  }).join('、')
  let copy
  if (from) {
    const source = slotLabel(from)
    copy = prev
      ? { title: `${source}和${here}互换？`, desc: `${moving} 换到${here}，${prev.name} Lv${prev.level} 换到${source}。`, ok: '互换' }
      : { title: `把${candidate.name}从${source}换到${here}？`, desc: `${source}会空出来。`, ok: '换过来' }
    if (duplicateNames) copy.desc += `${duplicateNames}也会卸下。`
  } else if (kind === 'other') {
    const owner = candidate.occupiedBy.operatorName || '其他密探'
    const operator = props.targetOperator.name || '当前密探'
    const extra = (duplicateNames ? `${duplicateNames}会卸下。` : '') + (prev ? `${here}原来的${prev.name}会卸下。` : '')
    copy = { title: `${moving} 正被${owner}佩戴`, desc: `换到${operator}的${here}后，${owner}那边会空出来。${extra}`, ok: '拿过来' }
  } else {
    const also = prev ? `，${here}原来的${prev.name}也会卸下` : ''
    copy = { title: '同名星石只能装一颗', desc: `${moving} 装到${here}，${duplicateNames} 会卸下${also}。`, ok: '换上这颗' }
  }
  trigger.focus({ preventScroll: true })
  pickerConfirm.value = { ...copy, candidate, duplicates, from, slot, loadouts: props.draftLoadouts }
}

function dismissPickerConfirm() { pickerConfirm.value = null }

function confirmCandidate() {
  const { candidate, duplicates, from, slot, loadouts } = pickerConfirm.value
  dismissPickerConfirm()
  if (loadouts !== props.draftLoadouts || slot !== targetSlot.value) {
    notice.value = '星石装配已变化，请重新选择。'
    return
  }
  equipCandidate(candidate, duplicates, from)
}

function equipCandidate(candidate, duplicates, from) {
  const assignment = assignmentFor(candidate)
  const previousId = loadout.value[assignment.targetSlot]
  for (const slot of duplicates) {
    assignment.loadouts = clearDraftSlot({ ...assignment, targetSlot: slot })
  }
  const result = canAssignStarInstance(assignment)
  if (!result.allowed) { notice.value = result.reason; return }
  let next = assignInstanceToDraft(assignment)
  if (from && previousId) {
    const swap = { ...assignment, loadouts: next, targetSlot: from, instanceId: previousId }
    const allowed = canAssignStarInstance(swap)
    if (!allowed.allowed) { notice.value = allowed.reason; return }
    next = assignInstanceToDraft(swap)
  }
  publish(next)
  selectedPreset.value[activeKind.value] = ''
  flashPicker(`已装到${slotLabel(assignment.targetSlot)}`)
}

function flashPicker(message) {
  pickerToast.value = message
  clearTimeout(pickerToastTimer)
  pickerToastTimer = setTimeout(() => { pickerToast.value = '' }, 1800)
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
