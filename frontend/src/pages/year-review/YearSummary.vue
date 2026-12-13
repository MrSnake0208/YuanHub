<template>
  <div ref="container" class="yr-summary">
    <template v-if="previewUrl">
      <div class="yr-poster-wrap yr-in" style="--i:1" :style="{ width: previewWidth + 'px' }">
        <img :src="previewUrl" :alt="data.year + ' 年度回顾海报'" @error="previewFailed" />
      </div>
      <div class="yr-actions yr-in" style="--i:2">
        <button v-if="shareFile" type="button" class="yr-btn yr-secondary yr-mobile" @click="share"><Share2 :size="17" aria-hidden="true" />分享</button>
        <button type="button" class="yr-btn yr-primary" @click="download"><Download :size="17" aria-hidden="true" />保存图片</button>
      </div>
    </template>
    <template v-else-if="error">
      <p role="alert">{{ error }}</p>
      <button type="button" class="yr-btn yr-secondary" @click="generate">重新生成</button>
    </template>
    <template v-else>
      <p role="status">正在生成海报…</p>
      <Teleport to="body">
        <div class="yr-render" aria-hidden="true" inert>
          <YearPoster ref="sheet" :key="attempt" :data="snapshot" :year="data.year" :cutoff="cutoff" />
        </div>
      </Teleport>
    </template>
    <button type="button" class="yr-replay yr-in" style="--i:3" @click="$emit('replay')"><RotateCcw :size="14" aria-hidden="true" />从头再看</button>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { Download, RotateCcw, Share2 } from '@lucide/vue'
import { renderShareImage, useShareImage } from '@/utils/shareImage.js'
import { posterSnapshot } from './api.js'
import YearPoster from './YearPoster.vue'

const props = defineProps({ data: { type: Object, required: true } })
defineEmits(['replay'])
const snapshot = posterSnapshot(props.data)
const cutoff = props.data.cutoff.split('-').map(Number).join('.')
const sheet = ref(null)
const container = ref(null)
const attempt = ref(0)
const error = ref('')
const size = ref({ width: 350, height: 560 })
const ratio = ref(1)
const previewWidth = computed(() => Math.min(size.value.width, 540, Math.max(240, (size.value.height - 112) * ratio.value)))
const { previewUrl, shareFile, preview, releaseImage, share, download } = useShareImage(() => 'YuanHub-' + props.data.year + '-年度回顾.png')
let operation, observer
async function generate() {
  operation?.abort()
  releaseImage()
  error.value = ''
  attempt.value++
  operation = new AbortController()
  const { signal } = operation
  try {
    await nextTick()
    if (signal.aborted) return
    const result = await renderShareImage(sheet.value.posterRoot, signal)
    if (signal.aborted) return
    ratio.value = result.width / result.height
    preview(result.blob)
  } catch (reason) {
    if (signal.aborted) return
    console.error('[year-review] poster render failed', reason)
    error.value = reason?.name === 'Error' && reason.message || '海报生成失败，请重试'
  }
}
function previewFailed() {
  releaseImage()
  error.value = '海报预览失败，请重试'
}
onMounted(() => {
  observer = new ResizeObserver(([entry]) => { size.value = entry.contentRect })
  observer.observe(container.value)
  generate()
})
onBeforeUnmount(() => {
  observer?.disconnect()
  operation?.abort()
  releaseImage()
})
</script>

<style scoped>
.yr-render { position: fixed; top: 0; left: -10000px; width: 540px; pointer-events: none; }
.yr-summary { display: flex; flex: 1 0 360px; flex-direction: column; align-items: center; min-height: 0; }
.yr-poster-wrap { flex: none; overflow: hidden; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 10px 30px color-mix(in srgb, var(--ink) 12%, transparent); }
.yr-poster-wrap img { display: block; width: 100%; height: auto; -webkit-touch-callout: default; user-select: auto; }
.yr-actions { display: flex; gap: 10px; width: 100%; max-width: 360px; margin-top: 18px; }
.yr-btn { display: inline-flex; flex: 1; align-items: center; justify-content: center; gap: 6px; height: 46px; border-radius: 12px; font: 700 15px var(--font-b); cursor: pointer; }
.yr-summary > .yr-btn { flex: none; padding-inline: 20px; }
.yr-primary { border: 0; background: var(--tea); color: var(--on-strong); }
.yr-secondary { border: 1px solid var(--line); background: var(--surface); color: var(--ink); }
.yr-replay { display: inline-flex; align-items: center; gap: 4px; margin-top: 6px; padding: 12px; border: 0; background: none; color: var(--ink-60); font: 600 13px var(--font-b); cursor: pointer; }
@media (min-width: 768px) {
  .yr-mobile { display: none; }
}
</style>
