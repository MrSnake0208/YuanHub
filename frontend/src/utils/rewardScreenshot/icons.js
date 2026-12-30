import { digitTemplate } from './digits.js'
import { BOWL_SIZE, STAMINA_WIDTH, bowlTemplate } from './stamina.js'

const SIDE = 80

function samples(points, pixels) {
  const offsets = new Uint16Array(points.length)
  const weights = new Float32Array(points.length * 3)
  const sums = [0, 0, 0]
  let square = 0
  for (const [i, { pos, index }] of points.entries()) {
    offsets[i] = pos * 3
    for (let c = 0; c < 3; c++) {
      const v = pixels[index + c]
      weights[i * 3 + c] = v
      sums[c] += v
      square += v * v
    }
  }
  const means = sums.map(s => s / points.length)
  for (let i = 0; i < weights.length; i++) weights[i] -= means[i % 3]
  return { offsets, weights, norm: Math.sqrt(square - means.reduce((a, m, i) => a + m * sums[i], 0)) }
}

function iconVariant(w, h, bytes) {
  const points = []
  for (let y = 0; y < h; y++) {
    for (let x = (3 - y % 3) % 3; x < w; x += 3) {
      const dx = x - Math.floor(w / 2)
      const dy = y - 31
      points.push({ pos: (dy + 40) * SIDE + dx + 40, index: points.length * 3, dx, dy })
    }
  }
  return {
    full: samples(points, bytes),
    fast: samples(points.filter((p, i) => i % 8 === 0), bytes),
    lower: samples(points.filter(p => p.dy >= -13), bytes),
    upper: samples(points.filter(p => p.dy <= 5), bytes),
    lock: samples(points.filter(p => p.dx >= 7 && p.dy >= -5), bytes)
  }
}

export function loadTemplates(bytes) {
  let pos = bytes.indexOf(10) + 1
  const meta = JSON.parse(new TextDecoder().decode(bytes.subarray(0, pos)))
  const icons = meta.icons.map(info => {
    const variants = [[62, 52], [63, 52], [64, 53]].map(([w, h]) => {
      const variant = iconVariant(w, h, bytes.subarray(pos))
      pos += variant.full.weights.length
      return variant
    })
    return { info, variants }
  })
  function take(size) {
    const start = pos
    pos += size
    return bytes.subarray(start, pos)
  }
  const digits = []
  for (const [i, [h, w]] of meta.digits.entries()) {
    if (i % 10 === 0) digits.push([])
    digits.at(-1).push(digitTemplate(w, h, take(w * h), i % 10))
  }
  const bowl = bowlTemplate(take(BOWL_SIZE))
  const staminaDigits = []
  for (let cap = 19; cap <= 22; cap++) {
    const group = []
    for (let d = 0; d < 10; d++) {
      const [h, w] = take(2)
      group.push(digitTemplate(w, h, take(w * h), d, STAMINA_WIDTH))
    }
    staminaDigits.push(group)
  }
  if (pos !== bytes.length) throw new Error('模板长度不符')
  return { icons, digits, bowl, staminaDigits }
}

function correlate(patch, { offsets, weights, norm }, delta) {
  let r = 0, g = 0, b = 0, squares = 0, dot = 0
  for (let i = 0; i < offsets.length; i++) {
    const p = offsets[i] + delta
    const a = patch[p], c = patch[p + 1], d = patch[p + 2]
    r += a
    g += c
    b += d
    squares += a * a + c * c + d * d
    dot += a * weights[3 * i] + c * weights[3 * i + 1] + d * weights[3 * i + 2]
  }
  return dot / (norm * Math.sqrt(squares - (r * r + g * g + b * b) / offsets.length) || Infinity)
}

function peak(patch, template, x, y, radius, step) {
  let score = -1, dx = 0, dy = 0
  for (let j = y - radius; j <= y + radius; j += step) {
    for (let i = x - radius; i <= x + radius; i += step) {
      const s = correlate(patch, template, (j * SIDE + i) * 3)
      if (s > score) {
        score = s
        dx = i
        dy = j
      }
    }
  }
  return { score, dx, dy }
}

function refine(patch, { icon, dx, dy }) {
  let best
  for (const variant of icon.variants) {
    const match = peak(patch, variant.full, dx, dy, 2, 1)
    if (!best || match.score > best.score) best = { ...match, variant, icon }
  }
  return best
}

export function matchIcon(frame, icons, x, y) {
  const patch = new Uint8Array(SIDE * SIDE * 3)
  for (let j = 0; j < SIDE; j++) {
    const p = ((y + j - 40) * frame.width + x - 40) * 3
    if (p >= 0) patch.set(frame.rgb.subarray(p, p + SIDE * 3), j * SIDE * 3)
  }
  const ranked = icons.map(icon => ({ icon, ...peak(patch, icon.variants[1].fast, 0, 0, 4, 2) }))
    .sort((a, b) => b.score - a.score)
  const best = ranked[0]
  if (best.score < .48) return { score: best.score }
  const candidates = ranked.slice(0, 5)
  const isLock = entry => entry.icon.info.id.endsWith('jinsuo')
  if (candidates.some(isLock)) candidates.push(...ranked.slice(5).filter(isLock))
  const matches = candidates.map(candidate => refine(patch, candidate)).sort((a, b) => b.score - a.score)
  let winner = matches[0]
  const margin = winner.score - matches[1].score
  // 只标记像心纸的未命中格，不参与识别和合并决策。
  const unknown = () => winner.score >= .63 && matches.slice(0, 2).every(m => m.icon.info.entityType === 'agent')
    ? { score: winner.score, unknownHeart: true } : { score: winner.score }
  if (winner.score < .7) return unknown()
  if (isLock(winner)) {
    const locks = matches.filter(isLock).map(m => ({
      ...m, color: correlate(patch, m.variant.lock, (m.dy * SIDE + m.dx) * 3)
    })).sort((a, b) => b.color - a.color)
    if (locks[0].color < .87 || locks[0].color - locks[1].color < .018) return { score: winner.score }
    winner = locks[0]
  } else if (margin < .018) return unknown()
  const { dx, dy } = winner
  let score = winner.score
  // 优先保留淡出边缘的半区确认分，模糊图标才按整图分和领先幅度补认。
  if (score < .9) {
    if (isLock(winner) || margin < .08) return unknown()
    const half = part => {
      const [first, ...others] = matches.map(m => correlate(patch, m.variant[part], (m.dy * SIDE + m.dx) * 3))
      return first - Math.max(...others) >= .08 ? first : 0
    }
    const visible = Math.max(half('upper'), half('lower'))
    if (visible >= (score >= .85 ? .9 : .94)) score = visible
    else if (winner.icon.info.entityType === 'agent'
      ? score < .8 || margin < .12
      : score < .75 || margin < .2) return unknown()
  }
  return { ...winner.icon.info, score, x: x + dx, y: y + dy }
}
