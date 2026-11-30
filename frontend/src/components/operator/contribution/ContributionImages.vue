<template>
  <div v-if="error" class="pcx-inline-note is-danger" role="alert">
    <span>截图没读到。</span>
    <button type="button" class="pcx-text-btn" @click="load">重试</button>
  </div>
  <p v-else-if="!images.length" class="pcx-muted" role="status">正在读取截图…</p>
  <div v-else class="pcx-thumbs pcx-private-images" :class="{ 'is-single': images.length === 1 }">
    <div v-for="(url, index) in images" :key="url" class="pcx-thumb">
      <button type="button" class="pcx-thumb-open pcx-private-image" :class="{ 'is-markable': markable }"
        :aria-label="markable ? `标记第 ${index + 1} 张${kindLabel(index)}截图的问题位置` : `放大第 ${index + 1} 张${kindLabel(index)}截图`"
        @click="activate($event, url, index)">
        <img :src="url" alt="" />
        <i v-if="mark?.image === index" class="pcx-image-mark" :style="position(mark)" aria-hidden="true"></i>
      </button>
      <span class="pcx-image-kind">{{ kindLabel(index) }}</span>
    </div>
  </div>
</template>

<script setup>
import { onScopeDispose, ref, watch } from 'vue'
import { getContributionImage } from '@/api/operatorContribution.js'
import { CONTRIBUTION_IMAGE_GROUPS, contributionImageKind } from './model.js'

const props = defineProps({ receipt: { type: Object, required: true }, mark: Object, markable: Boolean })
const emit = defineEmits(['zoom', 'mark'])
const images = ref([])
const error = ref(false)
let generation = 0

function kindLabel(index) {
  const kind = contributionImageKind(props.receipt.image_kinds?.[index])
  const label = CONTRIBUTION_IMAGE_GROUPS.find(group => group.kind === kind)?.label ?? CONTRIBUTION_IMAGE_GROUPS[0].label
  return props.receipt.image_reused?.[index] ? `${label} · 沿用` : label
}

function reset() {
  images.value.forEach(url => URL.revokeObjectURL(url))
  images.value = []
}

async function load() {
  const read = ++generation
  reset()
  error.value = false
  try {
    const blobs = await Promise.all(Array.from({ length: props.receipt.image_count }, (_, index) => getContributionImage(props.receipt.id, index)))
    if (read === generation) images.value = blobs.map(blob => URL.createObjectURL(blob))
  } catch {
    if (read === generation) error.value = true
  }
}

function position(mark) {
  return { left: mark.x * 100 + '%', top: mark.y * 100 + '%' }
}

function activate(event, url, image) {
  if (!props.markable) {
    emit('zoom', { url, mark: props.mark?.image === image ? props.mark : null })
    return
  }
  const bounds = event.currentTarget.getBoundingClientRect()
  const relative = (coordinate, start, size) => Math.max(0, Math.min(1, (coordinate - start) / size))
  emit('mark', {
    image,
    x: event.detail ? relative(event.clientX, bounds.left, bounds.width) : 0.5,
    y: event.detail ? relative(event.clientY, bounds.top, bounds.height) : 0.5
  })
}

watch(() => props.receipt.id, load, { immediate: true })
onScopeDispose(() => { generation++; reset() })
</script>
