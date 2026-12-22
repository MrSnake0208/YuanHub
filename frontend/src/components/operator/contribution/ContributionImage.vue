<template>
  <img :key="attempt" :src="url" referrerpolicy="no-referrer" @error="recover" />
</template>

<script setup>
import { onScopeDispose, ref, watch } from 'vue'
import { getContributionImageUrl } from '@/api/operatorContribution.js'
import { discardPrivateImage, privateImageSession } from '@/api/privateImageCache.js'

const props = defineProps({ src: { type: String, required: true }, source: Object })
const emit = defineEmits(['error'])
const url = ref(props.src)
const attempt = ref(0)
let generation = 0
let retrying = false

watch([() => props.src, () => props.source?.submission_id, () => props.source?.index], () => {
  generation++
  retrying = false
  attempt.value = 0
  url.value = props.src
})

watch(privateImageSession, () => {
  generation++
  if (props.source) url.value = null
}, { flush: 'sync' })

async function recover(event) {
  if (retrying || !url.value || event.currentTarget.getAttribute('src') !== url.value) return
  if (props.source && url.value.startsWith('blob:')) {
    discardPrivateImage('contribution', props.source.submission_id, props.source.index)
  }
  if (attempt.value || !props.source || url.value.startsWith('blob:')) {
    emit('error')
    return
  }
  retrying = true
  const read = generation
  try {
    const signed = await getContributionImageUrl(props.source.submission_id, props.source.index)
    if (read !== generation) return
    if (signed?.url) {
      url.value = signed.url
      attempt.value = 1
    } else {
      emit('error')
    }
  } catch {
    if (read === generation) emit('error')
  } finally {
    if (read === generation) retrying = false
  }
}

onScopeDispose(() => { generation++ })
</script>
