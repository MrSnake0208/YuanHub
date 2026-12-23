import { isPermanentRecruitmentPool } from '@/data/recruitmentPoolTypes.js'
import { maxHeight } from '@/utils/shareImage.js'
import { sharePoolDetails } from './recruitmentShareImage.js'

export const archiveTooLong = '记录太多，一张图放不下'
const dot = date => date.replaceAll('-', '.')

function dates({ start_date: start, end_date: end }, permanent) {
  if (permanent) return '无限期'
  if (!start) return end ? dot(end) + ' 止' : '日期未知'
  if (!end) return dot(start) + ' 起'
  return dot(start) + ' – ' + dot(end.slice(0, 4) === start.slice(0, 4) ? end.slice(5) : end)
}

export function recruitmentArchiveSnapshot(archive, catalog, agents, records) {
  const byPool = new Map()
  for (const event of records) {
    if (!byPool.has(event.pool_id)) byPool.set(event.pool_id, [])
    byPool.get(event.pool_id).push(event)
  }
  const pools = []
  for (const pool of archive.pools) {
    const id = pool.pool_id, total = archive.pool_summaries?.[id]?.known_total_pulls
    if (!byPool.has(id) && !(total > 0)) continue
    const { definition, name, type, upAgents, rows } = sharePoolDetails(pool, catalog, agents, byPool.get(id) || [])
    if (!rows.length && !(total > 0)) continue
    const permanent = isPermanentRecruitmentPool(definition)
    const start = permanent ? '' : definition.start_date || ''
    pools.push({
      id, name, type, total, permanent, start, year: start.slice(0, 4),
      dateLabel: dates(definition, permanent), ups: permanent ? [] : upAgents, rows,
    })
  }
  pools.sort((a, b) => Number(a.permanent) - Number(b.permanent) || b.start.localeCompare(a.start))
  const years = [...new Set(pools.filter(pool => pool.rows.length && pool.year).map(pool => pool.year))]
  const { known_total_pulls, event_count, four_star_count, average_gold_pulls } = archive.summary
  return {
    game: archive.game_snapshot, pools, years, generatedAt: new Date().toLocaleDateString('sv-SE'),
    all: { pulls: known_total_pulls, golds: event_count - four_star_count, average: average_gold_pulls?.toFixed(1) },
  }
}

function groupStats(pools, permanent) {
  const rows = pools.flatMap(pool => pool.rows)
  const known = rows.filter(row => row.pull_span > 0)
  return {
    label: permanent ? '常驻池' : '限时池',
    pulls: pools.reduce((sum, pool) => sum + (pool.total ?? 0), 0),
    golds: rows.length,
    average: known.length ? (known.reduce((sum, row) => sum + row.pull_span, 0) / known.length).toFixed(1) : null,
    missed: permanent ? null : rows.filter(row => row.up_status === 'non_up').length,
  }
}

export function recruitmentShareRange(snapshot, year) {
  const selected = year ? snapshot.pools.filter(pool => pool.year === year) : snapshot.pools
  const pools = selected.filter(pool => pool.rows.length)
  const empty = selected.filter(pool => !pool.rows.length)
  const groups = []
  for (const permanent of [false, true]) {
    const group = selected.filter(pool => pool.permanent === permanent)
    if (group.length) groups.push(groupStats(group, permanent))
  }
  const starts = pools.map(pool => pool.start.slice(0, 7)).filter(Boolean)
  const first = starts.at(-1), last = starts[0]
  return {
    title: year ? year + ' 年卡池' : '全部卡池',
    range: first === last ? dot(first || '') : dot(first) + ' – ' + dot(last),
    game: snapshot.game, pools, groups,
    all: year ? groups[0] : snapshot.all,
    empty: { count: empty.length, pulls: empty.reduce((sum, pool) => sum + pool.total, 0) },
  }
}

export function checkArchiveSize(pools) {
  // 页头、统计和页脚至少 310px，每池另计标题、留白和 32px 明细行。
  const minimum = pools.reduce((height, pool) => height + 78 + pool.rows.length * 32, 310)
  if (minimum > maxHeight) throw new Error(archiveTooLong)
}
