import { addCalendarDays } from '../../utils/businessDay.js'

const trim = value => String(Number(value.toFixed(1)))

export function paceLabel(daysPerPiece) {
  if (!daysPerPiece) return ''
  const month = '每月 ' + trim(30 / daysPerPiece) + ' 片'
  return daysPerPiece < 1 ? month : '约 ' + trim(daysPerPiece) + ' 天一片 · ' + month
}

// 今年不写年份，明年写「明年」，其余写具体年份。
export function dayParts(day, today) {
  const [year, month, date] = day.split('-').map(Number)
  const offset = year - Number(today.slice(0, 4))
  const prefix = offset === 0 ? '' : offset === 1 ? '明年' : year + '年'
  return {
    prefix, day: month + '月' + date + '日',
    short: (offset > 1 || offset < 0 ? year + '/' : prefix) + month + '/' + date
  }
}

export function estimateDate(info, option, today) {
  if (info.target?.state === 'full') return '已满'
  if (info.target?.gap === 0) return '现在就能升'
  if (!option.daysPerPiece) return '算不出日期'
  const days = Math.ceil(info.target.gap * option.days / option.picked)
  const date = addCalendarDays(info.eta_from || info.as_of, days)
  const { prefix, day } = dayParts(date, today)
  return prefix ? prefix + Number(date.slice(5, 7)) + '月' : day
}
