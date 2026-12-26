<template>
  <footer class="fw-composer" :class="{ 'is-player-composer': player }">
    <div v-if="quickOpen" class="fw-quick" data-workbench-popover="quick" role="group" aria-label="常用回复">
      <button v-for="reply in quickReplies" :key="reply" type="button" @click="insertText(reply)">{{ reply }}</button>
    </div>
    <div class="fw-composer-rail">
      <div class="fw-composer-box" @dragover.prevent @drop.prevent="!mediaBusy && media.handleDrop($event)">
        <textarea
          class="field-unstyled"
          ref="input"
          v-model="content"
          rows="2"
          maxlength="1000"
          :aria-label="player ? '追加消息' : '处理回复'"
          :placeholder="player ? '追加消息，补充问题细节或回复内容…' : `回复 ${reporter}…  可粘贴截图`"
          :disabled="busy"
          @input="insertError = ''"
          @paste="!mediaBusy && media.handlePaste($event)"
          @keydown.enter="handleShortcut"
        />
        <div v-if="media.items.length" class="fw-attach-chips" aria-label="待发送附件">
          <span v-for="(item, index) in media.items" :key="index" class="fw-chip">
            <component :is="item.kind === 'IMAGE' ? ImageIcon : Paperclip" :size="13" aria-hidden="true" />
            <span :title="item.file.name">{{ item.file.name }}</span>
            <button type="button" :disabled="mediaBusy" :aria-label="`移除附件 ${item.file.name}`" @click="media.remove(index)"><X :size="13" aria-hidden="true" /></button>
          </span>
        </div>
        <p v-if="media.optimizing" class="fw-composer-message" role="status">正在优化图片…</p>
        <p v-if="media.error || insertError" class="fw-composer-message is-error" role="alert">{{ media.error || insertError }}</p>
        <div class="fw-composer-bar">
          <div class="fw-composer-tools">
            <input ref="fileInput" hidden type="file" :accept="player ? FEEDBACK_FILE_ACCEPT : FEEDBACK_IMAGE_ACCEPT + ',' + FEEDBACK_FILE_ACCEPT" multiple :disabled="mediaBusy" @change="media.selectFiles" />
            <template v-if="player">
              <input ref="imageInput" hidden type="file" :accept="FEEDBACK_IMAGE_ACCEPT" multiple :disabled="mediaBusy" @change="media.selectFiles" />
              <button class="fw-text-btn" type="button" :disabled="mediaBusy" @click="imageInput.click()"><ImagePlus :size="15" aria-hidden="true" />截图</button>
              <button class="fw-text-btn" type="button" :disabled="mediaBusy" @click="fileInput.click()"><Paperclip :size="15" aria-hidden="true" />文件</button>
            </template>
            <template v-else>
              <button class="fw-text-btn touch-target" type="button" aria-label="添加截图或文件" title="添加截图或文件" :disabled="mediaBusy" @click="fileInput.click()"><Paperclip :size="17" aria-hidden="true" /></button>
              <button class="fw-text-btn" type="button" title="插入当前版本" :disabled="busy" @click="insertText(productVersionLabel)">{{ productVersionLabel }}</button>
              <button class="fw-text-btn" data-workbench-popover="quick" type="button" :disabled="busy" :aria-expanded="quickOpen" @click="emit('toggle-quick')">常用回复<ChevronDown :size="13" aria-hidden="true" /></button>
            </template>
          </div>
          <div class="fw-send-actions">
            <button v-if="!player" class="feedback-button" type="button" :disabled="!canSend" @click="emit('submit', true)">发送并结案</button>
            <button class="feedback-primary-action" type="button" :disabled="!canSend" title="发送（⌘ / Ctrl + Enter）" @click="emit('submit', false)"><Send :size="15" aria-hidden="true" />{{ sending ? '发送中…' : player ? '追加消息' : '发送' }}</button>
          </div>
        </div>
      </div>
    </div>
  </footer>
</template>

<script setup>
import { computed, ref } from 'vue'
import { ChevronDown, Image as ImageIcon, ImagePlus, Paperclip, Send, X } from '@lucide/vue'
import { productVersionLabel } from '@/config/buildInfo.js'
import { FEEDBACK_FILE_ACCEPT, FEEDBACK_IMAGE_ACCEPT } from '@/utils/feedbackMedia.js'

const props = defineProps({ reporter: String, media: { type: Object, required: true }, busy: Boolean, sending: Boolean, quickOpen: Boolean, player: Boolean })
const content = defineModel({ type: String, required: true })
const emit = defineEmits(['toggle-quick', 'close-quick', 'submit'])
const input = ref(null)
const fileInput = ref(null)
const imageInput = ref(null)
const insertError = ref('')
const mediaBusy = computed(() => props.busy || props.media.uploading || props.media.optimizing)
const canSend = computed(() => !mediaBusy.value && Boolean(content.value.trim()))
const quickReplies = [
  '已确认是 bug，会在下个版本修复，修好后这里会通知你。',
  '麻烦补一张出问题时的完整截图，最好能看到页面顶部。',
  '这个是设计如此：',
  '已在 {version} 修复，刷新页面即可生效。'
].map(text => text.replace('{version}', productVersionLabel))

function insertText(text) {
  if (props.busy) return
  const field = input.value
  const { selectionStart, selectionEnd, maxLength } = field
  if (field.value.length - (selectionEnd - selectionStart) + text.length > maxLength) {
    insertError.value = '插入后将超过 1000 字符，请缩短回复或选中文字替换。'
  } else {
    field.setRangeText(text, selectionStart, selectionEnd, 'end')
    content.value = field.value
    insertError.value = ''
  }
  emit('close-quick')
  field.focus()
}

function handleShortcut(event) {
  if (event.isComposing || !(event.metaKey || event.ctrlKey)) return
  event.preventDefault()
  if (!event.repeat && canSend.value) emit('submit', false)
}
</script>

<style scoped>
.fw-composer { flex: none; position: relative; padding-block: 12px 16px; padding-inline: var(--fw-thread-inset-start) var(--fw-thread-inset-end); border-top: 1px solid var(--line); }
.fw-composer-box { border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
.fw-composer-box:focus-within { border-color: var(--theme-focus, var(--accent)); }
textarea { width: 100%; min-height: 88px; display: block; resize: none; padding: 10px 12px 4px; border: 0; outline: 0; background: transparent; color: var(--ink); font: 14px/1.7 var(--font-b); }
textarea::placeholder { color: var(--ink-35); }
.fw-attach-chips { display: flex; gap: 6px; padding: 4px 12px; overflow-x: auto; }
.fw-chip { display: inline-flex; flex: none; max-width: min(210px, 100%); align-items: center; gap: 5px; padding: 3px 4px 3px 8px; border: 1px solid var(--line); border-radius: 6px; font-size: 12px; color: var(--ink-60); }
.fw-chip > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.fw-chip svg, .fw-chip button { flex: none; }
.fw-chip button, .fw-text-btn { display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 6px; background: transparent; color: var(--ink-60); cursor: pointer; }
.fw-chip button { width: 24px; height: 24px; padding: 0; }
.fw-composer-message { padding: 2px 12px; font-size: 12px; color: var(--ink-60); }
.fw-composer-message.is-error { color: var(--theme-danger-text, var(--rouge)); }
.fw-composer-bar, .fw-composer-tools, .fw-send-actions { display: flex; align-items: center; gap: 6px; }
.fw-composer-bar { justify-content: space-between; flex-wrap: wrap; padding: 6px 8px 8px; }
.fw-text-btn { min-height: var(--control-h-sm); gap: 3px; padding: 0 8px; font: 600 12.5px var(--font-b); white-space: nowrap; }
.fw-text-btn:hover:not(:disabled) { background: var(--theme-wash, var(--cream)); color: var(--ink); }
.fw-text-btn:disabled { opacity: .55; cursor: default; }
.fw-send-actions { margin-left: auto; }
.fw-send-actions button { min-height: var(--control-h); display: inline-flex; align-items: center; justify-content: center; gap: 6px; padding: 0 14px; font: 700 13px var(--font-b); white-space: nowrap; }
.fw-quick { position: absolute; bottom: calc(100% - 6px); inset-inline-start: var(--fw-thread-inset-start); z-index: var(--z-popover); width: min(520px, calc(100% - var(--fw-thread-inset-start) - var(--fw-thread-inset-end))); display: grid; gap: 2px; padding: 6px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
.fw-quick button { padding: 8px 10px; border: 0; border-radius: 6px; background: transparent; color: var(--ink); font: 13px/1.6 var(--font-b); text-align: left; cursor: pointer; }
.fw-quick button:hover { background: var(--theme-wash, var(--cream)); }
button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: -2px; }

@media (max-width: 1199px) {
  .fw-composer { padding-block: 10px 14px; }
}
@media (max-width: 767px) {
  .fw-composer { padding-block: 8px calc(10px + env(safe-area-inset-bottom)); }
  .fw-composer-bar { flex-direction: column; align-items: stretch; gap: 6px; }
  .fw-composer-tools { gap: 8px; }
  .fw-send-actions button { padding: 0 12px; }
  .is-player-composer .fw-composer-bar { flex-direction: row; align-items: center; }
  .is-player-composer .fw-composer-tools { gap: 2px; }
}
</style>
