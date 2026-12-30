import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { auth } from '../../store/auth.js'
import { request } from '../../api/request.js'
import { createUuid } from '../createUuid.js'
import { TEMPLATE_VERSION } from './version.js'

const preferences = ref(new Map())

function preference(key) {
  if (!key) return null
  try { return localStorage.getItem(key) } catch { return null }
}

export function useScreenshotReports(props) {
  const user = computed(() => String(auth.userInfo?.id || ''))
  const key = computed(() => user.value && 'reward-screenshot:share:' + user.value)
  const allowed = computed(() => preferences.value.get(key.value) === 'yes')
  const pending = shallowRef([])
  const asked = ref(false)
  let controller = new AbortController()
  function cancel() {
    controller.abort()
    controller = new AbortController()
    reset()
  }
  watch([user, () => auth.sessionGeneration, () => props.accountId, () => props.game], cancel, { flush: 'sync' })
  watch(key, value => {
    if (value && !preferences.value.has(value)) preferences.value.set(value, preference(value))
  }, { immediate: true })
  function storage(event) {
    if (!event.key || event.key === key.value) preferences.value.set(key.value, preference(key.value))
  }
  onMounted(() => window.addEventListener('storage', storage))
  onBeforeUnmount(() => {
    cancel()
    window.removeEventListener('storage', storage)
  })

  function setAllowed(value) {
    if (!key.value) return
    const state = value ? 'yes' : 'no'
    preferences.value.set(key.value, state)
    try { localStorage.setItem(key.value, state) } catch { /* 本次会话仍可开关 */ }
    if (value) sendPending()
  }

  async function send(report, manual = false) {
    const account = props.accountId
    const expectedUserId = user.value
    const { signal } = controller
    const active = () => !signal.aborted && account && expectedUserId && !auth.endingSession && (manual || allowed.value)
    if (!active()) return false
    try {
      const body = await encode(report)
      if (!active()) return false
      const receipt = await request('/v1/inventory/reward-screenshots/diagnostics?account_id=' + encodeURIComponent(account), {
        method: 'POST', auth: true, expectedUserId, signal, raw: true, multipart: true, body, refreshOn401: false
      })
      return ['accepted', 'duplicate'].includes(receipt?.status)
    } catch { return false }
  }

  async function sendPending() {
    const batch = pending.value
    pending.value = []
    const { signal } = controller
    for (const report of batch) {
      if (signal.aborted || !allowed.value) break
      await send(report)
    }
  }
  function saved(reports) {
    if (!reports.length || !key.value) return
    if (allowed.value) {
      pending.value = reports
      void sendPending()
    } else if (preferences.value.get(key.value) == null) {
      pending.value = reports
      asked.value = true
    }
  }
  function reset() {
    pending.value = []
    asked.value = false
  }
  return { allowed, setAllowed, asked, saved, reset, sendFailure: image => send({ image, cells: [] }, true) }
}

export function isUnrecognizedReward(cell) {
  return !cell.repeat && cell.state === 'unknown' && (cell.unknownHeart || cell.unknownItem)
}

export function problemReports(images, cells, amount) {
  const grouped = new Map()
  const reports = new Map()
  for (const cell of cells) {
    if (!cell.eligible) continue
    const key = cell.entityType + ':' + cell.id
    if (!grouped.has(key)) grouped.set(key, [])
    grouped.get(key).push(cell)
  }
  for (const cell of cells) {
    if (cell.state === 'clipped') continue
    let problem
    if (isUnrecognizedReward(cell)) {
      problem = { code: cell.unknownHeart ? 'reward_unknown_heart' : 'reward_unknown_item', count: cell.readCount ?? undefined }
    } else if (cell.eligible) {
      const key = cell.entityType + ':' + cell.id
      const peers = grouped.get(key)
      const final = amount(key)
      if (cell.state === 'no-count') {
        problem = { code: 'reward_count_blank', final_count: final ? (peers.length === 1 ? final : cell.fixed || undefined) : undefined }
      } else {
        // 同名多格只有全部未记入时才能确定每格的最终数量。
        if (final == null || final === cell.count || (final !== 0 && peers.length !== 1)) continue
        problem = { code: 'reward_count_changed', count: cell.count, final_count: final }
      }
      problem.entity_id = cell.id
      problem.name = cell.name
    } else continue
    if (!reports.has(cell.image)) reports.set(cell.image, { image: images[cell.image], cells: [] })
    reports.get(cell.image).cells.push({ cell, problem })
  }
  return [...reports.values()]
}

async function decoded(file) {
  const img = new Image()
  const url = URL.createObjectURL(file)
  try {
    img.src = url
    await img.decode()
    return img
  } finally { URL.revokeObjectURL(url) }
}

export async function canReportFailure(file) {
  try {
    const img = await decoded(file)
    return img.naturalWidth > 0 && img.naturalHeight > 0 && Math.max(img.naturalWidth, img.naturalHeight) <= 65535
  } catch { return false }
}

function box(cell, left, sx, sy, w, h) {
  const x = Math.max(0, Math.floor((cell.x - left - cell.r) * sx))
  const y = Math.max(0, Math.floor((cell.y - cell.r) * sy))
  return [x, y, Math.min(w, Math.ceil((cell.x - left + cell.r) * sx)) - x,
    Math.min(h, Math.ceil((cell.y + cell.r) * sy)) - y]
}

async function encode({ image, cells }) {
  const img = await decoded(image.file)
  const ow = img.naturalWidth, oh = img.naturalHeight
  const whole = image.status !== 'ok'
  const { left, width } = whole ? { left: 0, width: ow } : image.window
  if (!whole && (ow !== image.width || oh !== image.height || left < 0 || width <= 0 || left + width > ow)) throw new Error()
  const canvas = document.createElement('canvas')
  try {
    const maxScale = Math.min(1, 4096 / width, 4096 / oh, Math.sqrt(4194304 / (width * oh)))
    for (let scale = maxScale; scale > maxScale * .05; scale *= .8) {
      const w = canvas.width = Math.max(1, Math.floor(width * scale))
      const h = canvas.height = Math.max(1, Math.floor(oh * scale))
      canvas.getContext('2d').drawImage(img, left, 0, width, oh, 0, 0, w, h)
      for (const quality of [.92, .83, .72, .6, .48]) {
        const jpeg = await new Promise(resolve => canvas.toBlob(resolve, 'image/jpeg', quality))
        if (!jpeg || jpeg.type !== 'image/jpeg' || jpeg.size > 524288) continue
        const reward = {
          version: TEMPLATE_VERSION, source: whole ? 'unknown' : image.kind,
          original: [ow, oh], crop: [left, 0, width, oh], size: [w, h],
          failure: whole ? image.status : undefined,
          cells: cells.map(({ cell, problem }) => ({
            ...problem, row: cell.row, col: cell.col, box: box(cell, left, w / width, h / oh, w, h),
            score: Math.min(1, Math.max(0, cell.score))
          }))
        }
        const packet = { schema_version: 1, feature: 'reward_screenshot', event_id: createUuid(), occurred_at: new Date().toISOString(), reward }
        const body = new FormData()
        body.append('manifest', new Blob([JSON.stringify(packet)], { type: 'application/json' }))
        body.append('files', jpeg)
        return body
      }
    }
    throw new Error()
  } finally { canvas.width = canvas.height = 0 }
}
