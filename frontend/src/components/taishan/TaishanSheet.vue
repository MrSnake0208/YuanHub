<template>
  <Teleport to="body">
    <div
      class="tsf-mask" :class="{ 'is-short': shortViewport }" :style="viewportStyle"
      @pointerdown.capture="backdrop.pointerdownCapture" @pointermove.capture="backdrop.pointermoveCapture"
      @pointerup.capture="backdrop.pointerupCapture" @pointercancel.capture="backdrop.pointercancelCapture"
      @click="backdrop.click"
    >
      <div ref="panel" class="tsf-sheet" role="dialog" aria-modal="true" :aria-labelledby="labelledby" tabindex="-1" @focusin="revealFocusedControl">
        <slot :request-close="requestClose" :set-scroll-body="setScrollBody" />
      </div>
    </div>
  </Teleport>
</template>

<script setup>
import { onScopeDispose, ref } from 'vue'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
import { dialog } from '../../utils/dialog.js'

const props = defineProps({ labelledby: { type: String, required: true }, dirty: Boolean })
const emit = defineEmits(['close'])
const open = ref(true)
const panel = ref(null)
const scrollBody = ref(null)
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(open, scrollBody, panel)

function setScrollBody(element) {
  scrollBody.value = element
}

async function requestClose(onDiscard = () => emit('close')) {
  if (!props.dirty || await dialog.confirm({
    title: '放弃未保存的修改？',
    confirmText: '放弃修改',
    cancelText: '继续编辑',
  })) {
    if (open.value) onDiscard()
  }
}

const backdrop = useBackdropClose(requestClose)
useModalFocus(open, panel, {
  initialFocus: () => panel.value, onEscape: requestClose, preventScroll: true, preventRestoreScroll: true,
})
useBodyScrollLock(open)
onScopeDispose(() => { open.value = false })
</script>
