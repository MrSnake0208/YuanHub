import { computed, watch } from 'vue'
import { auth } from '@/store/auth.js'

const limit = 50 * 1024 * 1024
const images = new Map()
const pending = new Map()
let bytes = 0

const userId = computed(() => auth.isLoggedIn && !auth.endingSession && !auth.refreshRejected
  ? String(auth.userInfo?.id || '').trim()
  : '')
export const privateImageSession = [userId, () => auth.sessionGeneration]

watch(privateImageSession, () => {
  images.clear()
  pending.clear()
  bytes = 0
}, { flush: 'sync' })

function imageKey(category, objectId, imageId) {
  return JSON.stringify([userId.value, category, objectId, imageId])
}

function removeImage(key) {
  const blob = images.get(key)
  if (!blob) return
  bytes -= blob.size
  images.delete(key)
}

export function discardPrivateImage(category, objectId, imageId) {
  const key = imageKey(category, objectId, imageId)
  pending.delete(key)
  removeImage(key)
}

export async function getPrivateImage(category, objectId, imageId, download, authorize) {
  if (!userId.value) return download(authorize && await authorize())

  const key = imageKey(category, objectId, imageId)
  if (pending.has(key)) return pending.get(key)

  const request = Promise.resolve(authorize?.()).then(async grant => {
    if (pending.get(key) !== request) throw new Error('登录状态已变化')
    const cached = images.get(key)
    if (cached) {
      images.delete(key)
      images.set(key, cached)
      return cached
    }
    const blob = await download(grant)
    if (pending.get(key) !== request) throw new Error('图片请求已失效')
    // 签名直链只交给本次调用者。
    if (!(blob instanceof Blob) || !blob.size || blob.size > limit) return blob
    while (bytes + blob.size > limit) removeImage(images.keys().next().value)
    images.set(key, blob)
    bytes += blob.size
    return blob
  }).finally(() => {
    if (pending.get(key) === request) pending.delete(key)
  })
  pending.set(key, request)
  return request
}
