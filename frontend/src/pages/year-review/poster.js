import { nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { readItemCatalog, useItemCatalog } from '@/store/itemCatalog.js'
import { renderShareImage, useShareImage } from '@/utils/shareImage.js'

const tooLong = '分享图过长，暂时无法保存为一张图'
const posterMessages = new Set([
  tooLong, '装饰图片加载失败，请检查网络后重试', '图片准备超时，请检查网络后重试',
  '分享图字体加载失败，请检查网络后重试。', '未能读取图片尺寸，请重试', '图片生成失败，请重试或改用手动截图',
])

// 只在同一层找分隔符，跳过 rgb()、嵌套混色等内部的逗号和括号。
function delimiter(value, start, token) {
  let depth = 0
  for (let i = start; i < value.length; i++) {
    if (!depth && value[i] === token) return i
    if (value[i] === '(') depth++
    if (value[i] === ')') depth--
  }
  throw new Error('无法解析分享图颜色：' + value)
}

function channels(color) {
  if (color === 'transparent') return [0, 0, 0, 0]
  const match = /^(rgba?\(|color\(srgb\s+)([^()]+)\)$/i.exec(color)
  if (!match) return null
  const parts = match[2].trim().split(/[\s,/]+/)
  const scale = /^color/i.test(match[1]) ? 255 : 1
  return parts.map((part, i) => {
    const n = parseFloat(part)
    if (part.endsWith('%')) return n / 100 * (i === 3 ? 1 : 255)
    return i === 3 ? n : n * scale
  })
}

// 部分内核连独立的 color 属性也保留混色表达式。按预乘透明度混合，
// 让与 transparent 混合的 1% 渐隐终点仍保留原色。
function mixSrgb(color, resolve) {
  const start = /^color-mix\(\s*in\s+srgb\s*,/i.exec(color)?.[0].length
  if (!start) throw new Error('无法转换分享图颜色：' + color)
  const comma = delimiter(color, start, ',')
  const stop = value => {
    const weight = /\s+([\d.]+)%$/.exec(value)
    const [r, g, b, alpha = 1] = resolve(weight ? value.slice(0, weight.index) : value)
    return { rgb: [r, g, b], alpha, weight: weight ? Number(weight[1]) / 100 : null }
  }
  const a = stop(color.slice(start, comma).trim())
  const b = stop(color.slice(comma + 1, -1).trim())
  const weight = a.weight ?? (b.weight === null ? .5 : 1 - b.weight)
  const left = a.alpha * weight
  const right = b.alpha * (1 - weight)
  const alpha = left + right
  if (!alpha) return [0, 0, 0, 0]
  return [...a.rgb.map((n, i) => (n * left + b.rgb[i] * right) / alpha), alpha]
}

function replaceColors(value, resolve) {
  const pattern = /\b(?:color-mix\(|color\(srgb\s)/gi
  let result = '', offset = 0, match
  while ((match = pattern.exec(value))) {
    const end = delimiter(value, pattern.lastIndex, ')') + 1
    const [r, g, b, alpha = 1] = resolve(value.slice(match.index, end))
    result += value.slice(offset, match.index) + `rgba(${Math.round(r)},${Math.round(g)},${Math.round(b)},${alpha})`
    offset = pattern.lastIndex = end
  }
  return result + value.slice(offset)
}

// html2canvas 1.x 的 CSSParsedDeclaration 无法解析 color-mix() 和 color(srgb …)。
export function preparePosterColors(root) {
  const properties = [
    'color', 'backgroundColor', 'backgroundImage', 'listStyleImage', 'boxShadow',
    'borderTopColor', 'borderRightColor', 'borderBottomColor', 'borderLeftColor',
    'textShadow', 'textDecorationColor', 'webkitTextStrokeColor',
  ]
  const changes = []
  for (const node of [root, ...root.querySelectorAll('*')]) {
    const style = getComputedStyle(node)
    for (const key of properties) {
      const value = style[key]
      if (value && /color-mix\(|color\(srgb\s/i.test(value)) changes.push({ node, key, value })
    }
  }
  if (!changes.length) return
  const probe = root.ownerDocument.createElement('span')
  probe.style.display = 'none'
  const cache = new Map()
  function resolve(color) {
    if (cache.has(color)) return cache.get(color)
    let rgba = channels(color)
    if (!rgba) {
      probe.style.color = ''
      probe.style.color = color
      rgba = probe.style.color && channels(getComputedStyle(probe).color)
      if (!rgba) rgba = mixSrgb(color, resolve)
    }
    cache.set(color, rgba)
    return rgba
  }
  root.append(probe)
  try {
    for (const change of changes) change.value = replaceColors(change.value, resolve)
  } finally {
    probe.remove()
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
      const { blob } = await renderShareImage(root, signal, { tooLong })
      if (!signal.aborted) preview(blob)
    } catch (reason) {
      if (signal.aborted) return
      console.error('[year-review] poster render failed', reason)
      error.value = posterMessages.has(reason?.message) ? reason.message : '分享图生成失败，请重试'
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
