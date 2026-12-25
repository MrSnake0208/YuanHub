import { recognizePixels } from '../utils/rewardScreenshot/core.js'
import { loadTemplates } from '../utils/rewardScreenshot/icons.js'
import { TEMPLATE_VERSION } from '../utils/rewardScreenshot/version.js'
import { readPixels, withinLimit } from '../utils/rewardScreenshot/decode.js'

let templates

async function decode(file) {
  // 保留原始通道值，避免广色域转换改变淡出行的笔画对比度。
  const bitmap = await createImageBitmap(file, { colorSpaceConversion: 'none' })
  try {
    const { width, height } = bitmap
    if (!withinLimit(width, height)) return null
    const rgba = readPixels(new OffscreenCanvas(width, height), bitmap, width, height)
    return { rgba, width, height }
  } finally {
    bitmap.close()
  }
}

function fingerprint(rgba) {
  const pixels = new Uint32Array(rgba.buffer, rgba.byteOffset, rgba.length / 4)
  let a = 0, b = 0
  for (const pixel of pixels) {
    a = Math.imul(a ^ pixel, 16777619)
    b = Math.imul(b + pixel, 31)
  }
  return a + '/' + b
}

self.onmessage = async ({ data }) => {
  if (data.type === 'load') {
    try {
      const response = await fetch(import.meta.env.BASE_URL + `reward-vision/${TEMPLATE_VERSION}.bin`)
      if (!response.ok) throw new Error()
      templates = loadTemplates(new Uint8Array(await response.arrayBuffer()))
      self.postMessage({ type: 'ready', decode: typeof createImageBitmap === 'function' && typeof OffscreenCanvas === 'function' })
    } catch {
      self.postMessage({ type: 'error', code: 'VISION_LOAD_FAILED' })
    }
    return
  }

  let pixels = data
  if (data.file) {
    try {
      pixels = await decode(data.file)
    } catch {
      self.postMessage({ type: 'fallback' })
      return
    }
  }
  if (!pixels) {
    self.postMessage({ type: 'decode-failed' })
    return
  }
  try {
    const { rgba, width, height } = pixels
    const result = recognizePixels(rgba, width, height, templates)
    self.postMessage({ type: 'result', width, height, fingerprint: fingerprint(rgba), ...result })
  } catch {
    self.postMessage({ type: 'error', code: 'VISION_RECOGNITION_FAILED' })
  }
}
