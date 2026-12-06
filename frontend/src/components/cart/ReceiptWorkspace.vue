<template>
  <Teleport to="body" :disabled="!drawer">
    <div v-show="!drawer || open" :class="drawer ? 'cart-receipt-mask' : 'cart-receipt-column'" v-on="backdropClose">
      <div ref="panel" :class="drawer ? 'cart-receipt-drawer' : 'cart-receipt-desktop'"
        :role="drawer ? 'dialog' : undefined" :aria-modal="drawer ? 'true' : undefined"
        :aria-label="drawer ? '购物清单' : undefined" tabindex="-1">
        <slot />
      </div>
    </div>
  </Teleport>
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { nextTick, ref, toRef, watch } from 'vue'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'

const props = defineProps({ open: Boolean, drawer: Boolean })
const emit = defineEmits(['close', 'focus-trigger'])
const panel = ref(null)
const modalOpen = toRef(props, 'open')
const close = () => emit('close')

useModalFocus(modalOpen, panel, { initialFocus: () => panel.value?.querySelector('[data-receipt-close]'), onEscape: close, preventRestoreScroll: true })
watch(() => props.drawer, drawer => {
  const active = document.activeElement
  const wasInside = panel.value?.contains(active)
  const wasTrigger = active?.matches('[data-receipt-trigger]')
  if (!wasInside && !wasTrigger) return
  nextTick(() => {
    if (drawer !== props.drawer) return
    const current = document.activeElement
    if (current !== active && current !== document.body && !current?.matches('main')) return
    if (drawer && !props.open && wasInside) emit('focus-trigger')
    if (!drawer) panel.value?.focus({ preventScroll: true })
  })
}, { flush: 'sync' })
useBodyScrollLock(modalOpen)
const backdropClose = useBackdropClose(close, { busy: () => !props.drawer || !props.open })
</script>

<style scoped>
.cart-receipt-mask { background: var(--theme-overlay, rgba(73, 59, 44, .5)); }
.cart-receipt-drawer { background: var(--surface); }
</style>
<style scoped src="./receiptWorkspaceDesktop.css"></style>
<style scoped src="./receiptWorkspaceMobile.css"></style>
