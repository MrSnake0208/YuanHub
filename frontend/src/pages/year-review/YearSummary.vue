<template>
  <div class="yr-summary" role="region" aria-label="海报预览与分享">
    <template v-if="previewUrl">
      <div class="yr-poster-wrap yr-in" style="--i:1">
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
          <YearPoster ref="sheet" :key="attempt" :data="snapshot" :year="data.year" :cutoff="data.cutoff" :game="data.game" />
        </div>
      </Teleport>
    </template>
    <button type="button" class="yr-replay yr-in" style="--i:3" @click="$emit('replay')"><RotateCcw :size="14" aria-hidden="true" />从头再看</button>
  </div>
</template>

<script setup>
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { readItemCatalog, useItemCatalog } from '@/store/itemCatalog.js'
import { Download, RotateCcw, Share2 } from '@lucide/vue'
import { renderShareImage, useShareImage } from '@/utils/shareImage.js'
import { posterSnapshot, preparePosterColors } from './poster.js'
import YearPoster from './YearPoster.vue'

const props = defineProps({ data: { type: Object, required: true } })
defineEmits(['replay'])
const snapshot = posterSnapshot(props.data)
const sheet = ref(null)
const attempt = ref(0)
const error = ref('')
const { previewUrl, shareFile, preview, releaseImage, share, download } = useShareImage(() => 'YuanHub-' + props.data.year + '-年度回顾.png')
let operation
async function generate() {
  operation?.abort()
  releaseImage()
  error.value = ''
  attempt.value++
  operation = new AbortController()
  const { signal } = operation
  try {
    if (!useItemCatalog().catalogSnapshot.value) await readItemCatalog().catch(() => {})
    await nextTick()
    if (signal.aborted) return
    const root = sheet.value.posterRoot
    preparePosterColors(root)
    const result = await renderShareImage(root, signal, { tooLong: '海报过长，暂时无法保存为一张图' })
    if (signal.aborted) return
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
onMounted(generate)
onBeforeUnmount(() => {
  operation?.abort()
  releaseImage()
})
</script>

<style scoped>
.yr-render { position: fixed; top: 0; left: -10000px; width: 540px; pointer-events: none; }
.yr-summary { display: flex; flex: none; width: 100%; flex-direction: column; align-items: center; min-height: 0; }
.yr-poster-wrap { flex: none; width: 100%; max-width: 540px; overflow: hidden; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 10px 30px color-mix(in srgb, var(--ink) 12%, transparent); }
.yr-poster-wrap img { display: block; width: 100%; height: auto; -webkit-touch-callout: default; user-select: auto; }
.yr-actions { position: sticky; bottom: 0; z-index: 1; display: flex; gap: 10px; width: 100%; max-width: 360px; margin-top: 18px; }
.yr-btn { display: inline-flex; flex: 1; align-items: center; justify-content: center; gap: 6px; height: 46px; border-radius: 12px; font: 700 15px var(--font-b); cursor: pointer; }
.yr-summary > .yr-btn { flex: none; padding-inline: 20px; }
.yr-primary { border: 0; background: var(--tea); color: var(--on-strong); }
.yr-secondary { border: 1px solid var(--line); background: var(--surface); color: var(--ink); }
.yr-replay { display: inline-flex; align-items: center; gap: 4px; margin-top: 6px; padding: 12px; border: 0; background: none; color: var(--ink-60); font: 600 13px var(--font-b); cursor: pointer; }
@media (min-width: 768px) {
  .yr-mobile { display: none; }
}
</style>
