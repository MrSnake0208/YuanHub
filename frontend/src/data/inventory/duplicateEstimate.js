const PIECES = 80
export const RUMOR = 10
export const pickupPieces = (info, duplicates = info.duplicates, rumor = info.rumor) =>
  info.total - (duplicates ?? 0) * PIECES - (rumor ? RUMOR : 0)

export function rumorCount(info) {
  if (typeof info.rumor !== 'boolean' || info.total == null || info.issue || info.pending || info.wait_days < 0) return null
  return pickupPieces(info, info.duplicates, false)
}

export const PACE_TICK = 42
const daysBetween = ({ start, as_of }) => start ? (Date.parse(as_of) - Date.parse(start)) / 86400000 + 1 : 0
export const missingDraws = info => info.duplicates == null && !info.issue && info.pending === 0 && !info.auto

export function commonPace(items) {
  const paces = Object.values(items).filter(info => info.recent?.days >= 30)
    .map(({ recent }) => recent.gained / recent.days).sort((a, b) => a - b)
  if (paces.length < 5) return null
  return { mid: paces[Math.round((paces.length - 1) / 2)] }
}

function paceJudge(speed, reference, count, best, current) {
  if (!reference || speed == null) return null
  const ratio = speed / reference
  const pct = speed ? Math.max(5, Math.min(100, Math.round(ratio * PACE_TICK))) : 0
  if (count === best) return { pct, verdict: '对得上', tone: 'good' }
  if (count === current || ratio >= 1.55) return { pct, verdict: '太快', tone: 'danger' }
  if (ratio >= 1.2 || (best != null && count < best)) return { pct, verdict: '偏快', tone: 'warn' }
  if (ratio >= .78 && best == null) return { pct, verdict: '对得上', tone: 'good' }
  return { pct, verdict: ratio >= .55 ? '偏慢' : '太慢', tone: 'muted' }
}

export function candidates(info, pace) {
  const { recent, duplicates } = info
  const total = pickupPieces(info, 0)
  const days = daysBetween(info)
  const max = Math.max(0, Math.floor(total / PIECES))
  const scanned = recent?.days >= 30
  const daily = scanned && pace ? (recent.gained + pace.mid * 60) / (recent.days + 60) : null
  const reference = daily ?? (scanned ? recent.gained / recent.days : pace?.mid)
  let best = max === 0 ? 0 : null
  let center = max
  let missing = false
  if (daily != null && days >= 30) {
    const expected = daily * days
    const exact = Math.max(0, Math.min(max, (total - expected) / PIECES))
    center = Math.round(exact)
    if (Math.abs(exact - center) <= .35) best = center
    missing = duplicates != null && best > duplicates && info.picked > expected * 1.5 &&
      !info.auto && !info.issue && info.pending === 0 && info.target?.state !== 'full' &&
      info.manual?.since !== 0 && !(info.wait_days < 0)
  }
  function option(count) {
    const picked = pickupPieces(info, count)
    const daysPerPiece = days > 0 && picked > 0 ? days / picked : null
    const judge = paceJudge(days > 0 ? picked / days : null, reference, count, best, missing ? duplicates : null)
    return { count, picked, days, daysPerPiece, judge, pace: shortPace(daysPerPiece) || (picked > 0 ? '捡 ' + picked + ' 片' : '全靠抽卡') }
  }
  // 库存可能很大，只生成邻近的四个选项。漏记时始终保留现在和建议的次数。
  const from = Math.max(0, Math.min(center - 2, max - 3))
  const near = missing
    ? [option(duplicates), ...Array.from({ length: Math.min(3, best - duplicates) }, (_, i) => option(best - i)).reverse()]
    : Array.from({ length: Math.min(max + 1, 4) }, (_, i) => option(from + i)).reverse()
  const anchor = scanned && recent.gained ? '最近 ' + shortPace(recent.days / recent.gained)
    : reference ? '平时 ' + shortPace(1 / reference) : ''
  return { best, max, near, option, missing, anchor }
}

const trim = value => String(value >= 10 ? Math.round(value) : Number(value.toFixed(1)))
export function shortPace(daysPerPiece) {
  if (!daysPerPiece) return ''
  return daysPerPiece < 1 ? '一天 ' + trim(1 / daysPerPiece) + ' 片' : trim(daysPerPiece) + ' 天一片'
}
