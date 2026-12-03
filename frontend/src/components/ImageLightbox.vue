<template>
  <Teleport to="body">
    <section v-if="activeImage" ref="panel" class="fw-lightbox-mask" :class="{ 'has-group': hasGroup }"
      role="dialog" aria-modal="true" aria-label="图片预览" tabindex="-1"
      v-on="backdropClose" @keydown.left.prevent="stepImage(-1)" @keydown.right.prevent="stepImage(1)">
      <button ref="closeButton" class="fw-lightbox-close touch-target" type="button" aria-label="关闭预览" @click="close">
        <X :size="22" aria-hidden="true" />
      </button>
      <button v-if="hasGroup" class="fw-image-prev touch-target" type="button" aria-label="上一张" @click="stepImage(-1)">
        <ChevronLeft :size="24" aria-hidden="true" />
      </button>
      <figure>
        <img :src="activeImage.src" :alt="activeImage.alt || ''" referrerpolicy="no-referrer"
          @touchstart.passive="startSwipe" @touchend.passive="endSwipe" @touchcancel.passive="cancelSwipe" />
        <figcaption v-if="activeImage.caption || hasGroup || originalLink">
          <span v-if="activeImage.caption">{{ activeImage.caption }}</span>
          <span v-if="hasGroup" aria-live="polite">{{ index + 1 }} / {{ images.length }}</span>
          <a v-if="originalLink" :href="activeImage.src" target="_blank" rel="noopener noreferrer">原图</a>
        </figcaption>
      </figure>
      <button v-if="hasGroup" class="fw-image-next touch-target" type="button" aria-label="下一张" @click="stepImage(1)">
        <ChevronRight :size="24" aria-hidden="true" />
      </button>
    </section>
  </Teleport>
</template>

<script setup>
import { computed, ref } from 'vue'
import { ChevronLeft, ChevronRight, X } from '@lucide/vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'

const props = defineProps({
  images: { type: Array, required: true },
  originalLink: Boolean,
  lockScroll: { type: Boolean, default: true }
})
const index = defineModel('index', { type: Number, required: true })
const activeImage = computed(() => props.images[index.value])
const hasGroup = computed(() => props.images.length > 1)
const open = computed(() => index.value >= 0)
const panel = ref(null)
const closeButton = ref(null)
const backdropClose = useBackdropClose(close)
useBodyScrollLock(() => open.value && props.lockScroll)
useModalFocus(open, panel, {
  initialFocus: () => closeButton.value,
  onEscape: close,
  preventRestoreScroll: true
})

function close() {
  cancelSwipe()
  index.value = -1
}

function stepImage(offset) {
  const count = props.images.length
  if (hasGroup.value) index.value = (index.value + offset + count) % count
}

let swipeStart = null
function startSwipe(event) {
  swipeStart = hasGroup.value && event.touches.length === 1 ? event.touches[0] : null
}

function cancelSwipe() {
  swipeStart = null
}

function endSwipe(event) {
  const start = swipeStart
  cancelSwipe()
  if (!start || event.touches.length) return
  const end = Array.from(event.changedTouches).find(touch => touch.identifier === start.identifier)
  if (!end) return
  const dx = end.clientX - start.clientX
  const dy = end.clientY - start.clientY
  if (Math.abs(dx) > 48 && Math.abs(dx) > Math.abs(dy)) stepImage(dx < 0 ? 1 : -1)
}
</script>

<style scoped>
.fw-lightbox-mask {
  --lightbox-close-space: calc(24px + var(--control-h-lg));
  position: fixed;
  inset: 0;
  z-index: var(--z-overlay-raised);
  display: grid;
  grid-template-columns: minmax(0, auto);
  grid-template-rows: minmax(0, 1fr);
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: calc(var(--lightbox-close-space) + env(safe-area-inset-top))
    max(16px, env(safe-area-inset-right)) calc(var(--lightbox-close-space) + env(safe-area-inset-bottom))
    max(16px, env(safe-area-inset-left));
  background: var(--theme-overlay, color-mix(in srgb, var(--ink) 80%, transparent));
}
.fw-lightbox-mask.has-group { grid-template-columns: auto minmax(0, auto) auto; }
figure {
  align-self: center;
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  justify-items: center;
  min-width: 0;
  max-width: 1080px;
  max-height: 100%;
  margin: 0;
  pointer-events: none;
}
img {
  display: block;
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  border-radius: 8px;
  pointer-events: auto;
}
.has-group img { touch-action: pan-y pinch-zoom; }
figcaption {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 4px 10px;
  max-height: 20dvh;
  margin-top: 10px;
  overflow: auto;
  overflow-wrap: anywhere;
  color: var(--on-strong);
  font-size: 13px;
  text-align: center;
  pointer-events: auto;
}
figcaption a { color: inherit; text-decoration: underline; }
button {
  display: grid;
  place-items: center;
  width: var(--control-h-lg);
  height: var(--control-h-lg);
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--tea);
  color: var(--on-strong);
  cursor: pointer;
}
.fw-lightbox-close {
  position: absolute;
  top: max(16px, env(safe-area-inset-top));
  right: max(16px, env(safe-area-inset-right));
}
@media (max-width: 767px) {
  .fw-lightbox-mask {
    padding-right: max(12px, env(safe-area-inset-right));
    padding-bottom: max(16px, env(safe-area-inset-bottom));
    padding-left: max(12px, env(safe-area-inset-left));
  }
  .fw-lightbox-mask.has-group {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-template-rows: minmax(0, 1fr) auto;
    justify-items: center;
  }
  figure { grid-area: 1 / 1 / 2 / -1; }
  .fw-image-prev { grid-area: 2 / 1; justify-self: end; }
  .fw-image-next { grid-area: 2 / 2; justify-self: start; }
}
</style>
