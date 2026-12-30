import { getItem, itemName } from '../../store/itemCatalog.js'
import { getOperator, operatorName } from '../../store/operatorCatalog.js'
import { FRONTEND_HIDDEN_ITEM_IDS, sortItemsByGameOrder } from './itemSections.js'
import { isHiddenAgent } from './agentManifest.js'
import { validateInventoryRecord } from './exchange.js'
import { businessDate } from '../../utils/businessDay.js'
import { OFFICIAL_AFFAIRS_CHANNEL, OFFICIAL_AFFAIRS_ITEM_IDS } from './officialAffairsRewards.js'
import { MAIN_STAGE_CHANNEL, MAIN_STAGE_REWARD_ID } from './mainStageRewards.js'
import { TRAINING_REWARD_GROUPS } from './trainingRewards.js'

export const CUSTOM_REWARD_CHANNEL_PRESETS = Object.freeze([
  '手动记录', '月卡', '补偿邮件', '活动', '密探特训', '氪金', '签到/成就', '商店兑换',
])

export const DAILY_REWARD_PRESETS = Object.freeze([
  { id: 'daily-zhuyu', channel: '每日茱萸', itemId: 'zhuyu', itemName: '茱萸', count: 1 },
  { id: 'agent-daily', channel: '密探日常', itemId: 'baijinbi', itemName: '白金币', count: 50 },
  { id: 'monthly-card', channel: '月卡奖励', itemId: 'baijinbi', itemName: '白金币', count: 60 },
])

export function dailyRewardRecordId(presetId, effectiveAt) {
  if (!DAILY_REWARD_PRESETS.some(preset => preset.id === presetId) || !Number.isFinite(Date.parse(effectiveAt))) {
    throw new TypeError('请选择有效的日常来源和发生时间')
  }
  // 已有白金币来源保留记录键，避免升级后重复入账。
  const namespace = presetId === 'daily-zhuyu' ? 'daily-reward' : 'daily-whitecoin'
  return `yuanhub:${namespace}:${presetId}:${businessDate(effectiveAt)}`
}

export function validateRewardAnnotation(current, effectiveAt, entityType, entryIds) {
  if (!Array.isArray(current)) throw new TypeError('库存盘点加载失败，请重试')
  if (!['item', 'agent'].includes(entityType)) throw new TypeError('请选择有效的奖励类型')
  const inventory = current.find(entry => entry.entity_type === entityType)
  for (const id of new Set(entryIds)) {
    const name = entityType === 'agent' ? operatorName(id) : itemName(id)
    const baselines = [inventory?.full_baseline_at, inventory?.entries?.[id]?.listed_baseline_at]
      .map(value => Date.parse(value)).filter(Number.isFinite)
    if (!baselines.length) throw new TypeError(`尚无${name}库存盘点，请先同步或盘点库存，再补标来源`)
    const time = Date.parse(effectiveAt)
    if (!Number.isFinite(time) || time > Math.max(...baselines)) {
      throw new TypeError(`奖励发生时间晚于${name}库存盘点，请填写实际发生时间，或选择新增收入`)
    }
  }
}

export const SHOUCHUN_DISPATCH_CHANNEL = '派遣-寿春'
export const DISPATCH_COMBO = Object.freeze({
  id: '洛阳+寿春', label: '洛阳+寿春', icon: 'bird',
  parts: [
    { channel: '派遣-洛阳', name: '洛阳', entityType: 'item', field: 'luoyangStamina' },
    { channel: SHOUCHUN_DISPATCH_CHANNEL, name: '寿春', entityType: 'agent', field: 'shouchunStamina' },
  ],
})
export const BASE_INTEL_CHANNEL = '据点情报'
export const MIXED_REWARDS = Object.freeze({
  id: '派遣+情报', label: '派遣+情报', icon: 'bird',
  parts: [
    DISPATCH_COMBO.parts[0],
    { channel: BASE_INTEL_CHANNEL, name: '情报材料', entityType: 'item' },
    { ...DISPATCH_COMBO.parts[1], name: '密探心纸' },
  ],
})

export const REWARD_CHANNELS = Object.freeze([
  { id: '派遣-洛阳', label: '派遣 · 洛阳', hint: '鸟食、白金币与兵书全卷', entityType: 'item', icon: 'bird' },
  { id: SHOUCHUN_DISPATCH_CHANNEL, label: '派遣 · 寿春', hint: '密探心纸', entityType: 'agent', icon: 'flower' },
  { id: BASE_INTEL_CHANNEL, label: BASE_INTEL_CHANNEL, hint: '密探心纸与进阶材料', entityType: null, icon: 'scroll' },
  { id: '历练', label: '历练', hint: '兵书与修为材料', entityType: 'item', icon: 'book' },
  { id: OFFICIAL_AFFAIRS_CHANNEL, label: OFFICIAL_AFFAIRS_CHANNEL, hint: '突破、修为与兵书残卷', entityType: 'item', icon: 'clipboard' },
  { id: MAIN_STAGE_CHANNEL, label: MAIN_STAGE_CHANNEL, hint: '兵书残卷', entityType: 'item', icon: 'book' },
  { id: '手动补录', label: '其他奖励', hint: '自行选择类型', entityType: null, icon: 'pencil' },
])
const OTHER_REWARD_CHANNEL = '手动补录'
const LUOYANG_IDS = new Set(['jizhi', 'sherou', 'mazi', 'zhuyu', 'baijinbi', 'bingshuquanjuan'])
const BASE_INTEL_IDS = new Set(['bingshucanjuan', 'yingqiongyao', 'diguanghe', 'jincuodao', 'jianjia', 'qingtingyan', 'yuanyu'])
const TRAINING_REWARD_IDS = new Set(TRAINING_REWARD_GROUPS.flatMap(group => group.stages.flatMap(stage => Object.keys(stage.rewards))))

export function manualAcquisitionChannel(channel, customChannel) {
  if (channel !== OTHER_REWARD_CHANNEL) return channel
  return typeof customChannel === 'string' ? customChannel.trim() : ''
}

function isSpAgent(entity) {
  return entity?.entity_type === 'agent' && isHiddenAgent(entity)
}

export function rewardOptionsForChannel(channel, entities, fallbackType = channel === BASE_INTEL_CHANNEL ? 'agent' : 'item') {
  const preset = REWARD_CHANNELS.find(item => item.id === channel)
  if (!preset) throw new TypeError('请选择获取渠道')
  const type = preset.entityType || fallbackType
  const options = entities.filter(entity => {
    if (entity.entity_type !== type) return false
    if (isSpAgent(entity)) return false
    if (channel === '手动补录' && type === 'item' && FRONTEND_HIDDEN_ITEM_IDS.includes(entity.id)) return false
    if (channel === '派遣-洛阳') return LUOYANG_IDS.has(entity.id)
    if (channel === BASE_INTEL_CHANNEL && type === 'item') return BASE_INTEL_IDS.has(entity.id)
    if (channel === '历练') return TRAINING_REWARD_IDS.has(entity.id) || (entity.category ?? getItem(entity.id)?.category) === '修为进阶材料'
    if (channel === OFFICIAL_AFFAIRS_CHANNEL) return OFFICIAL_AFFAIRS_ITEM_IDS.has(entity.id)
    if (channel === MAIN_STAGE_CHANNEL) return entity.id === MAIN_STAGE_REWARD_ID
    return true
  }).map(entity => ({ ...(type === 'item' ? getItem(entity.id) : getOperator(entity.id)), ...entity }))
  if (channel === '派遣-洛阳') {
    return sortItemsByGameOrder(options)
      .sort((a, b) => Number(a.id === 'bingshuquanjuan') - Number(b.id === 'bingshuquanjuan'))
  }
  return type === 'item' ? sortItemsByGameOrder(options) : options.sort((a, b) => (b.rarity || 0) - (a.rarity || 0) || a.name.localeCompare(b.name, 'zh-CN'))
}

export function validateManualRewardChannel(record, entities, sourceChannel = record.acquisition_channel) {
  const options = rewardOptionsForChannel(sourceChannel, entities, record.entity_type)
  for (const entry of record.entries) {
    if (!options.some(option => option.id === entry.id && option.entity_type === record.entity_type)) {
      throw new TypeError(`「${entry.name || entry.id}」不属于此渠道的奖励范围`)
    }
    if (entry.id === 'baijinbi' && (!Number.isInteger(entry.count) || entry.count < 1 || entry.count > 2147483647)) {
      throw new TypeError('白金币数量必须为 1–2147483647 的整数')
    }
  }
  if (record.acquisition_channel !== sourceChannel && (!record.acquisition_channel || record.acquisition_channel.trim().length > 64)) {
    throw new TypeError('自定义获取渠道不能为空，且不能超过 64 个字符')
  }
  if (record.acquisition_channel !== sourceChannel && /[\r\n]/.test(record.acquisition_channel)) {
    throw new TypeError('自定义获取渠道不能包含换行')
  }
  return validateInventoryRecord(record)
}

export function manualRewardTimestamp(date, clock) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || !/^([01]\d|2[0-3]):[0-5]\d(?::[0-5]\d)?$/.test(clock)) {
    throw new TypeError('请填写有效的日期与时间，例如 2026-09-14、15:42:56')
  }
  const value = new Date(`${date}T${clock.length === 5 ? clock + ':00' : clock}`)
  const [year, month, day] = date.split('-').map(Number)
  const [hours, minutes] = clock.split(':').map(Number)
  if (!Number.isFinite(value.getTime()) || value.getFullYear() !== year || value.getMonth() + 1 !== month || value.getDate() !== day || value.getHours() !== hours || value.getMinutes() !== minutes) {
    throw new TypeError('该日期或时间不存在，请重新选择')
  }
  return value.toISOString()
}

export function mixedHeartCounts(entries, { rewards, manualHearts, removed }) {
  const counts = new Map()
  const hasShouchun = [...rewards.values()].some(entry => entry.entity_type === 'agent' && entry.dispatch != null)
  for (const entry of entries) {
    if (entry.entity_type !== 'agent') continue
    const total = Number(entry.count)
    if (!/^\d+$/.test(String(entry.count)) || total < 1 || total > 2147483647) continue
    const key = 'agent:' + entry.id
    const shot = rewards.get(key)
    const manual = manualHearts.get(entry.id)
    let intel = Math.min(total, manual?.intel ?? 0)
    const rest = Math.max(0, total - intel - (manual?.dispatch ?? 0))
    if (shot?.dispatch != null) {
      const recognized = Math.max(0, (shot.intel ?? 0) - (removed.get(key)?.intel ?? 0))
      intel += Math.min(recognized, rest)
    } else if (shot?.intel != null) intel += rest
    else {
      const fixedIntel = manual?.intel > 0, fixedDispatch = manual?.dispatch > 0
      if (fixedIntel !== fixedDispatch ? fixedIntel : !hasShouchun) intel += rest
    }
    counts.set(entry.id, { intel, dispatch: total - intel })
  }
  return counts
}

export function splitMixedRewards(entries, screenshot) {
  const intelItems = [], intelHearts = [], luoyang = [], shouchun = []
  const hearts = mixedHeartCounts(entries, screenshot)
  for (const entry of entries) {
    if (entry.entity_type === 'item') {
      const items = BASE_INTEL_IDS.has(entry.id) ? intelItems : luoyang
      items.push(entry)
      continue
    }
    if (!hearts.has(entry.id)) throw new TypeError(`${entry.name || entry.id}：数量必须为 1 至 2147483647 的整数`)
    const { intel, dispatch } = hearts.get(entry.id)
    if (intel) intelHearts.push({ ...entry, count: intel })
    if (dispatch) shouchun.push({ ...entry, count: dispatch })
  }
  return [
    { channel: BASE_INTEL_CHANNEL, entityType: 'agent', entries: intelHearts },
    { channel: BASE_INTEL_CHANNEL, entityType: 'item', entries: intelItems },
    { ...DISPATCH_COMBO.parts[0], entries: luoyang },
    { ...DISPATCH_COMBO.parts[1], entries: shouchun },
  ]
}
