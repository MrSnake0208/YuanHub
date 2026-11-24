<template>
  <Teleport to="body">
    <div v-if="open" class="quick-dialog-mask" :style="viewportStyle" v-on="backdropClose">
      <section ref="panel" class="quick-dialog" :class="{ 'is-short-viewport': shortViewport }" role="dialog" aria-modal="true" :aria-labelledby="titleId" :aria-busy="locked" tabindex="-1" @focusin="revealFocusedControl">
        <header><h3 :id="titleId" ref="heading" tabindex="-1">{{ title }}</h3><button type="button" :disabled="locked" :aria-label="`关闭${title}`" @click="$emit('close')"><X :size="20" aria-hidden="true" /></button></header>
        <div ref="body" class="quick-dialog-body"><slot /></div>
        <footer v-if="$slots.footer" class="quick-dialog-footer"><slot name="footer" /></footer>
      </section>
    </div>
  </Teleport>
</template>
<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { onBeforeUnmount, ref, useId, watch } from 'vue'
import { X } from '@lucide/vue'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
const props = defineProps({ open: Boolean, title: String, locked: Boolean, backdropDirty: Boolean })
const emit = defineEmits(['close'])
const panel = ref(null), body = ref(null), heading = ref(null), titleId = useId()
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(() => props.open, body, panel)
useModalFocus(() => props.open, panel, { preventScroll: true, initialFocus: () => heading.value, onEscape: () => { if (!props.locked) emit('close') } })
let previousOverflow
watch(() => props.open, value => {
  if (value) { previousOverflow = document.body.style.overflow; document.body.style.overflow = 'hidden' }
  else if (previousOverflow !== undefined) { document.body.style.overflow = previousOverflow; previousOverflow = undefined }
}, { immediate: true })
onBeforeUnmount(() => { if (previousOverflow !== undefined) document.body.style.overflow = previousOverflow })
const backdropClose = useBackdropClose(() => emit('close'), { busy: () => props.locked, dirty: () => props.backdropDirty })
</script>
<style scoped src="./inventoryQuickDialogDesktop.css"></style>
<style scoped src="./inventoryQuickDialogMobile.css"></style>
