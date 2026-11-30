<template>
  <div class="pcx-submit" :class="{ 'is-sheet': inSheet }">
    <div class="pcx-submit-target">
      <strong>{{ operator.name }} · {{ item.label }}</strong>
      <span>拍图前请确认主辅星全空。</span>
    </div>

    <input ref="picker" type="file" hidden accept="image/jpeg,image/png,image/webp,.jpg,.jpeg,.png,.webp" :disabled="busy" @change="pickImages" />
    <section v-for="group in groups" :key="group.kind" class="pcx-upload-group" @click="lastGroup = group.kind">
      <component :is="inSheet ? 'h3' : 'h4'" class="pcx-upload-title">{{ group.title }}</component>
      <template v-if="group.kind === 'panel'">
        <ShotGuide v-bind="shotPropsOf(item)" />
        <ShotGuide v-if="item.group === 'level' || item.group === 'break'" v-bind="currentXiuweiGuide" class="pcx-compact-guide" />
      </template>
      <figure v-else-if="group.kind === 'star'" class="pcx-shot is-marked">
        <div class="pcx-shot-photo">
          <img src="/examples/operator-contribution/huaji-page.webp" alt="化极页截图示意" loading="lazy" width="719" height="1279" />
          <span class="pcx-shot-mark pcx-shot-photo-mark" style="left: 6%; top: 6%; width: 88%; height: 17%" aria-hidden="true"></span>
        </div>
        <figcaption>拍下化极页的当前星级节点。</figcaption>
      </figure>
      <template v-else>
        <p class="pcx-inline-note">属性详情里的奇闻属性（漆园蝶）</p>
        <ShotGuide v-bind="oddityGuide" />
      </template>

      <div v-if="group.images.length" class="pcx-thumbs">
        <div v-for="(image, index) in group.images" :key="image.reuse ? image.kind : image.url" class="pcx-thumb">
          <button v-if="image.url" type="button" class="pcx-thumb-open" :aria-label="'放大' + group.title + '第 ' + (index + 1) + ' 张'"
            :disabled="busy" @click="$emit('zoom', { url: image.url })">
            <img :src="image.url" alt="" />
          </button>
          <button v-else-if="image.previewError" type="button" class="pcx-text-btn" :disabled="busy" @click="$emit('retry-preview', image)">重试读图</button>
          <span v-else class="pcx-image-kind" role="status">正在读图…</span>
          <button type="button" class="pcx-thumb-remove touch-target" :aria-label="'移除' + group.title + '第 ' + (index + 1) + ' 张'"
            :disabled="busy" @click="$emit('remove', image)"><X :size="13" aria-hidden="true" /></button>
          <span v-if="image.reuse" class="pcx-image-kind">沿用上次</span>
        </div>
      </div>
      <div :class="group.images.length ? 'pcx-shot-tools' : 'pcx-upload-actions'">
        <button v-if="!group.images.length" type="button" class="pcx-drop" :disabled="busy"
          :aria-label="'选择' + group.title" @click="openPicker(group, false)">
          <ImagePlus :size="20" aria-hidden="true" />选择截图
        </button>
        <template v-else>
          <button v-if="group.images.length < group.limit" type="button" class="pcx-text-btn touch-target"
            :disabled="busy" @click="openPicker(group, true)"><Plus :size="15" aria-hidden="true" />继续选图</button>
          <button type="button" class="pcx-text-btn touch-target" :aria-label="'更换' + group.title"
            :disabled="busy" @click="openPicker(group, false)"><RefreshCw :size="14" aria-hidden="true" />{{ group.images.length > 1 ? '换这组图' : '换图' }}</button>
        </template>
        <button v-if="canReadClipboard" type="button" :class="group.images.length ? 'pcx-text-btn touch-target' : 'pcx-drop'"
          :aria-label="'粘贴' + group.title" :disabled="busy || disabled || readingClipboard" @click="pasteFromClipboard(group.kind)">
          <ClipboardPaste :size="group.images.length ? 15 : 20" aria-hidden="true" />粘贴
        </button>
      </div>
      <p v-if="clipboardErrors[group.kind]" class="pcx-inline-note is-danger" role="alert">
        <AlertCircle :size="15" aria-hidden="true" />剪贴板里没有可用的截图
      </p>
    </section>

    <p v-if="draft.error" class="pcx-inline-note is-danger" role="alert">
      <AlertCircle :size="15" aria-hidden="true" /><span>{{ draft.error }}</span>
    </p>
    <footer class="pcx-submit-foot">
      <p v-if="missing" class="pcx-submit-why" role="status">还缺{{ missing }}。</p>
      <div class="pcx-submit-actions">
        <button v-if="inSheet" type="button" class="pcx-btn is-secondary" :disabled="busy" @click="$emit('cancel')">稍后再说</button>
        <button type="button" class="pcx-btn is-primary" :disabled="!!missing || busy || disabled" @click="$emit('submit')">
          <Loader2 v-if="busy" :size="15" class="pcx-spin" aria-hidden="true" />
          {{ busy ? '正在提交…' : draft.failed ? '重试提交' : '提交核对' }}
        </button>
      </div>
    </footer>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { AlertCircle, ClipboardPaste, ImagePlus, Loader2, Plus, RefreshCw, X } from '@lucide/vue'
import { FEEDBACK_IMAGE_ACCEPT, filesFromClipboard, normalizeClipboardFile } from '@/utils/feedbackMedia.js'
import ShotGuide from './ShotGuide.vue'
import { CONTRIBUTION_IMAGE_GROUPS, currentXiuweiGuide, missingImageGroups, oddityGuide, shotPropsOf } from './model.js'

const props = defineProps({
  operator: { type: Object, required: true },
  item: { type: Object, required: true },
  draft: { type: Object, required: true },
  inSheet: Boolean,
  disabled: Boolean
})
const emit = defineEmits(['pick', 'remove', 'retry-preview', 'zoom', 'submit', 'cancel'])
const picker = ref(null)
let selection
let lastGroup = 'panel'
let active = false
const canReadClipboard = typeof navigator !== 'undefined' && typeof navigator.clipboard?.read === 'function'
const clipboardTypes = new Set(FEEDBACK_IMAGE_ACCEPT.split(','))
const readingClipboard = ref(false)
const clipboardErrors = ref({})
const busy = computed(() => props.draft.busy)
const groups = computed(() => CONTRIBUTION_IMAGE_GROUPS.map(group => ({
  ...group,
  images: props.draft.images.filter(image => image.kind === group.kind)
})))
const missing = computed(() => missingImageGroups(props.draft.images).map(group => group.title).join('、'))

function openPicker(group, append) {
  const input = picker.value
  if (!input) return
  selection = { kind: group.kind, append }
  input.multiple = group.limit > 1
  input.click()
}

function pickImages(event) {
  const files = Array.from(event.target.files)
  if (selection && files.length) {
    clipboardErrors.value[selection.kind] = false
    emit('pick', selection.kind, files, selection.append)
  }
  selection = null
  event.target.value = ''
}

function addPastedFiles(kind, files) {
  clipboardErrors.value[kind] = false
  emit('pick', kind, files, kind === 'panel')
}

async function pasteFromClipboard(kind) {
  if (busy.value || props.disabled || readingClipboard.value) return
  const currentImage = () => props.draft.images.find(image => image.kind === kind)
  const original = currentImage()
  readingClipboard.value = true
  clipboardErrors.value[kind] = false
  let files
  try {
    const items = await navigator.clipboard.read()
    files = (await Promise.all(items.map(async item => {
      const type = item.types.find(type => clipboardTypes.has(type)) || item.types.find(type => type.startsWith('image/'))
      if (!type) return null
      const blob = await item.getType(type)
      return normalizeClipboardFile(new File([blob], 'pasted-image', { type }))
    }))).filter(Boolean)
  } catch {
    files = []
  } finally {
    readingClipboard.value = false
  }
  if (!active || busy.value || props.disabled) return
  const latest = currentImage()
  if (kind !== 'panel' && latest !== original && !latest?.reuse) return
  if (files.length) addPastedFiles(kind, files)
  else clipboardErrors.value[kind] = true
}

function handlePaste(event) {
  if (event.defaultPrevented || busy.value || props.disabled) return
  const focus = document.activeElement
  if (focus?.matches('input, textarea') || focus?.isContentEditable) return
  const files = filesFromClipboard(event.clipboardData).filter(file =>
    file.type.startsWith('image/') || (!file.type && /\.(jpe?g|png|webp)$/i.test(file.name)))
  if (!files.length) return
  event.preventDefault()
  addPastedFiles(lastGroup, files)
}

onMounted(() => {
  active = true
  window.addEventListener('paste', handlePaste)
})
onBeforeUnmount(() => {
  active = false
  window.removeEventListener('paste', handlePaste)
})
</script>
