<template>
  <div class="pcx-submit" :class="{ 'is-sheet': inSheet }">
    <div class="pcx-rule-banner" role="note">
      <AlertCircle :size="15" aria-hidden="true" />
      <span>拍图前请确认：<strong>主辅星全空</strong></span>
    </div>

    <input
      ref="picker"
      type="file"
      hidden
      :accept="FEEDBACK_IMAGE_ACCEPT"
      :disabled="locked"
      @change="pickImages"
    />

    <!-- 四张截图：每类 1 张；这一项变化的那张排第一，其余默认沿用上次 -->
    <div class="pcx-slot-pair">
      <section
        v-for="(group, index) in orderedGroups"
        :key="group.kind"
        class="pcx-slot"
        :class="{ 'is-paste-target': activePasteKind === group.kind, 'is-main': group.kind === mainKind }"
        @click="activePasteKind = group.kind"
        @focusin="activePasteKind = group.kind"
      >
        <header class="pcx-slot-head">
          <div class="pcx-slot-title-wrap">
            <span class="pcx-step-num" :class="{ 'is-done': !!group.image }">
              <Check v-if="group.image" :size="12" aria-hidden="true" />
              <template v-else>{{ index + 1 }}</template>
            </span>
            <component :is="inSheet ? 'h3' : 'h4'" class="pcx-slot-title">{{ group.title }}</component>
            <span v-if="group.kind === mainKind" class="pcx-slot-extra">这次要换</span>
          </div>
          <span v-if="group.image?.reuse" class="pcx-reuse-tag">沿用上次</span>
          <span v-else-if="group.image" class="pcx-done-tag">新图</span>
        </header>

        <div class="pcx-single-compare">
          <div class="pcx-single-guide">
            <ShotGuide v-bind="group.guide" compact @zoom="$emit('zoom', { guide: group.guide })" />
          </div>

          <div class="pcx-single-yours">
            <div v-if="group.image" class="pcx-thumb">
              <button
                v-if="group.image.url"
                type="button"
                class="pcx-thumb-open"
                :aria-label="'放大' + group.title"
                :disabled="locked"
                @click.stop="$emit('zoom', { url: group.image.url, source: group.image.reuse })"
              >
                <ContributionImage :src="group.image.url" :source="group.image.reuse" :style="{ objectPosition: group.guide.imagePosition || '50% 100%' }"
                  alt="" @error="$emit('preview-error', group.image)" />
              </button>
              <div v-else class="pcx-preview-state">
                <button v-if="group.image.previewError" type="button" class="pcx-text-btn touch-target" :disabled="locked"
                  @click="$emit('retry-preview', group.image)">重试读图</button>
                <span v-else role="status">正在读图…</span>
              </div>
              <button
                type="button"
                class="pcx-thumb-remove touch-target"
                :aria-label="'删除' + group.title"
                :disabled="locked"
                @click.stop="$emit('remove', group.image)"
              >
                <X :size="12" aria-hidden="true" />
              </button>
              <span v-if="group.image.url" class="pcx-yours-tag">{{ group.image.reuse ? '沿用上次' : '你的图' }}</span>
            </div>
            <button
              v-else
              type="button"
              class="pcx-empty-zone is-compact"
              :disabled="locked"
              @click.stop="openPicker(group)"
            >
              <ImagePlus :size="16" aria-hidden="true" />
              <span>选图或 Ctrl/⌘+V</span>
            </button>
          </div>
        </div>

        <div class="pcx-single-foot">
          <p class="pcx-slot-caption">{{ group.guide.caption ?? DEFAULT_SHOT_CAPTION }}</p>
          <div class="pcx-single-tools">
            <button
              type="button"
              class="pcx-text-btn touch-target"
              :disabled="locked"
              :aria-label="(group.image ? '替换' : '选择') + group.title"
              @click.stop="openPicker(group)"
            >
              <RefreshCw v-if="group.image" :size="13" aria-hidden="true" />
              <ImagePlus v-else :size="13" aria-hidden="true" />
              {{ group.image ? '替换' : '选图' }}
            </button>
            <button
              type="button"
              class="pcx-text-btn touch-target"
              :disabled="locked || readingClipboard"
              :aria-label="'粘贴' + group.title"
              @click.stop="pasteFromClipboard(group.kind)"
            >
              <ClipboardPaste :size="13" aria-hidden="true" />粘贴
            </button>
            <button v-if="group.canReuse && !group.image" type="button" class="pcx-text-btn touch-target" :disabled="locked"
              :aria-label="'沿用上次的' + group.title" @click="$emit('reuse', group.kind)">沿用上次</button>
          </div>
        </div>

        <p v-if="clipboardNotes[group.kind]" class="pcx-inline-note is-danger" role="alert">
          <AlertCircle :size="14" aria-hidden="true" />{{ clipboardNotes[group.kind] }}
        </p>
      </section>
    </div>

    <p v-if="draft.error" class="pcx-inline-note is-danger" role="alert">
      <AlertCircle :size="15" aria-hidden="true" /><span>{{ draft.error }}</span>
    </p>

    <footer class="pcx-submit-foot">
      <div class="pcx-submit-status" role="status">
        <template v-if="missing">
          <span class="pcx-status-dot is-warn" aria-hidden="true"></span>
          <span>还缺 <strong>{{ missing }}</strong></span>
        </template>
        <template v-else-if="allReused">
          <span class="pcx-status-dot is-warn" aria-hidden="true"></span>
          <span>四张都是上次的，<strong>至少换一张新图</strong></span>
        </template>
        <template v-else>
          <CheckCircle2 :size="15" class="pcx-ready-icon" aria-hidden="true" />
          <span class="pcx-ready-text">四张截图已齐全，可以提交</span>
        </template>
      </div>
      <div class="pcx-submit-actions">
        <button v-if="inSheet" type="button" class="pcx-btn is-secondary" :disabled="locked" @click="$emit('cancel')">稍后再说</button>
        <button type="button" class="pcx-btn is-primary" :disabled="!!missing || allReused || locked" @click="$emit('submit')">
          <Loader2 v-if="busy" :size="15" class="pcx-spin" aria-hidden="true" />
          {{ busy ? '正在提交…' : draft.failed ? '重试提交' : '提交核对' }}
        </button>
      </div>
    </footer>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { AlertCircle, Check, CheckCircle2, ClipboardPaste, ImagePlus, Loader2, RefreshCw, X } from '@lucide/vue'
import { FEEDBACK_IMAGE_ACCEPT, filesFromClipboard, normalizeClipboardFile } from '@/utils/feedbackMedia.js'
import ContributionImage from './ContributionImage.vue'
import ShotGuide from './ShotGuide.vue'
import {
  CONTRIBUTION_IMAGE_GROUPS,
  currentXiuweiGuide,
  DEFAULT_SHOT_CAPTION,
  levelPageGuide,
  mainKindOf,
  missingImageGroups,
  oddityGuide,
  shotPropsOf,
  starGuide
} from './model.js'

const props = defineProps({
  item: { type: Object, required: true },
  draft: { type: Object, required: true },
  reusableImages: { type: Array, required: true },
  inSheet: Boolean,
  disabled: Boolean
})

const emit = defineEmits(['pick', 'reuse', 'remove', 'retry-preview', 'preview-error', 'zoom', 'submit', 'cancel'])

const picker = ref(null)
const activePasteKind = ref(mainKindOf(props.item))
const clipboardNotes = ref({})
const readingClipboard = ref(false)
const clipboardTypes = FEEDBACK_IMAGE_ACCEPT.split(',').filter(type => type.startsWith('image/'))
let selection
let mounted = false

const busy = computed(() => props.draft.busy)
const locked = computed(() => busy.value || props.disabled)

const mainKind = computed(() => mainKindOf(props.item))
const orderedGroups = computed(() => {
  const isXiuwei = mainKind.value === 'xiuwei'
  const guides = {
    level: isXiuwei ? levelPageGuide : shotPropsOf(props.item),
    xiuwei: isXiuwei ? shotPropsOf(props.item) : currentXiuweiGuide,
    star: starGuide,
    oddity: oddityGuide
  }
  const order = mainKind.value === 'xiuwei' ? ['xiuwei', 'level', 'star', 'oddity'] : ['level', 'xiuwei', 'star', 'oddity']
  return order.map(kind => {
    const group = CONTRIBUTION_IMAGE_GROUPS.find(g => g.kind === kind)
    return {
      ...group,
      guide: guides[kind],
      image: imageOf(kind),
      canReuse: props.reusableImages.some(source => source.kind === kind)
    }
  })
})
const missing = computed(() => missingImageGroups(props.draft.images).map(g => g.title).join('、'))
const allReused = computed(() => props.draft.images.length > 0 && props.draft.images.every(image => image.reuse))

const imageOf = kind => props.draft.images.find(image => image.kind === kind)

function openPicker(group) {
  const input = picker.value
  if (!input || locked.value) return
  activePasteKind.value = group.kind
  selection = group.kind
  input.click()
}

function pickImages(event) {
  const file = event.target.files?.[0]
  if (selection && file && !locked.value) addImage(selection, file)
  selection = null
  event.target.value = ''
}

function addImage(kind, file) {
  clipboardNotes.value[kind] = ''
  emit('pick', kind, file)
}

async function pasteFromClipboard(kind) {
  if (locked.value || readingClipboard.value) return
  activePasteKind.value = kind
  clipboardNotes.value[kind] = ''
  const original = imageOf(kind)
  readingClipboard.value = true
  let file
  let message = '剪贴板里没有 JPG、PNG 或 WebP 截图。'
  try {
    const items = await navigator.clipboard.read()
    const item = items.find(entry => entry.types.some(type => clipboardTypes.includes(type)))
    if (item) {
      const type = item.types.find(type => clipboardTypes.includes(type))
      const blob = await item.getType(type)
      file = normalizeClipboardFile(new File([blob], 'pasted-image', { type }))
    }
  } catch {
    message = '无法直接读取剪贴板，请按 Ctrl/⌘+V 粘贴。'
  } finally {
    readingClipboard.value = false
  }
  if (!mounted || locked.value || imageOf(kind) !== original) return
  if (file) addImage(kind, file)
  else clipboardNotes.value[kind] = message
}

function handlePaste(event) {
  if (event.defaultPrevented || locked.value) return
  const focus = document.activeElement
  if (focus?.matches('input, textarea') || focus?.isContentEditable) return
  const file = filesFromClipboard(event.clipboardData)
    .find(value => value.type.startsWith('image/') || (!value.type && /\.(jpe?g|png|webp)$/i.test(value.name)))
  if (!file) return
  event.preventDefault()
  addImage(activePasteKind.value, file)
}

onMounted(() => {
  mounted = true
  window.addEventListener('paste', handlePaste)
})
onBeforeUnmount(() => {
  mounted = false
  window.removeEventListener('paste', handlePaste)
})
</script>
