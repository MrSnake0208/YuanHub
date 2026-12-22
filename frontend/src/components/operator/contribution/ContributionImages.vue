<template>
  <p v-if="!receipt.image_count" class="pcx-muted">截图已过保留期。</p>
  <div v-else-if="error" class="pcx-inline-note is-danger" role="alert">
    <span>截图没读到。</span>
    <button type="button" class="pcx-text-btn" @click="load">重试</button>
  </div>
  <p v-else-if="!images.length" class="pcx-muted" role="status">正在读取截图…</p>
  <div v-else-if="forReview" class="pcs-shots-grid">
    <figure v-for="shot in reviewShots" :key="shot.index" class="pcs-shot-card" :class="{ 'is-marked': mark?.image === shot.index }">
      <figcaption class="pcs-shot-bar">
        <span class="pcs-shot-kind">{{ shot.label }}</span>
        <span v-if="shot.reused" class="pcx-reuse-tag">沿用</span>
      </figcaption>
      <div class="pcs-shot-frame">
        <button type="button" class="pcs-shot-btn" :class="{ 'is-markable': markable }" :disabled="disabled"
          :aria-label="markable ? '标记' + shot.label + '截图的问题位置' : '放大查看' + shot.label + '截图'"
          @click="activate($event, shot.url, shot.index)">
          <ContributionImage :src="shot.url" :source="sourceOf(shot.index)" :style="{ objectPosition: markable ? 'center' : shot.kind === 'oddity' ? '50% 76%' : '50% 100%' }"
            alt="" @error="error = true" />
          <i v-if="markable && mark?.image === shot.index && previewMark" class="pcx-image-mark" :style="position(previewMark)" aria-hidden="true"></i>
        </button>
        <span v-if="!markable" class="pcs-shot-zoom-hint" aria-hidden="true"><ZoomIn :size="12" /></span>
      </div>
    </figure>
  </div>
  <div v-else class="pcx-thumbs pcx-private-images" :class="{ 'is-single': images.length === 1 }">
    <div v-for="(url, index) in images" :key="url" class="pcx-thumb">
      <button type="button" class="pcx-thumb-open pcx-private-image" :class="{ 'is-markable': markable }"
        :aria-label="markable ? `标记第 ${index + 1} 张${kindLabel(index)}截图的问题位置` : `放大第 ${index + 1} 张${kindLabel(index)}截图`"
        @click="activate($event, url, index)">
        <ContributionImage :src="url" :source="sourceOf(index)" alt="" @error="error = true" />
        <i v-if="mark?.image === index" class="pcx-image-mark" :style="position(mark)" aria-hidden="true"></i>
      </button>
      <span class="pcx-image-kind">{{ kindLabel(index) }}</span>
    </div>
  </div>
</template>

<script setup>
import { computed, onScopeDispose, ref, watch } from 'vue'
import { ZoomIn } from '@lucide/vue'
import { getContributionImage } from '@/api/operatorContribution.js'
import { privateImageSession } from '@/api/privateImageCache.js'
import ContributionImage from './ContributionImage.vue'
import { CONTRIBUTION_IMAGE_GROUPS, contributionImageKind } from './model.js'

const props = defineProps({ receipt: { type: Object, required: true }, mark: Object, markable: Boolean, forReview: Boolean, disabled: Boolean })
const emit = defineEmits(['zoom', 'mark'])
const images = ref([])
const error = ref(false)
const previewMark = ref(null)
let generation = 0

const reviewShots = computed(() => {
  const kinds = images.value.map((_, index) => contributionImageKind(props.receipt.image_kinds?.[index]))
  const legacyLevels = kinds.filter(kind => kind === 'level').length > 1
  let level = 0
  return images.value.map((url, index) => {
    const kind = kinds[index]
    const order = CONTRIBUTION_IMAGE_GROUPS.findIndex(group => group.kind === kind)
    const base = CONTRIBUTION_IMAGE_GROUPS[order]?.label || '等级'
    const label = kind === 'level' && legacyLevels ? `${base} #${++level}` : base
    return { url, index, kind, label, order, reused: props.receipt.image_reused?.[index] }
  }).sort((a, b) => a.order - b.order)
})

function kindLabel(index) {
  const kind = contributionImageKind(props.receipt.image_kinds?.[index])
  const label = CONTRIBUTION_IMAGE_GROUPS.find(group => group.kind === kind)?.label ?? CONTRIBUTION_IMAGE_GROUPS[0].label
  return props.receipt.image_reused?.[index] ? `${label} · 沿用` : label
}

function reset() {
  generation++
  images.value.filter(url => url.startsWith('blob:')).forEach(url => URL.revokeObjectURL(url))
  images.value = []
  previewMark.value = null
}

async function load() {
  reset()
  const read = generation
  error.value = false
  try {
    const sources = await Promise.all(Array.from({ length: props.receipt.image_count }, (_, index) => getContributionImage(props.receipt.id, index)))
    if (read !== generation) return
    for (const source of sources) images.value.push(typeof source === 'string' ? source : URL.createObjectURL(source))
  } catch {
    if (read !== generation) return
    reset()
    error.value = true
  }
}

const sourceOf = index => ({ submission_id: props.receipt.id, index })

function position(mark) {
  return { left: mark.x * 100 + '%', top: mark.y * 100 + '%' }
}

function activate(event, url, image) {
  if (!props.markable) {
    emit('zoom', { url, source: sourceOf(image), mark: props.mark?.image === image ? props.mark : null })
    return
  }
  const bounds = event.currentTarget.getBoundingClientRect()
  const relative = (coordinate, start, size) => Math.max(0, Math.min(1, (coordinate - start) / size))
  if (props.forReview) {
    const { naturalWidth, naturalHeight } = event.currentTarget.querySelector('img')
    if (!naturalWidth || !naturalHeight) return
    const scale = Math.min(bounds.width / naturalWidth, bounds.height / naturalHeight)
    const width = naturalWidth * scale
    const height = naturalHeight * scale
    const left = bounds.left + (bounds.width - width) / 2
    const top = bounds.top + (bounds.height - height) / 2
    if (event.detail && (event.clientX < left || event.clientX > left + width || event.clientY < top || event.clientY > top + height)) return
    const x = event.detail ? relative(event.clientX, left, width) : 0.5
    const y = event.detail ? relative(event.clientY, top, height) : 0.5
    previewMark.value = { x: (left - bounds.left + x * width) / bounds.width, y: (top - bounds.top + y * height) / bounds.height }
    emit('mark', { image, x, y })
    return
  }
  emit('mark', {
    image,
    x: event.detail ? relative(event.clientX, bounds.left, bounds.width) : 0.5,
    y: event.detail ? relative(event.clientY, bounds.top, bounds.height) : 0.5
  })
}

watch([() => props.receipt, () => props.receipt.id, () => props.receipt.status, () => props.receipt.image_count], load, { immediate: true })
watch(privateImageSession, reset, { flush: 'sync' })
onScopeDispose(reset)
</script>
