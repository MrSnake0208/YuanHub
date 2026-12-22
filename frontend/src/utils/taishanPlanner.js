const numberFormat = new Intl.NumberFormat('zh-CN')
const statFields = [['level', '等级'], ['attack', '攻击'], ['hp', '生命']]
const profIcons = { 地: 'earth', 水: 'water', 火: 'fire', 风: 'wind', 阳: 'yang', 阴: 'yin', 混沌: 'chaos' }

export const formatNum = value => value == null ? '—' : numberFormat.format(value)
export const panelValue = value => Number.isSafeInteger(value) && value >= 0 ? value : null
export const levelLabel = value => value == null ? '等级待补录' : `Lv${value}`
export const canJoinBattle = (rule, agent) => !rule.battleAllow?.length || rule.battleAllow.some(attr => agent.prof.includes(attr))

export function conditionChips(slot) {
  const chips = []
  if (slot.attr) {
    chips.push({
      kind: 'attr',
      text: `${slot.attr.join('/')}属性`,
      icons: slot.attr.filter(attr => profIcons[attr]).map(attr => `${import.meta.env.BASE_URL}assets/prof-icons/${profIcons[attr]}.webp`),
    })
  }
  if (slot.job) chips.push({ kind: 'job', text: slot.job.join('/') })
  if (slot.level) chips.push({ kind: 'level', text: `Lv≥${slot.level}` })
  if (slot.attack) chips.push({ kind: 'stat', text: `攻 ≥ ${formatNum(slot.attack)}` })
  if (slot.hp) chips.push({ kind: 'stat', text: `血 ≥ ${formatNum(slot.hp)}` })
  return chips
}

export function applyPanelOverrides(box, overrides) {
  return box.map(agent => {
    const patch = Object.hasOwn(overrides, agent.id) ? overrides[agent.id] : null
    const manualAttack = panelValue(patch?.attack)
    const manualHp = panelValue(patch?.hp)
    const attack = manualAttack ?? agent.attack
    const hp = manualHp ?? agent.hp
    return {
      ...agent, attack, hp, manualAttack, manualHp,
      autoAttack: agent.attack, autoHp: agent.hp,
      isManual: manualAttack != null || manualHp != null,
      needsPanel: attack == null || hp == null,
    }
  })
}

export const characterIdOf = agent => agent.characterId ?? agent.id

// 同角色共用容量为 1 的出口，每张卡保留独立的候选边和费用。
function minCostMatch(candidates, available) {
  const characterNodes = new Map()
  for (const agent of available) {
    const id = characterIdOf(agent)
    if (!characterNodes.has(id)) characterNodes.set(id, candidates.length + characterNodes.size)
  }
  const source = candidates.length + characterNodes.size
  const sink = source + 1
  const graph = Array.from({ length: sink + 1 }, () => [])
  function add(from, to, cost) {
    const edge = { to, cost, remaining: 1, reverse: graph[to].length }
    graph[to].push({ to: from, cost: -cost, remaining: 0, reverse: graph[from].length })
    graph[from].push(edge)
    return edge
  }

  const edges = candidates.map((options, seat) => {
    add(source, seat, 0)
    return options.map(option => ({
      option, edge: add(seat, characterNodes.get(characterIdOf(option.agent)), option.cost),
    }))
  })
  for (const node of characterNodes.values()) add(node, sink, 0)

  while (true) {
    const distance = Array(graph.length).fill(Infinity)
    const predecessor = Array(graph.length)
    const queued = new Set([source])
    const queue = [source]
    distance[source] = 0
    for (let head = 0; head < queue.length; head += 1) {
      const node = queue[head]
      queued.delete(node)
      if (node === sink) continue
      for (const edge of graph[node]) {
        const next = distance[node] + edge.cost
        if (!edge.remaining || edge.to === source || next >= distance[edge.to]) continue
        distance[edge.to] = next
        predecessor[edge.to] = [node, edge]
        if (!queued.has(edge.to)) {
          queued.add(edge.to)
          queue.push(edge.to)
        }
      }
    }
    if (!predecessor[sink]) break
    for (let node = sink; node !== source;) {
      const [previous, edge] = predecessor[node]
      edge.remaining = 0
      graph[node][edge.reverse].remaining = 1
      node = previous
    }
  }

  return edges.map(options => options.find(({ edge }) => edge.remaining === 0)?.option)
}

function verifyText(agent, requirement) {
  const stats = []
  if (requirement.attack) stats.push(`攻 ${formatNum(agent.attack)}`)
  if (requirement.hp) stats.push(`血 ${formatNum(agent.hp)}`)
  if (!stats.length) stats.push([agent.prof.join('/'), agent.subProf.join('/')].filter(Boolean).join('·'))
  return [levelLabel(agent.level), ...stats].filter(Boolean).join(' · ')
}

export function primaryStat(agent, requirement) {
  if (requirement.attack) return `攻 ${formatNum(agent.attack)}`
  if (requirement.hp) return `血 ${formatNum(agent.hp)}`
  return levelLabel(agent.level)
}

export function getDeficits(agent, requirement) {
  if (requirement.attr && !requirement.attr.some(attr => agent.prof.includes(attr))) return null
  if (requirement.job && !requirement.job.some(job => agent.subProf.includes(job))) return null
  return statFields.flatMap(([field, label]) => {
    const target = requirement[field]
    const current = agent[field]
    return target && (current == null || current < target) ? [{ field, label, current, target }] : []
  })
}

function surplusCost(agent, requirement) {
  const relative = (value, threshold) => Math.round(10000 * value / (value + threshold))
  const excess = statFields.reduce((sum, [field]) => {
    const target = requirement[field]
    return target ? sum + relative(agent[field] - target, target) : sum
  }, 0)
  // 同样贴近门槛时，仍优先留下整体练度较高的密探。
  const strength = relative(agent.level ?? 0, 100) +
    relative(agent.attack ?? 0, 7500) + relative(agent.hp ?? 0, 30000)
  return excess * 30001 + strength
}

function trainingCost(deficits, agent) {
  // 将不同数值的差距换成可相加的整数费用；未读到的面板只需要玩家先核对。
  const scales = { level: 60000, attack: 50, hp: 12 }
  return deficits.reduce((cost, { field, current, target }) => {
    if (current == null && field !== 'level') return cost + Math.max(1, 10 - Math.floor((agent.level ?? 0) / 12))
    return cost + (target - (current ?? 0)) * scales[field]
  }, 0)
}

export function vacancyHint(suggestion) {
  if (!suggestion?.incomingAgent) return '暂无候选'
  if (!suggestion.direct) return `调 ${suggestion.incomingAgent.name}`
  return suggestion.kind === 'missing-panel' ? '补面板' : `推 ${suggestion.agent.name}`
}

function buildSuggestions(seats, candidates, current, available, skipTraining) {
  const maximumTrainingCost = Math.max(0, ...candidates.flat().map(option => option.training))
  const moveWeight = seats.length + 1
  const currentCharacters = current.map(option => option && characterIdOf(option.agent))
  // 保住已填席位，培养费用相同才比较换位数。
  const keepSeatCost = (maximumTrainingCost * seats.length + 1) * moveWeight
  const futureOptions = candidates.map((options, index) => options.map(option => ({
    ...option,
    cost: option.training * moveWeight + Number(currentCharacters[index] !== characterIdOf(option.agent)) +
      (current[index] ? 0 : keepSeatCost),
  })))
  const isSkipped = option => option.deficits.length > 0 && skipTraining.has(option.agent.id)
  const future = minCostMatch(skipTraining.size
    ? futureOptions.map(options => options.filter(option => !isSkipped(option)))
    : futureOptions, available)
  let unfilteredFuture
  const currentSeatByCharacter = new Map()
  currentCharacters.forEach((id, index) => {
    if (id != null) currentSeatByCharacter.set(id, index)
  })

  function replacementChain(assignment, index) {
    const chain = []
    for (let targetIndex = index; targetIndex != null;) {
      const option = assignment[targetIndex]
      if (!option) return []
      chain.push({ option, targetIndex })
      targetIndex = currentSeatByCharacter.get(characterIdOf(option.agent))
    }
    return chain
  }

  const result = []
  seats.forEach((vacancy, index) => {
    if (current[index]) return
    const chain = replacementChain(future, index)
    const incomingAgent = chain[0]?.option.agent ?? null
    if (!incomingAgent) {
      const skippedAgents = new Map()
      if (skipTraining.size) {
        // 被排除的培养动作也可能在换位链的另一头，而非直接补空位。
        unfilteredFuture ??= minCostMatch(futureOptions, available)
        const blockedChain = replacementChain(unfilteredFuture, index).map(({ option }) => option)
        if (blockedChain.some(isSkipped)) {
          for (const option of [...candidates[index], ...blockedChain]) {
            if (isSkipped(option)) skippedAgents.set(option.agent.id, option.agent)
          }
        }
      }
      result.push({
        id: vacancy.key, vacancyKey: vacancy.key, seatKey: vacancy.key, stageIdx: vacancy.stageIdx,
        stageName: vacancy.stageName, condTitle: vacancy.condTitle, kind: 'no-candidate',
        incomingAgent, direct: true, skippedAgents: [...skippedAgents.values()],
        actionText: '需要招募符合条件的密探',
        gapDetail: '当前账号可用的同条件密探不足', cost: Infinity,
      })
      return
    }

    // 从当前空席沿换位链找到每项培养动作，并保留该动作实际对应的目标席。
    let previousSeat = vacancy
    for (const { option, targetIndex } of chain) {
      const target = seats[targetIndex]
      const needsPanel = option.deficits.some(gap => gap.current == null && gap.field !== 'level')
      if (option.deficits.length) {
        const steps = option.deficits.map(({ field, label, current, target }) => {
          if (current == null) return field === 'level' ? `需在名册补录等级 ≥ ${target}` : `待手填${label}面板`
          return field === 'level' ? `Lv${current} → ${target}` : `${label} ${formatNum(current)} → ${formatNum(target)}`
        })
        const details = option.deficits.map(({ field, label, current, target }) => {
          if (current == null) return field === 'level' ? '' : `需确认${label} ≥ ${formatNum(target)}`
          return `差 ${formatNum(target - current)}${field === 'level' ? ' 级' : ''}`
        })
        const direct = targetIndex === index
        if (!direct) {
          const movedAgent = current[targetIndex].agent
          details.push(`${movedAgent.name} 调去 ${previousSeat.stageName} · ${previousSeat.condTitle}，由 ${option.agent.name} 补 ${movedAgent.name} 原位置`)
        }
        result.push({
          id: `${vacancy.key}-${option.agent.id}`, vacancyKey: vacancy.key, seatKey: target.key,
          stageIdx: target.stageIdx, stageName: target.stageName, condTitle: target.condTitle,
          agent: option.agent, kind: needsPanel ? 'missing-panel' : 'upgrade',
          incomingAgent, direct,
          actionText: steps.join(' · '),
          gapDetail: details.filter(Boolean).join('，'),
          cost: option.training,
        })
      }
      previousSeat = target
    }
  })

  const priority = { 'missing-panel': 0, upgrade: 1, 'no-candidate': 2 }
  return result.sort((a, b) => priority[a.kind] - priority[b.kind] || a.cost - b.cost)
}

export function solveGarrison(rule, box, {
  clearedStages = rule.stages.length, actualGarrison = {}, includeSuggestions = true, pins = {},
  completed = {}, recordedAgent, borrowOptions, skipTraining = new Set(), unavailable = {}, previous,
} = {}) {
  const boxById = new Map(box.map(agent => [agent.id, agent]))
  const fixed = new Map()
  for (const [key, ids] of Object.entries(actualGarrison)) {
    if (!completed[key.split('-')[0]]) continue
    fixed.set(key, ids.map(id => boxById.get(id) ?? recordedAgent?.(id)).filter(Boolean))
  }
  const completedCharacters = new Set([...fixed.values()].flat().map(characterIdOf))
  const pinnedCharacters = new Set()
  const assignedMap = new Map()
  const seats = []
  let filledTotal = 0
  function assign(seat, agent) {
    Object.assign(seat, {
      filled: true, agent, verifyText: verifyText(agent, seat.requirement), primaryStat: primaryStat(agent, seat.requirement),
    })
    assignedMap.set(agent.id, seat)
    filledTotal += 1
  }

  const stages = rule.stages.map((stage, stageIdx) => {
    const locked = stageIdx >= clearedStages
    const doneSource = completed[stageIdx]
    const conditions = stage.slots.map((slot, index) => {
      const key = `${stageIdx}-${index}`
      const chips = conditionChips(slot)
      const title = chips.map(chip => chip.text).join(' · ')
      const requirement = { ...slot, level: Math.max(stage.minLevel || 0, slot.level || 0) }
      const positions = Array.from({ length: locked ? 0 : rule.perCondition }, (_, copy) => ({
        key: `${key}-${copy}`, conditionKey: key, stageIdx, stageName: stage.name, condTitle: title, requirement,
      }))
      positions.forEach((seat, copy) => {
        if (doneSource) {
          const agent = fixed.get(key)?.[copy]
          seat.completed = true
          if (agent) {
            seat.pinned = pins[key]?.[copy] === agent.id
            assign(seat, agent)
          }
          return
        }
        const agent = boxById.get(pins[key]?.[copy])
        if (!agent || unavailable[key]?.has(characterIdOf(agent)) || completedCharacters.has(characterIdOf(agent)) ||
            pinnedCharacters.has(characterIdOf(agent))) return
        const deficits = getDeficits(agent, requirement)
        if (deficits == null) return
        Object.assign(seat, { pinned: true, unmet: deficits.length > 0, deficits })
        assign(seat, agent)
        pinnedCharacters.add(characterIdOf(agent))
      })
      seats.push(...positions)
      return { key, title, chips, seats: positions, unavailable: unavailable[key] ?? completedCharacters, total: rule.perCondition }
    })
    return { ...stage, idx: stageIdx, conditions, locked, done: !!doneSource, doneSource, total: stage.slots.length * rule.perCondition }
  })

  const autoSeats = seats.filter(seat => !seat.pinned && !seat.completed)
  const autoAgents = box.filter(agent => !pinnedCharacters.has(characterIdOf(agent)) && !completedCharacters.has(characterIdOf(agent)))
  const candidates = autoSeats.map(seat => autoAgents.flatMap(agent => {
    if (unavailable[seat.conditionKey]?.has(characterIdOf(agent))) return []
    const deficits = getDeficits(agent, seat.requirement)
    return deficits ? [{ agent, deficits, training: trainingCost(deficits, agent) }] : []
  }))
  const exact = candidates.map((options, index) => options.flatMap(option => {
    const { requirement, stageIdx } = autoSeats[index]
    const { deficits, agent } = option
    if (!deficits.length) return [{ ...option, cost: surplusCost(agent, requirement) }]
    if (deficits.length !== 1 || deficits[0].field === 'level') return []
    const choices = borrowOptions?.(agent, requirement, stageIdx) ?? []
    if (!choices.length) return []
    const choice = choices.reduce((best, next) =>
      next.changes < best.changes || (next.changes === best.changes && next.value < best.value) ? next : best)
    const projected = { ...agent, [deficits[0].field]: choice.value }
    return [{ ...option, borrowCost: choice.changes, cost: surplusCost(projected, requirement) }]
  }))
  const battlePenalty = Math.max(0, ...exact.flat().map(option => option.cost)) * autoSeats.length + 1
  // 少换一人优先于所有已填席位的属性和门槛费用之和。
  const replacementPenalty = battlePenalty * (autoSeats.length + 1)
  const borrowPenalty = replacementPenalty * (autoSeats.length + 1)
  const assignment = minCostMatch(exact.map((options, index) => options.map(option => ({
    ...option,
    cost: option.cost + (option.borrowCost ? borrowPenalty : 0) + (canJoinBattle(rule, option.agent) ? battlePenalty : 0) +
      (actualGarrison[autoSeats[index].conditionKey]?.includes(option.agent.id) ? 0 : replacementPenalty),
  }))), autoAgents)

  autoSeats.forEach((seat, index) => {
    const option = assignment[index]
    if (!option) return
    assign(seat, option.agent)
    if (option.deficits.length) Object.assign(seat, { deficits: option.deficits, unmet: true })
  })
  // 旧名单只是偏好；自动排不满时保留仍可用的旧人选，玩家可以按游戏结果确认。
  const usedCharacters = new Set([...assignedMap.values()].map(({ agent }) => characterIdOf(agent)))
  for (const [index, seat] of autoSeats.entries()) {
    if (seat.filled) continue
    for (const id of actualGarrison[seat.conditionKey] ?? []) {
      const agent = boxById.get(id)
      if (!agent || unavailable[seat.conditionKey]?.has(characterIdOf(agent)) || usedCharacters.has(characterIdOf(agent))) continue
      const deficits = getDeficits(agent, seat.requirement)
      if (!deficits) continue
      assign(seat, agent)
      Object.assign(seat, { deficits, unmet: deficits.length > 0 })
      assignment[index] = { agent, deficits }
      usedCharacters.add(characterIdOf(agent))
      break
    }
  }
  // 同列两格条件相同。匹配结束后让留任者回到原格，再用稳定的格子 key 生成培养建议。
  if (previous && rule.perCondition === 2) {
    for (const stage of stages) {
      if (stage.locked || stage.done) continue
      for (const condition of stage.conditions) {
        const [a, b] = condition.seats
        if (a.pinned || b.pinned) continue
        if (previous.get(a.agent?.id)?.key === b.key || previous.get(b.agent?.id)?.key === a.key) {
          const key = a.key
          a.key = b.key
          b.key = key
          condition.seats.reverse()
        }
      }
    }
  }
  const missingTotal = seats.length - filledTotal
  const suggestions = missingTotal && includeSuggestions
    ? buildSuggestions(autoSeats, candidates, assignment, autoAgents, skipTraining)
    : []
  const firstSuggestion = new Map()
  for (const item of suggestions) {
    if (!firstSuggestion.has(item.vacancyKey)) firstSuggestion.set(item.vacancyKey, item)
  }
  for (const stage of stages) {
    stage.filled = 0
    for (const condition of stage.conditions) {
      condition.filled = condition.seats.filter(seat => seat.filled).length
      condition.missing = stage.locked ? 0 : condition.total - condition.filled
      stage.filled += condition.filled
      for (const seat of condition.seats) seat.suggestion = firstSuggestion.get(seat.key)
    }
    stage.missing = stage.locked ? 0 : stage.total - stage.filled
  }
  return { stages, totalSeats: seats.length, filledTotal, missingTotal, isFull: missingTotal === 0, assignedMap, suggestions }
}
