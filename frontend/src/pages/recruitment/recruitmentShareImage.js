import { nextTick } from 'vue'
import { avatarUrl } from '@/api/request.js'
import { normalizeRecruitmentPoolType, recruitmentPoolDateLabel, recruitmentPoolType } from '@/data/recruitmentPoolTypes.js'
import { resolveOperatorPortrait } from '@/utils/operatorPortrait.js'
import { poolAgentOptions, recruitmentPoolCatalog, resolveRecruitmentAgent } from './rules.js'

function portrait(agent) {
  const path = agent.avatar || agent.avatar_url
  if (!path) return resolveOperatorPortrait(agent.operator_id || agent.id, agent)
  return path.startsWith('/assets/') ? path : avatarUrl(path)
}

// 只挑选出图所需的字段，金序号按保存顺序计算后再反转。
export function recruitmentShareSnapshot(pool, stats, catalog, agents, records) {
  const definition = recruitmentPoolCatalog(pool, catalog) || pool.mapped_snapshot || pool.snapshot
  const options = poolAgentOptions(pool, catalog, agents)
  const byId = new Map(options.map(agent => [agent.id, agent]))
  const upAgents = options.filter(agent => agent.poolSlot).map(agent =>
    Object.freeze({ id: agent.id, name: agent.name || agent.id, avatar: portrait(agent) }))
  let gold = 0
  const rows = records.map(event => {
    const snapshot = event.agent_snapshot
    const agent = byId.get(snapshot.agent_id) || resolveRecruitmentAgent(event, pool, catalog, agents)
    const rarity = Number(snapshot.rarity ?? agent.rarity) || 5
    return Object.freeze({
      event_id: event.event_id, name: agent.name || snapshot.name || snapshot.agent_id,
      avatar: portrait(agent), rarity, four_star: rarity === 4, gold_order: rarity === 4 ? null : ++gold,
      pull_span: event.pull_span ?? '', up_status: event.up_status,
    })
  }).reverse()
  const permanent = normalizeRecruitmentPoolType(definition.pool_type) === 'permanent'
  const showUp = !permanent && stats.pity_status !== 'not_applicable' &&
    (stats.pity_status === 'inferred' || stats.pity_status === 'no_samples' || upAgents.length > 0)
  return Object.freeze({
    pool: Object.freeze({
      name: definition.name || pool.mapped_snapshot?.name || pool.snapshot.name,
      type: recruitmentPoolType(definition.pool_type).label,
      dateLabel: recruitmentPoolDateLabel(definition), showUp,
      upAgents: Object.freeze(showUp ? upAgents : []),
    }),
    summary: Object.freeze({
      progress: Number.isInteger(pool.progress) && pool.progress >= 0 && pool.progress < 40 ? pool.progress : null,
      known_total_pulls: stats.known_total_pulls, four_star_count: stats.four_star_count,
      gold_count: stats.four_star_count == null ? null : stats.event_count - stats.four_star_count,
      average_gold_pulls: stats.average_gold_pulls?.toFixed(1),
      total_up_rate: stats.total_up_rate, small_pity_win_rate: stats.small_pity_win_rate,
      guaranteed_gold_count: stats.guaranteed_gold_count,
    }),
    rows: Object.freeze(rows),
    generatedAt: new Date().toLocaleDateString('sv-SE'),
  })
}

const layoutWidth = 540
const maxHeight = 16384
const maxArea = 16000000
const tooLong = '记录过多，请改用密探视图或手动截图'

// 仅按最密档头像本身的高度预排除必然超限的情况，避免挂载数万张头像。
export function checkShareSize(view, count) {
  const minimum = view === 'progress' ? Math.ceil(count / 3) * 32 : Math.ceil(count / 10) * 40
  if (minimum > maxHeight) throw new Error(tooLong)
}

function checkActive(signal) {
  if (signal.aborted) throw new DOMException('已取消', 'AbortError')
}

async function prepareSheet(root, signal) {
  checkActive(signal)
  const fonts = root.ownerDocument.fonts
  const text = [...new Set(root.textContent)].join('')
  const images = Array.from(root.querySelectorAll('img'), async img => {
    try {
      await img.decode()
      // html2canvas 不支持 object-fit，按头像框居中裁切非方形图片。
      if (img.alt && img.naturalWidth !== img.naturalHeight) {
        if (img.naturalWidth > img.naturalHeight) img.style.width = 'auto'
        else img.style.height = 'auto'
      }
    } catch {
      if (!img.alt) throw new Error('装饰图片加载失败，请检查网络后重试')
      img.replaceWith(Array.from(img.alt)[0])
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

export async function renderRecruitmentShare(root, view, columns, signal) {
  const [{ default: html2canvas }] = await Promise.all([import('html2canvas'), prepareSheet(root, signal)])
  checkActive(signal)
  for (const count of view === 'progress' ? [1, 2, 3] : [5, 8, 10]) {
    columns.value = count
    await nextTick()
    checkActive(signal)
    const height = sheetHeight(root)
    if (fitsCanvas(layoutWidth * 2, height * 2)) break
  }

  const canvas = document.createElement('canvas')
  let frame
  const releaseCanvas = () => { canvas.width = canvas.height = 0 }
  signal.addEventListener('abort', releaseCanvas, { once: true })
  try {
    const height = sheetHeight(root)
    if (height <= 0) throw new Error('未能读取图片尺寸，请重试')
    if (height > maxHeight) throw new Error(tooLong)
    // 先确定整数输出宽度，按向上取整后的实际像素高度约束面积。
    let width = layoutWidth * 2
    while (width > layoutWidth && !fitsCanvas(width, Math.ceil(height * width / layoutWidth))) width--
    await html2canvas(root, {
      canvas, width: layoutWidth, scale: width / layoutWidth, useCORS: true, logging: false,
      windowWidth: 1080, scrollX: 0, scrollY: 0, backgroundColor: '#f8f3e8',
      ignoreElements: node => !root.ownerDocument.head.contains(node) && !node.contains(root) && !root.contains(node),
      onclone: async (doc, cloned) => {
        frame = doc.defaultView.frameElement
        await prepareSheet(cloned, signal)
        const pixels = Math.ceil(sheetHeight(cloned) * width / layoutWidth)
        if (!fitsCanvas(width, pixels)) throw new Error(tooLong)
        canvas.width = width
        canvas.height = pixels
      },
    })
    checkActive(signal)
    const blob = await new Promise(resolve => canvas.toBlob(resolve, 'image/png'))
    if (!blob) throw new Error('图片生成失败，请重试或改用手动截图')
    return { blob, width }
  } finally {
    signal.removeEventListener('abort', releaseCanvas)
    releaseCanvas()
    frame?.remove()
  }
}
