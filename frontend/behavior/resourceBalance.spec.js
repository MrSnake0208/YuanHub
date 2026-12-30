import { beforeEach, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { installViewport } from '../test-support/viewport.js'
import ResourceBalanceReport from '../src/components/inventory/ResourceBalanceReport.vue'
import InventoryStatsWorkspace from '../src/components/inventory/InventoryStatsWorkspace.vue'

beforeEach(() => {
  installViewport()
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.removeItem('inventory-draw-layout')
  localStorage.removeItem('inventory-draw-resource-view')
})

const from = '2026-09-28'
const to = '2026-10-02'
const snapshot = (date, count, extra = []) => ({
  record_id: date, entity_type: 'item', record_type: 'stock_snapshot', snapshot_scope: 'listed',
  effective_at: `${date}T12:00:00+08:00`, entries: [{ id: 'baijinbi', count }, ...extra],
})
const reward = {
  ...snapshot('2026-10-01', 20), record_type: 'reward_delta', acquisition_channel: '月卡奖励',
}
const mailbox = { readMailbox: async () => null, loadMailbox: async () => ({ records: [], history: [] }) }
const report = (records, props = {}) => mount(ResourceBalanceReport, { props: { from, to, records, ...mailbox, ...props } })
const calendar = wrapper => wrapper.get('[aria-label="抽卡资源视图"] button:last-child').trigger('click')
const day = (wrapper, date) => wrapper.findAll('button.dc-cell').find(node => node.get('time').attributes('datetime') === date)
const coinDetail = wrapper => wrapper.get('.sh-draw-day .cmp-day-row').findAll('strong').map(node => node.text())

it('勾选茱萸按每个 50 折算，合计与走势同步，实际库存不变', async () => {
  const wrapper = report([snapshot(from, 100, [{ id: 'zhuyu', count: 2 }])])
  const fruit = wrapper.get('.sh-eq-chip:last-of-type')
  expect(wrapper.get('.sh-day-stat strong').text()).toBe('100')
  await fruit.trigger('click')
  expect(wrapper.get('.sh-res-val').text()).toBe('100')
  expect(wrapper.get('.sh-eq-total strong').text()).toBe('200')
  expect(wrapper.get('.sh-day-stat strong').text()).toBe('200')
  await fruit.trigger('click')
  expect(wrapper.get('.sh-day-stat strong').text()).toBe('100')
})

it('仅盘点白金币时茱萸合计缺测，切回实际口径恢复已知余额', async () => {
  const wrapper = report([snapshot(from, 100)])
  await calendar(wrapper)
  const fruit = wrapper.get('.sh-eq-chip:last-of-type')
  await fruit.trigger('click')
  expect(wrapper.get('.sh-eq-total strong').text()).toBe('—')
  expect(wrapper.get('.sh-res-val').text()).toBe('100')
  await day(wrapper, from).trigger('click')
  expect(coinDetail(wrapper)[0]).toBe('—')
  await fruit.trigger('click')
  expect(day(wrapper, from).get('small').text()).toBe('100')
})

it('月历区分缺测、首次零库存、沿用和重复零盘点', async () => {
  const wrapper = report([snapshot('2026-09-29', 0), snapshot('2026-10-01', 0)])
  expect(wrapper.get('.sh-res-val').text()).toBe('0')
  expect(wrapper.findAll('.sh-res-val')[1].text()).toBe('—')
  await calendar(wrapper)
  for (const [date, balance, status] of [
    [from, '—', '无基准'],
    ['2026-09-29', '0', '基准'],
    ['2026-09-30', '0', '未更新'],
    ['2026-10-01', '0', '0'],
  ]) {
    await day(wrapper, date).trigger('click')
    expect(coinDetail(wrapper)).toEqual([balance, status])
  }
  expect(day(wrapper, '2026-09-29').get('.dc-state').text()).toBe('首次盘点')
  expect(day(wrapper, '2026-10-01').get('.dc-state').text()).toBe('没变化')
})

it('手机月历按盘点后奖励推算余额，选日显示日期和来源，沿用日不重复奖励', async () => {
  installViewport(390)
  const wrapper = report([snapshot('2026-09-29', 100), reward])
  await calendar(wrapper)
  expect(day(wrapper, '2026-10-01').get('.is-baijinbi b').text()).toBe('+20')
  await day(wrapper, '2026-10-01').trigger('click')
  expect(wrapper.get('.sh-draw-day').text()).toContain('10月1日')
  expect(wrapper.get('.sh-day-rec-row').text()).toContain('月卡奖励')
  await day(wrapper, to).trigger('click')
  expect(coinDetail(wrapper)).toEqual(['120', '未更新'])
  expect(day(wrapper, to).find('.dc-row').exists()).toBe(false)
  expect(wrapper.find('.sh-day-rec-row').exists()).toBe(false)
})

it('仅奖励保留收入但无余额，周期外盘点可作为期初', async () => {
  const wrapper = report([reward])
  expect(wrapper.get('.sh-res-val').text()).toBe('—')
  expect(wrapper.get('.sh-res-meta b').text()).toBe('+20')
  await wrapper.setProps({ records: [snapshot('2026-09-27', 100), reward] })
  expect(wrapper.get('.sh-res-meta').text()).toContain('期初 100')
  expect(wrapper.get('.sh-res-val').text()).toBe('120')
})

it('统计工作区区分本期无流水、读取失败与记录超限，重试成功显示已知零库存', async () => {
  const wrapper = mount(InventoryStatsWorkspace, { props: {
    ledger: 'resources', books: [{ id: 'resources', label: '抽卡资源' }], periods: [], periodId: 'custom',
    fromDate: from, toDate: to, records: [], favorites: new Set(), ...mailbox,
  } })
  expect(wrapper.get('[role="status"]').text()).toContain('9月28日 – 10月2日')
  expect(wrapper.find('.sh-empty-primary').exists()).toBe(true)
  for (const error of ['接口不可用', '统计范围内记录过多，无法完整读取。']) {
    await wrapper.setProps({ error })
    expect(wrapper.get('[role="alert"]').text()).toContain(error)
    expect(wrapper.find('.sh-empty-primary').exists()).toBe(false)
    expect(wrapper.findComponent(ResourceBalanceReport).exists()).toBe(false)
  }
  await wrapper.get('[role="alert"] button').trigger('click')
  expect(wrapper.emitted('retry')).toHaveLength(1)
  await wrapper.setProps({ error: '', records: [snapshot(from, 0)] })
  expect(wrapper.get('.sh-res-val').text()).toBe('0')
})

it('邮件与茱萸可叠加，邮件读取失败后可切回实际余额', async () => {
  const records = [snapshot(from, 1000, [{ id: 'zhuyu', count: 2 }, { id: 'fuchuan', count: 10 }])]
  const history = [{ effective_at: records[0].effective_at, white_coin_mails: [{ count: 8, coins_per_mail: 90 }], fu_chuan_mail_count: 2 }]
  const loadMailbox = vi.fn().mockResolvedValueOnce({ records, history }).mockRejectedValue(new Error('邮件读取失败'))
  const wrapper = report(records, { loadMailbox })
  const [mail, fruit] = wrapper.findAll('.sh-eq-chip')
  await mail.trigger('click')
  await flushPromises()
  expect(wrapper.get('.sh-eq-total strong').text()).toBe('1,720')
  expect(wrapper.get('.sh-day-stat strong').text()).toBe('1,720')
  expect(wrapper.get('.sh-res-foot-info').text()).toContain('待领邮件 6')
  await fruit.trigger('click')
  await calendar(wrapper)
  expect(coinDetail(wrapper)[0]).toBe('1,820')
  expect(loadMailbox).toHaveBeenCalledTimes(1)
  await fruit.trigger('click')
  await wrapper.setProps({ mailboxRevision: 1 })
  await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toContain('邮件读取失败')
  await mail.trigger('click')
  expect(coinDetail(wrapper)[0]).toBe('1,000')
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)
})
