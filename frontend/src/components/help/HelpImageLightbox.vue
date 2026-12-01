<template>
  <Teleport to="body">
    <div v-if="image" class="help-lightbox-mask" v-on="backdropClose">
      <section ref="panel" class="help-lightbox" role="dialog" aria-modal="true" aria-label="查看截图大图" tabindex="-1">
        <button type="button" class="close-image touch-target" aria-label="关闭大图" @click="emit('close')"><X :size="20" /></button>
        <img :src="image.src" :alt="image.alt" referrerpolicy="no-referrer" />
        <p v-if="image.alt">{{ image.alt }}</p>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, ref } from 'vue'
import { X } from '@lucide/vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'

const props = defineProps({ image: Object })
const emit = defineEmits(['close'])
const open = computed(() => !!props.image)
const panel = ref(null)
const backdropClose = useBackdropClose(() => emit('close'))
useBodyScrollLock(open)
useModalFocus(open, panel, { initialFocus: () => panel.value?.querySelector('button'), onEscape: () => emit('close') })
</script>

<style scoped>
.help-lightbox-mask { position: fixed; z-index: var(--z-overlay-panel); inset: 0; background: var(--theme-overlay, color-mix(in srgb, var(--ink) 60%, transparent)); display: grid; place-items: center; padding: 16px; }
.help-lightbox { position: relative; max-width: 100%; padding: 12px; background: var(--surface); border: 1px solid var(--line); border-radius: 12px; text-align: center; }
.help-lightbox img { display: block; max-width: min(88vw, 1080px); max-height: 80dvh; margin-inline: auto; object-fit: contain; border-radius: 8px; }
.help-lightbox p { margin: 8px 0 0; }
.close-image { position: absolute; top: 16px; right: 16px; display: grid; place-items: center; min-width: var(--control-h); min-height: var(--control-h); border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); cursor: pointer; }
</style>
