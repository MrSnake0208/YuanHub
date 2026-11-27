import { ITEM_CATALOG } from './catalog.js'
import { MAIN_STAGE_CHANNEL, MAIN_STAGE_REWARD_STAGES } from './mainStageRewards.js'

export const OFFICIAL_AFFAIRS_CHANNEL = '待办公务'

export const OFFICIAL_AFFAIRS_GROUPS = [
  { id: 'battle', name: '请求出战', stages: [
    { level: 'battle-1', rewards: { jianjia: 2 } },
    { level: 'battle-2', rewards: { jianjia: 3, yuanyu: 1 } },
    { level: 'battle-3', rewards: { jianjia: 3, yuanyu: 1, diguanghe: 1 } },
    { level: 'battle-4', rewards: { jianjia: 3, diguanghe: 1, jincuodao: 1 } },
    { level: 'battle-5', rewards: { jianjia: 3, jincuodao: 1, yingqiongyao: 1 } },
    { level: 'battle-6', rewards: { jianjia: 4, ziyunying: 2, qingtingyan: 1 } },
  ] },
  { id: 'decision', name: '决策事件', stages: [
    { level: 'decision-1', name: '正面出击', rewards: { bingshucanjuan: 20 } },
  ] },
  { id: 'supply-ds', name: '物资 · 地水', stages: [
    { level: 'ds-1', cost: '粮草×5', rewards: { zhuojiu: 5, zaidijinsuo: 1 } },
    { level: 'ds-2', cost: '粮草×10', rewards: { zhuojiu: 6, zaidijinsuo: 2 } },
    { level: 'ds-3', cost: '粮草×15', rewards: { qingjiu: 7, zaidijinsuo: 2 } },
    { level: 'ds-4', cost: '粮草×25', rewards: { qingjiu: 8, zaidijinsuo: 3 } },
    { level: 'ds-5', cost: '粮草×40', rewards: { baimozhijiu: 8, zaidijinsuo: 3 } },
    { level: 'ds-6', cost: '白盐×10', rewards: { zhuojiu: 6, shuixinjinsuo: 2 } },
    { level: 'ds-7', cost: '白盐×15', rewards: { qingjiu: 7, shuixinjinsuo: 2 } },
    { level: 'ds-8', cost: '白盐×25', rewards: { qingjiu: 8, shuixinjinsuo: 3 } },
    { level: 'ds-9', cost: '白盐×40', rewards: { baimozhijiu: 8, shuixinjinsuo: 3 } },
  ] },
  { id: 'supply-fh', name: '物资 · 火风', stages: [
    { level: 'fh-1', cost: '粮草×5', rewards: { juanshan: 5, tianfengjinsuo: 1 } },
    { level: 'fh-2', cost: '粮草×10', rewards: { juanshan: 6, tianfengjinsuo: 2 } },
    { level: 'fh-3', cost: '粮草×15', rewards: { cuishan: 7, tianfengjinsuo: 2 } },
    { level: 'fh-4', cost: '粮草×25', rewards: { cuishan: 8, tianfengjinsuo: 3 } },
    { level: 'fh-5', cost: '粮草×40', rewards: { jinsishan: 8, tianfengjinsuo: 3 } },
    { level: 'fh-6', cost: '白盐×10', rewards: { juanshan: 6, huoyuanjinsuo: 2 } },
    { level: 'fh-7', cost: '白盐×15', rewards: { cuishan: 7, huoyuanjinsuo: 2 } },
    { level: 'fh-8', cost: '白盐×25', rewards: { cuishan: 8, huoyuanjinsuo: 3 } },
    { level: 'fh-9', cost: '白盐×40', rewards: { jinsishan: 8, huoyuanjinsuo: 3 } },
  ] },
  { id: 'supply-yy', name: '物资 · 阴阳', stages: [
    { level: 'yy-1', cost: '粮草×5', rewards: { tongjing: 5, huaiyinjinsuo: 1 } },
    { level: 'yy-2', cost: '粮草×10', rewards: { tongjing: 6, huaiyinjinsuo: 2 } },
    { level: 'yy-3', cost: '粮草×15', rewards: { liubojing: 7, huaiyinjinsuo: 2 } },
    { level: 'yy-4', cost: '粮草×25', rewards: { liubojing: 8, huaiyinjinsuo: 3 } },
    { level: 'yy-5', cost: '粮草×40', rewards: { liujinjing: 8, huaiyinjinsuo: 3 } },
    { level: 'yy-6', cost: '白盐×10', rewards: { tongjing: 6, yangmingjinsuo: 2 } },
    { level: 'yy-7', cost: '白盐×15', rewards: { liubojing: 7, yangmingjinsuo: 2 } },
    { level: 'yy-8', cost: '白盐×25', rewards: { liubojing: 8, yangmingjinsuo: 3 } },
    { level: 'yy-9', cost: '白盐×40', rewards: { liujinjing: 8, yangmingjinsuo: 3 } },
  ] },
]

export const OFFICIAL_AFFAIRS_ITEM_IDS = new Set(OFFICIAL_AFFAIRS_GROUPS.flatMap(group => group.stages.flatMap(stage => Object.keys(stage.rewards))))
const itemNames = new Map(ITEM_CATALOG.map(item => [item.id, item.name]))
const MAX_COUNT = 2147483647

export function officialAffairsUnavailableReason(game, channel = OFFICIAL_AFFAIRS_CHANNEL) {
  return ['代号鸢', '如鸢'].includes(game) ? '' : `当前游戏没有已核实的${channel}预设，请按材料填写实际奖励。`
}

export function officialAffairsStageLabel(stage) {
  const rewards = Object.entries(stage.rewards).map(([id, count]) => `${itemNames.get(id)}×${count}`).join(' + ')
  const label = stage.cost ? `${stage.cost} → ${rewards}` : rewards
  return [stage.name, label].filter(Boolean).join(' · ')
}

function invalid(message, field) {
  throw Object.assign(new TypeError(message), { field })
}

export function calculateOfficialAffairsRewards({ game, groupId, level, runs, entities, channel = OFFICIAL_AFFAIRS_CHANNEL }) {
  const mainStage = channel === MAIN_STAGE_CHANNEL
  const unavailable = officialAffairsUnavailableReason(game, channel)
  if (unavailable) invalid(unavailable, 'game')
  const stages = mainStage ? MAIN_STAGE_REWARD_STAGES : OFFICIAL_AFFAIRS_GROUPS.find(group => group.id === groupId)?.stages
  if (!stages) invalid('请选择公务类型', 'group')
  const stage = stages.find(stage => stage.level === level)
  if (!stage) invalid(mainStage ? '请选择主线关卡' : '请选择公务奖励档位', 'level')
  const rewards = Object.entries(stage.rewards)
  const maxRuns = Math.floor(MAX_COUNT / Math.max(...Object.values(stage.rewards)))
  const count = Number(runs)
  const runsLabel = mainStage ? '扫荡次数' : '完成次数'
  if (!/^\d+$/.test(String(runs)) || !Number.isSafeInteger(count) || count < 1) invalid(`${runsLabel}必须为正整数`, 'runs')
  if (count > maxRuns) invalid(`${mainStage ? '本关' : '本档'}${runsLabel}最多为 ${maxRuns} 次`, 'runs')
  const entries = rewards.map(([id, perRunCount]) => {
    const entity = entities.find(entity => entity.entity_type === 'item' && entity.id === id)
    if (!entity) invalid(`当前奖励目录缺少材料「${itemNames.get(id)}」，请重新加载目录或按材料填写`, 'catalog')
    return { id, name: entity.name, count: perRunCount * count }
  })
  return { entries, runs: count, maxRuns }
}

export function calculateOfficialAffairsRewardBatch({ game, selections, entities, channel }) {
  const totals = new Map()
  for (const selection of selections) {
    const { entries } = calculateOfficialAffairsRewards({ game, ...selection, entities, channel })
    for (const entry of entries) {
      const count = (totals.get(entry.id)?.count || 0) + entry.count
      if (count > MAX_COUNT) invalid(`材料「${entry.name}」合计数量不能超过 ${MAX_COUNT}，请减少次数或分笔录入`, 'runs')
      totals.set(entry.id, { ...entry, count })
    }
  }
  return { entries: [...totals.values()] }
}
