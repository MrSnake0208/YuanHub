import { CALENDAR_DISPLAY_GROUPS, calendarDisplay, validateCalendarClassification } from './activityCalendarTypes.js'

export const CALENDAR_GAMES = Object.freeze(['代号鸢', '如鸢'])
export const CALENDAR_CATEGORIES = Object.freeze({ ACTIVITY: '活动', RECRUITMENT: '卡池', LOGIN: '签到', SHOP: '商店', MAINTENANCE: '维护', OTHER: '其他' })
export const MANUAL_CATEGORIES = Object.freeze(Object.fromEntries(Object.entries(CALENDAR_CATEGORIES).filter(([key]) => key !== 'RECRUITMENT')))
export const SERVER_TIME_ZONE = 'Asia/Shanghai'
export const CALENDAR_ENDING_WINDOW_MS = 72 * 60 * 60 * 1000
export const CALENDAR_TIME_FILTERS = Object.freeze({ '': '全部', ongoing: '进行中', ending: '近 3 天结束' })

export function serverToday(now = new Date()) {
  const parts = new Intl.DateTimeFormat('en-US', { timeZone: SERVER_TIME_ZONE, year: 'numeric', month: '2-digit', day: '2-digit' }).formatToParts(now)
  const part = type => parts.find(item => item.type === type).value
  return `${part('year')}-${part('month')}-${part('day')}`
}

export function isCalendarDate(value) {
  if (typeof value !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(value) || value.startsWith('0000')) return false
  const date = new Date(value + 'T00:00:00Z')
  return Number.isFinite(date.getTime()) && date.toISOString().slice(0, 10) === value
}

export function addCalendarDays(date, days) {
  const value = new Date(date + 'T00:00:00Z')
  value.setUTCDate(value.getUTCDate() + days)
  return value.toISOString().slice(0, 10)
}

export function millisecondsUntilServerMidnight(now = new Date()) {
  // Asia/Shanghai uses UTC+08:00; calendar dates never use the browser's local zone.
  return Date.parse(addCalendarDays(serverToday(now), 1) + 'T00:00:00+08:00') - now.getTime()
}

export function safeCalendarUrl(value) {
  try {
    const url = new URL(value)
    return ['http:', 'https:'].includes(url.protocol) && url.hostname ? url.href : ''
  } catch { return '' }
}

export function normalizeCalendarItem(value) {
  if (value?.source_type === 'PRIVATE_ITEM') return null
  if (!value || typeof value.id !== 'string' || !value.id || !CALENDAR_GAMES.includes(value.game) || !Object.hasOwn(CALENDAR_CATEGORIES, value.category) || typeof value.title !== 'string' || !value.title.trim()) return null
  if (!isCalendarDate(value.start_date) || (value.end_date != null && (!isCalendarDate(value.end_date) || value.end_date < value.start_date))) return null
  const paired = /^([01]\d|2[0-3]):[0-5]\d$/.test(value.start_time) && /^([01]\d|2[0-3]):[0-5]\d$/.test(value.end_time)
  return {
    id: value.id, source_type: ['RECRUITMENT_POOL', 'LEVEL'].includes(value.source_type) ? value.source_type : 'MANUAL', source_ref: value.source_ref ?? null,
    game: value.game, title: value.title.trim(), category: value.category,
    subtype: typeof value.subtype === 'string' ? value.subtype : null, subtype_detail: typeof value.subtype_detail === 'string' ? value.subtype_detail : null,
    pool_type: value.source_type === 'RECRUITMENT_POOL' && typeof value.pool_type === 'string' ? value.pool_type : null,
    up_agent_names: value.source_type === 'RECRUITMENT_POOL' && value.category === 'RECRUITMENT' && Array.isArray(value.up_agent_names)
      ? [...new Set(value.up_agent_names.filter(name => typeof name === 'string').map(name => name.trim()).filter(Boolean))] : [],
    start_date: value.start_date, end_date: value.end_date ?? null,
    start_time: paired || (value.end_date == null && /^([01]\d|2[0-3]):[0-5]\d$/.test(value.start_time)) ? value.start_time : null, end_time: value.end_date != null && paired ? value.end_time : null,
    start_at: validCalendarInstant(value.start_at), end_at: value.end_date == null ? null : validCalendarInstant(value.end_at),
    time_zone: value.time_zone || SERVER_TIME_ZONE, description: typeof value.description === 'string' ? value.description : '', source_url: safeCalendarUrl(value.source_url),
  }
}

export function normalizeCalendarItems(items) { return (Array.isArray(items) ? items : []).map(normalizeCalendarItem).filter(Boolean) }

// Normalized public items have stable ids. Starts and ends may overlap; total does not.
export function summarizeCalendarDay(items, today) {
  const counts = { starts: 0, ends: 0, ongoing: 0, total: 0 }
  const seen = new Set()
  for (const item of items) {
    if (item.source_type === 'PRIVATE_ITEM' || seen.has(item.id) || item.start_date > today || (item.end_date != null && item.end_date < today)) continue
    seen.add(item.id)
    counts.total++
    if (item.start_date === today) counts.starts++
    if (item.end_date === today) counts.ends++
    if (item.start_date < today && (item.end_date == null || item.end_date > today)) counts.ongoing++
  }
  return counts
}

export function calendarStatuses(item, today, now = Date.now()) {
  if (item.source_type === 'PRIVATE_ITEM') return [item.end_date < today ? '已过日期' : item.start_date > today ? '未到日期' : item.start_date === item.end_date ? '今天' : '日期范围内']
  if (item.end_at && Date.parse(item.end_at) <= now) return ['已结束']
  if (item.start_at && Date.parse(item.start_at) > now) return ['即将开始']
  if (!item.end_at && item.end_date != null && item.end_date < today) return ['已结束']
  if (!item.start_at && item.start_date > today) return ['即将开始']
  const labels = []
  if (item.end_date === today) labels.push('今日结束')
  if (item.start_date === today) labels.push('今日开始')
  return labels.length ? labels : ['进行中']
}

export function groupCalendarItems(items, today) {
  const weekEnd = addCalendarDays(today, 7)
  const sections = [{ key: 'today', title: '今天', groups: [] }, { key: 'week', title: '接下来 7 天', groups: [] }, { key: 'later', title: '更晚', groups: [] }]
  const sorted = items.filter(item => item.end_date == null || item.end_date >= today).slice().sort((a, b) => {
    const rank = item => item.end_date === today ? 0 : item.start_date === today ? 1 : item.start_date < today ? 2 : 3
    return rank(a) - rank(b) || a.start_date.localeCompare(b.start_date) || (a.start_time || '').localeCompare(b.start_time || '') || a.id.localeCompare(b.id)
  })
  for (const item of sorted) {
    const date = item.start_date <= today ? today : item.start_date
    const section = sections[date === today ? 0 : date <= weekEnd ? 1 : 2]
    let group = section.groups.find(group => group.date === date)
    if (!group) { group = { date, items: [] }; section.groups.push(group) }
    group.items.push(item)
  }
  return sections
}

export function calendarFilters(query = {}) {
  const first = value => Array.isArray(value) ? value[0] : value
  const game = first(query.game), category = first(query.category), status = first(query.status)
  const requestedGroup = first(query.display_group) === 'FURNITURE' ? 'PERMANENT' : first(query.display_group)
  const displayGroup = Object.hasOwn(CALENDAR_DISPLAY_GROUPS, requestedGroup) ? requestedGroup : ''
  return {
    game: CALENDAR_GAMES.includes(game) ? game : '',
    category: !displayGroup && Object.hasOwn(CALENDAR_CATEGORIES, category) ? category : '',
    display_group: displayGroup,
    // A contradictory shared URL gives the explicit recruitment category priority.
    exclude_recruitment: category !== 'RECRUITMENT' && displayGroup !== 'RECRUITMENT' && ['1', true].includes(first(query.exclude_recruitment)),
    status: Object.hasOwn(CALENDAR_TIME_FILTERS, status) ? status : '',
  }
}

export function calendarFilterQuery(query, patch) {
  const next = { ...calendarFilters(query), ...patch }
  if (patch.display_group) next.category = ''
  if (patch.category) next.display_group = ''
  if (patch.display_group === 'RECRUITMENT') next.exclude_recruitment = false
  if (patch.exclude_recruitment === true && next.display_group === 'RECRUITMENT') next.display_group = ''
  if (patch.category === 'RECRUITMENT') next.exclude_recruitment = false
  else if (patch.exclude_recruitment === true && next.category === 'RECRUITMENT') next.category = ''
  const filters = calendarFilters(next)
  const result = { ...query }
  for (const key of ['game', 'category', 'display_group', 'exclude_recruitment', 'status']) {
    if (filters[key]) result[key] = key === 'exclude_recruitment' ? '1' : filters[key]
    else delete result[key]
  }
  return result
}

export function calendarTimeBounds(item) {
  return {
    start: Date.parse(item.start_at || item.start_date + 'T00:00:00+08:00'),
    end: item.end_date == null ? Infinity : Date.parse(item.end_at || addCalendarDays(item.end_date, 1) + 'T00:00:00+08:00'),
  }
}

export function filterCalendarItems(items, filters, now = Date.now()) {
  return items.filter(item => {
    if (filters.game && item.game !== filters.game) return false
    if (filters.category && item.category !== filters.category) return false
    if (filters.display_group && calendarDisplay(item).group !== filters.display_group) return false
    if (filters.exclude_recruitment && item.category === 'RECRUITMENT') return false
    if (!filters.status) return true
    const { start, end } = calendarTimeBounds(item)
    return start <= now && now < end && (filters.status !== 'ending' || end - now <= CALENDAR_ENDING_WINDOW_MS)
  })
}

export function nextCalendarBoundary(items, now = Date.now()) {
  let next = Infinity
  for (const item of items) {
    const { start, end } = calendarTimeBounds(item)
    for (const time of [start, end, end - CALENDAR_ENDING_WINDOW_MS]) {
      if (time > now && time < next) next = time
    }
  }
  return next
}

export const CALENDAR_VIEWS = Object.freeze({ agenda: '日程', timeline: '时间轴', month: '月历' })
export const CALENDAR_VIEW_STORAGE_KEY = 'yuanhub.activity-calendar.view.v1'
const firstQueryValue = value => Array.isArray(value) ? value[0] : value

export function calendarView(query = {}, preference = '', wide = false) {
  const value = firstQueryValue(query.view)
  if (Object.hasOwn(CALENDAR_VIEWS, value)) return value
  return Object.hasOwn(CALENDAR_VIEWS, preference) ? preference : wide ? 'timeline' : 'agenda'
}

export function calendarAnchorDate(query, today) {
  const value = firstQueryValue(query.date)
  return isCalendarDate(value) ? value : today
}

export function calendarViewQuery(query, patch, today) {
  const result = { ...query }
  if (Object.hasOwn(patch, 'view')) {
    if (Object.hasOwn(CALENDAR_VIEWS, patch.view)) result.view = patch.view
    else delete result.view
  }
  if (Object.hasOwn(patch, 'date')) {
    if (isCalendarDate(patch.date) && patch.date !== today) result.date = patch.date
    else delete result.date
  }
  return result
}

export function calendarDayDistance(from, to) {
  return Math.round((Date.parse(to + 'T00:00:00Z') - Date.parse(from + 'T00:00:00Z')) / 86400000)
}

export function calendarDates(range) {
  return Array.from({ length: calendarDayDistance(range.from, range.to) + 1 }, (_, index) => addCalendarDays(range.from, index))
}

export function shiftCalendarMonth(date, offset) {
  const value = new Date(date + 'T00:00:00Z')
  const day = value.getUTCDate()
  value.setUTCDate(1)
  value.setUTCMonth(value.getUTCMonth() + offset)
  const last = new Date(value)
  last.setUTCMonth(last.getUTCMonth() + 1, 0)
  value.setUTCDate(Math.min(day, last.getUTCDate()))
  return value.toISOString().slice(0, 10)
}

export function monthGridRange(date) {
  const first = date.slice(0, 7) + '-01'
  const from = addCalendarDays(first, -((new Date(first + 'T00:00:00Z').getUTCDay() + 6) % 7))
  const last = addCalendarDays(shiftCalendarMonth(first, 1), -1)
  const count = Math.max(35, Math.ceil((calendarDayDistance(from, last) + 1) / 7) * 7)
  return { from, to: addCalendarDays(from, count - 1) }
}

export function timelineRange(date) { return { from: addCalendarDays(date, -7), to: addCalendarDays(date, 27) } }
export function timelineWeekRange(date) { return { from: addCalendarDays(date, -1), to: addCalendarDays(date, 5) } }

export function calendarRequestRange(view, date, today) {
  if (view === 'month') return monthGridRange(date)
  if (view === 'timeline') return timelineRange(date)
  return { from: today, to: addCalendarDays(today, 90) }
}

export function timelineItemPosition(item, range) {
  if ((item.end_date != null && item.end_date < range.from) || item.start_date > range.to) return null
  const start = item.start_date < range.from ? range.from : item.start_date
  const end = item.end_date == null || item.end_date > range.to ? range.to : item.end_date
  return {
    column: calendarDayDistance(range.from, start) + 1,
    span: calendarDayDistance(start, end) + 1,
    clippedStart: item.start_date < range.from,
    clippedEnd: item.end_date == null || item.end_date > range.to,
  }
}

// Pack only visible date intervals; inclusive end dates cannot share a start day.
export function timelineLanes(items, range) {
  const entries = items.map(item => ({ item, position: timelineItemPosition(item, range) }))
    .filter(entry => entry.position)
    .sort((a, b) => a.position.column - b.position.column || b.position.span - a.position.span || privateTimeOrder(a.item, b.item) || a.item.id.localeCompare(b.item.id))
  const lanes = [], ends = []
  for (const entry of entries) {
    // ponytail: scan concurrent lanes; use a heap if real event volume warrants it.
    let lane = ends.findIndex(end => end < entry.position.column)
    if (lane < 0) { lane = lanes.length; lanes.push([]) }
    lanes[lane].push(entry)
    ends[lane] = entry.position.column + entry.position.span - 1
  }
  return lanes
}

export function calendarItemsOnDay(items, date) {
  const seen = new Set()
  return items.filter(item => {
    if (seen.has(item.id) || item.start_date > date || (item.end_date != null && item.end_date < date)) return false
    seen.add(item.id)
    return true
  }).sort((a, b) => Number(b.end_date === date) - Number(a.end_date === date) || a.start_date.localeCompare(b.start_date) || privateTimeOrder(a, b) || a.id.localeCompare(b.id))
}

function privateTimeOrder(a, b) {
  const privateA = a.source_type === 'PRIVATE_ITEM', privateB = b.source_type === 'PRIVATE_ITEM'
  return Number(privateA) - Number(privateB) || (privateA && privateB ? (a.start_time || '').localeCompare(b.start_time || '') : 0)
}

export function monthCalendarDays(items, date) {
  return calendarDates(monthGridRange(date)).map(day => ({ date: day, inMonth: day.slice(0, 7) === date.slice(0, 7), items: calendarItemsOnDay(items, day) }))
}

// Pack weekly slices without changing event identity or the inclusive business dates.
export function monthCalendarWeeks(items, date, maxRows = 3) {
  const byId = new Map()
  for (const item of items) if (!byId.has(item.id)) byId.set(item.id, item)
  const unique = [...byId.values()]
    .sort((a, b) => a.start_date.localeCompare(b.start_date) || (b.end_date || '9999-12-31').localeCompare(a.end_date || '9999-12-31') || a.id.localeCompare(b.id))
  const days = monthCalendarDays(unique, date), weeks = []
  let previousRows = new Map()
  for (let offset = 0; offset < days.length; offset += 7) {
    const weekDays = days.slice(offset, offset + 7)
    const range = { from: weekDays[0].date, to: weekDays[6].date }
    const lanes = [], currentRows = new Map()
    const entries = unique.map(item => ({ item, position: timelineItemPosition(item, range) })).filter(entry => entry.position)
    // Continuing events reserve their old rows before new events fill the gaps.
    entries.sort((a, b) => Number(previousRows.has(b.item.id)) - Number(previousRows.has(a.item.id)))
    for (const entry of entries) {
      const { column, span } = entry.position
      const available = row => !(lanes[row] || []).some(other => column < other.position.column + other.position.span && other.position.column < column + span)
      let row = previousRows.get(entry.item.id)
      if (row == null || !available(row)) {
        row = 0
        while (!available(row)) row++
      }
      lanes[row] ||= []
      lanes[row].push({ ...entry, row })
      currentRows.set(entry.item.id, row)
    }
    // Drop empty rows when shorter events end, keeping continuing rows ordered.
    const packed = lanes.filter(lane => lane?.length).flatMap((lane, row) => lane.map(entry => {
      currentRows.set(entry.item.id, row)
      return { ...entry, row }
    }))
    const segments = packed.filter(entry => entry.row < maxRows)
    const visibleOnDay = index => new Set(segments.filter(({ position }) => position.column <= index + 1 && position.column + position.span > index + 1).map(entry => entry.item.id))
    weeks.push({
      ...range, segments, rowCount: Math.max(0, ...segments.map(entry => entry.row + 1)),
      days: weekDays.map((day, index) => {
        const visible = visibleOnDay(index)
        return { ...day, hiddenCount: day.items.filter(item => !visible.has(item.id)).length }
      }),
    })
    previousRows = currentRows
  }
  return weeks
}

export function calendarDateLabel(date, options = { month: 'long', day: 'numeric', weekday: 'short' }) {
  return new Intl.DateTimeFormat('zh-CN', { ...options, timeZone: 'UTC' }).format(new Date(date + 'T00:00:00Z'))
}

function validCalendarInstant(value) {
  return typeof value === 'string' && /(?:Z|[+-]\d{2}:\d{2})$/.test(value) && Number.isFinite(Date.parse(value)) ? value : null
}
export function calendarEnded(item, today, now = Date.now()) {
  return item.end_at ? Date.parse(item.end_at) <= now : item.end_date != null && item.end_date < today
}
export function calendarDeadline(item, today, now = Date.now()) {
  if (item.source_type === 'PRIVATE_ITEM') return ''
  if (item.end_at && Date.parse(item.end_at) <= now) return '已截止'
  if (item.start_at && Date.parse(item.start_at) > now) {
    const startDay = serverToday(new Date(item.start_at))
    return startDay === today ? '今天稍后开始' : `${calendarDayDistance(today, startDay)} 天后开始`
  }
  if (item.end_at && (item.start_at || item.start_date <= today)) {
    const minutes = Math.ceil((Date.parse(item.end_at) - now) / 60000)
    if (minutes < 1440) return minutes < 60 ? `还有 ${minutes} 分钟` : `还有 ${Math.ceil(minutes / 60)} 小时`
    return `还有 ${Math.ceil(minutes / 1440)} 天`
  }
  if (item.start_date > today) return `${calendarDayDistance(today, item.start_date)} 天后开始`
  if (item.end_date == null) return '持续进行'
  if (item.end_date < today) return ''
  const days = calendarDayDistance(today, item.end_date)
  return days === 0 ? '今天结束' : days === 1 ? '明天结束' : `还有 ${days} 天`
}

export function calendarPoolRemaining(item, today, now = Date.now()) {
  if (item.source_type === 'PRIVATE_ITEM' || item.category !== 'RECRUITMENT' || item.end_date == null) return ''
  if (item.start_at ? Date.parse(item.start_at) > now : item.start_date > today) return ''
  if (calendarEnded(item, today, now)) return ''
  const deadline = calendarDeadline(item, today, now)
  if (deadline === '今天结束') return '（今天结束）'
  if (deadline === '明天结束') return '（剩 1 天）'
  return deadline.startsWith('还有 ') ? `（${deadline.replace('还有 ', '剩 ')}）` : ''
}

export function calendarRangeLabel(item) {
  if (item.source_type === 'PRIVATE_ITEM') {
    const multiDay = item.start_date !== item.end_date
    const range = multiDay ? `${item.start_date} — ${item.end_date}` : item.start_date
    return `${range} · ${item.start_time ? (multiDay ? '开始日 ' : '') + item.start_time + '（上海时间）' : '全天'}`
  }
  const start = item.start_date + (item.start_time ? ' ' + item.start_time : '')
  const end = item.end_date == null ? '持续进行' : item.end_date + (item.end_time ? ' ' + item.end_time : '')
  return `${start} — ${end}`
}

export function calendarForm(entry = null) {
  const item = entry?.item || {}
  return { id: item.id || '', version: entry?.version ?? null, game: item.game || CALENDAR_GAMES[0], title: item.title || '', category: item.category || 'ACTIVITY', subtype: item.subtype || (entry ? '' : 'LARGE_EVENT'), subtype_detail: item.subtype_detail || '', start_date: item.start_date || '', end_date: item.end_date || '', precise: !!(item.start_time || item.end_time), start_time: item.start_time || '', end_time: item.end_time || '', time_zone: item.time_zone || SERVER_TIME_ZONE, description: item.description || '', source_url: item.source_url || '', source_note: entry?.source_note || '', enabled: entry?.enabled !== false }
}

export function validateCalendarForm(form) {
  const errors = validateCalendarClassification(form)
  if (!CALENDAR_GAMES.includes(form.game)) errors.game = '请选择游戏。'
  if (!form.title.trim() || form.title.trim().length > 120) errors.title = '请填写 1–120 字的标题。'
  if (!Object.hasOwn(MANUAL_CATEGORIES, form.category)) errors.category = '请选择手工活动类型；招募在卡池管理维护。'
  if (!isCalendarDate(form.start_date)) errors.start_date = '请填写有效日期。'
  if (form.end_date && !isCalendarDate(form.end_date)) errors.end_date = '请填写有效日期。'
  if (form.end_date && !errors.start_date && !errors.end_date && form.end_date < form.start_date) errors.end_date = '结束日期不能早于开始日期。'
  if (form.precise) {
    for (const key of (form.end_date ? ['start_time', 'end_time'] : ['start_time'])) if (!/^([01]\d|2[0-3]):[0-5]\d$/.test(form[key])) errors[key] = '请填写有效时间；有结束日期时开始、结束时间须成对填写。'
    if (!errors.start_time && !errors.end_time && form.start_date === form.end_date && form.end_time < form.start_time) errors.end_time = '同日结束时间不能早于开始时间。'
  }
  for (const key of ['description', 'source_note']) if (form[key].length > 1000) errors[key] = '最多填写 1000 字。'
  const sourceUrl = safeCalendarUrl(form.source_url)
  if (form.source_url && (form.source_url.length > 2048 || !sourceUrl || sourceUrl.length > 2048)) errors.source_url = '请填写完整的 http/https 来源链接，最多 2048 字。'
  if (form.id && (!Number.isInteger(form.version) || form.version < 0)) errors.version = '版本信息缺失，请返回列表刷新后重试。'
  return errors
}

export function calendarPayload(form) {
  const body = { game: form.game, title: form.title.trim(), category: form.category, subtype: form.subtype || null, subtype_detail: form.subtype_detail || null, start_date: form.start_date, end_date: form.end_date || null, start_time: form.precise ? form.start_time : null, end_time: form.precise && form.end_date ? form.end_time : null, time_zone: form.time_zone, description: form.description.trim() || null, source_url: safeCalendarUrl(form.source_url) || null, source_note: form.source_note.trim() || null, enabled: form.enabled }
  if (form.id) body.expected_version = form.version
  return body
}
