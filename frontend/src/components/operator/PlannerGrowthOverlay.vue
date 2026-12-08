<template>
  <Teleport to="body">
    <div class="planner-growth-overlay" :class="{ 'is-sheet': isPhone }" v-on="isPhone ? backdropClose : {}">
      <section :id="id" ref="panel" class="planner-growth-panel" role="dialog"
        :aria-modal="isPhone || undefined" :aria-label="title" tabindex="-1" @keydown.esc.stop="close">
        <header class="planner-growth-panel-head">
          <h3>{{ title }}</h3>
          <button type="button" aria-label="关闭" :disabled="busy" @click="close"><X :size="18" aria-hidden="true" /></button>
        </header>
        <slot />
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { onMounted, ref, watch } from 'vue'
import { X } from '@lucide/vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { usePlannerPopoverPosition } from './usePlannerPopoverPosition.js'

const props = defineProps({ id: String, title: String, anchor: Object, busy: Boolean })
const emit = defineEmits(['close'])
const panel = ref(null)
const { isPhone } = useViewportTier()
function close() { if (!props.busy) emit('close') }
const backdropClose = useBackdropClose(close, { busy: () => props.busy })
usePlannerPopoverPosition(() => isPhone.value ? null : props.anchor, panel)
useModalFocus(() => isPhone.value, panel, { initialFocus: () => panel.value, onEscape: close, preventScroll: true, preventRestoreScroll: true })
onMounted(() => { if (!isPhone.value) panel.value?.focus({ preventScroll: true }) })
watch(isPhone, (mobile, _, onCleanup) => {
  if (!mobile) return
  const overflow = document.body.style.overflow
  document.body.style.overflow = 'hidden'
  onCleanup(() => { document.body.style.overflow = overflow })
}, { immediate: true })
</script>

<style scoped>
.planner-growth-overlay { display: contents; }
.planner-growth-panel { position: fixed; z-index: var(--z-popover); box-sizing: border-box; width: min(380px, calc(100vw - 16px)); overflow-y: auto; overscroll-behavior: contain; padding: 12px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); color: var(--ink); box-shadow: 0 10px 25px rgba(var(--theme-shadow-rgb), .18); }
.planner-growth-panel-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 8px; }
.planner-growth-panel-head h3 { margin: 0; font: 800 17px var(--font-s); }
.planner-growth-panel-head button { display: grid; flex: none; place-items: center; min-width: var(--control-h-sm); min-height: var(--control-h-sm); border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); cursor: pointer; }
.is-sheet { position: fixed; z-index: var(--z-overlay-panel); inset: 0; display: flex; align-items: flex-end; background: var(--theme-overlay, rgba(var(--theme-shadow-rgb, 73, 59, 44), .38)); }
.is-sheet .planner-growth-panel { position: relative; width: 100%; max-height: 86dvh; padding: 12px 16px calc(16px + env(safe-area-inset-bottom)); border-radius: 18px 18px 0 0; }
</style>
