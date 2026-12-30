import { readCount } from './digits.js'
import { matchIcon } from './icons.js'
import { grid, resize } from './grid.js'
import { locateWindows } from './locate.js'
import { BOWL_WIDTH, findBowl, readStamina } from './stamina.js'

// 仅在合并时核对未收录图标，特征不进入公开结果。
function signature(frame, x, y) {
  const colors = []
  for (let j = -24; j <= 24; j += 8) {
    for (let i = -24; i <= 24; i += 8) {
      const p = ((y + j) * frame.width + x + i) * 3
      for (let c = 0; c < 3; c++) colors.push(frame.rgb[p + c])
    }
  }
  return colors
}

function identify(frame, layout, templates) {
  const cells = []
  for (const [row, line] of layout.rows.entries()) {
    const clipped = line.cells.filter(c => c.top < .3 || c.bottom < .3).length > line.cells.length / 2
    for (const { x, y, col } of line.cells) {
      const match = matchIcon(frame, templates.icons, x, y)
      cells.push({
        row, col, x, y, r: 49, id: null, name: null, entityType: null,
        ...match, clipped, base: !!line.base
      })
    }
  }
  // 仅用原有高置信匹配选择缩放和窗口，补认格保留真实分数。
  const scores = cells.filter(c => c.id && c.score >= .9).map(c => c.score).sort((a, b) => a - b)
  const n = scores.length
  const median = n ? (scores[n >> 1] + scores[(n - 1) >> 1]) / 2 : 0
  return { frame, cells, median, layoutScore: layout.score, kind: layout.kind, score: scores.reduce((a, b) => a + b, 0) }
}

function captureStamina(result, frame, bowl, templates, offset = 0) {
  result.bowl = { x: offset + bowl.x / frame.scale, y: bowl.y / frame.scale, width: BOWL_WIDTH / frame.scale }
  result.stamina = readStamina(frame, bowl, templates.staminaDigits)
}

function recognizeWindow(rgba, width, height, templates, offset = 0, span = width) {
  const left = Math.max(0, offset)
  const window = { left, width: Math.min(width, offset + span) - left }
  const empty = status => ({ status, kind: 'unknown', cells: [], window, score: 0, median: 0 })
  const scale = 720 / span
  if (98 / scale < 60) return empty('too-small')
  const initial = resize(rgba, width, height, scale, offset, span)
  const layout = grid(initial)
  let best = identify(initial, layout, templates)
  if (best.median < .955) {
    const ratios = [initial.height / 1280, .81, .91, .75, .68, .6, .86, .95, 1.04, 1.08].filter(r => r >= .6 && r <= 1.08 && r !== 1)
    const options = ratios.map(ratio => ({ ratio, score: grid(initial, ratio).score })).sort((a, b) => b.score - a.score)
    for (const { ratio, score } of options.slice(0, 2)) {
      if (score < Math.max(1, layout.score * .65)) break
      if (98 * ratio / scale < 60) {
        if (!best.score) return empty('too-small')
        break
      }
      const frame = resize(rgba, width, height, scale / ratio, offset, span)
      const result = identify(frame, grid(frame), templates)
      if (result.score > best.score || (!best.score && result.layoutScore > best.layoutScore)) best = result
      if (best.median >= .955) break
    }
  }
  if (!best.score && best.layoutScore < 3.5) return empty('no-reward')
  const { frame, kind, cells, score, median } = best
  if (span === width && frame.scale > scale) {
    window.width = Math.round(720 / frame.scale)
    window.left = Math.round((width - window.width) / 2)
  }
  const incomplete = new Set()
  for (const cell of cells) {
    const count = readCount(frame, cell.x, cell.y, templates.digits)
    cell.count = cell.id ? count : null
    if (!cell.id) {
      cell.signature = signature(frame, cell.x, cell.y)
      cell.label = count
      if (cell.base) delete cell.unknownHeart
      else if (cell.unknownHeart || cell.score >= .68) {
        if (!cell.unknownHeart) cell.unknownItem = true
        cell.readCount = count
      }
    }
    if (cell.count === null) incomplete.add(cell.row)
    cell.x = offset + cell.x / frame.scale
    cell.y /= frame.scale
    cell.r /= frame.scale
  }
  for (const cell of cells) {
    cell.clipped = cell.clipped && incomplete.has(cell.row)
    cell.state = cell.clipped ? 'clipped' : !cell.id ? 'unknown' : cell.count === null ? 'no-count' : 'ok'
  }
  const result = { status: 'ok', kind, cells, window, score, median }
  if (kind === 'dispatch') {
    const bowl = findBowl(frame, templates.bowl)
    if (bowl) captureStamina(result, frame, bowl, templates, offset)
    else if (offset < 0 || offset + span > width) result.retryScale = frame.scale
  }
  return result
}

function selectWindow(rgba, width, height, templates) {
  const full = () => recognizeWindow(rgba, width, height, templates)
  if (width * 98 / 720 < 60) return full()
  let initial = height / width >= 1.9 ? full() : null
  if (initial?.median >= .955) return initial

  const windows = []
  let small
  for (const { x, r } of locateWindows(rgba, width, height)) {
    const index = windows.findIndex(w => Math.abs(w.window.left + w.window.width / 2 - x) < r * 7)
    const previous = windows[index]
    if (previous?.median > .96) continue
    const span = Math.round(r * 720 / 49)
    const centered = Math.abs(x - width / 2) < r * .1
    const fullWidth = centered && Math.abs(span - width) < r * .2
    let result = fullWidth ? (initial ??= full()) : recognizeWindow(rgba, width, height, templates, Math.round(x - span / 2), span)
    // 居中铺满高度时，用原图高度复核缩略图估算误差造成的数字留空。
    if (centered && Math.abs(span - height * 720 / 1280) < r * .2 && result.cells.some(c => c.id && c.score >= .9 && c.count === null)) {
      initial ??= full()
      const confirmed = image => image.cells.filter(c => c.state === 'ok' && c.score >= .9).length
      if (confirmed(initial) > confirmed(result)) result = initial
    }
    if (result.status === 'too-small') small ??= result
    if (!result.score) continue
    if (!previous) windows.push(result)
    else if (result.score > previous.score) windows[index] = result
  }
  if (windows.length > 1) {
    windows.sort((a, b) => a.window.left - b.window.left)
    return { ...windows[0], multiWindow: true }
  }
  if (windows.length) return initial?.score > windows[0].score ? initial : windows[0]
  const fallback = initial ?? full()
  return !fallback.score && small ? small : fallback
}

export function recognizePixels(rgba, width, height, templates) {
  const { score, median, retryScale, ...result } = selectWindow(rgba, width, height, templates)
  // 短行可能把窗口中线估偏到裁框越界，仅单画面按原图中线再找一次。
  if (retryScale && !result.multiWindow) {
    const frame = resize(rgba, width, height, retryScale)
    const bowl = findBowl(frame, templates.bowl)
    if (bowl) captureStamina(result, frame, bowl, templates)
  }
  return { stamina: null, ...result }
}
