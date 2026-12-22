import { nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { readItemCatalog, useItemCatalog } from '@/store/itemCatalog.js'
import { renderShareImage, useShareImage } from '@/utils/shareImage.js'

// html2canvas 1.x 不认识浏览器为 color-mix(in srgb, …) 生成的 color(srgb …)。
// 只转换离屏海报的计算样式，保持站内 token 的颜色和透明度。
export function preparePosterColors(root) {
  const properties = ['color', 'backgroundColor', 'backgroundImage', 'borderTopColor', 'borderRightColor', 'borderBottomColor', 'borderLeftColor', 'boxShadow']
  const changes = []
  for (const node of [root, ...root.querySelectorAll('*')]) {
    const style = getComputedStyle(node)
    for (const key of properties) {
      if (!style[key].includes('color(srgb ')) continue
      const value = style[key].replace(/color\(srgb ([\d.e-]+) ([\d.e-]+) ([\d.e-]+)(?: \/ ([\d.e-]+))?\)/g, (_, r, g, b, a) => {
        const rgb = [r, g, b].map(n => Math.round(n * 255))
        return `rgba(${rgb.join(',')},${a ?? 1})`
      })
      changes.push({ node, key, value })
    }
  }
  for (const { node, key, value } of changes) node.style[key] = value
}

export function useYearPoster(model, page) {
  const sheet = ref(null)
  const height = ref(0)
  const error = ref('')
  const generating = ref(false)
  const { previewUrl, shareFile, preview, releaseImage, share, download } = useShareImage(
    () => 'YuanHub-' + model.value.year + '-年度回顾.png',
  )
  let operation

  function clear() {
    operation?.abort()
    releaseImage()
    generating.value = false
    height.value = 0
    error.value = ''
  }

  async function generate() {
    if (generating.value || previewUrl.value) return
    error.value = ''
    generating.value = true
    operation = new AbortController()
    const { signal } = operation
    try {
      await nextTick()
      if (signal.aborted) return
      const root = sheet.value.posterRoot
      // 先按这一份数据的排版占位，导出前后保持同一个外框。
      height.value ||= root.offsetHeight
      if (model.value.coin && !useItemCatalog().catalogSnapshot.value) {
        await readItemCatalog().catch(() => {})
        await nextTick()
      }
      if (signal.aborted) return
      preparePosterColors(root)
      const { blob } = await renderShareImage(root, signal, { tooLong: '分享图过长，暂时无法保存为一张图' })
      if (!signal.aborted) preview(blob)
    } catch (reason) {
      if (signal.aborted) return
      console.error('[year-review] poster render failed', reason)
      error.value = reason?.name === 'Error' && reason.message || '分享图生成失败，请重试'
    } finally {
      if (!signal.aborted) generating.value = false
    }
  }

  function previewFailed() {
    releaseImage()
    error.value = '分享图预览失败，请重试'
  }

  watch(model, clear, { flush: 'sync' })
  watch(page, current => {
    if (current?.key === 'share' && !error.value) void generate()
  })
  onBeforeUnmount(clear)
  return { sheet, height, error, generating, previewUrl, shareFile, generate, previewFailed, share, download }
}
