import { prepareOperatorBoxImage } from './operatorBoxImageCapture.js'
import { BATTLE_IMAGE_MAX_PIXELS, battleImageGeometry } from './battleImages.js'

const OPTIONAL_PORTRAIT = 'img[data-battle-optional]'
const PORTRAIT_HOLDER = '[data-battle-portrait]'
const OPTIONAL_PORTRAIT_TIMEOUT_MS = 2000

// 按出图文字加载字体子集；字体服务不可用时退回系统字体，不阻断出图。
// 配队图数据区另用宋体 500，样式表由 BattleImageSheet 挂载时按需加入，克隆文档会一并带上。
function loadExportFonts(element) {
  const fonts = element.ownerDocument.fonts
  if (!fonts?.load) return Promise.resolve()
  const text = element.textContent || '代号鸢 0123456789'
  const faces = ['600 16px "Noto Serif SC"', '900 16px "Noto Serif SC"', '700 16px "Archivo"']
  if (element.classList?.contains('is-team')) faces.push('500 16px "Noto Serif SC"')
  return Promise.all(faces.map(font => fonts.load(font, text))).catch(() => {})
}

async function waitForAssets(element) {
  const cleanups = []
  let timer
  try {
    const images = Array.from(element.querySelectorAll('img'), image => new Promise((resolve, reject) => {
      const optional = image.matches(OPTIONAL_PORTRAIT)
      if (optional && image.hidden) return resolve()
      let portraitTimer
      const cleanup = () => {
        clearTimeout(portraitTimer)
        image.removeEventListener('load', loaded)
        image.removeEventListener('error', failed)
      }
      const loaded = () => {
        if (!image.naturalWidth) return failed()
        cleanup()
        resolve()
      }
      const failed = () => {
        cleanup()
        if (!optional) return reject(new Error('密探图片加载失败，请检查网络后重试。'))
        image.hidden = true
        image.removeAttribute('srcset')
        image.removeAttribute('src')
        resolve()
      }
      if (image.complete) return loaded()
      image.addEventListener('load', loaded)
      image.addEventListener('error', failed)
      if (optional) portraitTimer = setTimeout(failed, OPTIONAL_PORTRAIT_TIMEOUT_MS)
      cleanups.push(cleanup)
    }))
    await Promise.race([
      Promise.all([loadExportFonts(element), element.ownerDocument.fonts?.ready, ...images]),
      new Promise((_, reject) => { timer = setTimeout(() => reject(new Error('图片准备超时，请检查网络后重试。')), 20000) }),
    ])
  } finally { clearTimeout(timer); cleanups.forEach(cleanup => cleanup()) }
}

export async function renderBattleImage(element) {
  await waitForAssets(element)
  const { width, scale } = battleImageGeometry(element)
  const portraits = Array.from(element.querySelectorAll(PORTRAIT_HOLDER), holder => holder.querySelector(`${OPTIONAL_PORTRAIT}:not([hidden])`))
  const { default: html2canvas } = await import('html2canvas')
  const canvas = await html2canvas(element, {
    width, scale, windowWidth: width, scrollX: 0, scrollY: 0,
    backgroundColor: '#fffaf0', useCORS: true, logging: false,
    // html2canvas 会在 onclone 前等待 iframe 加载，因此在回调内再挂入可选立绘。
    ignoreElements: node => node.matches(OPTIONAL_PORTRAIT) || (!element.ownerDocument.head.contains(node) && !node.contains(element) && !element.contains(node)),
    onclone: async (document, cloned) => {
      try {
        cloned.querySelectorAll(PORTRAIT_HOLDER).forEach((holder, index) => {
          const portrait = portraits[index]
          if (portrait) holder.prepend(document.importNode(portrait, false))
        })
        await waitForAssets(cloned)
        const height = Math.max(cloned.scrollHeight, Math.ceil(cloned.getBoundingClientRect().height))
        if (Math.floor(height * scale) * Math.floor(width * scale) > BATTLE_IMAGE_MAX_PIXELS) {
          throw Object.assign(new Error('单段内容过长，请减少该回合的动作或备注后重试。'), { code: 'IMAGE_TOO_TALL' })
        }
        // 竖排名字、立绘渐隐与长命盘缩放沿用密探分享图的导出预处理。
        await prepareOperatorBoxImage(document, cloned)
      } catch (error) {
        document.defaultView.frameElement?.remove()
        throw error
      }
    },
  })
  try {
    return await new Promise((resolve, reject) => canvas.toBlob(blob => blob ? resolve(blob) : reject(new Error('图片生成失败，请重试。')), 'image/png'))
  } finally { canvas.width = canvas.height = 0 }
}
