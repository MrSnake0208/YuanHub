import { ref, shallowRef } from 'vue'
import { tryNextItemIcon } from '../store/itemCatalog.js'

export const sharePatternUrl = import.meta.env.BASE_URL + 'maayuan/maayuan-pattern.webp'
const outputWidth = 1080
export const maxHeight = 16384
const maxArea = 16000000

function checkActive(signal) {
  if (signal.aborted) throw new DOMException('已取消', 'AbortError')
}

// 离屏图及其克隆由导出流程依次解码，避免首个 error 事件提前终止整张海报。
async function decodeImage(img, signal) {
  for (;;) {
    checkActive(signal)
    try {
      await img.decode()
      return
    } catch (error) {
      if (!img.hasAttribute('data-item-icon') || !tryNextItemIcon(img)) throw error
    }
  }
}

async function prepareSheet(root, signal) {
  checkActive(signal)
  const fonts = root.ownerDocument.fonts
  const text = [...new Set(root.textContent)].join('')
  // 平铺背景不在 img 列表内，和页脚标志一起等到解码完成。
  const pattern = new Image()
  pattern.src = sharePatternUrl
  const images = [pattern, ...root.querySelectorAll('img')].map(async img => {
    const isAvatar = img.matches('.share-avatar img')
    try {
      await decodeImage(img, signal)
      // html2canvas 不支持 object-fit，按头像框居中裁切非方形图片。
      if (isAvatar && img.naturalWidth !== img.naturalHeight) {
        if (img.naturalWidth > img.naturalHeight) img.style.width = 'auto'
        else img.style.height = 'auto'
      }
    } catch {
      if (!isAvatar) throw new Error('装饰图片加载失败，请检查网络后重试')
      img.replaceWith(Array.from(img.alt || '?')[0])
    }
  })
  const faces = ['700 16px "Noto Serif SC"', '900 16px "Noto Serif SC"', '700 16px "Archivo"', '800 16px "Archivo"']
  let timer, cancel
  try {
    await Promise.race([
      Promise.all([...images, ...faces.map(face => fonts?.load(face, text)), fonts?.ready]),
      new Promise((_, reject) => {
        cancel = () => reject(signal.reason)
        signal.addEventListener('abort', cancel, { once: true })
        timer = setTimeout(() => reject(new Error('图片准备超时，请检查网络后重试')), 20000)
      }),
    ])
    checkActive(signal)
  } finally {
    clearTimeout(timer)
    signal.removeEventListener('abort', cancel)
  }
}

function sheetHeight(root) {
  return Math.ceil(root.getBoundingClientRect().height)
}

function fitsCanvas(width, height) {
  return height <= maxHeight && width * height <= maxArea
}

export async function renderShareImage(root, signal, { layoutWidth = 540, fit, tooLong = '图片尺寸过大，请重试' } = {}) {
  const [{ default: html2canvas }] = await Promise.all([import('html2canvas'), prepareSheet(root, signal)])
  checkActive(signal)
  const pixelHeight = (height, width) => Math.ceil(height * width / layoutWidth)
  if (fit) await fit(() => fitsCanvas(outputWidth, pixelHeight(sheetHeight(root), outputWidth)))
  checkActive(signal)

  const canvas = document.createElement('canvas')
  let frame
  const releaseCanvas = () => { canvas.width = canvas.height = 0 }
  signal.addEventListener('abort', releaseCanvas, { once: true })
  try {
    const height = sheetHeight(root)
    if (height <= 0) throw new Error('未能读取图片尺寸，请重试')
    if (height > maxHeight) throw new Error(tooLong)
    // 先确定整数输出宽度，按向上取整后的实际像素高度约束面积。
    let width = outputWidth
    if (!fit && !fitsCanvas(width, pixelHeight(height, width))) throw new Error(tooLong)
    while (width > layoutWidth && !fitsCanvas(width, pixelHeight(height, width))) width--
    await html2canvas(root, {
      canvas, width: layoutWidth, scale: width / layoutWidth, useCORS: true, logging: false,
      windowWidth: outputWidth, scrollX: 0, scrollY: 0, backgroundColor: '#F6EDD0',
      ignoreElements: node => !root.ownerDocument.head.contains(node) && !node.contains(root) && !root.contains(node),
      onclone: async (doc, cloned) => {
        frame = doc.defaultView.frameElement
        await prepareSheet(cloned, signal)
        const pixels = pixelHeight(sheetHeight(cloned), width)
        if (!fitsCanvas(width, pixels)) throw new Error(tooLong)
        canvas.width = width
        canvas.height = pixels
      },
    })
    checkActive(signal)
    const blob = await new Promise(resolve => canvas.toBlob(resolve, 'image/png'))
    if (!blob) throw new Error('图片生成失败，请重试或改用手动截图')
    return { blob, width, height: canvas.height }
  } finally {
    signal.removeEventListener('abort', releaseCanvas)
    releaseCanvas()
    frame?.remove()
  }
}

export function useShareImage(filename) {
  const previewUrl = ref('')
  const shareFile = shallowRef(null)
  function releaseImage() {
    if (previewUrl.value) URL.revokeObjectURL(previewUrl.value)
    previewUrl.value = ''
    shareFile.value = null
  }
  function preview(blob) {
    releaseImage()
    previewUrl.value = URL.createObjectURL(blob)
    shareFile.value = supportedFile(blob)
  }
  function supportedFile(blob) {
    try {
      if (!navigator.share || !navigator.canShare) return null
      const file = new File([blob], filename(), { type: 'image/png' })
      return navigator.canShare({ files: [file] }) ? file : null
    } catch { return null }
  }
  async function share() {
    const file = shareFile.value
    if (!file) return
    try {
      await navigator.share({ files: [file] })
    } catch (error) {
      if (error?.name !== 'AbortError' && shareFile.value === file) shareFile.value = null
    }
  }
  function download() {
    if (!previewUrl.value) return
    const link = document.createElement('a')
    link.href = previewUrl.value
    link.download = filename()
    document.body.appendChild(link)
    try { link.click() } finally { link.remove() }
  }
  return { previewUrl, shareFile, preview, releaseImage, share, download }
}
