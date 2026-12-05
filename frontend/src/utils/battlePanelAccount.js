import { agentMatchesGame } from '../data/inventory/agentManifest.js'
import { STAR_QUALITY_LABELS } from '../data/starDiscs.js'
import { starWearRestrictionReason } from '../data/starStones.js'
import { STAR_LOADOUT_SLOTS, normalizeStarInventoryEntry } from '../domain/starLoadout.js'
import { createDiscLoadoutState } from './operatorDiscLoadouts.js'
import { operatorLevelBreakthroughStage } from './operatorGrowthRules.js'
import { operatorHuaji } from './operatorHuaji.js'

const number = value => value === '' || value == null || !Number.isFinite(Number(value)) ? null : Number(value)
const term = value => String(value || '').normalize('NFKC').replace(/\s+/g, '')

export function battlePanelStarWearReason(name, operator) {
  return starWearRestrictionReason(name, { subProf: operator?.profession_label, prof: operator?.stone_elements })
}

export function battlePanelAccountEntries({ catalog, current, state, loadout, account }, rules) {
  if (!rules || account.game !== '代号鸢') return []
  if (state?.account_id !== account.id || loadout?.account_id !== account.id || state.generation !== loadout.generation) {
    throw new Error('星石数据与当前账号或配装版本不一致，请重新读取。')
  }
  const rawEntries = {}
  for (const row of Array.isArray(current) ? current : [current]) {
    if (row?.account_id !== account.id || row.game !== account.game) throw new Error('图鉴数据与当前账号不一致，请重新读取。')
    Object.assign(rawEntries, row.entries)
  }
  const inventory = new Map((state.inventory || []).map(raw => {
    const stone = normalizeStarInventoryEntry(raw)
    return [stone.instanceId, stone]
  }))
  return catalog.flatMap(op => {
    const raw = rawEntries[op.id]
    if (!raw || !agentMatchesGame(op, account.game)) return []
    const huaji = operatorHuaji({ ...op, ...raw })
    const rule = rules.operators.find(item => item.name === op.name || item.name === op.alias)
    if (!huaji.owned || !rule) return []
    const notes = [], oddities = {}
    for (const id of Object.keys(rule.oddity_max)) {
      const field = rules.oddity_fields[id]
      const saved = raw.combat_stats?.oddities?.[field.source]
      const value = number(saved && typeof saved === 'object' ? saved.current : saved)
      oddities[id] = value == null || field.scale === 1 ? value : Math.round(value * field.scale)
    }
    const hasLoadout = Object.hasOwn(loadout.loadouts || {}, op.id)
    const stones = STAR_LOADOUT_SLOTS.flatMap(slot => {
      const instance = loadout.loadouts?.[op.id]?.[slot]
      const legacySlot = slot.replace('support', 'assist')
      const legacy = !hasLoadout && (raw.star_stones || []).find(stone => stone.type === legacySlot || stone.type + '1' === legacySlot)
      if (!instance && !legacy?.name) return []
      const kind = slot.startsWith('main') ? 'main' : 'support'
      const saved = hasLoadout ? inventory.get(instance) : { ...legacy, kind, quality: legacy.quality ?? legacy.rarity, breakthroughStage: legacy.breakthrough_stage }
      if (!saved || saved.kind !== kind) throw new Error('星石装备与背包不一致，请重新读取。')
      const quality = typeof saved.quality === 'number' ? saved.quality : ['白', '绿', '蓝', '紫', '橙'].indexOf(STAR_QUALITY_LABELS[saved.quality] || saved.quality) + 1
      const match = rules.stones.find(stone => stone.name === saved.name && stone.slot === kind && stone.quality === quality)
      const level = number(saved.level)
      const min = level == null ? null : Math.floor((level - 1) / 10)
      const max = match && level != null ? Math.min(Math.floor(level / 10), match.max_level / 10 - 1) : null
      const recorded = number(saved.breakthroughStage)
      const breakthrough = recorded != null ? recorded : min != null && min === max ? min : null
      if (!match) notes.push(`${saved.name}的品质或规则未对应，请在星石栏补选。`)
      return [{ id: match?.id ?? null, level, breakthrough }]
    })
    const discLoadouts = createDiscLoadoutState(raw.disc_loadouts, raw.discs).loadouts.map((item, index) => {
      const discs = [], missing = []
      for (const name of item.discNames) {
        const matches = Object.entries(rule.discs).filter(([, title]) => term(title) === term(name))
        if (matches.length === 1) discs.push(Number(matches[0][0]))
        else missing.push(name)
      }
      return { name: `命盘${index + 1}`, discs, missing }
    })
    const member = { id: rule.id, level: number(raw.level), breakthrough: operatorLevelBreakthroughStage(raw),
      potential: number(raw.elite), star: huaji.stage, awakened: !rule.can_awaken || huaji.stage !== 25 ? false : huaji.awakened,
      oddities, discs: [...discLoadouts[0].discs], stones, base_override: null, energy_cap: null, entry_energy: rules.preview_options.entry_energy_default }
    return [{ id: op.id, name: rule.name, level: member.level, ruleId: rule.id, member, discLoadouts, notes }]
  })
}
