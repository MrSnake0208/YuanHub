import { inkSignal, readDigits } from './digits.js'

export const STAMINA_WIDTH = 102
const H = 34
const W = STAMINA_WIDTH
export const BOWL_WIDTH = 36
const BOWL_HEIGHT = 28
export const BOWL_SIZE = BOWL_WIDTH * BOWL_HEIGHT

// 两种尺寸各自按采样点中心筛选椭圆内的点。
function shape(pixels, step) {
  const width = BOWL_WIDTH / step, height = BOWL_HEIGHT / step
  const offsets = []
  const values = []
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (((x + .5) / width * 2 - 1) ** 2 + ((y + .5) / height * 2 - 1) ** 2 > 1.1) continue
      let sum = 0
      for (let j = 0; j < step; j++) {
        for (let i = 0; i < step; i++) {
          sum += pixels[(y * step + j) * BOWL_WIDTH + x * step + i]
        }
      }
      offsets.push([x - width / 2, y - height / 2])
      values.push(sum / step / step)
    }
  }
  const mean = values.reduce((a, b) => a + b, 0) / values.length
  const weights = values.map(v => v - mean)
  return { offsets, weights, norm: Math.sqrt(weights.reduce((s, v) => s + v * v, 0)) }
}

export function bowlTemplate(pixels) {
  return { half: shape(pixels, 2), full: shape(pixels, 1) }
}

function peak(gray, width, { offsets, weights, norm }, left, right, top, bottom) {
  let best = { score: 0 }
  for (let y = top; y <= bottom; y++) {
    for (let x = left; x <= right; x++) {
      let sum = 0, squares = 0, dot = 0
      for (let i = 0; i < offsets.length; i++) {
        const v = gray[(y + offsets[i][1]) * width + x + offsets[i][0]]
        sum += v
        squares += v * v
        dot += v * weights[i]
      }
      const score = dot / (norm * Math.sqrt(Math.max(1, squares - sum * sum / offsets.length)))
      if (score > best.score) best = { score, x, y }
    }
  }
  return best
}

// 只缩小碗所在的窄条，粗定位后回到原尺寸微调。
export function findBowl({ gray, width, height }, { half, full }) {
  const mid = Math.round((width / 2 + 134) / 2)
  const start = mid - 18
  const rows = height >> 1
  if (mid + 18 > (width >> 1)) return null
  const strip = new Float32Array(36 * rows)
  for (let y = 0; y < rows; y++) {
    for (let x = 0; x < 36; x++) {
      const p = 2 * (y * width + start + x)
      strip[y * 36 + x] = (gray[p] + gray[p + 1] + gray[p + width] + gray[p + width + 1]) / 4
    }
  }
  const rough = peak(strip, 36, half, 12, 24, 8, Math.ceil(rows * .7) - 1)
  if (rough.score < .6) return null
  const x = (start + rough.x) * 2, y = rough.y * 2
  const best = peak(gray, width, full, x - 2, x + 2, Math.max(14, y - 2), Math.min(height - 14, y + 2))
  return best.score >= .7 ? best : null
}

function green(r, g, b) {
  return r > g ? 0 : Math.max(0, Math.min(255, Math.trunc((Math.min(r, g) - b) * 1.5 - 60)))
}

// 绿色后缀按列切段，只读减号与右括号之间的数字。没有绿色返回 0，读不清返回 null。
function readDiscount(frame, x, y, digits) {
  const ink = inkSignal(frame, x, y, W, H, green)
  if (!ink) return 0
  const segments = []
  let run = null
  for (let i = 0; i < W; i++) {
    let top = H, bottom = -1
    for (let j = 0; j < H; j++) {
      if (ink.signal[j * W + i] <= .3) continue
      top = Math.min(top, j)
      bottom = j
    }
    if (bottom < 0) {
      run = null
    } else if (run) {
      run.right = i + 1
      run.top = Math.min(run.top, top)
      run.bottom = Math.max(run.bottom, bottom)
    } else {
      run = { left: i, right: i + 1, top, bottom }
      segments.push(run)
    }
  }
  if (!segments.length) return 0
  const dash = segments.findIndex((s, i) => i > 0 && s.bottom - s.top < 6)
  if (dash < 1 || segments.length < dash + 3) return null
  const cut = inkSignal(frame, x, y, W, H, green, segments[dash].right, segments.at(-1).left)
  return readDigits(cut, digits, true)?.count ?? null
}

export function readStamina(frame, bowl, digits) {
  const x = bowl.x + 20, y = bowl.y - 21
  if (y < 0 || y + H > frame.height) return null
  const cost = readDigits(inkSignal(frame, x, y, W, H), digits, true)
  if (!cost || cost.x > 10) return null
  const discount = readDiscount(frame, x, y, digits)
  if (discount === null || (cost.count + discount) % 10) return null
  return { cost: cost.count, discount }
}
