import test from 'node:test'
import assert from 'node:assert/strict'
import { ITEM_CATALOG, AGENT_CATALOG } from '../src/data/inventory/catalog.js'
import { REWARD_CHANNELS, dailyRewardRecordId, validateRewardAnnotation, rewardOptionsForChannel, validateManualRewardChannel, manualAcquisitionChannel, manualRewardTimestamp, splitMixedRewards, mixedHeartCounts } from '../src/data/inventory/rewardChannels.js'

const entities = [
  ...ITEM_CATALOG.map(({ id, name }) => ({ entity_type: 'item', id, name })),
  ...AGENT_CATALOG.map(({ id, name }) => ({ entity_type: 'agent', id, name })),
]

function heartSplit(count, shot, { manual, removed, otherDispatch = false } = {}) {
  const key = 'agent:zhang'
  const rewards = new Map()
  if (shot) rewards.set(key, { entity_type: 'agent', ...shot })
  if (otherDispatch) rewards.set('agent:li', { entity_type: 'agent', dispatch: 0 })
  const parts = splitMixedRewards([{ entity_type: 'agent', id: 'zhang', count }], {
    rewards, manualHearts: new Map([['zhang', manual]]), removed: new Map([[key, removed]]),
  })
  return Object.fromEntries(parts.filter(part => part.entries.length).map(part => [part.channel, part.entries[0].count]))
}

test('两边都有心纸时先留情报，减少到一张或增加到七张都不拆出零数量', () => {
  const shot = { intel: 2, dispatch: 3 }
  assert.deepEqual(heartSplit(1, shot), { 据点情报: 1 })
  assert.deepEqual(heartSplit(5, shot), { 据点情报: 2, '派遣-寿春': 3 })
  assert.deepEqual(heartSplit(7, shot), { 据点情报: 2, '派遣-寿春': 5 })
  assert.deepEqual(heartSplit(2, { intel: 5, dispatch: 2 }, { removed: { intel: 5 } }), { '派遣-寿春': 2 })
})

test('未读出数量也算出现过，未出现的密探按有无寿春心纸分配', () => {
  assert.deepEqual(heartSplit(4, { intel: 0 }, { otherDispatch: true }), { 据点情报: 4 })
  assert.deepEqual(heartSplit(4, { dispatch: 0 }), { '派遣-寿春': 4 })
  assert.deepEqual(heartSplit(4, { intel: 2, dispatch: 0 }), { 据点情报: 2, '派遣-寿春': 2 })
  assert.deepEqual(heartSplit(4, null, { otherDispatch: true }), { '派遣-寿春': 4 })
  assert.deepEqual(heartSplit(4, null), { 据点情报: 4 })
})

test('手填写入两边后只拆剩余数量，减少时先扣寿春', () => {
  const manual = { intel: 1, dispatch: 2 }
  assert.deepEqual(heartSplit(8, { intel: 2, dispatch: 3 }, { manual }), { 据点情报: 3, '派遣-寿春': 5 })
  assert.deepEqual(heartSplit(2, null, { manual }), { 据点情报: 1, '派遣-寿春': 1 })
  assert.deepEqual(heartSplit(1, null, { manual }), { 据点情报: 1 })
})

test('原图释放后沿用单一固定来源，重新识别出的部分仍随新图', () => {
  const manual = { intel: 0, dispatch: 3 }
  assert.deepEqual(heartSplit(4, null, { manual }), { '派遣-寿春': 4 })
  assert.deepEqual(heartSplit(4, null, { manual: { intel: 2, dispatch: 0 }, otherDispatch: true }), { 据点情报: 4 })
  assert.deepEqual(heartSplit(4, { intel: 1 }, { manual }), { 据点情报: 1, '派遣-寿春': 3 })
})

test('关闭时跳过无效心纸数量，保存时仍拒绝无效清单', () => {
  const screenshot = { rewards: new Map(), manualHearts: new Map(), removed: new Map() }
  for (const count of ['', 'abc', '2.5', 0, -1, 2147483648]) {
    const entries = [{ id: 'zhang', entity_type: 'agent', count }]
    assert.equal(mixedHeartCounts(entries, screenshot).size, 0)
    assert.throws(() => splitMixedRewards(entries, screenshot), /数量必须/)
  }
})

test('派遣补记逐个验证碎片基线，名称来自目录，完整基线与条目基线取较新者', () => {
  const [a, b] = AGENT_CATALOG
  const at = '2026-10-23T09:00:00Z'
  const current = [{ entity_type: 'item', full_baseline_at: at }, {
    entity_type: 'agent', entries: { [a.id]: { listed_baseline_at: at } },
  }]
  assert.throws(() => validateRewardAnnotation(current, at, 'agent', [a.id, b.id]), error => error.message.includes(`尚无${b.name}`))
  current[1].entries[b.id] = { listed_baseline_at: '2026-10-23T08:00:00Z' }
  assert.throws(() => validateRewardAnnotation(current, at, 'agent', [a.id, b.id]), error => error.message.includes(`晚于${b.name}`))
  current[1].full_baseline_at = at
  assert.doesNotThrow(() => validateRewardAnnotation(current, at, 'agent', [a.id, b.id]))
  current[1].entries[a.id].listed_baseline_at = '2026-10-23T10:00:00Z'
  assert.doesNotThrow(() => validateRewardAnnotation(current, '2026-10-23T09:30:00Z', 'agent', [a.id]))
  assert.throws(() => validateRewardAnnotation(current, 'invalid', 'agent', [a.id]))
})
test('快捷日常 ID 按来源和北京时间 05:00 游戏日稳定，跨日或来源不同才变化', () => {
  const first = dailyRewardRecordId('monthly-card', '2026-09-30T04:59:59+08:00')
  assert.equal(first, dailyRewardRecordId('monthly-card', '2026-09-29T12:00:00+08:00'))
  assert.notEqual(first, dailyRewardRecordId('monthly-card', '2026-09-30T05:00:00+08:00'))
  assert.notEqual(first, dailyRewardRecordId('agent-daily', '2026-09-30T04:59:59+08:00'))
  assert.throws(() => dailyRewardRecordId('unknown', '2026-09-30T05:00:00+08:00'))
  assert.throws(() => dailyRewardRecordId('monthly-card', undefined))
})
test('补标必须由白金币自身的完整或列出条目基线覆盖，不能用心纸或茱萸盘点代替', () => {
  const at = '2026-09-30T10:00:00+08:00'
  assert.throws(() => validateRewardAnnotation([], at, 'item', ['baijinbi']), /尚无白金币/)
  assert.throws(() => validateRewardAnnotation([{ entity_type: 'agent', full_baseline_at: at }], at, 'item', ['baijinbi']), /尚无白金币/)
  assert.throws(() => validateRewardAnnotation([{ entity_type: 'item', entries: { zhuyu: { listed_baseline_at: at } } }], at, 'item', ['baijinbi']), /尚无白金币/)
  const current = [{ entity_type: 'item', full_baseline_at: '2026-09-30T09:00:00+08:00', entries: { baijinbi: { listed_baseline_at: at } } }]
  assert.doesNotThrow(() => validateRewardAnnotation(current, at, 'item', ['baijinbi']))
  assert.throws(() => validateRewardAnnotation(current, '2026-09-30T10:00:01+08:00', 'item', ['baijinbi']), /晚于/)
  assert.doesNotThrow(() => validateRewardAnnotation([{ entity_type: 'item', full_baseline_at: at }], at, 'item', ['baijinbi']))
})
test('洛阳只提供四种鸟食、白金币与兵书全卷，不能通过类型选择带入心纸', () => {
  assert.deepEqual(rewardOptionsForChannel('派遣-洛阳', entities, 'agent').map(entry => entry.id), ['mazi', 'jizhi', 'sherou', 'zhuyu', 'baijinbi', 'bingshuquanjuan'])
})
test('寿春和据点情报默认提供心纸，并补齐品质以支持筛选', () => {
  for (const channel of ['派遣-寿春', '据点情报']) {
    const options = rewardOptionsForChannel(channel, entities)
    assert.equal(options.length, AGENT_CATALOG.length - 2)
    assert.ok(options.every(entry => entry.entity_type === 'agent' && entry.rarity))
    assert.equal(options.some(entry => /sp$/i.test(entry.id)), false)
  }
})
test('据点情报仅允许指定的七种材料，寿春仍只允许心纸', () => {
  const ids = ['bingshucanjuan', 'yingqiongyao', 'diguanghe', 'jincuodao', 'jianjia', 'qingtingyan', 'yuanyu']
  assert.deepEqual(new Set(rewardOptionsForChannel('据点情报', entities, 'item').map(entry => entry.id)), new Set(ids))
  const record = { acquisition_channel: '据点情报', entity_type: 'item', entries: ids.map(id => ({ id, count: 1 })) }
  assert.doesNotThrow(() => validateManualRewardChannel(record, entities))
  assert.throws(() => validateManualRewardChannel({ ...record, entries: [{ id: 'bingshuquanjuan', count: 1 }] }, entities), /奖励范围/)
  assert.throws(() => validateManualRewardChannel({ ...record, acquisition_channel: '派遣-寿春' }, entities), /奖励范围/)
})
test('历练仅提供两种兵书与修为进阶材料', () => {
  const expected = ITEM_CATALOG.filter(entry => entry.category === '修为进阶材料' || ['bingshuquanjuan', 'bingshucanjuan'].includes(entry.id))
  assert.deepEqual(new Set(rewardOptionsForChannel('历练', entities).map(entry => entry.id)), new Set(expected.map(entry => entry.id)))
})
test('其他奖励仍可选择道具或心纸，渠道预设保持完整', () => {
  assert.equal(REWARD_CHANNELS.length, 7)
  const otherItems = rewardOptionsForChannel('手动补录', entities, 'item')
  assert.equal(otherItems.length, ITEM_CATALOG.length)
  assert.equal(otherItems.some(entry => entry.id === 'zhuangjinboli'), true)
  assert.equal(rewardOptionsForChannel('手动补录', entities, 'agent').length, AGENT_CATALOG.length - 2)
})
test('提交前再次阻止不属于对应渠道的条目，不影响历史报告导入协议', () => {
  assert.throws(() => validateManualRewardChannel({ acquisition_channel: '派遣-洛阳', entity_type: 'item', entries: [{ id: 'liutaobingshu' }] }, entities), /奖励范围/)
  assert.throws(() => validateManualRewardChannel({ acquisition_channel: '派遣-寿春', entity_type: 'item', entries: [{ id: 'jizhi' }] }, entities), /奖励范围/)
  assert.throws(() => validateManualRewardChannel({ acquisition_channel: '历练', entity_type: 'item', entries: [{ id: 'liutaobingshu' }] }, entities), /奖励范围/)
  assert.doesNotThrow(() => validateManualRewardChannel({ acquisition_channel: '历练', entity_type: 'item', entries: [{ id: 'bingshuquanjuan' }] }, entities))
  assert.throws(() => rewardOptionsForChannel('未知渠道', entities), /获取渠道/)
})
test('白金币允许普通正整数和星光65，仍拒绝零、小数与越界', () => {
  const record = count => ({ record_type: 'reward_delta', acquisition_channel: '月卡奖励', entity_type: 'item', entries: [{ id: 'baijinbi', count }] })
  for (const count of [1, 50, 60, 65, 80, 90, 2147483647]) assert.doesNotThrow(() => validateManualRewardChannel(record(count), entities, '手动补录'))
  for (const count of [0, -1, 1.5, 2147483648, NaN]) assert.throws(() => validateManualRewardChannel(record(count), entities, '手动补录'), /整数/)
})
test('其他奖励允许自定义渠道，但仍按选择的来源类型校验奖励', () => {
  const base = { record_type: 'reward_delta', entity_type: 'item', entries: [{ id: 'jizhi', count: 1 }] }
  assert.doesNotThrow(() => validateManualRewardChannel({ ...base, acquisition_channel: '活动邮件' }, entities, '手动补录'))
  assert.throws(() => validateManualRewardChannel({ ...base, acquisition_channel: '' }, entities, '手动补录'), /自定义获取渠道/)
  assert.throws(() => validateManualRewardChannel({ ...base, acquisition_channel: '活动\n邮件' }, entities, '手动补录'), /换行/)
  assert.doesNotThrow(() => validateManualRewardChannel({ ...base, acquisition_channel: '活动派遣' }, entities, '手动补录'))
})
test('其他奖励的实际渠道名使用自定义字段，不使用预设内部名称', () => {
  assert.equal(manualAcquisitionChannel('手动补录', ' 活动邮件 '), '活动邮件')
  assert.equal(manualAcquisitionChannel('派遣-洛阳', '活动邮件'), '派遣-洛阳')
  assert.equal(manualAcquisitionChannel('手动补录', ''), '')
})
test('自定义日期时间严格校验格式、日期存在性和时刻边界，使用本机时区', () => {
  assert.equal(manualRewardTimestamp('2026-09-14', '15:42:56'), new Date(2026, 8, 14, 15, 42, 56).toISOString())
  assert.equal(manualRewardTimestamp('2026-09-14', '15:42'), new Date(2026, 8, 14, 15, 42, 0).toISOString())
  for (const [date, clock] of [['2026-02-30', '12:00'], ['2026-09-14', '24:00'], ['2026-09-14', '12:60'], ['2026-13-01', '12:00'], ['', '12:00'], ['2026-09-14', '']]) {
    assert.throws(() => manualRewardTimestamp(date, clock))
  }
})

test('电影心纸按目录关系排除，普通 ID 的 sp 后缀不影响奖励资格', () => {
  const catalog = [
    { entity_type: 'agent', id: 'future_movie', name: '电影', sp_of: 'base' },
    { entity_type: 'agent', id: 'normalsp', name: '普通', sp_of: null },
    { entity_type: 'agent', id: 'empty', name: '普通空字段', spOf: '' },
  ]
  assert.deepEqual(rewardOptionsForChannel('派遣-寿春', catalog).map(entry => entry.id).sort(), ['empty', 'normalsp'])
})


test('手动补录允许装金玻璃，历练和派遣仍按原有渠道限制', () => {
  const record = { acquisition_channel: '手动补录', entity_type: 'item', entries: [{ id: 'zhuangjinboli', count: 1 }] }
  assert.doesNotThrow(() => validateManualRewardChannel(record, entities))
  for (const channel of ['历练', '派遣-洛阳', '派遣-寿春']) {
    assert.throws(() => validateManualRewardChannel({ ...record, acquisition_channel: channel }, entities), /奖励范围/)
  }
})

test('每日茱萸使用独立稳定来源键，保留历史白金币键', () => {
  const before = '2026-10-22T04:59:59+08:00'
  const after = '2026-10-22T05:00:00+08:00'
  assert.equal(dailyRewardRecordId('agent-daily', after), 'yuanhub:daily-whitecoin:agent-daily:2026-10-22')
  assert.equal(dailyRewardRecordId('daily-zhuyu', before), 'yuanhub:daily-reward:daily-zhuyu:2026-10-21')
  assert.notEqual(dailyRewardRecordId('daily-zhuyu', before), dailyRewardRecordId('daily-zhuyu', after))
})
test('茱萸补标必须由茱萸盘点覆盖，混合奖励逐种检查', () => {
  const at = '2026-10-22T10:00:00+08:00'
  const current = [{ entity_type: 'item', entries: { baijinbi: { listed_baseline_at: at } } }]
  assert.throws(() => validateRewardAnnotation(current, at, 'item', ['zhuyu']), /尚无茱萸/)
  assert.throws(() => validateRewardAnnotation(current, at, 'item', ['baijinbi', 'zhuyu']), /尚无茱萸/)
  current[0].entries.zhuyu = { listed_baseline_at: at }
  assert.doesNotThrow(() => validateRewardAnnotation(current, at, 'item', ['baijinbi', 'zhuyu']))
  current[0].entries.zhuyu.listed_baseline_at = '2026-10-22T09:59:59+08:00'
  assert.throws(() => validateRewardAnnotation(current, at, 'item', ['baijinbi', 'zhuyu']), /晚于茱萸/)
})
