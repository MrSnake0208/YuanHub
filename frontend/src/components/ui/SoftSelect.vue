<template>
  <div ref="root" class="soft-select" :class="{ 'is-open': open, 'is-disabled': disabled, 'drop-up': dropUp, 'is-horizontal': presentation === 'horizontal' }" @keydown.esc.prevent.stop="close(true)">
    <select class="soft-select-native field-unstyled" :value="modelValue" :disabled="disabled" :aria-label="ariaLabel" tabindex="-1" aria-hidden="true" @change="choose($event.target.value)">
      <option v-if="placeholder" value="">{{ placeholder }}</option>
      <option v-for="option in normalizedOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
    </select>
    <button ref="trigger" type="button" class="soft-select-trigger field-control field-select" :disabled="disabled" aria-haspopup="listbox" :aria-label="ariaLabel" :aria-expanded="open" @click="toggle" @keydown.down.prevent="openAt(1)" @keydown.up.prevent="openAt(-1)">
      <span class="soft-select-option-label" :class="{ 'is-placeholder': !selectedOption }">{{ selectedOption?.label || placeholder || '请选择' }}</span>
      <small v-if="selectedOption?.description" class="soft-select-option-description">{{ selectedOption.description }}</small>
    </button>
    <div v-if="open" ref="listbox" class="soft-select-listbox field-options" role="listbox" :aria-label="ariaLabel" @keydown="onListKeydown">
      <button v-if="placeholder" type="button" class="soft-select-option field-option" role="option" :aria-selected="modelValue === ''" :tabindex="activeIndex === 0 ? 0 : -1" @focus="activeIndex = 0" @click="choose('')">
        <span class="soft-select-copy"><span class="soft-select-option-label">{{ placeholder }}</span></span>
        <Check v-if="modelValue === ''" :size="15" :stroke-width="2.6" aria-hidden="true" />
      </button>
      <button v-for="(option, index) in normalizedOptions" :key="option.value" type="button" class="soft-select-option field-option" role="option" :aria-selected="option.value === String(modelValue ?? '')" :tabindex="activeIndex === index + placeholderOffset ? 0 : -1" @focus="activeIndex = index + placeholderOffset" @click="choose(option.value)">
        <span class="soft-select-copy">
          <span class="soft-select-option-label">{{ option.label }}</span>
          <small v-if="option.description" class="soft-select-option-description">{{ option.description }}</small>
        </span>
        <Check v-if="option.value === String(modelValue ?? '')" :size="15" :stroke-width="2.6" aria-hidden="true" />
      </button>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { Check } from '@lucide/vue'

const props = defineProps({
  modelValue: { type: [String, Number], default: '' },
  options: { type: Array, default: function () { return [] } },
  disabled: Boolean,
  ariaLabel: { type: String, default: '选择选项' },
  placeholder: { type: String, default: '' },
  presentation: { type: String, default: 'stacked' },
})
const emit = defineEmits(['update:modelValue', 'change'])
const root = ref(null)
const trigger = ref(null)
const listbox = ref(null)
const open = ref(false)
const activeIndex = ref(0)
const dropUp = ref(false)
const normalizedOptions = computed(function () {
  return props.options.map(function (option) {
    return typeof option === 'object'
      ? { value: String(option.value ?? ''), label: String(option.label ?? option.value ?? ''), description: String(option.description ?? '') }
      : { value: String(option), label: String(option) }
  })
})
const placeholderOffset = computed(function () { return props.placeholder ? 1 : 0 })
const allValues = computed(function () {
  return (props.placeholder ? [''] : []).concat(normalizedOptions.value.map(function (option) { return option.value }))
})
const selectedOption = computed(function () { return normalizedOptions.value.find(function (option) { return option.value === String(props.modelValue ?? '') }) || null })

function selectedIndex() {
  const index = allValues.value.indexOf(String(props.modelValue ?? ''))
  return index === -1 ? 0 : index
}
function focusActive() {
  nextTick(function () { listbox.value?.querySelectorAll('.soft-select-option')?.[activeIndex.value]?.focus() })
}
function updateDropDirection() {
  nextTick(function () {
    const rect = trigger.value?.getBoundingClientRect()
    if (!rect) return
    const expectedHeight = Math.min(228, window.innerHeight * 0.4)
    dropUp.value = window.innerHeight - rect.bottom < expectedHeight && rect.top > window.innerHeight - rect.bottom
  })
}
function toggle() { if (props.disabled) return; open.value ? close() : openAt(0) }
function openAt(direction) {
  if (props.disabled) return
  open.value = true
  activeIndex.value = Math.max(0, Math.min(allValues.value.length - 1, selectedIndex() + direction))
  updateDropDirection()
  focusActive()
}
function close(restoreFocus = false) { open.value = false; dropUp.value = false; if (restoreFocus) nextTick(function () { trigger.value?.focus() }) }
function choose(value) { if (props.disabled) return; emit('update:modelValue', value); emit('change', value); close(true) }
function onListKeydown(event) {
  const max = allValues.value.length - 1
  if (event.key === 'ArrowDown') { event.preventDefault(); activeIndex.value = Math.min(max, activeIndex.value + 1); focusActive() }
  else if (event.key === 'ArrowUp') { event.preventDefault(); activeIndex.value = Math.max(0, activeIndex.value - 1); focusActive() }
  else if (event.key === 'Home') { event.preventDefault(); activeIndex.value = 0; focusActive() }
  else if (event.key === 'End') { event.preventDefault(); activeIndex.value = max; focusActive() }
  else if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); choose(allValues.value[activeIndex.value]) }
  else if (event.key === 'Tab') close()
}
function onPointerDown(event) { if (open.value && !root.value?.contains(event.target)) close() }
onMounted(function () { document.addEventListener('pointerdown', onPointerDown, true) })
onBeforeUnmount(function () { document.removeEventListener('pointerdown', onPointerDown, true) })
</script>

<style scoped>
.soft-select { position: relative; width: 100%; min-width: 0; }
.soft-select-native { position: absolute; width: 1px; height: 1px; margin: -1px; padding: 0; overflow: hidden; clip-path: inset(50%); opacity: 0; pointer-events: none; }
.soft-select-trigger {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  text-align: left;
}
.soft-select-trigger:focus-visible { outline: 0; }
.soft-select-option-label, .soft-select-option-description { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.soft-select-option-label.is-placeholder { color: var(--ink-35); }
.soft-select-option-description { color: var(--ink-60); font-size: 12px; }
.soft-select-copy { display: grid; flex: 1; min-width: 0; }
.is-horizontal .soft-select-copy { display: flex; align-items: center; gap: 8px; }
.is-horizontal .soft-select-option-description { margin-inline-start: auto; }
.soft-select-listbox { max-height: min(220px, 40vh); max-height: min(220px, 40dvh); overflow: auto; }
.drop-up .soft-select-listbox { top: auto; bottom: calc(100% + 6px); }
.soft-select-option:focus-visible { outline: 2px solid var(--field-focus); outline-offset: -2px; }

@media (forced-colors: active) {
  .soft-select-trigger:focus-visible { outline: 2px solid Highlight; }
}
</style>
