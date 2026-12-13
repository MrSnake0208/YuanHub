import { request, xinzhiIconUrl } from '@/api/request.js'
import { getOperator, operatorAgents, readOperatorCatalog } from '@/store/operatorCatalog.js'
import { resolveOperatorPortrait } from '@/utils/operatorPortrait.js'
import { resolveRecruitmentAgent } from '../recruitment/rules.js'

const labels = { journey: '第一次记录', operators: '密探', baijinbi: '白金币', hearts: '心纸', recruitment: '抽卡回忆' }
const coinIcon = '/inventory-icons/items/baijinbi.webp'

function operator(id) {
  const entry = getOperator(id)
  return { id, name: entry?.name || id, avatar: resolveOperatorPortrait(id, entry), rarity: entry?.rarity }
}

function gold(row) {
  const agent = resolveRecruitmentAgent({ agent_snapshot: row }, null, [], operatorAgents.value)
  const avatar = resolveOperatorPortrait(agent.operator_id || row.agent_id, agent)
  return { id: row.agent_id, name: agent.name || row.name, avatar, count: row.count }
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
  const operators = section('operators')
  const coins = section('baijinbi')
  const hearts = section('hearts')
  const draws = section('recruitment')
  const pool = draws?.top_pool
  const golds = draws?.golds.map(gold) || []
  return {
    year, cutoff: result.through_date, missing,
    journey: journey && { startDate: journey.start_date, days: journey.days },
    operators: operators?.current_recorded_count ? {
      count: operators.current_recorded_count, featured: operators.featured_ids.map(operator), recent: operators.sort === 'recent',
    } : null,
    baijinbi: coins?.reward_acquired || coins?.recorded_spent ? {
      collected: coins.reward_acquired, spent: coins.recorded_spent, icon: coinIcon,
    } : null,
    xinzhi: hearts?.length ? {
      top: hearts.map(({ operator_id: id, count }, i) => ({ ...operator(id), count, rank: i + 1, xinzhiIcon: xinzhiIconUrl(id) })),
    } : null,
    recruitment: draws?.gold_count ? {
      goldCount: draws.gold_count, golds,
      topGold: draws.top_gold ? gold(draws.top_gold) : null,
      topPool: pool && {
        name: pool.name, count: pool.count,
        agents: golds.filter(item => pool.agent_ids.includes(item.id)),
      },
    } : null,
  }
}

// 只传海报展示字段，不把完整招募列表交给渲染组件。
export function posterSnapshot(data) {
  const { journey, operators, baijinbi, xinzhi, recruitment, missing } = data
  const face = ({ name, avatar, rarity }) => ({ name, avatar, rarity })
  const { topGold, topPool } = recruitment || {}
  return {
    journey, missing, baijinbi,
    operators: operators && { count: operators.count, featured: operators.featured.slice(0, 3).map(face) },
    xinzhi: xinzhi && { top: xinzhi.top.map(item => ({ ...face(item), count: item.count })) },
    recruitment: recruitment && {
      goldCount: recruitment.goldCount,
      topGold: topGold && { name: topGold.name, avatar: topGold.avatar, count: topGold.count },
      topPool: topPool && {
        name: topPool.name, count: topPool.count,
        agents: topPool.agents.map(({ name, avatar }) => ({ name, avatar })),
      },
    },
  }
}
