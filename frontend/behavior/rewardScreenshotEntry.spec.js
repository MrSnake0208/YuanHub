import { File } from 'node:buffer'
import { URL as NodeURL } from 'node:url'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { RouterLink } from 'vue-router'
import RewardEntryWorkspace from '../src/components/inventory/RewardEntryWorkspace.vue'
import * as inventory from '../src/api/inventory.js'
import * as rewardCatalog from '../src/api/rewardCatalog.js'
import * as planner from '../src/api/operatorPlanner.js'
import { auth } from '../src/store/auth.js'
import * as vision from '../src/utils/rewardScreenshot/index.js'
import { mergeScreenshots } from '../src/utils/rewardScreenshot/merge.js'

URL.createObjectURL ??= NodeURL.createObjectURL
URL.revokeObjectURL ??= NodeURL.revokeObjectURL

const catalog = [
  { entity_type: 'agent', id: 'zhang', name: '张三', rarity: 5 },
  { entity_type: 'agent', id: 'li', name: '李四', rarity: 5 },
  { entity_type: 'agent', id: 'wang', name: '王五', rarity: 5 },
  { entity_type: 'item', id: 'jizhi', name: '鸡炙', rarity: 3 },
  { entity_type: 'item', id: 'baijinbi', name: '白金币', rarity: 3 },
  { entity_type: 'item', id: 'jincuodao', name: '金错刀', rarity: 3 },
]

const shots = new WeakMap()
function shot(kind, entries, cost, discount = 0) {
  const file = new File([], kind + '.png', { type: 'image/png' })
  shots.set(file, { kind, entries, stamina: cost ? { cost, discount } : null })
  return file
}

function recognize(files) {
  return mergeScreenshots(files.map((file, index) => {
    const { kind, entries, stamina } = shots.get(file)
    return {
      index, kind, stamina, status: 'ok', width: 720, height: 540,
      cells: entries.map(([id, count], col) => ({
        image: index, row: 0, col, x: 80 + col * 100, y: 300, r: 40,
        entityType: catalog.find(entity => entity.id === id)?.entity_type ?? 'item',
        id, count, state: count === null ? 'no-count' : 'ok',
      })),
    }
  }))
}

const intel = shot('intel', [['zhang', 2], ['jincuodao', 3]])
const luoyang = shot('dispatch', [['baijinbi', 50]], 36, 4)
const shouchun = shot('dispatch', [['zhang', 3]], 80)
const mixed = [intel, luoyang, shouchun]
const material = ['据点情报', 'item', { jincuodao: 3 }]
const coins = ['派遣-洛阳', 'item', { baijinbi: 50 }, 36, 4]
const intelHearts = (zhang = 2) => ['据点情报', 'agent', { zhang }]
const dispatchHearts = (zhang = 3) => ['派遣-寿春', 'agent', { zhang }, 80, 8]
const fourRecords = [intelHearts(), material, coins, dispatchHearts()]

const find = selector => document.querySelector(selector)
const channel = () => find('.channel-choices input:checked')?.value
const quantity = name => find('input[aria-label="' + name + '数量"]').value
const choose = name => click('.channel-choices input[value="' + name + '"]')
const add = name => click('.reward-tile[aria-label^="添加' + name + '"]')
const setCount = value => fill('input[aria-label="张三数量"]', value)

async function click(selector) {
  find(selector).click()
  await flushPromises()
}

async function fill(selector, value) {
  const input = find(selector)
  input.value = String(value)
  input.dispatchEvent(new Event(input.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }))
  await flushPromises()
}

async function upload(...files) {
  const event = new Event('drop', { bubbles: true, cancelable: true })
  Object.defineProperty(event, 'dataTransfer', { value: { files } })
  find('.shot-entry').dispatchEvent(event)
  await vi.dynamicImportSettled()
  await flushPromises()
}

async function save(expected, times = 1) {
  await click('.ledger-primary')
  expect(inventory.importInventory).toHaveBeenCalledTimes(times)
  const { records } = inventory.importInventory.mock.calls.at(-1)[0]
  expect(records).toHaveLength(expected.length)
  expect(new Set(records.map(record => record.record_id)).size).toBe(expected.length)
  expect(new Set(records.map(record => record.effective_at)).size).toBe(1)
  for (const [source, type, amounts, cost, hours] of expected) {
    const record = records.find(row => row.acquisition_channel === source && row.entity_type === type)
    expect(record).toMatchObject({ account_id: 'acc-1', record_type: 'reward_delta', effective_at: expect.any(String) })
    expect(record.entries).toHaveLength(Object.keys(amounts).length)
    expect(Object.fromEntries(record.entries.map(({ id, count }) => [id, count]))).toEqual(amounts)
    if (cost !== undefined) expect(record).toMatchObject({ stamina_cost: cost, dispatch_hours: hours })
    else {
      expect(record).not.toHaveProperty('stamina_cost')
      expect(record).not.toHaveProperty('dispatch_hours')
    }
  }
  return records
}

let wrapper, previousUser
beforeEach(async () => {
  previousUser = auth.userInfo
  auth.userInfo = { id: 'reward-test' }
  vi.spyOn(rewardCatalog, 'getRewardCatalog').mockResolvedValue(catalog)
  vi.spyOn(planner, 'getTrainingWorkspace').mockImplementation(async account => ({ schema_version: 1, account_id: account, revision: 0 }))
  vi.spyOn(vision, 'recognizeRewardScreenshots').mockImplementation(recognize)
  vi.spyOn(inventory, 'deleteRecord').mockResolvedValue(true)
  vi.spyOn(inventory, 'importInventory').mockImplementation(async ({ records }) => ({
    accepted: records.length, duplicates: 0, history_only: 0, superseded: 0, warnings: [],
  }))
  wrapper = mount(RewardEntryWorkspace, {
    attachTo: document.body,
    global: { components: { RouterLink } },
    props: { compact: true, accountId: 'acc-1', accountName: '测试账号', game: '代号鸢' },
  })
  await click('.workspace-actions button')
})
afterEach(() => { auth.userInfo = previousUser })

it('情报与两地派遣合成一份清单，一次保存四条流水，再记一笔不保留混合来源', async () => {
  await upload(...mixed)
  expect(channel()).toBe('派遣+情报')
  expect(find('.shot-summary small').textContent).toContain('1 张情报、2 张派遣，已相加')
  expect(document.querySelectorAll('.basket-list li')).toHaveLength(3)
  expect(document.querySelectorAll('.reward-tile[aria-label^="添加张三"]')).toHaveLength(1)
  expect(quantity('张三')).toBe('5')
  expect(quantity('金错刀')).toBe('3')
  expect(quantity('白金币')).toBe('50')
  await save(fourRecords)
  await click('.ledger-primary')
  expect(find('.channel-choices input[value="派遣+情报"]')).toBeNull()
  expect(channel()).not.toBe('派遣+情报')
})

it.each([['直接撤销', false], ['中途失败再重试', true]])('%s后四条流水全部撤回，改数量再存仍按原图拆分', async (_, retry) => {
  await upload(...mixed)
  const records = await save(fourRecords)
  const ids = records.map(record => record.record_id)
  if (retry) inventory.deleteRecord.mockResolvedValueOnce(true).mockRejectedValueOnce(new Error('删除失败'))
  await click('.saved-row button')
  if (retry) {
    expect(find('.undo-error').textContent).toContain('已撤 1 条，还剩 3 条')
    expect(inventory.deleteRecord.mock.calls).toEqual(ids.slice(0, 2).map(id => [id, 'acc-1']))
    await click('.saved-row button')
  }
  const deleted = retry ? [ids[0], ids[1], ...ids.slice(1)] : ids
  expect(inventory.deleteRecord.mock.calls).toEqual(deleted.map(id => [id, 'acc-1']))
  await setCount(7)
  await save([intelHearts(), material, coins, dispatchHearts(5)], 2)
})

it('张三减到一张时先提示清空寿春体力，再只记情报心纸', async () => {
  await upload(...mixed)
  await setCount(1)
  await click('.ledger-primary')
  expect(inventory.importInventory).not.toHaveBeenCalled()
  expect(find('.error-message').textContent).toContain('已填写寿春体力')
  await fill('input[aria-label="寿春体力"]', '')
  await save([intelHearts(1), material, coins])
})

it('合并的五张改成七张，情报仍记两张，寿春记五张', async () => {
  await upload(...mixed)
  await setCount(7)
  await save([intelHearts(), material, coins, dispatchHearts(5)])
})

it.each([
  ['寿春', [shot('dispatch', [['li', 3]], 80)], [intelHearts(6), ['派遣-寿春', 'agent', { li: 3, wang: 1 }, 80, 8]]],
  ['情报', [], [['据点情报', 'agent', { zhang: 6, wang: 1 }]]],
])('手加新密探归%s，只在情报出现的心纸增量仍归情报', async (_, extra, hearts) => {
  await upload(intel, luoyang, ...extra)
  await setCount(6)
  await add('王五')
  await save([...hearts, material, coins])
})

it.each(['据点情报', '派遣-寿春'])('先传%s再补另一类图，手动增加的一张留在原来源', async source => {
  const intelFirst = source === '据点情报'
  await upload(intelFirst ? intel : shouchun)
  expect(channel()).toBe(source)
  await add('张三')
  await upload(intelFirst ? shouchun : intel, luoyang)
  expect(channel()).toBe('派遣+情报')
  expect(quantity('张三')).toBe('6')
  await save([intelHearts(intelFirst ? 3 : 2), material, coins, dispatchHearts(intelFirst ? 3 : 4)])
})

it('补填体力与暂存寿春图冲突时回退输入，保留当前五张心纸', async () => {
  const unread = shot('dispatch', [['zhang', 5]])
  await upload(unread)
  await choose('派遣-洛阳')
  await add('鸡炙')
  await upload(unread)
  expect(channel()).toBe('洛阳+寿春')
  await click('[aria-label="移除鸡炙"]')
  const field = 'input[aria-label="第 1 张的体力"]'
  await fill(field, 80)
  expect(find('.error-message').textContent).toContain('已暂存截图奖励')
  expect(find(field).value).toBe('')
  expect(channel()).toBe('洛阳+寿春')
  expect(quantity('张三')).toBe('5')
  await save([['派遣-寿春', 'agent', { zhang: 5 }]])
})

it('只补记录时拒绝补情报图，保留用途和原清单', async () => {
  await upload(shouchun)
  await fill('#dispatch-reward-purpose', 'annotation')
  await upload(intel)
  expect(find('.error-message').textContent).toContain('请先保存这笔补记')
  expect(find('#dispatch-reward-purpose').value).toBe('annotation')
  expect(channel()).toBe('派遣-寿春')
  expect(quantity('张三')).toBe('3')
  expect(document.querySelectorAll('.basket-list li')).toHaveLength(1)
  expect(find('[aria-label="对照 1 张截图"]')).not.toBeNull()
})

async function refillRemoved() {
  await upload(shot('intel', [['zhang', 5], ['zhang', null]]), luoyang)
  await click('[aria-label="移除张三"]')
  await fill('#shot-count-0-1', 2)
  expect(quantity('张三')).toBe('2')
}

it('删除已读五张后补两张，清空补填再填两张不重复', async () => {
  await refillRemoved()
  await fill('#shot-count-0-1', '')
  expect(find('input[aria-label="张三数量"]')).toBeNull()
  await fill('#shot-count-0-1', 2)
  expect(quantity('张三')).toBe('2')
  await save([intelHearts(), coins])
})

it('删除已读五张后补两张，改成四张再撤销识别只剩手填两张', async () => {
  await refillRemoved()
  await setCount(4)
  await click('.shot-actions button:last-child')
  expect(quantity('张三')).toBe('2')
  expect(find('.shot-pick')).not.toBeNull()
})

it.each([['直接保存', false], ['再传一批', true]])('关闭重开后%s，原来的两位密探保留各自来源', async (_, anotherBatch) => {
  await upload(shot('intel', [['zhang', 2]]), shot('dispatch', [['li', 3]], 80))
  await click('[aria-label="关闭奖励工作台"]')
  await click('.workspace-actions button')
  expect(find('.shot-pick')).not.toBeNull()
  expect(quantity('张三')).toBe('2')
  expect(quantity('李四')).toBe('3')
  const rows = [['派遣-寿春', 'agent', { li: 3 }, 80, 8]]
  if (anotherBatch) {
    await upload(shot('intel', [['wang', 4]]), luoyang)
    await save([...rows, ['据点情报', 'agent', { zhang: 2, wang: 4 }], coins])
  } else await save([...rows, intelHearts()])
})

it('先手填寿春两张，传情报四张再加一张，补洛阳后保留寿春两张和情报五张', async () => {
  await choose('派遣-寿春')
  await add('张三')
  await setCount(2)
  await upload(shot('intel', [['zhang', 4]]))
  expect(channel()).toBe('据点情报')
  await add('张三')
  await upload(luoyang)
  expect(quantity('张三')).toBe('7')
  await save([intelHearts(5), ['派遣-寿春', 'agent', { zhang: 2 }], coins])
})

it.each([['直接切回', false], ['重复上传被拦下再切回', true]])('切走后%s，恢复混合清单和体力', async (_, repeat) => {
  await upload(...mixed)
  await choose('派遣-洛阳')
  if (repeat) {
    await upload(...mixed)
    expect(find('.error-message').textContent).toContain('已暂存截图奖励')
    expect(channel()).toBe('派遣-洛阳')
    expect(find('.basket-list li')).toBeNull()
  }
  await choose('派遣+情报')
  expect(quantity('张三')).toBe('5')
  expect(find('[aria-label="对照 3 张截图"]')).not.toBeNull()
  await save(fourRecords)
})

it('一次列出两种图的未读数量和两地体力，按各自图片补填', async () => {
  await upload(shot('intel', [['zhang', null], ['jincuodao', 3]]),
    shot('dispatch', [['baijinbi', 50]]), shot('dispatch', [['zhang', null]]))
  expect(document.querySelectorAll('.shot-issues input[placeholder="数量"]')).toHaveLength(2)
  expect(document.querySelectorAll('.shot-issues input[placeholder="体力"]')).toHaveLength(2)
  await fill('#shot-count-0-0', 2)
  await fill('#shot-count-2-0', 3)
  await fill('[aria-label="第 2 张的体力"]', 36)
  await fill('[aria-label="第 3 张的体力"]', 80)
  expect(quantity('张三')).toBe('5')
  await save(fourRecords)
})

it.each([
  ['只传情报', [intel], '据点情报', [intelHearts(), material]],
  ['派遣没有可记奖励', [intel, shot('dispatch', [['unknown', 5]], 80)], '据点情报', [intelHearts(), material]],
  ['只传派遣', [luoyang, shouchun], '洛阳+寿春', [coins, dispatchHearts()]],
  ['情报没有可记奖励', [shot('intel', [['unknown', 5]]), luoyang, shouchun], '洛阳+寿春', [coins, dispatchHearts()]],
])('%s时沿用单来源流程', async (_, files, source, rows) => {
  await upload(...files)
  expect(channel()).toBe(source)
  await save(rows)
})

it('撤销混合识别只保留上传前手填的情报心纸', async () => {
  await choose('据点情报')
  await add('张三')
  await upload(...mixed)
  expect(quantity('张三')).toBe('6')
  await click('.shot-actions button:last-child')
  expect(channel()).toBe('据点情报')
  expect(find('.shot-pick')).not.toBeNull()
  expect(quantity('张三')).toBe('1')
  await save([intelHearts(1)])
})

function expectCleared() {
  expect(find('.shot-pick')).not.toBeNull()
  expect(find('.basket-list li')).toBeNull()
  expect(find('.channel-choices input[value="派遣+情报"]')).toBeNull()
  expect(channel()).not.toBe('派遣+情报')
}

it('清空混合清单同时清掉截图和两地体力', async () => {
  await upload(...mixed)
  await click('.basket-heading button')
  expectCleared()
  for (const source of ['派遣-洛阳', '派遣-寿春']) {
    await choose(source)
    expect(find('input[aria-label="消耗体力"]').value).toBe('')
  }
})

it('请求失败后原样重试，四条流水的编号和内容不变', async () => {
  inventory.importInventory.mockRejectedValueOnce(new Error('Failed to fetch'))
  await upload(...mixed)
  const original = JSON.parse(JSON.stringify(await save(fourRecords)))
  expect(find('.ledger-primary').textContent).toContain('原样重试')
  expect(await save(fourRecords, 2)).toEqual(original)
  expect(find('.saved-row')).not.toBeNull()
})

it('切换账号后不带入混合清单和原图', async () => {
  await upload(...mixed)
  expect(quantity('张三')).toBe('5')
  await wrapper.setProps({ accountId: 'acc-2', accountName: '另一个测试账号' })
  await flushPromises()
  await click('.workspace-actions button')
  expectCleared()
  expect(inventory.importInventory).not.toHaveBeenCalled()
})
