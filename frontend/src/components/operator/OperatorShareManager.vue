<template>
  <Teleport to="body">
    <!-- 保持管理器常驻，关闭弹窗不重置状态、引用或重复请求。 -->
    <div v-show="open" class="operator-share-mask" :class="{ 'is-short-viewport': shortViewport }" :style="viewportStyle" v-on="backdropClose">
      <section :id="dialogId" ref="panel" class="operator-share-dialog" role="dialog" aria-modal="true" :aria-labelledby="idPrefix + '-title'" :aria-describedby="idPrefix + '-account'" tabindex="-1" @focusin="revealFocusedControl">
        <header class="operator-share-header">
          <div><h2 :id="idPrefix + '-title'">分享当前账号</h2><p :id="idPrefix + '-account'">{{ accountName }}</p></div>
          <button ref="closeButton" type="button" class="operator-share-close" aria-label="关闭分享弹窗" @click="close"><X :size="20" aria-hidden="true" /></button>
        </header>
        <div ref="scrollBody" class="operator-share-body" :class="{ 'has-links': mode === 'link' }">
          <div class="operator-share-modes" role="group" aria-label="分享方式">
            <button type="button" :aria-pressed="mode === 'link'" @click="mode = 'link'">链接分享</button>
            <button type="button" :aria-pressed="mode === 'image'" @click="mode = 'image'">图片分享</button>
          </div>
          <div v-if="accountId" v-show="mode === 'image'">
            <slot name="image" :open="open && mode === 'image'">
              <OperatorBoxImageShare :open="open && mode === 'image'" :account-id="accountId" :game="game"
                :entries="imageEntries" :filtered-ids="imageFilteredIds" :selected-ids="imageSelectedIds" :initial-scope="selectedOnly ? 'selected' : 'filtered'" :ready="imageReady" :source-error="imageError" />
            </slot>
          </div>
          <AccountShareManager v-show="mode === 'link'" ref="manager" :account-id="accountId" :game="game"
            :shown="open && mode === 'link'" class="operator-share-content" :management-target="'#' + idPrefix + '-footer-management'"
            @status-change="$emit('status-change', $event)" @share-change="$emit('share-change', $event)" />
          <p v-if="!accountId" class="operator-share-empty">{{ !isLoggedIn ? '登录并选择账号后即可分享。' : '创建并选择账号后即可分享。' }}</p>
        </div>
        <footer class="operator-share-footer" aria-label="分享管理操作">
          <div v-show="mode === 'link'" :id="idPrefix + '-footer-management'" class="operator-share-footer-management"></div>
          <button type="button" class="operator-share-footer-button is-primary" @click="close">关闭</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { ref, watch } from 'vue'
import { X } from '@lucide/vue'
import AccountShareManager from '../AccountShareManager.vue'
import OperatorBoxImageShare from './OperatorBoxImageShare.vue'
import { modalFocusState, useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'

const props = defineProps({
  dialogId: { type: String, default: 'operator-share-dialog' },
  accountId: { type: String, required: true }, accountName: { type: String, default: '当前账号' }, isLoggedIn: { type: Boolean, default: true },
  game: { type: String, default: '' }, imageEntries: { type: Array, default: () => [] }, imageFilteredIds: { type: Array, default: () => [] },
  imageSelectedIds: { type: Array, default: () => [] }, selectedOnly: Boolean,
  imageReady: Boolean, imageError: { type: String, default: '' },
})
defineEmits(['status-change', 'share-change'])
const open = defineModel('open', { type: Boolean, default: false })
const idPrefix = props.dialogId.replace(/-dialog$/, '')
const manager = ref(null)
const mode = ref('link')
const panel = ref(null), closeButton = ref(null), scrollBody = ref(null)
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(open, scrollBody, scrollBody)
function close() {
  if (modalFocusState.panel && modalFocusState.panel !== panel.value) return
  open.value = false
}
useModalFocus(open, panel, { preventScroll: true, initialFocus: () => closeButton.value, onEscape: close, preventRestoreScroll: true })
watch(open, (visible, _, onCleanup) => {
  if (!visible) return
  mode.value = props.selectedOnly ? 'image' : 'link'
  const body = document.body, root = document.documentElement
  const x = window.scrollX, y = window.scrollY
  const previous = Object.fromEntries(['position', 'top', 'left', 'width', 'overflow', 'paddingRight'].map(key => [key, body.style[key]]))
  const rootOverflow = root.style.overflow
  const gap = root.clientWidth ? Math.max(0, window.innerWidth - root.clientWidth) : 0
  if (gap) body.style.paddingRight = `${parseFloat(getComputedStyle(body).paddingRight || '0') + gap}px`
  Object.assign(body.style, { position: 'fixed', top: `${-y}px`, left: `${-x}px`, width: '100%', overflow: 'hidden' })
  root.style.overflow = 'hidden'
  onCleanup(() => {
    Object.assign(body.style, previous)
    root.style.overflow = rootOverflow
    window.scrollTo(x, y)
  })
}, { immediate: true, flush: 'post' })
defineExpose({ copyCurrentShare: () => manager.value?.copyCurrentShare() ?? false })
const backdropClose = useBackdropClose(close, {
  busy: () => manager.value?.busy || !!scrollBody.value?.querySelector('.box-image-share[aria-busy="true"]'),
})
</script>
<style scoped>
.operator-share-mask { position: fixed; inset: 0; z-index: var(--z-overlay-panel); display: grid; place-items: center; box-sizing: border-box; padding: 24px; background: var(--theme-overlay, rgba(73, 59, 44, .5)); }
.operator-share-dialog { display: flex; flex-direction: column; min-width: 0; overflow: hidden; box-sizing: border-box; border: 1px solid var(--line); border-radius: 14px; background: var(--surface); color: var(--ink); box-shadow: 0 32px 80px -24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.4); }
.operator-share-dialog:focus { outline: none; }
.operator-share-header { display: flex; align-items: flex-start; justify-content: space-between; flex: none; gap: 16px; border-bottom: 1px solid var(--line); }
.operator-share-header > div { min-width: 0; }
.operator-share-header h2 { margin: 0; font: 900 20px/1.4 var(--font-s); }
.operator-share-header p { margin: 4px 0 0; color: var(--ink-60); font-size: 13px; line-height: 1.5; overflow-wrap: anywhere; }
.operator-share-close { display: grid; place-items: center; flex: none; width: 36px; height: 36px; border: 1px solid var(--line); border-radius: 10px; background: var(--cream); color: var(--ink); cursor: pointer; }
.operator-share-close:hover { background: var(--paper); }
.operator-share-close:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.operator-share-body { min-height: 0; min-width: 0; overflow-y: auto; overscroll-behavior: contain; scroll-padding-block: 12px; }
.operator-share-modes { display: flex; gap: 8px; padding: 14px 24px 0; }
.operator-share-modes button { padding: 8px 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font: 700 13px/1.5 var(--font-b); cursor: pointer; }
.operator-share-modes button[aria-pressed="true"] { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.operator-share-modes button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.operator-share-body.has-links { flex-grow: 1; }
.operator-share-empty { padding: 0 24px 20px; color: var(--ink-60); }
.operator-share-footer { display: flex; flex: none; align-items: center; gap: 12px; padding: 14px 24px; border-top: 1px solid var(--line); background: var(--surface); }
.operator-share-footer .operator-share-footer-management { flex: 1 1 auto; min-width: 0; }
.operator-share-footer-button { min-height: 38px; padding: 8px 12px; border: 1px solid var(--line); border-radius: 8px; background: transparent; color: var(--ink); font: 700 12px/1.5 var(--font-b); cursor: pointer; }
.operator-share-footer-button.is-danger { border-color: var(--rouge); color: var(--theme-danger-text, var(--rouge)); }
.operator-share-footer-button.is-primary { flex: none; margin-left: auto; min-width: 76px; background: var(--tea); border-color: var(--tea); color: var(--on-strong); }
.operator-share-footer-button:hover:not(:disabled) { background: var(--paper); }
.operator-share-footer-button.is-primary:hover { background: var(--theme-control-bg, var(--ink)); }
.operator-share-footer-button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.operator-share-footer-button:disabled { opacity: .5; cursor: not-allowed; }
.is-short-viewport .operator-share-header { padding-block: 8px; }
.is-short-viewport .operator-share-dialog { max-height: 100%; }
</style>
<style scoped src="./operatorShareManagerDesktop.css"></style>
<style scoped src="./operatorShareManagerMobile.css"></style>
