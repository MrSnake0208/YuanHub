const PIECES = 80
const daysBetween = ({ start, as_of }) => start ? (Date.parse(as_of) - Date.parse(start)) / 86400000 + 1 : 0
export const missingDraws = info => info.duplicates == null && !info.issue && info.pending === 0

export function commonPace(items) {
  const paces = []
  for (const info of Object.values(items)) {
    if (info.duplicates == null || info.auto || info.issue || info.target?.state === 'full' || info.picked == null || info.picked < 0) continue
    const days = daysBetween(info)
    if (days >= 30) paces.push(info.picked / days)
  }
  if (paces.length < 5) return null
  paces.sort((a, b) => a - b)
  const at = q => paces[Math.round((paces.length - 1) * q)]
  return { count: paces.length, mid: at(.5), low: at(.1), high: at(.9) }
}

export function candidates(info, pace) {
  const { total } = info
  const days = daysBetween(info)
  const max = Math.floor(total / PIECES)
  let best = max === 0 ? 0 : null
  // 直接求出落在常见速度范围的整数次数，避免按库存上限分配数组。
  if (pace && days >= 30) {
    const first = Math.max(0, Math.ceil((total - pace.high * days * 1.2) / PIECES))
    const last = Math.min(max, Math.floor((total - pace.low * days * .8) / PIECES))
    if (first === last) best = first
  }
  const center = pace && days > 0 ? Math.round((total - pace.mid * days) / PIECES) : max
  const from = Math.max(0, Math.min(center - 2, max - 4))
  const option = count => {
    const picked = total - count * PIECES
    return { count, picked, daysPerPiece: days > 0 && picked > 0 ? days / picked : null }
  }
  const near = Array.from({ length: Math.min(max + 1, 5) }, (_, i) => option(from + i)).reverse()
  return { best, max, near, option }
}

const trim = value => String(value >= 10 ? Math.round(value) : Number(value.toFixed(1)))
export function shortPace(daysPerPiece) {
  if (!daysPerPiece) return ''
  return daysPerPiece < 1 ? '一天 ' + trim(1 / daysPerPiece) + ' 片' : trim(daysPerPiece) + ' 天一片'
}
