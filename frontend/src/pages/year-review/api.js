import { request } from '@/api/request.js'
import { getOperator, operatorAgents, readOperatorCatalog, xinzhiIconUrl } from '@/store/operatorCatalog.js'
import { resolveOperatorPortrait } from '@/utils/operatorPortrait.js'
import { resolveRecruitmentAgent } from '../recruitment/rules.js'

const labels = {
  journey: '第一次记录', records: '记录志', operators: '密探', baijinbi: '白金币',
  inventory: '盘点余额', hearts: '心纸', recruitment: '出金记录', pulls: '卡池抽数',
}
const moduleLabels = { inventory: '库存', recruitment: '招募', operators: '密探' }
const spendingLabels = { exchange: '兑换符传', growth: '密探养成', other: '其他使用', unspecified: '未注明去向' }

function operator(id) {
  const entry = getOperator(id)
  return { id, name: entry?.name || id, avatar: resolveOperatorPortrait(id, entry), rarity: entry?.rarity }
}

function gold(row) {
  const agent = resolveRecruitmentAgent({ agent_snapshot: row }, null, [], operatorAgents.value)
  const avatar = resolveOperatorPortrait(agent.operator_id || row.agent_id, agent)
  return {
    id: row.operator_id || row.agent_id, name: agent.name || row.name, avatar, rarity: 5,
    count: row.count, date: row.date, pool: row.pool_id,
  }
}

export async function getYearReview(owner, accountId, game, year, signal) {
  const query = new URLSearchParams({ account_id: accountId, year })
  const [result] = await Promise.all([
    request('/v1/year-review?' + query, { auth: true, expectedUserId: owner, signal, cache: 'no-store' }),
    readOperatorCatalog().catch(() => null), // 本地图鉴仍可按 ID 解析
  ])
  if (result?.account?.id !== accountId || result.account.game !== game || result.year !== year) {
    throw new Error('账号或年份已变化，请重新读取')
  }
  const missing = Object.keys(labels).filter(key => result[key]?.status !== 'ready').map(key => labels[key])
  const section = key => result[key]?.status === 'ready' ? result[key].data : null
  const journey = section('journey')
  const records = section('records')
  const inventory = section('inventory')
  const pulls = section('pulls')
  const operators = section('operators')
  const coins = section('baijinbi')
  const hearts = section('hearts')
  const draws = section('recruitment')
  const pool = draws?.top_pool
  const golds = draws?.golds.map(gold) || []
  return {
    year, game, cutoff: result.through_date, missing,
    records: records?.total ? {
      total: records.total, days: records.days, months: records.months,
      firstDate: records.first_record_date, busiestDay: records.busiest_day,
      modules: records.modules.map(({ key, n }) => ({ key, n, label: moduleLabels[key] })),
    } : null,
    balance: inventory && { value: inventory.baijinbi, tickets: inventory.tickets, date: inventory.snapshot_date },
    pulls: pulls?.pools?.length ? {
      total: pulls.total, golds: pulls.golds, fourStars: pulls.four_stars,
      incomplete: pulls.incomplete || pulls.unknown_span_count > 0,
      pools: pulls.pools.map(({ id, name, type, start, end, pulls, unknown_span_count }) => ({
        id, name, type, start, end, pulls, incomplete: unknown_span_count > 0,
      })),
    } : null,
    roster: operators?.owned ? {
      owned: operators.owned, awakened: operators.awakened, fivePlus: operators.five_plus,
      faces: (operators.awakened ? operators.awakened_ids : operators.owned_ids).map(operator),
    } : null,
    journey: journey && { startDate: journey.start_date, days: journey.days },
    operators: operators?.current_recorded_count ? {
      count: operators.current_recorded_count, featured: operators.featured_ids.map(operator), recent: operators.sort === 'recent',
    } : null,
    baijinbi: coins?.reward_acquired || coins?.recorded_spent ? {
      collected: coins.reward_acquired, spent: coins.recorded_spent,
      estimated: (coins.adjusted_in ?? 0) > 0 || (coins.adjusted_out ?? 0) > 0,
      monthsIn: coins.months_in || [], monthsOut: coins.months_out || [],
      spentParts: (coins.spent_parts || []).map(({ key, value, tickets }) => ({ key, value, tickets, label: spendingLabels[key] })),
    } : null,
    xinzhi: hearts?.length ? {
      top: hearts.map(({ operator_id: id, count }, i) => ({ ...operator(id), count, rank: i + 1, xinzhiIcon: xinzhiIconUrl(id) })),
    } : null,
    recruitment: draws?.gold_count ? {
      goldCount: draws.gold_count, golds,
      events: (draws.gold_events || []).map(gold),
      firstGold: draws.first_gold ? gold(draws.first_gold) : null,
      topGold: draws.top_gold ? gold(draws.top_gold) : null,
      topPool: pool && {
        name: pool.name, count: pool.count,
        agents: golds.filter(item => pool.agent_ids.includes(item.id)),
      },
    } : null,
  }
}
