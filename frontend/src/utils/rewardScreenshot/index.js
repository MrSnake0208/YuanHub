import { checkDimensions, readPixels, withinLimit } from './decode.js'
import { mergeScreenshots, publicImage } from './merge.js'

let idle

function visionError(code) {
  const error = new Error(code)
  error.code = code
  if (code === 'VISION_ABORTED') error.name = 'AbortError'
  return error
}

async function abortable(promise, signal) {
  if (!signal) return promise
  let abort
  const aborted = new Promise((_, reject) => {
    abort = () => reject(visionError('VISION_ABORTED'))
    if (signal.aborted) abort()
    else signal.addEventListener('abort', abort, { once: true })
  })
  try {
    return await Promise.race([promise, aborted])
  } finally {
    signal.removeEventListener('abort', abort)
  }
}

function request(worker, data) {
  return new Promise((resolve, reject) => {
    worker.onmessage = ({ data }) => {
      if (data.type === 'error') reject(visionError(data.code))
      else resolve(data)
    }
    worker.onerror = () => reject(visionError('VISION_WORKER_FAILED'))
    worker.postMessage(data, data.rgba ? [data.rgba.buffer] : [])
  })
}

function createSession() {
  let worker
  try {
    worker = new Worker(new URL('../../workers/rewardVision.worker.js', import.meta.url), { type: 'module' })
  } catch {
    throw visionError('VISION_WORKER_FAILED')
  }
  const ready = request(worker, { type: 'load' }).catch(error => {
    worker.terminate()
    if (idle?.worker === worker) idle = null
    throw error
  })
  return { worker, ready }
}

export async function preloadRewardVision() {
  idle ??= createSession()
  await idle.ready
}

async function decodeOnPage(file, signal) {
  const url = URL.createObjectURL(file)
  const image = new Image()
  const abort = () => image.removeAttribute('src')
  signal?.addEventListener('abort', abort, { once: true })
  try {
    image.src = url
    await image.decode()
    const { naturalWidth: width, naturalHeight: height } = image
    if (!withinLimit(width, height)) return null
    const canvas = document.createElement('canvas')
    canvas.width = width
    canvas.height = height
    return { width, height, rgba: readPixels(canvas, image, width, height) }
  } finally {
    signal?.removeEventListener('abort', abort)
    URL.revokeObjectURL(url)
    abort()
  }
}

async function recognizeFile(file, worker, canDecode, signal) {
  if (!await checkDimensions(file) || signal?.aborted) return null
  if (canDecode) {
    const result = await request(worker, { file })
    if (result.type !== 'fallback') return result
  }
  const pixels = await decodeOnPage(file, signal)
  return pixels && !signal?.aborted && request(worker, pixels)
}

export async function recognizeRewardScreenshots(files, { signal, onProgress } = {}) {
  if (signal?.aborted) throw visionError('VISION_ABORTED')
  const batch = Array.from(files)
  if (!batch.length) return mergeScreenshots([])
  let session = idle ?? createSession()
  idle = null
  const images = []
  let loaded = false
  try {
    let { decode } = await abortable(session.ready, signal)
    loaded = true
    for (const [index, file] of batch.entries()) {
      if (signal?.aborted) throw visionError('VISION_ABORTED')
      const start = performance.now()
      const image = { index, name: file.name, width: 0, height: 0, kind: 'unknown', stamina: null, status: 'decode-failed', cells: [] }
      try {
        const result = await abortable(recognizeFile(file, session.worker, decode, signal), signal)
        if (result?.type === 'result') {
          delete result.type
          Object.assign(image, result)
          for (const cell of image.cells) cell.image = index
        }
      } catch (error) {
        image.code = typeof error.code === 'string' ? error.code : 'VISION_DECODE_FAILED'
        if (image.code === 'VISION_WORKER_FAILED') {
          session.worker.terminate()
          loaded = false
          session = createSession()
          decode = (await abortable(session.ready, signal)).decode
          loaded = true
        }
      }
      if (signal?.aborted) throw visionError('VISION_ABORTED')
      image.ms = Math.round(performance.now() - start)
      images.push(image)
      onProgress?.({ done: images.length, total: batch.length, file, image: publicImage(image) })
    }
    if (signal?.aborted) throw visionError('VISION_ABORTED')
    return mergeScreenshots(images)
  } finally {
    if (!loaded || signal?.aborted || idle) session.worker.terminate()
    else idle = session
  }
}
