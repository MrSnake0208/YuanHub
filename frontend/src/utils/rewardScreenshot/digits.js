const COUNT_WIDTH = 58
const COUNT_HEIGHT = 27

export function digitTemplate(width, height, pixels, digit, stride = COUNT_WIDTH) {
  const offsets = []
  const weights = []
  let sum = 0
  let squares = 0
  for (let i = 0; i < pixels.length; i++) {
    if (!pixels[i]) continue
    offsets.push(Math.floor(i / width) * stride + i % width)
    weights.push(pixels[i])
    sum += pixels[i]
    squares += pixels[i] ** 2
  }
  return {
    width, height, digit, offsets, weights, sum,
    mean: sum / pixels.length, norm: Math.sqrt(squares - sum * sum / pixels.length)
  }
}

// 三次加权盒式模糊近似半径 3 的高斯背景。
function blur(input, output, step, size) {
  for (let i = 0; i < input.length; i++) {
    const pos = Math.floor(i / step) % size
    let sum = input[i] * 12
    for (let j = 1; j <= 3; j++) {
      sum += (j === 3 ? 5 : 12) * (input[i - Math.min(pos, j) * step] + input[i + Math.min(size - pos - 1, j) * step])
    }
    output[i] = Math.round(sum / 70)
  }
}

function percentile(values, q) {
  const p = (values.length - 1) * q
  const i = Math.floor(p)
  return values[i] + (values[i + 1] - values[i]) * (p - i)
}

export function inkSignal(frame, x, y, W, H, pick = Math.min, left = 0, right = W) {
  const white = new Uint8Array(W * H)
  for (let j = 0; j < H; j++) {
    for (let i = left; i < right && x + i < frame.width; i++) {
      const p = 3 * ((y + j) * frame.width + x + i)
      white[j * W + i] = pick(frame.rgb[p], frame.rgb[p + 1], frame.rgb[p + 2])
    }
  }
  const sorted = white.slice().sort()
  if (percentile(sorted, .99) - percentile(sorted, .5) < 45) return null
  const temp = new Uint8Array(W * H)
  const bg = new Uint8Array(W * H)
  for (const step of [1, W]) {
    const size = step === 1 ? W : H
    blur(step === 1 ? white : temp, bg, step, size)
    blur(bg, temp, step, size)
    blur(temp, bg, step, size)
    if (step === 1) temp.set(bg)
  }
  const ink = white.map((v, i) => Math.max(v - bg[i], 0))
  const high = Math.max(1, percentile(ink.slice().sort(), .99))
  const signal = Float32Array.from(ink, v => v / high)
  const sum = new Float64Array((W + 1) * (H + 1))
  const squares = new Float64Array(sum.length)
  let energy = 0
  for (let i = 0; i < signal.length; i++) {
    const v = signal[i]
    if (v > .3) energy += v
    const p = i + W + 2 + Math.floor(i / W)
    sum[p] = v + sum[p - 1] + sum[p - W - 1] - sum[p - W - 2]
    squares[p] = v * v + squares[p - 1] + squares[p - W - 1] - squares[p - W - 2]
  }
  return { signal, sum, squares, energy, W, H }
}

function scoreDigit({ signal, sum, squares, W, H }, template) {
  const { width, height, offsets, weights, mean, norm } = template
  const scores = new Float32Array(W * (H - height + 1))
  const dy = height * (W + 1)
  let best = null
  for (let y = 0; y <= H - height; y++) {
    for (let x = 0; x <= W - width; x++) {
      const p = y * W + x
      const a = p + y
      const b = a + dy
      const total = sum[b + width] - sum[b] - sum[a + width] + sum[a]
      if (total < .4 * template.sum / 255) continue
      let dot = 0
      let light = 0
      for (let i = 0; i < offsets.length; i++) {
        const value = signal[p + offsets[i]]
        dot += value * weights[i]
        light += Math.min(1, value) * weights[i]
      }
      if (light < .4 * template.sum) continue
      const ss = squares[b + width] - squares[b] - squares[a + width] + squares[a]
      const score = (dot - total * mean) / (norm * Math.sqrt(ss - total * total / (width * height)))
      if (score >= .42) {
        scores[p] = score
        if (!best || score > best.score) best = { x, y, score, template }
      }
    }
  }
  return { template, scores, best, W, H }
}

function near(matches, base, range) {
  let found = null
  for (const { template, scores, W, H } of matches) {
    const [left, right] = range(template.width)
    const top = base - template.height
    for (let y = Math.max(0, top - 2); y <= Math.min(H - template.height, top + 2); y++) {
      for (let x = Math.max(0, left); x <= Math.min(W - template.width, right); x++) {
        const score = scores[y * W + x]
        if (score && (!found || score > found.score)) found = { x, y, score, template }
      }
    }
  }
  return found
}

function extend(chain, matches, forward) {
  for (;;) {
    const { x, y, template } = forward ? chain.at(-1) : chain[0]
    const right = x + template.width
    const next = near(matches, y + template.height, w => forward ? [right, right + 6] : [x - w - 6, x - w])
    if (!next) return
    if (forward) chain.push(next)
    else chain.unshift(next)
  }
}

function resolveDigit({ x, y, template }, scales, stamina, leading) {
  const scores = new Float32Array(10)
  for (const matches of scales) {
    for (const match of matches) {
      const d = match.template.digit
      if ((d === 1) !== (template.digit === 1)) continue
      const center = x + (template.width - match.template.width) / 2
      const rounded = !stamina && center % 2 === .5 ? Math.floor(center) : Math.round(center)
      const left = Math.max(0, rounded - 2)
      const candidate = near([match], y + template.height, () => [left, left + 4])
      if (candidate) scores[d] = Math.max(scores[d], candidate.score)
    }
  }
  if (stamina && leading) scores[0] = 0
  const first = Math.max(...scores)
  const digit = scores.indexOf(first)
  scores[digit] = 0
  const margin = first - Math.max(...scores)
  if (stamina) return (first >= .68 && margin >= .02) || (first >= .6 && margin >= .1) ? digit : null
  if (first < .68 || margin < .02) return null
  if (digit !== 1 && first < .78) {
    const ones = scales.flat().filter(m => m.template.digit === 1)
    const one = near(ones, y + template.height, () => [x - 2, x + template.width])
    if (one && one.score >= first - .05) return null
  }
  return digit
}

export function readDigits(ink, digits, stamina = false) {
  if (!ink?.energy) return null
  const scales = digits.map(group => group.map(t => scoreDigit(ink, t)))
  let best = null
  for (const [i, matches] of scales.entries()) {
    const seeds = matches.map(m => m.best).filter(Boolean).sort((a, b) => b.score - a.score)
    for (const seed of seeds.slice(0, 4)) {
      const chain = [seed]
      extend(chain, matches, true)
      extend(chain, matches, false)
      let weight = 0
      let covered = 0
      for (const { x, y, template, score } of chain) {
        weight += score
        for (let j = 0; j < template.offsets.length; j++) {
          if (template.weights[j] > 255 * .35) covered += ink.signal[y * ink.W + x + template.offsets[j]]
        }
      }
      const value = weight / chain.length * (.15 + .85 * Math.min(1, covered / ink.energy))
      if (!best || value > best.value) best = { chain, i, value }
    }
  }
  if (!best) return null
  const neighbors = scales.slice(Math.max(0, best.i - 1), best.i + 2)
  let count = 0
  for (const match of best.chain) {
    const digit = resolveDigit(match, neighbors, stamina, !count)
    if (digit === null || (!count && !digit)) return null
    count = count * 10 + digit
  }
  return { count, x: best.chain[0].x }
}

export function readCount(frame, x, y, digits) {
  if (y + 53 > frame.height || y + 26 < 0 || x < 4 || x + 54 > frame.width) return null
  const ink = inkSignal(frame, x - 4, y + 26, COUNT_WIDTH, COUNT_HEIGHT)
  return readDigits(ink, digits)?.count ?? null
}
