import { manualRewardTimestamp } from '../../data/inventory/rewardChannels.js'

// 只给显示补零，保存仍校验输入框里的原值。
export function entryTimeLabel({ date, clock }, previous) {
  const parts = clock.split(':').slice(0, 2)
  if (!parts.every(part => /^\d{1,2}$/.test(part))) return previous
  const time = parts.map(part => part.padStart(2, '0')).join(':')
  try { manualRewardTimestamp(date, time) } catch { return previous }
  const [, month, day] = date.split('-')
  return `${Number(month)}月${Number(day)}日 ${time}`
}
