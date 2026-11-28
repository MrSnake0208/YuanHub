// 据点升级规划算法（Fusion 定稿）：只读据点配置，无主观汇率。
// - 跨建筑统一口径：单座满级产能进度增量 (ΔR / R_10) ÷ Δ乌木
// - 单产物视图口径：每小时产出真实增量 ΔR ÷ Δ乌木
import { buildCost, buildings, cities } from './stronghold.js'

export const maxLevel = 10
export const productionOrder = ['商行', '书馆', '歌楼', '驿馆', '织户']
export const ALL_SCOPE = 'all'

const EPS = 1e-9

export function productionRate(row) {
  return row ? row.yieldAmount * 3600 / row.secondsPerYield : 0
}

export function rateAt(name, level) {
  return level > 0 ? productionRate(buildings[name].levels[level - 1]) : 0
}

function storageAt(name, level) {
  return level > 0 ? buildings[name].levels[level - 1].storageHours : 0
}

function stepCost(name, level) {
  return level === 0 ? buildCost : buildings[name].levels[level - 1].nextCost
}

function rangeCost(name, from, to) {
  let wood = 0
  let material = 0
  for (let level = from; level < to; level += 1) {
    const [w, m] = stepCost(name, level)
    wood += w
    material += m
  }
  return [wood, material]
}

// 单步「每乌木增量」低于下一步时视为深坑（如商行 4→5、7→8），整段跨过时标「直跳避坑」。
function spansPit(name, from, to) {
  const slope = level => (rateAt(name, level + 1) - rateAt(name, level)) / stepCost(name, level)[0]
  for (let level = from; level <= to - 2; level += 1) {
    if (slope(level) + EPS < slope(level + 1)) return true
  }
  return false
}

// 三档奖励不同的城池（由配置自动识别：广陵、雒阳、东阳、偃师、寿春、丹阳）。
const travelCities = new Set(
  cities
    .filter(city => city.rewards.some(items => items.join() !== city.rewards[0].join()))
    .map(city => city.name),
)
const travelTier = level => level >= 7 ? 3 : level >= 4 ? 2 : level >= 1 ? 1 : 0

export function cityBuildingNames(city) {
  return city.buildingOrder ?? ['商行', '书馆', city.specialty]
}

export function levelOf(record, city, name) {
  const stored = record.levels[city.name]?.[name]
  if (Number.isInteger(stored) && stored >= 1 && stored <= maxLevel) return stored
  return record.active[city.name] === name ? 1 : 0
}

export function activeEntries(record) {
  return cities.flatMap((city, order) => {
    const name = record.active[city.name]
    if (!name || !buildings[name]) return []
    const { product, unit, material } = buildings[name]
    const otherHighest = Math.max(
      0,
      ...cityBuildingNames(city)
        .filter(other => other !== name)
        .map(other => levelOf(record, city, other)),
    )
    return [{
      key: city.name, order, city, name, product, unit, material,
      level: levelOf(record, city, name), otherHighest, travel: travelCities.has(city.name),
    }]
  })
}

export function scopeOptions(entries) {
  return productionOrder
    .filter(name => entries.some(entry => entry.name === name))
    .map(name => ({ key: buildings[name].product, label: buildings[name].product, product: buildings[name].product }))
}

export function inScope(entries, scope) {
  return scope === ALL_SCOPE ? entries : entries.filter(entry => entry.product === scope)
}

function valueOf(scope) {
  return scope === ALL_SCOPE
    ? (entry, level) => rateAt(entry.name, level) / rateAt(entry.name, maxLevel)
    : (entry, level) => rateAt(entry.name, level)
}

export function describeMove(entry, from, to) {
  const [wood, material] = rangeCost(entry.name, from, to)
  const tags = []
  if (spansPit(entry.name, from, to)) tags.push({ kind: 'skip', text: '直跳避坑' })
  const storageGain = storageAt(entry.name, to) - storageAt(entry.name, from)
  if (from > 0 && storageGain > 0) tags.push({ kind: 'storage', text: `存积 +${storageGain}h` })
  if (entry.travel) {
    const before = travelTier(Math.max(from, entry.otherHighest))
    const after = travelTier(Math.max(to, entry.otherHighest))
    if (after > before) tags.push({ kind: 'travel', text: `游历升 ${after}★` })
  }
  return {
    entry, from, to, wood, material,
    rateBefore: rateAt(entry.name, from),
    rateAfter: rateAt(entry.name, to),
    rateGain: rateAt(entry.name, to) - rateAt(entry.name, from),
    tags,
  }
}

// 上凸包：从当前等级跳到平均每乌木收益最高的目标等级（并列取更近一级）。
function hullSegments(entry, value, from = entry.level) {
  const segments = []
  let current = from
  while (current < maxLevel) {
    let best = null
    for (let target = current + 1; target <= maxLevel; target += 1) {
      const slope = (value(entry, target) - value(entry, current)) / rangeCost(entry.name, current, target)[0]
      if (!best || slope > best.slope + EPS) best = { to: target, slope }
    }
    segments.push({ from: current, to: best.to, slope: best.slope })
    current = best.to
  }
  return segments
}

// 零输入：按凸包段性价比归并出连续升级队列。
export function upgradeQueue(entries, scope) {
  const value = valueOf(scope)
  const lanes = inScope(entries, scope).map(entry => ({ entry, segments: hullSegments(entry, value), index: 0 }))
  const queue = []
  for (;;) {
    let pick = null
    for (const lane of lanes) {
      const segment = lane.segments[lane.index]
      if (segment && (!pick || segment.slope > pick.segment.slope + EPS)) pick = { lane, segment }
    }
    if (!pick) break
    pick.lane.index += 1
    const move = describeMove(pick.lane.entry, pick.segment.from, pick.segment.to)
    queue.push({ ...move, slope: pick.segment.slope, rowKey: `${move.entry.key}:${move.from}` })
  }
  return queue
}

export function buildSlope(city, scope) {
  const names = cityBuildingNames(city).filter(name => scope === ALL_SCOPE || buildings[name].product === scope)
  if (!names.length) return null
  return Math.min(...names.map(name => (scope === ALL_SCOPE ? 1 / rateAt(name, maxLevel) : 1) * rateAt(name, 1) / buildCost[0]))
}
