import { combatInputSignature, operatorOddityCurrentError } from '../../utils/operatorCombatStats.js'
import { discLoadoutPayload } from '../../utils/operatorDiscLoadouts.js'
import { isLevelBreakthroughBoundary, operatorLevelBreakthroughStage } from '../../utils/operatorGrowthRules.js'
import { operatorAwakeningSupported, operatorHuaji, operatorHuajiDraft } from '../../utils/operatorHuaji.js'

export function breakthroughStageOrDefault(source) {
  const stage = operatorLevelBreakthroughStage(source)
  return stage === null && isLevelBreakthroughBoundary(source.level) ? Number(source.level) / 10 - 1 : stage
}

export function cardDraftHuaji(entry, draft) {
  const huaji = operatorHuajiDraft(entry, draft.star)
  return { ...huaji, awakened: huaji.owned ? draft.awakened : null }
}

export function boundedOddityValue(rawValue, maxValue) {
  if (rawValue === '' || rawValue == null) {
    return { value: rawValue, adjusted: false, reason: '', max: null }
  }
  const numericValue = Number(rawValue)
  if (!Number.isFinite(numericValue)) {
    return { value: rawValue, adjusted: false, reason: '', max: null }
  }
  const numericMax =
    maxValue !== '' && maxValue != null && Number.isFinite(Number(maxValue))
      ? Math.max(0, Number(maxValue))
      : null
  let value = Math.max(0, numericValue)
  let reason = value !== numericValue ? 'min' : ''
  if (numericMax != null && value > numericMax) {
    value = numericMax
    reason = 'max'
  }
  return {
    value,
    adjusted: value !== numericValue,
    reason,
    max: numericMax,
  }
}

export function cardOddityMax(entry, kind) {
  return entry.combatStats?.oddities?.[kind]?.max ?? ''
}

export function boundedCardOddityCurrent(entry, kind, rawValue) {
  const normalized = boundedOddityValue(rawValue, cardOddityMax(entry, kind))
  return Number.isFinite(Number(normalized.value)) ? Number(normalized.value) : 0
}

export function buildCardCombatInput(entry, growth, combat, stones) {
  const special = entry.combatStats?.oddities?.special
  return {
    operatorName: entry.name,
    spOf: entry.spOf || '',
    level: Number(growth.level) || 0,
    levelBreakthroughStage: breakthroughStageOrDefault(growth),
    elite: Number(growth.elite) || 0,
    starLevel: Number(growth.star) || 0,
    huaji: cardDraftHuaji(entry, growth),
    stones,
    oddities: {
      attack: { current: combat.oddityAttack },
      hp: { current: combat.oddityHp },
      special: { current: special ? special.current : 0 },
    },
  }
}

export function buildOperatorCardPatch({ entry, growth, combat, baseline, stones }) {
  for (const key of ['attack', 'hp']) {
    const value = key === 'attack' ? combat.oddityAttack : combat.oddityHp
    const error = operatorOddityCurrentError(key, value, cardOddityMax(entry, key))
    if (error) return { error: (key === 'attack' ? '攻击力奇闻' : '生命值奇闻') + error, patch: null }
  }

  const input = buildCardCombatInput(entry, growth, combat, stones)
  const modes = growth.modes || {}
  const patch = {
    expected_revision: growth.revision,
    reason: 'manual_correction',
    level: input.level,
    level_breakthrough_stage: input.levelBreakthroughStage,
    elite: input.elite,
    disc_loadouts: (growth.discLoadouts || []).map(discLoadoutPayload),
    star_stones: (growth.starStones || [])
      .filter(stone => stone && stone.name)
      .map(stone => ({ name: stone.name, type: stone.type, level: Number(stone.level) || 0 })),
    combat_stats: {
      manual_attack: combat.attack == null || combat.attack === '' ? null : Number(combat.attack),
      manual_hp: combat.hp == null || combat.hp === '' ? null : Number(combat.hp),
      display_mode: { attack: modes.attack || null, hp: modes.hp || null },
      oddities: {
        attack: { current: boundedCardOddityCurrent(entry, 'attack', combat.oddityAttack) },
        hp: { current: boundedCardOddityCurrent(entry, 'hp', combat.oddityHp) },
        special: { current: boundedCardOddityCurrent(entry, 'special', input.oddities.special.current) },
      },
    },
  }

  if ((combat.attack != null || combat.hp != null) &&
      (Number(combat.attack) !== Number(baseline.attack) || Number(combat.hp) !== Number(baseline.hp))) {
    const signature = combatInputSignature(input)
    patch.combat_stats.source = 'manual'
    patch.combat_stats.combat_input_signature = signature
    patch.combat_stats.observed_inputs = {
      level: growth.level,
      level_breakthrough_stage: input.levelBreakthroughStage,
      elite: growth.elite,
      star_level: growth.star,
      huaji: input.huaji,
      oddities_signature: signature,
      equipped_star_stones_signature: signature,
    }
  }

  const before = operatorHuaji(entry)
  if (JSON.stringify(before) !== JSON.stringify(input.huaji)) {
    patch.huaji = input.huaji
    if (!operatorAwakeningSupported(entry) && before.awakened === true && input.huaji.awakened === true) {
      delete patch.huaji.awakened
    }
  }
  return { error: '', patch }
}
