export const ROUTINE_PERIODS_FEATURE = 'routine-periods-v1'
export const DISPATCH_SETTINGS_FEATURE = 'dispatch-settings-v1'
export const DISPATCH_LOCATIONS = Object.freeze(['luoyang', 'shouchun'])
export const DISPATCH_HOURS_MIN = 1
export const DISPATCH_HOURS_MAX = 24
const DEFAULT_DISPATCH_SETTINGS = { luoyangHours: 8, shouchunHours: 8, feiyunLocation: 'luoyang' }

export function normalizeDispatchSettings(value) {
  const settings = {}
  for (const id of DISPATCH_LOCATIONS) {
    const key = id + 'Hours'
    const hours = Object.hasOwn(value, key) ? value[key] : DEFAULT_DISPATCH_SETTINGS[key]
    if (!Number.isInteger(hours) || hours < DISPATCH_HOURS_MIN || hours > DISPATCH_HOURS_MAX) throw new Error('派遣时长须为 1–24 小时的整数')
    settings[key] = hours
  }
  const feiyunLocation = Object.hasOwn(value, 'feiyunLocation') ? value.feiyunLocation : DEFAULT_DISPATCH_SETTINGS.feiyunLocation
  if (feiyunLocation !== 'none' && !DISPATCH_LOCATIONS.includes(feiyunLocation)) throw new Error('请选择有效的飞云派驻地点')
  return { ...settings, feiyunLocation }
}

export function dispatchCostPer(id, settings = DEFAULT_DISPATCH_SETTINGS) {
  // 九折直接按每小时 9 体力计算，整数时长不需要舍入。
  return settings[id + 'Hours'] * (settings.feiyunLocation === id ? 9 : 10)
}

export const validPlannerDate = date => /^\d{4}-\d{2}-\d{2}$/.test(date || '') && Number.isFinite(Date.parse(date)) && new Date(date).toISOString().slice(0, 10) === date
export function nextPlannerDate(date) {
  return new Date(Date.parse(date + 'T12:00:00Z') + 86400000).toISOString().slice(0, 10)
}
export function normalizeRoutinePeriods(periods = []) {
  if (!Array.isArray(periods) || periods.length > 366) throw new Error('每日安排最多366个日期分段')
  let previous = ''
  return periods.map(period => {
    if (!validPlannerDate(period.fromDate) || period.fromDate <= previous) throw new Error('每日安排日期必须有效、有序且不重复')
    previous = period.fromDate
    const result = { fromDate: period.fromDate }
    for (const [key, max] of [['luoyang', 4], ['shouchun', 4], ['purchaseCount', 8]]) {
      if (!Number.isInteger(period[key]) || period[key] < 0 || period[key] > max) throw new Error('每日次数超出允许范围')
      result[key] = period[key]
    }
    const dispatch = normalizeDispatchSettings(period)
    for (const [key, value] of Object.entries(dispatch)) if (value !== DEFAULT_DISPATCH_SETTINGS[key]) result[key] = value
    return result
  })
}
export function routineForDate(preferences = {}, date) {
  const period = preferences.routinePeriods?.findLast(period => period.fromDate <= date)
  // Each dated arrangement is a snapshot. Legacy periods retain their original 8h and 洛阳 discount.
  return period ? { ...preferences, ...DEFAULT_DISPATCH_SETTINGS, ...period } : { ...DEFAULT_DISPATCH_SETTINGS, ...preferences }
}
export function withRoutineRange(preferences, settings, fromDate, endDate = '') {
  if (!validPlannerDate(fromDate) || endDate && (!validPlannerDate(endDate) || endDate < fromDate)) throw new Error('请填写正确的每日安排日期范围')
  const periods = preferences.routinePeriods || []
  const after = endDate ? nextPlannerDate(endDate) : ''
  const restore = after ? routineForDate(preferences, after) : null
  const routinePeriods = [
    ...periods.filter(period => period.fromDate < fromDate),
    { ...settings, fromDate },
    ...(after ? [{ ...restore, fromDate: after }, ...periods.filter(period => period.fromDate > after)] : []),
  ]
  return { ...preferences, routinePeriods: normalizeRoutinePeriods(routinePeriods) }
}
