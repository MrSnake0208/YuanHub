import { resize, ringOffsets } from './grid.js'

function circles({ width, height, gray }, radius) {
  const distance = Math.max(1, radius * .065)
  const edge = Math.ceil(radius + distance) + 1
  const step = radius > 20 ? 2 : 1
  const ring = ringOffsets(width, radius, distance, 24)
  const points = []
  for (let y = edge; y < height - edge; y += step) {
    for (let x = edge; x < width - edge; x += step) {
      const p = y * width + x
      let hits = 0, sum = 0
      for (let i = 0; i < ring.length; i += 2) {
        const diff = gray[p + ring[i]] - gray[p + ring[i + 1]]
        if (diff > 12) {
          hits++
          sum += Math.min(90, diff)
        }
        if (i === 22 && hits < 5) break
      }
      const score = sum / (24 * 45)
      if (hits >= 14 && score > .45) points.push({ x, y, score })
    }
  }
  const peaks = []
  for (const p of points.sort((a, b) => b.score - a.score)) {
    if (!peaks.some(q => (q.x - p.x) ** 2 + (q.y - p.y) ** 2 < radius ** 2)) peaks.push(p)
  }
  return peaks
}

// 按两种结算页的列距连成行，用整行跨度校正半径。
function findRows(peaks, radius, pitch, columns) {
  const rows = []
  const used = new Set()
  for (const first of peaks.slice().sort((a, b) => a.x - b.x)) {
    if (used.has(first)) continue
    const row = [first]
    for (;;) {
      const target = row.at(-1).x + pitch * radius
      const next = peaks.find(p => !used.has(p) && Math.abs(p.y - first.y) < radius * .12 && Math.abs(p.x - target) < radius * .14)
      if (!next) break
      row.push(next)
    }
    if (row.length < 2 || row.length > columns) continue
    for (const point of row) used.add(point)
    const span = row.at(-1).x - first.x
    rows.push({
      x: first.x + span / 2, y: first.y, r: span / (row.length - 1) / pitch,
      count: row.length, score: row.reduce((sum, p) => sum + p.score, 0)
    })
  }
  return rows
}

export function locateWindows(rgba, width, height) {
  const scale = Math.min(1, 560 / Math.max(width, height))
  const frame = resize(rgba, width, height, scale)
  const rows = []
  for (let r = 8; r <= frame.width * .075; r *= 1.06) {
    const peaks = circles(frame, r)
    if (peaks.length < 2) continue
    rows.push(...findRows(peaks, r, 131 / 49, 5), ...findRows(peaks, r, 162.5 / 49, 4))
  }

  // 同中线、同尺度的行支持同一窗口，同一行只计分一次。
  const groups = []
  for (const row of rows.sort((a, b) => b.score - a.score)) {
    const group = groups.find(g => Math.abs(g.x - row.x) < g.r * .35 && Math.abs(g.r / row.r - 1) < .05)
    if (!group) groups.push({ x: row.x, r: row.r, ys: [row.y], score: row.score, best: row })
    else if (!group.ys.some(y => Math.abs(y - row.y) < group.r)) {
      group.ys.push(row.y)
      group.score += row.score
      if (row.count > group.best.count) group.best = row
    }
  }
  groups.sort((a, b) => b.score - a.score)
  return groups.slice(0, 4).filter(g => g.score > groups[0].score * .5)
    .map(({ best }) => ({ x: best.x / scale, r: best.r / scale }))
}
