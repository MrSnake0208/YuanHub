<template>
  <div ref="host" class="pf">
    <div class="pf-frame" :style="{ width: 540 * scale + 'px', height: height * scale + 'px' }">
      <button v-if="url" type="button" class="pf-preview" aria-label="放大查看分享图" aria-haspopup="dialog" @click="openZoom">
        <img :src="url" alt="年度回顾分享图" @error="$emit('failed')" />
      </button>
      <div v-else-if="error" class="pf-error">
        <p role="alert">{{ error }}</p>
        <button type="button" @click="$emit('retry')">重新生成</button>
      </div>
      <p v-else role="status">正在生成分享图…</p>
    </div>
    <Teleport to="body">
      <div v-if="zoom" ref="dialog" class="yr-zoom" role="dialog" aria-modal="true" aria-label="分享图大图"
        tabindex="-1" v-on="backdropClose">
        <img :src="url" alt="年度回顾分享图" />
        <button type="button" class="touch-target" aria-label="关闭大图" @click="closeZoom"><X :size="20" aria-hidden="true" /></button>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { X } from '@lucide/vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useModalFocus } from '@/composables/useModalFocus.js'

const props = defineProps({ url: String, height: Number, error: String })
defineEmits(['failed', 'retry'])
const host = ref(null)
const width = ref(0)
const availableHeight = ref(0)
const scale = computed(() => Math.min(.72, width.value / 540, availableHeight.value / props.height))
const zoom = ref(false)
const dialog = ref(null)
let observer

function openZoom(event) {
  event.currentTarget.focus({ preventScroll: true })
  zoom.value = true
}
const closeZoom = () => { zoom.value = false }
const backdropClose = useBackdropClose(closeZoom)
useModalFocus(zoom, dialog, {
  initialFocus: () => dialog.value,
  onEscape: closeZoom,
  preventRestoreScroll: true,
})

onMounted(() => {
  observer = new ResizeObserver(([entry]) => {
    width.value = entry.contentRect.width
    availableHeight.value = entry.contentRect.height
  })
  observer.observe(host.value)
})
onBeforeUnmount(() => observer.disconnect())
</script>

<style scoped>
.pf { display: grid; place-items: center; width: 100%; height: 100%; min-height: 0; overflow: hidden; }
.pf-frame { display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); place-items: center; overflow: hidden; border-radius: 16px; background: var(--surface); box-shadow: 0 0 0 1px var(--line), 0 16px 34px -16px rgba(var(--theme-shadow-rgb, 73, 59, 44), .4); }
.pf-preview { display: block; min-width: 0; width: 100%; height: 100%; min-height: 0; padding: 0; border: 0; background: none; cursor: zoom-in; }
.pf-preview img { display: block; width: 100%; height: 100%; object-fit: contain; }
.pf-preview:focus-visible { outline-offset: -4px; }
.pf-error { padding: 10px; text-align: center; overflow-wrap: anywhere; }
.pf-error button { margin-top: 10px; padding: 0 12px; min-height: 44px; border: 1px solid var(--line); border-radius: 99px; background: var(--cream); color: var(--ink); cursor: pointer; }
.yr-zoom { position: fixed; inset: 0; z-index: var(--z-overlay-panel); overflow: auto; overscroll-behavior: contain; padding: calc(24px + env(safe-area-inset-top)) env(safe-area-inset-right) calc(24px + env(safe-area-inset-bottom)) env(safe-area-inset-left); background: var(--theme-overlay, rgba(40, 32, 24, .72)); cursor: zoom-out; }
.yr-zoom img { display: block; width: min(540px, 100%); height: auto; margin: 0 auto; border-radius: 18px; cursor: default; }
.yr-zoom button { position: fixed; top: calc(18px + env(safe-area-inset-top)); right: calc(22px + env(safe-area-inset-right)); display: grid; place-items: center; width: 40px; height: 40px; padding: 0; border: 1px solid var(--line); border-radius: 50%; background: var(--surface); color: var(--ink); cursor: pointer; }
button:focus-visible { outline: 3px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
@media (max-width: 767px) {
  .yr-zoom { padding: calc(12px + env(safe-area-inset-top)) calc(12px + env(safe-area-inset-right)) calc(12px + env(safe-area-inset-bottom)) calc(12px + env(safe-area-inset-left)); }
}
</style>
