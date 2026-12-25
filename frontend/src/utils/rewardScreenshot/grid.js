// 对每个目标像素累加与原像素相交的面积，避免画布插值差异。
export function resize(rgba, width, height, scale, offset = 0, span = width) {
  const w = Math.round(span * scale)
  const h = Math.round(height * scale)
  const rgb = new Uint8ClampedArray(w * h * 3)
  const gray = new Uint8Array(w * h)
  const line = new Float32Array(w * 3)
  // 每一行共用同一组横向采样权重，直接从原图读取窗口内的像素。
  const starts = new Int32Array(w)
  const ends = new Int32Array(w)
  const spans = new Float64Array(w)
  const weights = new Float64Array(span + w)
  let left = 0, index = 0
  for (let x = 0; x < w; x++) {
    const right = Math.min(span, (x + 1) / scale)
    spans[x] = right - left
    const start = Math.max(-offset, Math.floor(left))
    starts[x] = start + offset
    for (let i = start; i < right && offset + i < width; i++) {
      weights[index++] = Math.min(i + 1, right) - Math.max(i, left)
    }
    ends[x] = index
    left = right
  }
  for (let y = 0; y < h; y++) {
    const top = y / scale
    const bottom = Math.min(height, (y + 1) / scale)
    line.fill(0)
    for (let j = Math.floor(top); j < bottom; j++) {
      const sy = (Math.min(bottom, j + 1) - Math.max(j, top)) / (bottom - top)
      let k = 0
      for (let x = 0; x < w; x++) {
        let p = (j * width + starts[x]) * 4
        let r = 0, g = 0, b = 0
        while (k < ends[x]) {
          const weight = weights[k++]
          r += rgba[p] * weight
          g += rgba[p + 1] * weight
          b += rgba[p + 2] * weight
          p += 4
        }
        const factor = sy / spans[x]
        line[3 * x] += r * factor
        line[3 * x + 1] += g * factor
        line[3 * x + 2] += b * factor
      }
    }
    rgb.set(line, y * w * 3)
    for (let x = 0; x < w; x++) gray[y * w + x] = (line[3*x] + line[3*x+1] + line[3*x+2]) / 3
  }
  return { rgb, gray, width: w, height: h, scale }
}

export function ringOffsets(width, radius, distance = 3, samples = 48) {
  const offsets = []
  for (let i = 0; i < samples; i++) {
    const angle = i * Math.PI * 2 / samples
    const offset = r => Math.round(r * Math.cos(angle)) + width * Math.round(r * Math.sin(angle))
    offsets.push(offset(radius - distance), offset(radius + distance))
  }
  return offsets
}

function contrast(gray, pos, ring, start = 0, end = ring.length) {
  let sum = 0
  for (let j = start; j < end; j += 2) {
    const diff = gray[pos + ring[j]] - gray[pos + ring[j + 1]]
    if (diff > 12) sum += Math.min(90, diff)
  }
  return sum / ((end - start) * 45)
}

// 在各列搜索亮圆边界，行内同高、相邻行等距。
function scan(frame, ratio, columns, pitch, ring) {
  const { width, height, gray } = frame
  const xs = Array.from({ length: columns }, (_, i) => Math.round((width - 1) / 2 + (i - (columns - 1) / 2) * pitch * ratio))
  if (xs[0] < 51 * ratio) return []
  const peaks = []
  for (let y = 0; y < height; y += 2) {
    let score = 0
    for (const x of xs) {
      const strength = contrast(gray, y * width + x, ring)
      if (strength > .14) score += strength
    }
    if (score <= .16) continue
    const prev = peaks.at(-1)
    if (prev && y - prev.y < 90 * ratio) {
      if (score > prev.score) Object.assign(prev, { y, score })
    } else peaks.push({ y, score })
  }
  return peaks.map(({ y }) => {
    const cells = []
    for (const [col, x] of xs.entries()) {
      let best = .14
      let cy = y
      for (let i = y - 3; i <= y + 3; i++) {
        const strength = contrast(gray, i * width + x, ring)
        if (strength > best) {
          best = strength
          cy = i
        }
      }
      if (best === .14) continue
      const pos = cy * width + x
      const top = contrast(gray, pos, ring, 56, 90)
      const bottom = contrast(gray, pos, ring, 8, 42)
      if (best > .32 || Math.max(top, bottom) > .38) cells.push({ x, y: cy, col, strength: best, top, bottom })
    }
    return { y, cells, score: cells.reduce((s, c) => s + c.strength, 0) }
  })
}

export function grid(frame, ratio = 1) {
  const ring = ringOffsets(frame.width, 49 * ratio)
  const bases = scan(frame, ratio, 2, 131, ring).filter(row => row.score > 1.1)
  let best = { score: 0, rows: [], kind: 'unknown' }
  for (const [kind, columns, pitch, gap] of [['dispatch', 5, 131, 140], ['intel', 4, 162.5, 152], ['dispatch', 4, 131, 140]]) {
    const rows = scan(frame, ratio, columns, pitch, ring)
    for (const anchor of rows) {
      if (anchor.score < .7) continue
      const aligned = [anchor]
      for (const direction of [-1, 1]) {
        for (let i = 1; ; i++) {
          const y = anchor.y + direction * i * gap * ratio
          const next = rows.find(row => (row.cells.length > 1 || row.cells[0]?.col === 0) && Math.abs(y - row.y) < 7 * ratio)
          if (!next) break
          if (direction < 0) aligned.unshift(next)
          else aligned.push(next)
        }
      }
      const first = aligned[0].y
      const base = kind === 'dispatch' && bases.find(row =>
        first - row.y > 100 * ratio && first - row.y < 330 * ratio)
      if (!base && anchor.score < 1.16) continue
      if (base) aligned.unshift({ ...base, base: true })
      const score = aligned.reduce((sum, row) => sum + row.score, 0)
      if (score > best.score) best = { score, rows: aligned, kind }
    }
  }
  return best
}
