import { getGarrisonOptions } from '../api/operator.js'
import { getCurrentStarLoadout } from '../api/starLoadout.js'
import { getCurrentStarState } from '../api/starState.js'
import { STAR_QUALITY_LABELS } from '../data/starDiscs.js'
import { characterIdOf, getDeficits } from './taishanPlanner.js'

const MAX_BATCH = 40
const requestTimes = new Map()
const blockedUntil = new Map()
const mainSlots = ['main1', 'main2', 'main3']
export const statField = requirement => requirement.attack ? 'attack' : requirement.hp ? 'hp' : null
export const targetKey = (id, stat, threshold) => JSON.stringify([id, stat, threshold])
const stoneKey = stone => `${stone.name}|${stone.level}|${stone.breakthrough_stage}`
const knownStone = stone => typeof stone?.name === 'string' && stone.quality === 'orange' &&
  Number.isSafeInteger(stone.level) && Number.isSafeInteger(stone.breakthrough_stage)
export const manualPanel = agent => agent.isManual || agent.attackSource === 'manual' || agent.hpSource === 'manual'

export function seatStarTarget(agent, requirement, deficits) {
  const stat = statField(requirement)
  if (!stat || manualPanel(agent) || deficits.length !== 1 ||
      deficits[0].field !== stat || deficits[0].current == null) return null
  const threshold = requirement[stat]
  return { key: targetKey(agent.id, stat, threshold), operatorId: agent.id, stat, threshold }
}

export async function readTaishanStars(accountId) {
  const [state, loadout] = await Promise.all([
    getCurrentStarState(accountId, { fresh: true }), getCurrentStarLoadout(accountId),
  ])
  const versions = [state?.generation, state?.revision, loadout?.generation, loadout?.revision]
  if (state?.account_id !== accountId || loadout?.account_id !== accountId ||
      !versions.every(v => Number.isSafeInteger(v) && v >= 0) ||
      (loadout.generation !== state.generation && loadout.revision !== 0) ||
      !Array.isArray(state.inventory) || !loadout.loadouts || Array.isArray(loadout.loadouts)) {
    throw new Error('星石快照不可用')
  }
  const mainStones = state.inventory.filter(stone => stone.kind === 'main')
  const inventory = new Map(mainStones.map(stone => [stone.instance_id, stone]))
  const equipped = new Map(Object.entries(loadout.loadouts).map(([id, slots]) => [
    id, mainSlots.flatMap(slot => slots[slot] ? [inventory.get(slots[slot])] : []),
  ]))
  return { versions, equipped, mainStones, hasBorrowableStones: mainStones.some(knownStone) }
}

export function borrowingTargets(box, plan, unavailableCharacters) {
  const pinnedCharacters = new Set([...plan.assignedMap.values()]
    .filter(seat => seat.pinned).map(seat => characterIdOf(seat.agent)))
  const groups = new Map()
  const targets = new Map()
  for (const stage of plan.stages) {
    if (stage.locked || stage.done) continue
    for (const { seats } of stage.conditions) {
      const requirement = seats[0]?.requirement
      const stat = requirement && statField(requirement)
      if (!stat) continue
      const threshold = requirement[stat]
      const pinIds = new Set(seats.filter(seat => seat.pinned).map(seat => seat.agent.id))
      const groupKey = targetKey('', stat, threshold)
      if (!groups.has(groupKey)) groups.set(groupKey, new Map())
      const group = groups.get(groupKey)
      for (const agent of box) {
        const character = characterIdOf(agent)
        if (manualPanel(agent) || unavailableCharacters.has(character) ||
            (pinnedCharacters.has(character) && !pinIds.has(agent.id))) continue
        const deficits = getDeficits(agent, requirement)
        if (deficits?.length !== 1 || deficits[0].field !== stat) continue
        const key = targetKey(agent.id, stat, threshold)
        const target = { key, operatorId: agent.id, stat, threshold }
        if (pinIds.has(agent.id)) targets.set(key, target)
        else group.set(key, { target, gap: agent[stat] == null ? Infinity : threshold - agent[stat] })
      }
    }
  }
  // shortcut: 每种门槛只试最接近的 6 位，更多候选要等服务端扩大计算预算。
  for (const group of groups.values()) {
    const closest = [...group.values()].sort((a, b) => a.gap - b.gap).slice(0, 6)
    for (const { target } of closest) targets.set(target.key, target)
  }
  return [...targets.values()]
}

function readOptions(response, batch, cache, snapshot) {
  const { stone_pool: stones, results, rule_version: rule } = response ?? {}
  const versions = [response?.star_state_generation, response?.star_state_revision,
    response?.star_loadout_generation, response?.star_loadout_revision]
  if (!rule || (cache.rule && cache.rule !== rule) || (snapshot.rule && snapshot.rule !== rule) ||
      !versions.every((v, i) => v === snapshot.versions[i]) ||
      !Array.isArray(stones) || !Array.isArray(results) || results.length !== batch.length) {
    throw new Error('星石快照不可用')
  }
  const pool = new Map(stones.map(stone => {
    if (!knownStone(stone) || stone.key !== stoneKey(stone) ||
        !Number.isSafeInteger(stone.count) || stone.count < 1) throw new Error('星石库存无效')
    return [stone.key, stone]
  }))
  if (pool.size !== stones.length) throw new Error('星石库存重复')

  const rows = batch.map(({ key, operatorId, stat, threshold }, index) => {
    const row = results[index]
    if (row?.operator_id !== operatorId || row.stat !== stat || row.threshold !== threshold ||
        !['current_pass', 'options', 'not_found', 'unavailable'].includes(row.status) ||
        !Array.isArray(row.options) || row.options.length > 8) throw new Error('星石方案目标不一致')
    if (row.reason === 'generation_mismatch') throw new Error('星石快照不可用')
    if (row.status === 'unavailable') return [key, { options: [], status: row.status }]
    const options = row.options.flatMap(option => {
      if (!Number.isSafeInteger(option?.value) || option.value < threshold ||
          !Number.isSafeInteger(option.change_count) || option.change_count < 0 ||
          !Array.isArray(option.stones) || option.stones.length > 3) return []
      const stones = option.stones.map(stone => pool.get(stone?.key))
      return stones.every(Boolean) ? [{
        value: option.value, changes: option.change_count, stones,
        estimated: Array.isArray(option.assumed_fields) && option.assumed_fields.length > 0,
      }] : []
    })
    // 搜索超限时 reason 会变，但有佩戴记录的空原配仍是规格待核。
    const currentUnknown = (row.reason?.startsWith('current_main_') || snapshot.equipped.get(operatorId)?.length > 0) &&
      options.some(option => !option.changes && !option.stones.length)
    return [key, {
      options: currentUnknown ? options.filter(option => option.changes > 0 || option.stones.length) : options,
      status: row.status, currentUnknown, searchExhausted: row.reason === 'search_budget_exhausted',
    }]
  })
  cache.rule = rule
  cache.pool = pool
  for (const [key, row] of rows) cache.results.set(key, row)
}

export function cachedTaishanStars(cache, snapshot, targets) {
  if (!cache.pool || !targets.every(target => cache.results.has(target.key))) return null
  const results = new Map(targets.map(({ key }) => [key, cache.results.get(key)]))
  return { pool: cache.pool, equipped: snapshot.equipped, results }
}

export async function fetchTaishanStars(cache, snapshot, targets, userId, accountId, isCurrent) {
  const missing = targets.filter(target => !cache.results.has(target.key))
  for (let i = 0; i < missing.length; i += MAX_BATCH) {
    if (!isCurrent()) return null
    const now = Date.now()
    const times = (requestTimes.get(userId) ?? []).filter(time => now - time < 60_000)
    if (times.length >= 10 || now < (blockedUntil.get(userId) ?? 0)) return null
    requestTimes.set(userId, [...times, now])
    const batch = missing.slice(i, i + MAX_BATCH)
    try {
      const response = await getGarrisonOptions({ accountId, userId, targets: batch })
      readOptions(response, batch, cache, snapshot)
    } catch (error) {
      if (error.status === 429) blockedUntil.set(userId, Date.now() + 60_000)
      throw error
    }
  }
  return cachedTaishanStars(cache, snapshot, targets)
}

export function starChoices(data, agent, requirement) {
  const field = statField(requirement)
  if (!data || !field || manualPanel(agent)) return []
  return data.results.get(targetKey(agent.id, field, requirement[field]))?.options ?? []
}

export function allocateStageStars(stage, data) {
  const result = new Map()
  if (!data || stage.done || stage.locked) return result
  const remaining = new Map([...data.pool].map(([key, stone]) => [key, stone.count]))
  const pending = []
  for (const { seats } of stage.conditions) {
    for (const seat of seats) {
      const stat = statField(seat.requirement)
      if (!stat || !seat.agent) continue
      if (!seat.deficits?.length) {
        for (const stone of data.equipped.get(seat.agent.id) ?? []) {
          if (!knownStone(stone)) continue
          const key = stoneKey(stone)
          if (remaining.has(key)) remaining.set(key, remaining.get(key) - 1)
        }
      } else if (seat.deficits.length === 1 && seat.deficits[0].field === stat) {
        const options = starChoices(data, seat.agent, seat.requirement)
        if (options.length) pending.push({ seat, options })
      }
    }
  }
  if ([...remaining.values()].some(count => count < 0)) return result

  let bestCount = -1
  let bestCost = Infinity
  const chosen = []
  function search(index, count, cost) {
    const upperBound = count + pending.length - index
    if (upperBound < bestCount || (upperBound === bestCount && cost >= bestCost)) return
    if (index === pending.length) {
      bestCount = count
      bestCost = cost
      result.clear()
      chosen.forEach((option, i) => {
        if (option) result.set(pending[i].seat.key, option)
      })
      return
    }

    for (const option of pending[index].options) {
      // 每颗都扣，连方案内重复的同规格星石也计入库存约束。
      for (const { key } of option.stones) remaining.set(key, remaining.get(key) - 1)
      if (option.stones.every(({ key }) => remaining.get(key) >= 0)) {
        chosen[index] = option
        search(index + 1, count + 1, cost + option.changes)
      }
      for (const { key } of option.stones) remaining.set(key, remaining.get(key) + 1)
    }
    chosen[index] = null
    search(index + 1, count, cost)
  }
  search(0, 0, 0)
  return result
}

export function stoneLabels(stones, inventory) {
  return stones.map(stone => {
    const differentStage = Number.isSafeInteger(stone.breakthrough_stage) && inventory.some(other =>
      other.name === stone.name && other.level === stone.level &&
      Number.isSafeInteger(other.breakthrough_stage) && other.breakthrough_stage !== stone.breakthrough_stage)
    const quality = STAR_QUALITY_LABELS[stone.quality] ?? stone.quality
    return `${stone.name} · ${quality} ${stone.level} 级${differentStage ? `（突破 ${stone.breakthrough_stage}）` : ''}`
  })
}

export function equippedStoneText(snapshot, agent) {
  if (manualPanel(agent)) return '手填面板'
  const stones = snapshot?.equipped?.get(agent.id)
  if (!stones || stones.some(stone => !stone)) return '没有主星记录'
  return stones.length ? stoneLabels(stones, snapshot.mainStones).join('、') : '未戴主星'
}
