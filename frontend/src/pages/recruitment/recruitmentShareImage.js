import { nextTick } from 'vue'
import { maxHeight, renderShareImage } from '@/utils/shareImage.js'
import { avatarUrl } from '@/api/images.js'
import { normalizeRecruitmentPoolType, recruitmentPoolDateLabel, recruitmentPoolType } from '@/data/recruitmentPoolTypes.js'
import { resolveOperatorPortrait } from '@/utils/operatorPortrait.js'
import { poolAgentOptions, recruitmentPoolCatalog, resolveRecruitmentAgent } from './rules.js'

function usableImage(src) {
  return src && (import.meta.env.MODE === 'android' || new URL(src, location.origin).origin === location.origin)
}

function portrait(agent) {
  const id = agent.operator_id || agent.id
  const path = agent.avatar || agent.avatar_url
  // Web 导出不依赖站外图片的跨域许可，旧直链改用站内素材。
  try {
    const avatar = path?.startsWith('/assets/') ? path : avatarUrl(path)
    if (usableImage(avatar)) return avatar
    const src = resolveOperatorPortrait(id, agent)
    if (usableImage(src)) return src
  } catch {
    // 无效地址也走本地兜底。
  }
  return resolveOperatorPortrait(id) || (id?.startsWith('char_') ? '/avatar/' + encodeURIComponent(id) + '.webp' : '')
}

// 只挑选出图所需的字段，金序号按保存顺序计算后再反转。
export function sharePoolDetails(pool, catalog, agents, records) {
  const definition = recruitmentPoolCatalog(pool, catalog) || pool.mapped_snapshot || pool.snapshot
  const options = poolAgentOptions(pool, catalog, agents)
  const byId = new Map(options.map(agent => [agent.id, agent]))
  const upSlots = options.filter(agent => agent.poolSlot)
  const upAgents = upSlots.filter(agent => Number(agent.rarity) !== 4).map(agent =>
    Object.freeze({ id: agent.id, name: agent.name || agent.id, avatar: portrait(agent) }))
  const rows = []
  for (const event of records) {
    const snapshot = event.agent_snapshot
    const agent = byId.get(snapshot.agent_id) || resolveRecruitmentAgent(event, pool, catalog, agents)
    const rarity = Number(snapshot.rarity ?? agent.rarity) || 5
    if (rarity !== 5) continue
    rows.push(Object.freeze({
      event_id: event.event_id, name: agent.name || snapshot.name || snapshot.agent_id,
      avatar: portrait(agent), rarity, gold_order: rows.length + 1,
      pull_span: event.pull_span ?? '', up_status: event.up_status,
    }))
  }
  return {
    definition, name: definition.name || pool.mapped_snapshot?.name || pool.snapshot.name,
    type: recruitmentPoolType(definition.pool_type).label,
    hasSlots: upSlots.length > 0, upAgents, rows: Object.freeze(rows.reverse()),
  }
}

export function recruitmentShareSnapshot(pool, stats, catalog, agents, records) {
  const { definition, name, type, hasSlots, upAgents, rows } = sharePoolDetails(pool, catalog, agents, records)
  const permanent = normalizeRecruitmentPoolType(definition.pool_type) === 'permanent'
  const showUp = !permanent && stats.pity_status !== 'not_applicable' &&
    (stats.pity_status === 'inferred' || stats.pity_status === 'no_samples' || hasSlots)
  return Object.freeze({
    pool: Object.freeze({
      name, type, dateLabel: recruitmentPoolDateLabel(definition), showUp,
      upAgents: Object.freeze(showUp ? upAgents : []),
    }),
    summary: Object.freeze({
      known_total_pulls: stats.known_total_pulls,
      gold_count: stats.four_star_count == null ? null : stats.event_count - stats.four_star_count,
      average_gold_pulls: stats.average_gold_pulls?.toFixed(1),
      total_up_rate: stats.total_up_rate, small_pity_win_rate: stats.small_pity_win_rate,
      guaranteed_gold_count: stats.guaranteed_gold_count,
    }),
    rows,
    generatedAt: new Date().toLocaleDateString('sv-SE'),
  })
}

export { sharePatternUrl } from '@/utils/shareImage.js'
const tooLong = '记录过多，请改用密探视图或手动截图'

// 仅按单列行高或最密档头像高度预排除必然超限的情况，避免挂载数万张头像。
export function checkShareSize(view, count) {
  const minimum = view === 'progress' ? count * 44 : Math.ceil(count / 10) * 38
  if (minimum > maxHeight) throw new Error(tooLong)
}

export function renderRecruitmentShare(root, view, columns, signal) {
  return renderShareImage(root, signal, {
    layoutWidth: view === 'progress' ? 432 : undefined,
    tooLong,
    async fit(fits) {
      if (view === 'progress') return
      for (const count of [5, 8, 10]) {
        columns.value = count
        await nextTick()
        if (signal.aborted || fits()) break
      }
    },
  })
}
