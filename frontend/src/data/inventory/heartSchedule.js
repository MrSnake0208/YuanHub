import { candidates, commonPace, missingDraws } from './duplicateEstimate.js'
import { dayParts } from './heartPickup.js'
import { heartTargetStageLabel } from '../operatorHeartGap.js'

export function pickupQuestion(info, today) {
  if (info.unowned) return ''
  switch (info.issue) {
    case 'operator': return info.candidate?.stage ? '心纸少了，可能升过星' : '还不知道化极进度'
    case 'bag': return '升过星，心纸还没更新'
    case 'stage': return dayParts(info.latest.date, today).short + ' 盘点时升到哪了？'
    case 'holding': return dayParts(info.latest.date, today).short + ' 只剩 ' + info.latest.holding + ' 片，对吗？'
    case 'awaken': return '觉醒了吗？'
    case 'draws': return info.stale_total != null ? '原盘点记录变了' : '哪里对不上？'
    default: return info.duplicates == null && info.pending > 0
      ? '新记的 ' + info.pending + ' 次还没算进' : '上次预计日已过'
  }
}

function statusFor(info, joinDate) {
  if (info.issue || (info.duplicates == null && info.pending > 0)) return 'check'
  if (info.target?.state === 'full') return 'full'
  if (info.target?.gap === 0) return 'ready'
  if (missingDraws(info)) return 'blank'
  if (info.eta && info.wait_days < 0) return 'check'
  if (joinDate && info.eta && info.wait_days >= 0) return 'scheduled'
  return info.picked <= 0 ? 'idle' : 'undated'
}

export function scheduleRows(agents, batch) {
  if (!agents.length) return []
  const pace = commonPace(batch.items)
  return agents.map(({ id, agent, isFav, holding }) => {
    const info = batch.items[id]
    const row = { id, agent, name: agent.name, fav: isFav, holding }
    if (info.unowned) return { ...row, status: 'unowned', blank: false, missing: false, issue: '' }
    const status = statusFor(info, batch.join_date)
    return {
      ...row, status, blank: missingDraws(info),
      missing: candidates(info, pace).missing,
      target: heartTargetStageLabel(info.target), gap: info.target?.gap,
      eta: info.eta, waitDays: info.wait_days, daysPerPiece: info.days_per_piece,
      issue: status === 'check' ? pickupQuestion(info, batch.today) : '',
      priority: info.issue ? 0 : info.duplicates == null ? 2 : 1
    }
  })
}

export function unownedRows(rows) {
  return rows.filter(row => row.status === 'unowned' && row.holding > 0).sort((a, b) => b.holding - a.holding)
}

export function scheduleGroups(rows, today) {
  const [year, month] = today.split('-').map(Number)
  const strip = Array.from({ length: 12 }, (_, index) => {
    const m = (month - 1 + index) % 12 + 1
    return { key: m, label: m + '月', next: m === 1 && index > 0, rows: [] }
  })
  const later = { key: 'later', label: '更晚', rows: [] }
  const groups = new Map()
  const scheduled = rows.filter(row => row.status === 'scheduled')
    .sort((a, b) => a.eta.localeCompare(b.eta) || a.gap - b.gap)
  for (const row of scheduled) {
    const [y, m] = row.eta.split('-').map(Number)
    const offset = (y - year) * 12 + m - month
    const bucket = strip[offset] || later
    bucket.rows.push(row)
    const near = offset < 6
    const key = near ? y + '-' + m : String(y)
    if (!groups.has(key)) {
      groups.set(key, {
        key, near, rows: [],
        prefix: near ? dayParts(row.eta, today).prefix : '',
        title: near ? m + '月' : y === year + 1 ? '明年再晚些' : y + ' 年'
      })
    }
    groups.get(key).rows.push(row)
  }
  return { groups: [...groups.values()], strip: [...strip, later] }
}
