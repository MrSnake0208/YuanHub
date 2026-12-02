<template>
  <span class="planner-select" :class="{ compact, numeric, 'is-soft': soft, 'show-descriptions': showDescriptions }">
    <button :id="id || controlId" ref="trigger" type="button" class="planner-select-trigger" role="combobox"
      :aria-label="label" aria-haspopup="listbox" :aria-expanded="open" :aria-controls="menuId"
      :aria-describedby="describedBy || undefined" :aria-invalid="invalid || undefined"
      :aria-activedescendant="open && activeIndex >= 0 ? optionId(activeIndex) : undefined"
      :disabled="disabled || !options.length" :title="selectedLabel || placeholder"
      @click="toggle" @keydown="onKeydown">
      <span class="planner-select-value" :class="{ placeholder: !selectedLabel }">
        <span>{{ selectedLabel || placeholder }}</span>
        <small v-if="showDescriptions && selectedOption?.description" class="planner-select-description">{{ selectedOption.description }}</small>
      </span>
      <ChevronDown :size="14" aria-hidden="true" />
    </button>
    <span :id="menuId" ref="menu" popover="auto" role="listbox" class="planner-select-menu"
      :class="{ numeric, 'is-soft': soft, 'show-descriptions': showDescriptions }" :aria-label="label" :style="menuStyle"
      @beforetoggle="open = $event.newState === 'open'" @toggle="onToggle">
      <span v-for="(option, index) in options" :id="optionId(index)" :key="option.value" role="option"
        class="planner-select-option" :class="{ active: index === activeIndex }"
        :aria-selected="option.value === modelValue" :aria-disabled="option.disabled || undefined"
        @pointermove="!option.disabled && $event.pointerType === 'mouse' && (activeIndex = index)"
        @pointerdown.prevent @click.prevent.stop="choose(index)">
        <span class="planner-select-option-text">
          <span>{{ option.label }}</span>
          <small v-if="showDescriptions && option.description" class="planner-select-description">{{ option.description }}</small>
        </span>
        <Check v-if="option.value === modelValue" :size="15" aria-hidden="true" />
      </span>
    </span>
  </span>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { Check, ChevronDown } from '@lucide/vue'

const props = defineProps({
  modelValue: { type: [String, Number], default: '' },
  options: { type: Array, required: true },
  label: { type: String, required: true },
  id: { type: String, default: '' },
  describedBy: { type: String, default: '' },
  invalid: Boolean,
  placeholder: { type: String, default: '请选择' },
  disabled: Boolean,
  compact: Boolean,
  numeric: Boolean,
  soft: Boolean,
  showDescriptions: Boolean,
  manualCommit: Boolean,
  menuWidth: { type: Number, default: 144 }
})
const emit = defineEmits(['update:modelValue', 'change'])
const controlId = 'planner-select-' + useId()
const menuId = controlId + '-menu'
const optionId = index => menuId + '-' + index
const trigger = ref(null), menu = ref(null), open = ref(false), activeIndex = ref(-1)
const menuStyle = ref({})
const selectedOption = computed(() => props.options.find(option => option.value === props.modelValue))
const selectedLabel = computed(() => selectedOption.value?.label || '')
const enabledIndices = computed(() => props.options.flatMap((option, index) => option.disabled ? [] : [index]))
let resizeObserver, visibilityObserver, search = '', searchTimer

function positionMenu() {
  if (!open.value) return
  const rect = trigger.value?.getBoundingClientRect()
  if (!rect?.width || !rect.height || trigger.value.matches(':disabled')) { close(); return }
  const viewport = window.visualViewport
  const leftEdge = (viewport?.offsetLeft || 0) + 8
  const topEdge = (viewport?.offsetTop || 0) + 8
  const rightEdge = leftEdge + (viewport?.width || document.documentElement.clientWidth) - 16
  const bottomEdge = topEdge + (viewport?.height || window.innerHeight) - 16
  if (rect.bottom <= topEdge || rect.top >= bottomEdge || rect.right <= leftEdge || rect.left >= rightEdge) { close(); return }
  const width = Math.min(Math.max(rect.width, props.menuWidth), rightEdge - leftEdge)
  const below = Math.max(0, bottomEdge - rect.bottom - 5)
  const above = Math.max(0, rect.top - topEdge - 5)
  const desiredHeight = Math.min(288, menu.value.scrollHeight + 2)
  const upwards = below < desiredHeight && above > below
  const maxHeight = Math.min(288, upwards ? above : below)
  const cssWidth = width + 'px'
  const widthChanged = menuStyle.value.width !== cssWidth
  menuStyle.value = {
    width: cssWidth, maxHeight: maxHeight + 'px',
    left: Math.min(Math.max(rect.left, leftEdge), rightEdge - width) + 'px',
    top: (upwards ? rect.top - 5 - Math.min(desiredHeight, maxHeight) : rect.bottom + 5) + 'px'
  }
  if (props.showDescriptions && widthChanged) nextTick(positionMenu)
}
function revealActive() {
  const option = document.getElementById(optionId(activeIndex.value))
  if (!option || !menu.value) return
  const optionRect = option.getBoundingClientRect(), menuRect = menu.value.getBoundingClientRect()
  if (optionRect.top < menuRect.top + 5) menu.value.scrollTop -= menuRect.top + 5 - optionRect.top
  else if (optionRect.bottom > menuRect.bottom - 5) menu.value.scrollTop += optionRect.bottom - menuRect.bottom + 5
}
async function show(index) {
  if (props.disabled || trigger.value?.matches(':disabled') || !enabledIndices.value.length) return
  activeIndex.value = index ?? props.options.findIndex(option => option.value === props.modelValue && !option.disabled)
  if (activeIndex.value < 0) activeIndex.value = enabledIndices.value[0]
  open.value = true
  menu.value.showPopover()
  positionMenu()
  await nextTick()
  positionMenu()
  revealActive()
}
function close(restoreFocus = false) {
  if (menu.value?.matches(':popover-open')) menu.value.hidePopover()
  open.value = false
  clearTimeout(searchTimer); search = ''
  if (restoreFocus) trigger.value?.focus({ preventScroll: true })
}
function toggle() { if (open.value) close(); else show() }
function choose(index, restoreFocus = true) {
  const option = props.options[index]
  if (!option || option.disabled || props.disabled || trigger.value?.matches(':disabled')) return
  close(restoreFocus)
  if (option.value !== props.modelValue) emit('update:modelValue', option.value)
  emit('change', option.value)
}
function move(direction) {
  const indices = enabledIndices.value
  const current = indices.indexOf(activeIndex.value)
  activeIndex.value = indices[Math.max(0, Math.min(indices.length - 1, current + direction))] ?? -1
  nextTick(revealActive)
}
function onKeydown(event) {
  if (['ArrowDown', 'ArrowUp', 'Home', 'End', 'Enter', ' '].includes(event.key)) {
    event.preventDefault()
    if (event.key === 'Home' || event.key === 'End') {
      const index = event.key === 'Home' ? enabledIndices.value[0] : enabledIndices.value.at(-1)
      if (!open.value) show(index)
      else { activeIndex.value = index ?? -1; nextTick(revealActive) }
    } else if (!open.value) show()
    else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') move(event.key === 'ArrowDown' ? 1 : -1)
    else choose(activeIndex.value)
  } else if (event.key === 'Escape' && open.value) {
    event.preventDefault(); event.stopPropagation(); close(true)
  } else if (event.key === 'Tab' && open.value) {
    if (props.manualCommit) close()
    else choose(activeIndex.value, false)
  } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
    event.preventDefault()
    clearTimeout(searchTimer); search += event.key.toLocaleLowerCase()
    const term = [...search].every(letter => letter === search[0]) ? search[0] : search
    const indices = enabledIndices.value
    const start = term.length === 1 ? indices.indexOf(activeIndex.value) + 1 : 0
    const ordered = [...indices.slice(start), ...indices.slice(0, start)]
    const index = ordered.find(index => String(props.options[index].label).toLocaleLowerCase().startsWith(term))
    if (index != null) {
      if (!open.value) show(index)
      else { activeIndex.value = index; nextTick(revealActive) }
    }
    searchTimer = setTimeout(() => { search = '' }, 600)
  }
}
function stopPositioning() {
  resizeObserver?.disconnect()
  visibilityObserver?.disconnect()
  visibilityObserver = undefined
  window.removeEventListener('resize', positionMenu)
  window.removeEventListener('scroll', positionMenu, true)
  window.visualViewport?.removeEventListener('resize', positionMenu)
  window.visualViewport?.removeEventListener('scroll', positionMenu)
}
function onToggle(event) {
  stopPositioning()
  open.value = event.newState === 'open' && Boolean(trigger.value?.isConnected && menu.value?.isConnected)
  if (open.value) {
    resizeObserver = new ResizeObserver(positionMenu)
    resizeObserver.observe(trigger.value)
    visibilityObserver = new IntersectionObserver((entries, observer) => {
      if (observer === visibilityObserver && entries.at(-1)?.intersectionRatio === 0) close()
    })
    visibilityObserver.observe(trigger.value)
    window.addEventListener('resize', positionMenu)
    window.addEventListener('scroll', positionMenu, true)
    window.visualViewport?.addEventListener('resize', positionMenu)
    window.visualViewport?.addEventListener('scroll', positionMenu)
  } else { clearTimeout(searchTimer); search = '' }
}
watch(() => props.disabled, value => { if (value) close() })
watch(() => [props.modelValue, props.options], () => {
  if (!open.value) return
  if (!enabledIndices.value.length) { close(); return }
  activeIndex.value = props.options.findIndex(option => option.value === props.modelValue && !option.disabled)
  if (activeIndex.value < 0) activeIndex.value = enabledIndices.value[0]
  nextTick(() => { positionMenu(); revealActive() })
})
onBeforeUnmount(() => { close(); stopPositioning() })
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.planner-select-trigger { border: 1px solid var(--planner-line, var(--line)); border-radius: 7px; background: var(--surface); color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.planner-select.is-soft .planner-select-trigger { border-width: 1.5px; border-radius: 10px; }
.planner-select-menu.is-soft { border-radius: 11px; }
.planner-select-menu.is-soft .planner-select-option { border-radius: 7px; }
.planner-select-description { color: var(--ink-60); }
.planner-select-value.placeholder { color: var(--ink-60); }
.planner-select-trigger > svg { color: var(--ink-60); }
.planner-select-trigger[aria-expanded="true"] { border-color: var(--accent); background: var(--cream); }
.planner-select-trigger:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.planner-select-trigger:disabled { opacity: .5; cursor: default; }
.planner-select-menu { border: 1px solid var(--planner-line, var(--line)); border-radius: 9px; background: var(--surface); box-shadow: 0 8px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.14); color: var(--theme-strong-text, var(--tea)); scrollbar-color: var(--line) transparent; }
.planner-select-option { border-radius: 5px; cursor: pointer; }
.planner-select-option[aria-selected="true"] { color: var(--theme-accent-text, var(--accent-strong)); }
.planner-select-option.active { background: var(--cream); }
.planner-select-option[aria-disabled="true"] { opacity: .45; cursor: default; }
@media (hover: hover) { .planner-select-trigger:hover:not(:disabled) { border-color: var(--accent); } }
</style>
<style scoped src="./plannerSelectDesktop.css"></style>
<style scoped src="./plannerSelectMobile.css"></style>
