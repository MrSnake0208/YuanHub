import { beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount, RouterLinkStub, DOMWrapper } from '@vue/test-utils'
import { routeLocationKey } from 'vue-router'
import RecruitmentPage from '../src/pages/recruitment/RecruitmentWorkspace.vue'
import * as api from '../src/api/recruitment.js'
import { listAccounts } from '../src/api/accounts.js'
import { getOperatorCatalog, getOperatorCurrent, patchOperatorCurrent } from '../src/api/operator.js'
import { activeAccount } from '../src/store/activeAccount.js'
import { auth } from '../src/store/auth.js'
import { subscribeAccountEvents } from '../src/store/accountEvents.js'
import { deferred, recruitmentCatalog, recruitmentEvent, recruitmentFixture } from '../test-support/recruitment.js'
import { FEATURE_KEYS, isFeatureEnabled } from '../src/config/features.js'
import { entryInput } from '../src/pages/recruitment/rules.js'
import { installViewport } from '../test-support/viewport.js'
import { dialog } from '../src/utils/dialog.js'

vi.mock('../src/config/features.js', async original => ({ ...(await original()), isFeatureEnabled: vi.fn(() => true) }))
vi.mock('../src/store/auth.js', async () => ({ auth: (await import('vue')).reactive({ accessToken: 'synthetic', userInfo: { id: 'user-a' } }) }))
vi.mock('../src/api/accounts.js', () => ({ listAccounts: vi.fn() }))
vi.mock('../src/api/operator.js', () => ({ getOperatorCatalog: vi.fn(), patchOperatorCurrent: vi.fn(), getOperatorCurrent: vi.fn(async () => [{ entries: { 'char-a': { starLevel: 1 } } }]) }))
vi.mock('../src/api/recruitment.js', () => ({ getRecruitmentArchive: vi.fn(), listRecruitmentEvents: vi.fn(), listRecruitmentBatches: vi.fn(), getRecruitmentCatalog: vi.fn(), recruitmentCommand: vi.fn(), exportRecruitment: vi.fn(), previewRecruitmentImport: vi.fn(), commitRecruitmentImport: vi.fn() }))
vi.mock('../src/store/accountEvents.js', () => ({ subscribeAccountEvents: vi.fn(() => vi.fn()) }))

let archives, records
function render(stubs = {}) { return mount(RecruitmentPage, { attachTo: document.body, global: { provide: { [routeLocationKey]: { fullPath: '/recruitment' } }, stubs: { IslandSidebar: true, SiteFooter: true, DataAccountContextBar: true, RecruitmentExchange: true, Teleport: false, RouterLink: RouterLinkStub, ...stubs } } }) }
async function selectPool(wrapper, index = 0) {
  await wrapper.findAll('.entry-label')[index].trigger('click')
  await vi.dynamicImportSettled()
  await flushPromises()
}
const button = (wrapper, text) => wrapper.findAll('button').find(item => item.text() === text)
beforeEach(() => {
  // These tests exercise editing; preview visibility is exercised separately below.
  vi.stubGlobal('IntersectionObserver', class { observe() {} disconnect() {} })
  vi.clearAllMocks(); isFeatureEnabled.mockImplementation(key => key !== FEATURE_KEYS.RECRUITMENT_SHARE_IMAGE); auth.accessToken = 'synthetic'; auth.userInfo = { id: 'user-a' }
  activeAccount.set('acc-a'); activeAccount.setGame('代号鸢', 'acc-a'); activeAccount.setGame('代号鸢', 'acc-b')
  archives = { 'acc-a': recruitmentFixture(), 'acc-b': { ...recruitmentFixture('acc-b'), summary: { ...recruitmentFixture().summary, known_total_pulls: 999 } } }
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }, { id: 'acc-b', name: '小号', game: '代号鸢' }])
  api.getRecruitmentArchive.mockImplementation(accountId => Promise.resolve(structuredClone(archives[accountId])))
  api.getRecruitmentCatalog.mockResolvedValue(recruitmentCatalog())
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'char-a', name: '测试绝密', rarity: 5, games: ['代号鸢'] }] })
  records = { 'acc-a': [{ ...recruitmentEvent('A', 17), agent_snapshot: { agent_id: 'char-a', name: '测试绝密' } }, { ...recruitmentEvent('B', 31), agent_snapshot: { agent_id: 'char-a', name: '测试绝密' } }], 'acc-b': [] }
  api.listRecruitmentEvents.mockImplementation(({ accountId }) => Promise.resolve({ items: structuredClone(records[accountId]), next_cursor: null, archive_revision: archives[accountId].archive_revision }))
  api.recruitmentCommand.mockResolvedValue({ archive_revision: 4 })
})

it('平均出绝密使用账号摘要，刷新和切换账号更新且不请求明细', async () => {
  archives['acc-a'].summary.average_gold_pulls = 26.73
  archives['acc-b'].summary.average_gold_pulls = 12
  const wrapper = render(); await flushPromises()
  expect(wrapper.findAll('.metrics-primary .summary-label-full').map(item => item.text()))
    .toEqual(['已知累计抽数', '平均出绝密抽数', '总 UP 率'])
  expect(wrapper.findAll('.metrics-secondary .summary-label-full').map(item => item.text()))
    .toEqual(['提前金 / 绝密次数', '常驻池已知抽数', '大保底次数'])
  expect(wrapper.findAll('.recruitment-highlights .summary-agent')).toHaveLength(3)
  expect(wrapper.find('.account-overview details').exists()).toBe(false)
  expect(wrapper.get('.summary-average').text()).toContain('平均出绝密抽数')
  expect(wrapper.get('.summary-average strong').text()).toBe('26.73')
  archives['acc-a'].summary.average_gold_pulls = 28.5
  wrapper.getComponent({ name: 'RecruitmentExchange' }).vm.$emit('committed'); await flushPromises()
  expect(wrapper.get('.summary-average strong').text()).toBe('28.50')
  activeAccount.set('acc-b'); await flushPromises()
  expect(wrapper.get('.summary-average strong').text()).toBe('12.00')
  expect(api.listRecruitmentEvents).not.toHaveBeenCalled()
  expect(api.listRecruitmentBatches).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('账号总UP和大保底随权威摘要刷新，切账号清空且迟到响应不回填', async () => {
  Object.assign(archives['acc-a'].summary, { up_gold_count: 2, known_up_gold_count: 3, unknown_up_gold_count: 0, total_up_rate: 66.7, guaranteed_gold_count: 1, pity_status: 'inferred' })
  Object.assign(archives['acc-b'].summary, { up_gold_count: 1, known_up_gold_count: 1, unknown_up_gold_count: 1, total_up_rate: 100, guaranteed_gold_count: null, pity_status: 'insufficient_history' })
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('.gold-statistics .total-up-metric strong').text()).toBe('66.7')
  expect(wrapper.get('.gold-statistics .total-up-metric .number-unit').text()).toBe('%')
  expect(wrapper.get('.gold-statistics .guaranteed-gold-metric strong').text()).toBe('1')
  expect(wrapper.get('.gold-statistics .guaranteed-gold-metric .number-unit').text()).toBe('次')
  expect(wrapper.get('.gold-statistics').find('.small-pity-metric').exists()).toBe(false)
  const lateA = deferred(), loadB = deferred()
  api.getRecruitmentArchive.mockReturnValueOnce(lateA.promise).mockReturnValueOnce(loadB.promise)
  wrapper.getComponent({ name: 'RecruitmentExchange' }).vm.$emit('committed')
  activeAccount.set('acc-b'); await flushPromises()
  expect(wrapper.find('.gold-statistics').exists()).toBe(false)
  loadB.resolve(structuredClone(archives['acc-b'])); await flushPromises()
  expect(wrapper.get('.total-up-metric strong').text()).toBe('100')
  expect(wrapper.get('.total-up-metric .number-unit').text()).toBe('%')
  expect(wrapper.get('.guaranteed-gold-metric strong').text()).toBe('—')
  expect(wrapper.get('.guaranteed-gold-metric').text()).toContain('统计尚未提供')
  lateA.resolve(structuredClone(archives['acc-a'])); await flushPromises()
  expect(wrapper.get('.total-up-metric strong').text()).toBe('100')
  expect(wrapper.get('.total-up-metric .number-unit').text()).toBe('%')
  Object.assign(archives['acc-b'].summary, { up_gold_count: 0, known_up_gold_count: 0, unknown_up_gold_count: 0, total_up_rate: null, guaranteed_gold_count: 0, pity_status: 'no_samples' })
  wrapper.getComponent({ name: 'RecruitmentExchange' }).vm.$emit('committed'); await flushPromises()
  expect(wrapper.get('.total-up-metric strong').text()).toBe('—')
  expect(wrapper.get('.guaranteed-gold-metric strong').text()).toBe('0')
  expect(wrapper.get('.guaranteed-gold-metric .number-unit').text()).toBe('次')
  expect(wrapper.get('.guaranteed-gold-metric').text()).toContain('暂无五星样本')
  expect(api.listRecruitmentEvents).not.toHaveBeenCalled()
  expect(api.listRecruitmentBatches).not.toHaveBeenCalled()
  wrapper.unmount()
})

it.each([null, undefined])('有绝密但平均出金为空（%s）时提示未填抽数', async value => {
  archives['acc-a'].summary.average_gold_pulls = value
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('.summary-average strong').text()).toBe('未填抽数')
  wrapper.unmount()
})

it('普池抽数与绝密排行保留并列，并随刷新及账号切换更新', async () => {
  Object.assign(archives['acc-a'].summary, {
    permanent_known_total_pulls: 1234,
    most_obtained_gold_agents: [{ agent_id: 'char-a', name: '旧名字', count: 8 }, { agent_id: 'char-b', name: '并列绝密', count: 8 }],
    most_non_up_gold_agents: [{ agent_id: 'char-c', name: '歪卡绝密', count: 3 }, { agent_id: 'char-d', name: '并列歪卡', count: 3 }],
    most_permanent_gold_agents: [{ agent_id: 'char-a', name: '旧名字', count: 2 }, { agent_id: 'char-b', name: '常驻并列绝密', count: 2 }]
  })
  Object.assign(archives['acc-b'].summary, { permanent_known_total_pulls: 0, most_obtained_gold_agents: [], most_non_up_gold_agents: [], most_permanent_gold_agents: [] })
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('.summary-permanent strong').text()).toBe((1234).toLocaleString())
  expect(wrapper.get('.summary-most-obtained').text()).toContain('测试绝密8 次')
  expect(wrapper.get('.summary-most-obtained').findAll('li')).toHaveLength(2)
  expect(wrapper.get('.summary-most-obtained').text()).toContain('并列绝密8 次')
  expect(wrapper.get('.summary-most-non-up').text()).toContain('歪卡绝密3 次')
  expect(wrapper.get('.summary-most-non-up').text()).toContain('并列歪卡3 次')
  expect(wrapper.get('.summary-most-permanent').text()).toContain('常驻池抽中最多的绝密')
  expect(wrapper.get('.summary-most-permanent').text()).toContain('测试绝密2 次')
  expect(wrapper.get('.summary-most-permanent').text()).toContain('常驻并列绝密2 次')
  expect(wrapper.find('.summary-most-permanent details').exists()).toBe(false)
  archives['acc-a'].summary.permanent_known_total_pulls = 1250
  archives['acc-a'].summary.most_non_up_gold_agents[0].count = 4
  archives['acc-a'].summary.most_permanent_gold_agents = [{ agent_id: 'char-b', name: '常驻并列绝密', count: 2 }]
  wrapper.getComponent({ name: 'RecruitmentExchange' }).vm.$emit('committed'); await flushPromises()
  expect(wrapper.get('.summary-permanent strong').text()).toBe((1250).toLocaleString())
  expect(wrapper.get('.summary-most-non-up').text()).toContain('歪卡绝密4 次')
  expect(wrapper.get('.summary-most-permanent').findAll('li')).toHaveLength(1)
  expect(wrapper.get('.summary-most-permanent').text()).not.toContain('测试绝密')
  activeAccount.set('acc-b'); await flushPromises()
  expect(wrapper.get('.summary-permanent strong').text()).toBe('0')
  expect(wrapper.get('.recruitment-highlights').text()).toBe('抽卡趣闻暂无记录，记录后查看抽卡趣闻')
  expect(wrapper.find('.highlight-grid').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('并列绝密')
  expect(api.listRecruitmentEvents).not.toHaveBeenCalled()
  expect(api.listRecruitmentBatches).not.toHaveBeenCalled()
  wrapper.unmount()
})

for (const [key, field] of [['most-obtained', 'most_obtained_gold_agents'], ['most-permanent', 'most_permanent_gold_agents']]) {
it.each([0, 1, 3])(`${key} 有 %i 位并列时全部展示且不提供展开按钮`, async count => {
  archives['acc-a'].summary[field] = Array.from({ length: count }, (_, index) => ({ agent_id: `gold-${index}`, name: `绝密${index}`, count: 5 }))
  const wrapper = render(); await flushPromises()
  const highlight = wrapper.get(`.summary-${key}`)
  expect(highlight.findAll('li')).toHaveLength(count)
  expect(highlight.find('button').exists()).toBe(false)
  if (!count) expect(highlight.text()).toContain('暂无记录')
  wrapper.unmount()
})

it.each([4, 5])(`${key} 有 %i 位并列时默认三位，可展开收起，切账号后恢复折叠`, async count => {
  const leaders = Array.from({ length: count }, (_, index) => ({ agent_id: `gold-${index}`, name: `绝密${index}`, count: 5 }))
  archives['acc-a'].summary[field] = leaders
  archives['acc-b'].summary[field] = leaders
  const wrapper = render(); await flushPromises()
  const highlight = () => wrapper.get(`.summary-${key}`)
  const names = () => highlight().findAll('li strong').map(item => item.text())
  expect(names()).toEqual(['绝密0', '绝密1', '绝密2'])
  expect(highlight().get('button').text()).toBe(`另有 ${count - 3} 位并列 · 展开全部`)
  expect(highlight().get('button').attributes('aria-expanded')).toBe('false')
  expect(highlight().get('button').attributes('aria-controls')).toBe(highlight().get('ul').attributes('id'))
  await highlight().get('button').trigger('click')
  expect(names()).toEqual(leaders.map(agent => agent.name))
  expect(highlight().findAll('li small').map(item => item.text())).toEqual(leaders.map(() => '5 次'))
  expect(highlight().get('button').text()).toBe('收起')
  expect(highlight().get('button').attributes('aria-expanded')).toBe('true')
  await highlight().get('button').trigger('click')
  expect(names()).toEqual(['绝密0', '绝密1', '绝密2'])
  await highlight().get('button').trigger('click')
  activeAccount.set('acc-b'); await flushPromises()
  expect(names()).toEqual(['绝密0', '绝密1', '绝密2'])
  expect(highlight().get('button').attributes('aria-expanded')).toBe('false')
  expect(api.listRecruitmentEvents).not.toHaveBeenCalled()
  expect(api.listRecruitmentBatches).not.toHaveBeenCalled()
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
  wrapper.unmount()
})
}

it('两个折叠榜独立展开，非UP榜继续显示所有并列', async () => {
  const leaders = Array.from({ length: 5 }, (_, index) => ({ agent_id: `gold-${index}`, name: `完整长名字绝密${index}`, count: 2 }))
  Object.assign(archives['acc-a'].summary, { most_obtained_gold_agents: leaders, most_permanent_gold_agents: leaders, most_non_up_gold_agents: leaders })
  const wrapper = render(); await flushPromises()
  await wrapper.get('.summary-most-permanent button').trigger('click')
  expect(wrapper.get('.summary-most-permanent').findAll('li')).toHaveLength(5)
  expect(wrapper.get('.summary-most-obtained').findAll('li')).toHaveLength(3)
  expect(wrapper.get('.summary-most-non-up').findAll('li')).toHaveLength(5)
  expect(wrapper.get('.summary-most-non-up').find('button').exists()).toBe(false)
  await wrapper.get('.summary-most-obtained button').trigger('click')
  await wrapper.get('.summary-most-permanent button').trigger('click')
  expect(wrapper.get('.summary-most-obtained').findAll('li')).toHaveLength(5)
  expect(wrapper.get('.summary-most-permanent').findAll('li')).toHaveLength(3)
  expect(wrapper.get('.summary-most-permanent button').attributes('aria-label')).toContain('常驻池抽中最多的绝密')
  wrapper.unmount()
})

it.each([null, undefined])('普池抽数与绝密排行在字段缺失或null（%s）时显示未知', async value => {
  archives['acc-a'].summary.most_permanent_gold_agents = value
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('.summary-permanent strong').text()).toBe('—')
  expect(wrapper.get('.summary-most-obtained').text()).toContain('—')
  expect(wrapper.get('.summary-most-non-up').text()).toContain('—')
  expect(wrapper.get('.summary-most-permanent .summary-empty').text()).toBe('—')
  expect(wrapper.find('.summary-agent-toggle').exists()).toBe(false)
  wrapper.unmount()
})

it('空榜与未知榜混合时仍保留各项状态', async () => {
  Object.assign(archives['acc-a'].summary, { most_obtained_gold_agents: [], most_non_up_gold_agents: [], most_permanent_gold_agents: null })
  const wrapper = render(); await flushPromises()
  expect(wrapper.find('.highlights-empty').exists()).toBe(false)
  expect(wrapper.get('.summary-most-obtained .summary-empty').text()).toBe('暂无记录')
  expect(wrapper.get('.summary-most-non-up .summary-empty').text()).toBe('暂无记录')
  expect(wrapper.get('.summary-most-permanent .summary-empty').text()).toBe('—')
  wrapper.unmount()
})

it('首次读取失败保留错误，不将常驻榜伪装成空记录', async () => {
  api.getRecruitmentArchive.mockRejectedValue(new Error('档案读取失败'))
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toBe('档案读取失败')
  expect(wrapper.find('.summary-most-permanent').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('暂无记录')
  wrapper.unmount()
})

it('打开卡池即可查看保底和录入出货，打开不写入', async () => {
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  const panel = editor(wrapper)
  expect(panel.get('.progress-card').isVisible()).toBe(true)
  expect(panel.get('.entry-shortcuts').isVisible()).toBe(true)
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
})

function firstRecordAccount() {
  records['acc-a'] = []
  archives['acc-a'].summary.event_count = 0
  const catalog = recruitmentCatalog()
  catalog.pools[0].up_agents = [{ id: 'slot-up', operator_id: 'char-a', name: '测试绝密', active: true }]
  api.getRecruitmentCatalog.mockResolvedValue(catalog)
}

async function saveRecord(wrapper) {
  await composer(wrapper).get('.composer-actions .primary').trigger('click')
  await flushPromises()
}
const confirmed = wrapper => editor(wrapper).find('.gacha-record.is-saved, .agent-record-card.is-saved, .progress-card.is-saved').exists()

function persistSubmittedRecord(summaryValues = {}) {
  api.recruitmentCommand.mockImplementation(async ({ accountId, data }) => {
    for (const entry of data.entries) {
      const event = { ...recruitmentEvent(entry.event_id, entry.pull_span, data.pool_id), up_status: entry.up_status, acquired_date: entry.acquired_date, note: entry.note, agent_snapshot: { agent_id: entry.agent_id, name: '测试绝密', rarity: 5 } }
      const index = records[accountId].findIndex(item => item.event_id === entry.event_id)
      if (index < 0) records[accountId].push(event)
      else records[accountId][index] = event
    }
    records[accountId] = records[accountId].filter(event => !data.deleted_event_ids.includes(event.event_id))
    const pool = archives[accountId].pools.find(pool => pool.pool_id === data.pool_id)
    if (data.remaining_pulls != null) pool.progress = 40 - data.remaining_pulls
    archives[accountId].summary.event_count = records[accountId].length
    const poolEvents = records[accountId].filter(event => event.pool_id === data.pool_id)
    const poolSummary = { known_total_pulls: poolEvents.filter(event => !event.batch_id).reduce((sum, event) => sum + (event.pull_span ?? 0), 0) + (pool.progress ?? 0), event_count: poolEvents.length, up_agent_counts: {} }
    for (const event of poolEvents) if (event.up_status === 'up') poolSummary.up_agent_counts[event.agent_snapshot.agent_id] = (poolSummary.up_agent_counts[event.agent_snapshot.agent_id] || 0) + 1
    archives[accountId].pool_summaries = { ...archives[accountId].pool_summaries, [data.pool_id]: { ...poolSummary, ...summaryValues } }
    archives[accountId].archive_revision++
    return { archive_revision: archives[accountId].archive_revision }
  })
}

it('读回失败时重新读取才确认保存，且只写一次', async () => {
  firstRecordAccount(); persistSubmittedRecord(); const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  api.listRecruitmentEvents.mockRejectedValueOnce(new Error('读回失败'))
  await editor(wrapper).get('.quick-up-button').trigger('click'); await saveRecord(wrapper); expect(confirmed(wrapper)).toBe(false)
  await button(editor(wrapper), '重新读取').trigger('click'); await flushPromises(); expect(confirmed(wrapper)).toBe(true)
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
})
it('档案读回失败或重试进行中不能提前确认', async () => {
  firstRecordAccount(); persistSubmittedRecord(); const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editor(wrapper).get('.quick-up-button').trigger('click'); api.getRecruitmentArchive.mockRejectedValueOnce(new Error('档案回读失败'))
  await saveRecord(wrapper); expect(confirmed(wrapper)).toBe(false)
  const reading = deferred(); api.getRecruitmentArchive.mockReturnValueOnce(reading.promise)
  await button(editor(wrapper), '重新核对本笔').trigger('click'); await flushPromises(); expect(confirmed(wrapper)).toBe(false)
  reading.reject(new Error('仍失败')); await flushPromises(); expect(confirmed(wrapper)).toBe(false)
  await button(editor(wrapper), '重新核对本笔').trigger('click'); await flushPromises(); expect(confirmed(wrapper)).toBe(true)
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
})

it('允许未知保底与未知间隔直接保存，原子请求与读回均保留未知', async () => {
  firstRecordAccount(); archives['acc-a'].pools[0].progress = null
  persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  expect(editor(wrapper).get('.remaining-field input').element.value).toBe('')
  await editor(wrapper).get('.quick-up-button').trigger('click')
  expect(editor(wrapper).text()).toContain('保底选填，留空保留原进度')
  await saveRecord(wrapper)
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  expect(api.recruitmentCommand.mock.calls[0][0].data).toMatchObject({ remaining_pulls: null, entries: [{ pull_span: null }] })
  expect(confirmed(wrapper)).toBe(true)
  expect(archives['acc-a'].pools[0].progress).toBeNull()
  expect(editor(wrapper).get('.pull-result b').text()).toBe('未知')
  expect(editor(wrapper).get('.remaining-field input').element.value).toBe('')
})


it('新增记录在回读第二页才出现时继续分页核验，不丢草稿或重复创建', async () => {
  firstRecordAccount(); persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editor(wrapper).get('.quick-up-button').trigger('click')
  api.listRecruitmentEvents.mockResolvedValueOnce({ items: [], next_cursor: 'after-first', archive_revision: 4 })
  const second = deferred(); api.listRecruitmentEvents.mockReturnValueOnce(second.promise)
  await saveRecord(wrapper)
  expect(confirmed(wrapper)).toBe(false)
  expect(api.listRecruitmentEvents.mock.calls.at(-1)[0].cursor).toBe('after-first')
  second.resolve({ items: structuredClone(records['acc-a']), next_cursor: null, archive_revision: 4 }); await flushPromises()
  expect(confirmed(wrapper)).toBe(true)
  expect(editor(wrapper).findAll('.gacha-record')).toHaveLength(1)
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
})

it('新增ID已回读但字段不同，重新核对同一ID，不再次提交或新增', async () => {
  firstRecordAccount(); persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editor(wrapper).get('.quick-up-button').trigger('click')
  await composer(wrapper).get('.pull-count-field input').setValue('20')
  api.listRecruitmentEvents.mockImplementationOnce(async () => {
    const data = structuredClone(records['acc-a']); data[0].pull_span = 19
    return { items: data, next_cursor: null, archive_revision: 4 }
  })
  await saveRecord(wrapper)
  expect(confirmed(wrapper)).toBe(false)
  const id = api.recruitmentCommand.mock.calls[0][0].data.entries[0].event_id
  expect(editor(wrapper).get('.quick-up-button').element.disabled).toBe(true)
  await editor(wrapper).get('.quick-up-button').trigger('click')
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  await button(editor(wrapper), '重新核对本笔').trigger('click'); await flushPromises()
  expect(records['acc-a']).toHaveLength(1)
  expect(records['acc-a'][0].event_id).toBe(id)
  expect(confirmed(wrapper)).toBe(true)
})

it('只读初始化，不会写入空档案；无账号给出创建入口', async () => {
  listAccounts.mockResolvedValue([])
  const wrapper = render({ DataAccountContextBar: false }); await flushPromises()
  expect(wrapper.text()).toContain('先创建游戏账号'); expect(api.getRecruitmentArchive).not.toHaveBeenCalled(); expect(api.recruitmentCommand).not.toHaveBeenCalled()
  expect(wrapper.find('.archive-toggle').exists()).toBe(false)
})
it('页头打开备份弹窗，关闭保留文件和选项，切账号关闭并清空', async () => {
  const wrapper = render({ DataAccountContextBar: false, RecruitmentExchange: false }); await flushPromises()
  const header = wrapper.get('.compact-tool-header'), context = header.get('.data-account-context-bar'), toggle = header.get('.archive-toggle')
  expect(header.get('.compact-tool-account').element.contains(context.element)).toBe(true)
  expect(context.find('select').exists()).toBe(false)
  expect(toggle.attributes('aria-haspopup')).toBe('dialog')
  expect(wrapper.find('.exchange-card').exists()).toBe(false)
  expect(document.querySelector('.data-exchange-dialog')).toBeNull()
  await toggle.trigger('click'); await flushPromises()
  const exchange = new DOMWrapper(document.body).get('.data-exchange-dialog')
  expect(exchange.get('[role="tab"][aria-selected="true"]').attributes('id')).toMatch(/-import-tab$/)
  expect(exchange.find('.data-exchange-footer-actions button').exists()).toBe(false)
  api.previewRecruitmentImport.mockResolvedValue({ target_revision: archives['acc-a'].archive_revision, expires_at: new Date(Date.now() + 60000).toISOString(), items: [], stats: { added: 0, duplicates: 0, conflicts: 0, skipped: 0 }, risks: [], can_commit: true })
  const input = exchange.get('input[type=file]')
  Object.defineProperty(input.element, 'files', { configurable: true, value: [{ name: 'backup.json', size: 100, text: async () => JSON.stringify({ schema: 'yuanhub.recruitment.v1', game: '代号鸢', source_account: { account_id: 'acc-a' }, events: [], batches: [], pools: [], temporary_agents: [] }) }] })
  await input.trigger('change'); await flushPromises()
  await exchange.get('select').setValue('use_backup'); await flushPromises()
  await exchange.get('[aria-label="关闭导入/导出"]').trigger('click'); await flushPromises()
  expect(document.querySelector('.data-exchange-dialog')).toBeNull()
  await toggle.trigger('click'); await flushPromises()
  const resumed = new DOMWrapper(document.body).get('.data-exchange-dialog')
  expect(resumed.get('.backup-import-card h3').text()).toContain('backup.json')
  expect(resumed.get('select').element.value).toBe('use_backup')
  await resumed.get('[role="tab"][id$="-export-tab"]').trigger('click')
  expect(resumed.get('.data-exchange-footer-actions button').element.disabled).toBe(false)
  expect(api.exportRecruitment).not.toHaveBeenCalled(); expect(api.previewRecruitmentImport).toHaveBeenCalled(); expect(api.commitRecruitmentImport).not.toHaveBeenCalled(); expect(api.recruitmentCommand).not.toHaveBeenCalled()
  activeAccount.set('acc-b'); await flushPromises()
  expect(document.querySelector('.data-exchange-dialog')).toBeNull()
  await toggle.trigger('click'); await flushPromises()
  expect(new DOMWrapper(document.body).get('.backup-import-card h3').text()).toBe('选择招募备份文件')
})
it('游戏快照不一致时仍能打开备份弹窗，允许导出但禁止导入', async () => {
  archives['acc-a'].game_mismatch = true
  const wrapper = render({ DataAccountContextBar: false, RecruitmentExchange: false }); await flushPromises()
  await wrapper.get('.archive-toggle').trigger('click'); await flushPromises()
  const exchange = new DOMWrapper(document.body).get('.data-exchange-dialog')
  expect(exchange.get('input[type=file]').element.disabled).toBe(true)
  expect(exchange.find('.data-exchange-footer-actions button').exists()).toBe(false)
  await exchange.get('[role="tab"][id$="-export-tab"]').trigger('click')
  expect(exchange.get('.data-exchange-footer-actions button').element.disabled).toBe(false)
})
const editor = () => new DOMWrapper(document.body).get('.pool-editor[role=dialog]')
const composer = wrapper => editor(wrapper).get('.entry-composer')
const feed = wrapper => editor(wrapper).findAll('.gacha-record')
async function editRow(wrapper, index = 0) { await feed(wrapper).at(-1 - index).get('.record-detail').trigger('click') }
it.each([390, 1440])('真实招募工作区跨布局保持行草稿、排序与焦点，不触发写入：%ipx', async width => {
  const viewport = installViewport(width)
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editRow(wrapper)
  const input = composer(wrapper).get('.pull-count-field input')
  await input.setValue('22'); input.element.focus()
  const instance = wrapper.getComponent({ name: 'PoolEditor' }).vm.$
  const rows = feed(wrapper).map(row => row.element)
  const reads = [api.getRecruitmentArchive.mock.calls.length, api.listRecruitmentEvents.mock.calls.length]
  for (const next of [430, 431, 520, 521, 699, 700, 767, 768, 1080, 1081, 320, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(wrapper.getComponent({ name: 'PoolEditor' }).vm.$).toBe(instance)
    expect(document.querySelectorAll('.pool-editor[role="dialog"]')).toHaveLength(1)
    expect(feed(wrapper).map(row => row.element)).toEqual(rows)
    expect(input.element.value).toBe('22')
    expect(document.activeElement).toBe(input.element)
    expect([api.getRecruitmentArchive.mock.calls.length, api.listRecruitmentEvents.mock.calls.length]).toEqual(reads)
    expect(api.recruitmentCommand).not.toHaveBeenCalled()
  }
})
async function addRecord(wrapper, agent = 'char-a', span = '12') {
  const quick = editor(wrapper).find('.quick-up-button[data-agent-id="' + agent + '"]')
  if (quick.exists()) await quick.trigger('click')
  else {
    await button(editor(wrapper), editor(wrapper).findAll('.quick-up-button').length ? '其他密探' : '新增记录').trigger('click')
    await composer(wrapper).get('.agent-choice[data-agent-id="' + agent + '"]').trigger('click')
  }
  await flushPromises()
  await composer(wrapper).get('.pull-count-field input').setValue(span); await composer(wrapper).get('.composer-actions .primary').trigger('click')
}
it('卡池封面最多显示三张立绘，内容区列出全部 UP', async () => {
  const catalog = recruitmentCatalog()
  catalog.pools[0].up_agents = [
    { id: 'slot-1', name: '杨修', operator_id: 'char_001_yangxiu', active: true },
    { id: 'slot-2', name: '贾诩', operator_id: 'char_002_jiaxu', active: true },
    { id: 'slot-3', name: '孙尚香', operator_id: 'char_003_sunshangxiang', active: true },
    { id: 'slot-4', name: '郭嘉', operator_id: 'char_004_guojia', active: true }
  ]
  api.getRecruitmentCatalog.mockResolvedValue(catalog)
  const wrapper = render(); await flushPromises()
  const cover = wrapper.get('.bn')
  expect(cover.findAll('.bn-art img')).toHaveLength(3)
  expect(cover.findAll('.bn-art img').map(item => new URL(item.attributes('src'), window.location.origin).pathname)).toEqual([
    '/assets/operator-portraits/char_001_yangxiu.webp',
    '/assets/operator-portraits/char_002_jiaxu.webp',
    '/assets/operator-portraits/char_003_sunshangxiang.webp'
  ])
  expect(wrapper.findAll('.pool-up-row .pool-up-name').map(item => item.text())).toEqual(['杨修', '贾诩', '孙尚香', '郭嘉'])
})
it('首页仅时间线，点击读取本池抽卡记录条，头像和出货抽数回显；密探名仅保留在无障碍标签；取消不写入且恢复焦点', async () => {
  const wrapper = render(); await flushPromises(); expect(wrapper.find('.history-card').exists()).toBe(false); expect(wrapper.find('.maintenance').exists()).toBe(false)
  expect(api.listRecruitmentEvents).not.toHaveBeenCalled(); expect(api.listRecruitmentBatches).not.toHaveBeenCalled(); await selectPool(wrapper)
  expect(wrapper.get('.pool-timeline').isVisible()).toBe(true); expect(api.listRecruitmentEvents.mock.calls.at(-1)[0]).toMatchObject({ poolId: 'pool-a', accountId: 'acc-a', order: 'asc' })
  expect(editor(wrapper).get('.record-view-switch').exists()).toBe(true)
  expect(editor(wrapper).get('.records-heading h3').text()).toContain('抽卡档案')
  expect(feed(wrapper).map(item => item.get('.pull-result b').text())).toEqual(['31', '17']); expect(feed(wrapper)[0].text()).not.toContain('测试绝密'); expect(feed(wrapper)[0].get('.record-detail').attributes('aria-label')).toContain('测试绝密'); expect(editor(wrapper).get('.entry-placeholder input').element.disabled).toBe(true)
  await editor(wrapper).get('.close-button').trigger('click'); await flushPromises(); expect(new DOMWrapper(document.body).find('.pool-editor[role=dialog]').exists()).toBe(false); expect(document.activeElement).toBe(wrapper.get('.entry-label').element); expect(api.recruitmentCommand).not.toHaveBeenCalled()
})
it('本池UP可快捷登记；其他密探默认逆序并支持名册同口径的属性/职业筛选', async () => {
  const catalog = recruitmentCatalog(); catalog.pools[0].up_agents = [{ id: 'slot-up', name: '测试UP', operator_id: 'char-a', active: true }]
  api.getRecruitmentCatalog.mockResolvedValue(catalog)
  getOperatorCatalog.mockResolvedValue({ operators: [
    { id: 'char-a', name: '测试绝密', rarity: 5, prof: '火', sub_prof: 'shenji', games: ['代号鸢'] },
    { id: 'char-b', name: '测试歪卡', avatar_url: '/other.png', rarity: 5, prof: '地', sub_prof: 'pojun', games: ['代号鸢'] },
    { id: 'char-c', name: '测试岐黄', name_pinyin: 'ceshi qihuang', rarity: 5, prof: '水', sub_prof: 'qihuang', games: ['代号鸢'] }
  ] })
  persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  const quick = editor(wrapper).get('.quick-up-button')
  expect(quick.attributes('aria-label')).toContain('测试绝密'); expect(button(editor(wrapper), '其他密探')).toBeTruthy()
  await quick.trigger('click'); await flushPromises()
  expect(composer(wrapper).find('.agent-picker').exists()).toBe(false); expect(editor(wrapper).get('.quick-up-button').attributes('aria-pressed')).toBe('true'); expect(api.recruitmentCommand).not.toHaveBeenCalled(); expect(document.activeElement).toBe(composer(wrapper).get('.pull-count-field input').element)
  await composer(wrapper).get('.pull-count-field input').setValue('12'); await composer(wrapper).get('.composer-actions .primary').trigger('click')
  await flushPromises()
  expect(feed(wrapper)[0].get('.pull-result b').text()).toBe('12')
  expect(confirmed(wrapper)).toBe(true)

  await button(editor(wrapper), '其他密探').trigger('click'); await flushPromises()
  const entry = () => composer(wrapper)
  expect(document.activeElement).toBe(entry().get('.agent-search input').element)
  await entry().get('.agent-search input').setValue('csqh')
  expect(entry().findAll('.agent-choice').map(item => item.attributes('data-agent-id'))).toEqual(['char-c'])
  await entry().get('.agent-picker-cancel').trigger('click'); await flushPromises()
  expect(editor(wrapper).get('.entry-placeholder input').element.disabled).toBe(true)

  await button(editor(wrapper), '其他密探').trigger('click'); await flushPromises()
  expect(entry().findAll('.agent-choice').map(item => item.attributes('data-agent-id'))).toEqual(['char-a', 'char-c', 'char-b', 'slot-up'])
  expect(document.activeElement).toBe(entry().get('.agent-search input').element); expect(entry().get('.pull-count-field input').element.disabled).toBe(true)

  const profButtons = entry().findAll('.agent-filter-options.is-prof button')
  await profButtons.find(item => item.text().includes('地')).trigger('click')
  expect(entry().findAll('.agent-choice').map(item => item.attributes('data-agent-id'))).toEqual(['char-b'])

  await profButtons.find(item => item.text() === '全部').trigger('click')
  const subProfButtons = entry().findAll('.agent-filter-options.is-subprof button')
  await subProfButtons.find(item => item.text() === '岐黄').trigger('click')
  expect(entry().findAll('.agent-choice').map(item => item.attributes('data-agent-id'))).toEqual(['char-c'])
  await entry().get('.agent-filter-reset').trigger('click')
  expect(entry().findAll('.agent-choice')).toHaveLength(4)

  const choice = entry().get('.agent-choice[data-agent-id="char-b"]')
  expect(choice.text()).toContain('测试歪卡'); expect(choice.get('img').attributes('src')).toContain('/other.png')
  await choice.trigger('click'); await flushPromises()
  expect(entry().find('.agent-picker').exists()).toBe(false); expect(document.activeElement).toBe(entry().get('.pull-count-field input').element)
  expect(editor(wrapper).find('.selected-agent-summary').exists()).toBe(false); expect(editor(wrapper).get('.add-record').text()).toContain('测试歪卡'); expect(editor(wrapper).get('.add-record img').attributes('src')).toContain('/other.png'); expect(editor(wrapper).find('.add-record .quick-up-mark').exists()).toBe(false)
})
it('密探视图不常驻删除按钮，进入记录编辑后再提供删除入口', async () => {
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await button(editor(wrapper), '密探视图').trigger('click')
  expect(editor(wrapper).findAll('.agent-record-card')).toHaveLength(2)
  expect(editor(wrapper).find('.agent-record-delete').exists()).toBe(false)
  expect(editor(wrapper).find('.agent-record-grid .delete-record').exists()).toBe(false)
  await editor(wrapper).findAll('.agent-record-detail')[0].trigger('click'); await flushPromises()
  expect(button(composer(wrapper), '删除记录')).toBeTruthy()
})
it('单次出货抽数限制为1–40，输入超限会收敛到40且共享规则拒绝绕过UI的超限值', async () => {
  expect(() => entryInput({ agent_id: 'char-a', pull_span: '41' })).toThrow('出货抽数须为 1–40')
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await button(editor(wrapper), '新增记录').trigger('click')
  const entry = composer(wrapper)
  await entry.get('.agent-choice[data-agent-id="char-a"]').trigger('click')
  await flushPromises()
  const pullInput = composer(wrapper).get('.pull-count-field input')
  expect(pullInput.attributes('max')).toBe('40'); expect(pullInput.attributes('step')).toBe('1')
  await pullInput.setValue('9999')
  expect(pullInput.element.value).toBe('40')
  await composer(wrapper).get('.composer-actions .primary').trigger('click')
  expect(feed(wrapper)).toHaveLength(3); expect(feed(wrapper)[0].get('.pull-result b').text()).toBe('40')
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  expect(api.recruitmentCommand.mock.calls[0][0].data.entries[0].pull_span).toBe(40)
})
it.each([false, true])('加入名册后自动关闭并在卡池内播报，冲突时已在名册 %s', async owned => {
  persistSubmittedRecord()
  getOperatorCurrent.mockResolvedValueOnce([{ entries: {} }])
  if (owned) patchOperatorCurrent.mockRejectedValueOnce({ code: 'operator_revision_conflict' })
  else patchOperatorCurrent.mockResolvedValueOnce({ starLevel: 1 })
  const wrapper = render(); await flushPromises(); await selectPool(wrapper); await addRecord(wrapper)
  await flushPromises()
  const body = new DOMWrapper(document.body)
  await button(body, '加入名册').trigger('click'); await flushPromises()
  expect(body.find('.roster-panel').exists()).toBe(false)
  const message = owned ? '所选密探已在名册中' : '已加入密探名册：测试绝密'
  expect(body.get('.roster-toast').text()).toBe(message)
  expect(editor().get('.roster-announcement[role=status]').text()).toBe(message)
  expect(editor().element.contains(document.activeElement)).toBe(true)
  activeAccount.set('acc-b'); await flushPromises()
  expect(body.find('.roster-toast').exists()).toBe(false)
  wrapper.unmount()
})

it('部分加入时只重试失败项，成功后提示累计人数', async () => {
  persistSubmittedRecord()
  getOperatorCatalog.mockResolvedValue({ operators: ['char-a', 'char-b'].map(id => ({ id, name: id, rarity: 5, games: ['代号鸢'] })) })
  getOperatorCurrent.mockResolvedValueOnce([{ entries: {} }])
  patchOperatorCurrent.mockResolvedValueOnce({ starLevel: 1 }).mockRejectedValueOnce(new Error('network')).mockResolvedValueOnce({ starLevel: 1 })
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  const entries = ['char-a', 'char-b'].map(agent_id => ({ agent_id, event_id: agent_id, pull_span: 12 }))
  wrapper.getComponent({ name: 'PoolEditor' }).vm.$emit('save', { operation: 'pool_records_save', data: { pool_id: 'pool-a', entries, deleted_event_ids: [] } })
  await flushPromises()
  const body = new DOMWrapper(document.body)
  await button(body, '加入名册').trigger('click'); await flushPromises()
  expect(body.find('.roster-toast').exists()).toBe(false)
  expect(body.findAll('.roster-list input').map(input => input.element.value)).toEqual(['char-b'])
  expect(body.get('.roster-panel [role=status]').text()).toContain('已加入 1 位密探')
  await button(body, '重试加入').trigger('click'); await flushPromises()
  expect(body.find('.roster-panel').exists()).toBe(false)
  expect(body.get('.roster-toast').text()).toBe('已加入 2 位密探')
  wrapper.unmount()
})

it('普通新增保存后留在本池，继续编辑原ID并改保底，重开回显且不重复新增', async () => {
  persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper); await addRecord(wrapper, 'char-a', '17')
  await flushPromises()
  expect(editor(wrapper).get('.entry-placeholder input').element.disabled).toBe(true)
  expect(feed(wrapper)).toHaveLength(3)
  expect(feed(wrapper)[0].get('.record-detail').attributes('aria-label')).toContain('本笔已保存')
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  await editRow(wrapper); await composer(wrapper).get('input').setValue('20')
  await editor(wrapper).get('.remaining-field input').setValue('19')
  await saveRecord(wrapper)
  expect(api.recruitmentCommand.mock.calls.at(-1)[0]).toMatchObject({ expectedRevision: 4, data: { remaining_pulls: 19, entries: [expect.objectContaining({ event_id: 'A', pull_span: 20 })] } })
  await editor(wrapper).get('.close-button').trigger('click'); await selectPool(wrapper)
  expect(feed(wrapper).map(item => item.get('.pull-result b').text())).toEqual(['17', '31', '20'])
  expect(editor(wrapper).get('.remaining-field input').element.value).toBe('19')
  await editor(wrapper).get('.remaining-field input').trigger('blur'); await flushPromises()
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(2)
  expect(records['acc-a']).toHaveLength(3)
})

it('移除只提交明确旧ID；取消单条编辑不改变记录，取消新增不写入', async () => {
  persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper); await editRow(wrapper); await composer(wrapper).get('input').setValue('20'); await composer(wrapper).get('.entry-cancel').trigger('click'); expect(feed(wrapper).at(-1).get('.pull-result b').text()).toBe('17')
  expect(editor(wrapper).find('.record-feed .delete-record').exists()).toBe(false)
  vi.spyOn(dialog, 'confirm').mockResolvedValueOnce(true)
  await editRow(wrapper); await button(composer(wrapper), '删除记录').trigger('click'); await flushPromises()
  await button(editor(wrapper), '新增记录').trigger('click')
  await composer(wrapper).get('.agent-choice').trigger('click')
  await composer(wrapper).get('.pull-count-field input').setValue('12')
  await composer(wrapper).get('.entry-cancel').trigger('click')
  expect(api.recruitmentCommand.mock.calls.at(-1)[0].data).toMatchObject({ entries: [], deleted_event_ids: ['A'] })
  await editor(wrapper).get('.close-button').trigger('click'); await selectPool(wrapper); expect(feed(wrapper)).toHaveLength(1)
  expect(records['acc-a'].map(row => row.event_id)).toEqual(['B'])
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
})
it('409重读保留草稿，核对后追加真记录；网络重试保留请求ID与事件ID', async () => {
  persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper); await editRow(wrapper)
  await composer(wrapper).get('input').setValue('19')
  archives['acc-a'].archive_revision = 4
  api.recruitmentCommand.mockRejectedValueOnce(Object.assign(new Error('revision changed'), { status: 409 }))
  await saveRecord(wrapper)
  expect(feed(wrapper).at(-1).get('.pull-result b').text()).toBe('19')
  expect(editor(wrapper).text()).toContain('草稿已保留')
  const first = api.recruitmentCommand.mock.calls.at(-1)[0].requestId
  api.recruitmentCommand.mockRejectedValueOnce(new Error('network'))
  await addRecord(wrapper)
  await flushPromises()
  const retry = structuredClone(api.recruitmentCommand.mock.calls.at(-1)[0])
  expect(retry.requestId).not.toBe(first)
  expect(retry.expectedRevision).toBe(4)
  expect(retry.data.entries).toHaveLength(2)
  await editor(wrapper).get('.save-retry').trigger('click'); await flushPromises()
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(3)
  expect(api.recruitmentCommand.mock.calls.at(-1)[0]).toEqual(retry)
  expect(records['acc-a']).toHaveLength(3)
  expect(records['acc-a'].find(event => event.event_id === 'A').pull_span).toBe(19)
})

it('心愿草稿按账号隔离，A迟到保存不会覆盖B的心愿或显示成功', async () => {
  records['acc-a'] = []; records['acc-b'] = []
  archives['acc-b'].pools[0].wish_agent_ids = ['a', 'c']
  api.getRecruitmentCatalog.mockResolvedValue({ pools: recruitmentCatalog().pools.map(pool => ({ ...pool, allow_custom_up: true })) })
  getOperatorCatalog.mockResolvedValue({ operators: ['a', 'b', 'c'].map(id => ({ id, name: id, rarity: 5, games: ['代号鸢'] })) })
  const saving = deferred()
  api.recruitmentCommand.mockReturnValueOnce(saving.promise)
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editor(wrapper).findAll('.is-wish-slot')[0].get('.quick-up-button').trigger('click')
  await editor(wrapper).get('.agent-choice[data-agent-id="a"]').trigger('click')
  await editor(wrapper).findAll('.is-wish-slot')[1].get('.quick-up-button').trigger('click')
  await editor(wrapper).get('.agent-choice[data-agent-id="b"]').trigger('click')
  await vi.waitFor(() => expect(api.recruitmentCommand).toHaveBeenCalledOnce())
  expect(api.recruitmentCommand).toHaveBeenCalledWith(expect.objectContaining({ accountId: 'acc-a', data: expect.objectContaining({ wish_agent_ids: ['a', 'b'] }) }))
  activeAccount.set('acc-b'); await flushPromises(); await selectPool(wrapper)
  expect(editor(wrapper).findAll('.is-wish-slot .quick-up-button').map(button => button.attributes('data-agent-id'))).toEqual(['a', 'c'])
  saving.resolve({ archive_revision: 4 }); await flushPromises()
  expect(editor(wrapper).findAll('.is-wish-slot .quick-up-button').map(button => button.attributes('data-agent-id'))).toEqual(['a', 'c'])
  expect(confirmed(wrapper)).toBe(false)
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
})

it('A迟到读写不覆盖B记录或关闭B新弹窗，切账号清旧草稿', async () => {
  const read = deferred(); api.listRecruitmentEvents.mockImplementation(({ accountId }) => accountId === 'acc-a' ? read.promise : Promise.resolve({ items: [], next_cursor: null, archive_revision: 3 }))
  const wrapper = render(); await flushPromises(); await selectPool(wrapper); activeAccount.set('acc-b'); await flushPromises(); await selectPool(wrapper); read.resolve({ items: records['acc-a'], next_cursor: null, archive_revision: 3 }); await flushPromises(); expect(feed(wrapper)).toHaveLength(0)
  api.listRecruitmentEvents.mockImplementation(({ accountId }) => Promise.resolve({ items: records[accountId], next_cursor: null, archive_revision: archives[accountId].archive_revision })); activeAccount.set('acc-a'); await flushPromises(); await selectPool(wrapper)
  const write = deferred(); api.recruitmentCommand.mockReturnValue(write.promise); await addRecord(wrapper)
  await flushPromises()
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  expect(api.recruitmentCommand.mock.calls[0][0].accountId).toBe('acc-a'); activeAccount.set('acc-b'); await flushPromises(); await selectPool(wrapper); write.resolve({ archive_revision: 4 }); await flushPromises()
  expect(new DOMWrapper(document.body).find('.pool-editor[role=dialog]').exists()).toBe(true); expect(wrapper.text()).not.toContain('已保存'); expect(wrapper.get('.summary strong').text()).toBe('999'); expect(feed(wrapper)).toHaveLength(0)
})
it('记录读取失败禁止保存可重试；分页不丢草稿且不混合不同版本', async () => {
  api.listRecruitmentEvents.mockRejectedValueOnce(new Error('records unavailable')); const wrapper = render(); await flushPromises(); await selectPool(wrapper); expect(editor(wrapper).get('.add-record').element.disabled).toBe(true); await button(editor(wrapper), '重新读取').trigger('click'); await flushPromises(); expect(feed(wrapper)).toHaveLength(2)
  await editor(wrapper).get('.close-button').trigger('click'); api.listRecruitmentEvents.mockResolvedValueOnce({ items: records['acc-a'], next_cursor: 'next', archive_revision: 3 }); await selectPool(wrapper); await button(editor(wrapper), '新增记录').trigger('click'); await composer(wrapper).get('.agent-choice').trigger('click'); await composer(wrapper).get('.pull-count-field input').setValue('12')
  api.listRecruitmentEvents.mockResolvedValueOnce({ items: [{ ...recruitmentEvent('C', 7), agent_snapshot: { agent_id: 'char-a', name: '测试绝密' } }], next_cursor: 'last', archive_revision: 3 }); await button(editor(wrapper), '继续加载记录').trigger('click'); await flushPromises(); expect(feed(wrapper)).toHaveLength(3); expect(composer(wrapper).get('.pull-count-field input').element.value).toBe('12'); expect(api.listRecruitmentEvents.mock.calls.at(-1)[0].cursor).toBe('next')
  api.listRecruitmentEvents.mockResolvedValueOnce({ items: [], next_cursor: null, archive_revision: 4 }); await button(editor(wrapper), '继续加载记录').trigger('click'); await flushPromises(); expect(editor(wrapper).text()).toContain('档案已变化'); expect(api.recruitmentCommand).not.toHaveBeenCalled()
})
it('目录失败可编辑旧抽数和保底，禁止新出货；只选本游戏绝密，UP固定身份回显新图鉴', async () => {
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'char-a', name: '正式密探', avatar: '/formal.png', rarity: 5, games: ['代号鸢'] }, { id: 'other', name: '另一游戏', rarity: 5, games: ['如鸢'] }, { id: 'r4', name: '机密', rarity: 4, games: ['代号鸢'] }] })
  const catalog = recruitmentCatalog(); catalog.pools[0].up_agents = [{ id: 'slot', name: '占位', operator_id: 'char-a', active: true }]; api.getRecruitmentCatalog.mockResolvedValue(catalog); records['acc-a'][0].agent_snapshot = { agent_id: 'slot', name: '旧名字' }
  let wrapper = render(); await flushPromises(); await selectPool(wrapper); await editRow(wrapper); expect(composer(wrapper).find('select').exists()).toBe(false); expect(editor(wrapper).get('.quick-up-button').attributes('aria-pressed')).toBe('true'); expect(editor(wrapper).get('.quick-up-button').attributes('aria-label')).toContain('正式密探'); expect(editor(wrapper).get('img').attributes('src')).toContain('/formal.png')
  wrapper.unmount(); api.getRecruitmentCatalog.mockRejectedValue(new Error('catalog unavailable')); wrapper = render(); await flushPromises(); await selectPool(wrapper)
  expect(editor(wrapper).get('.add-record').attributes('disabled')).toBeDefined(); await editRow(wrapper); expect(composer(wrapper).find('select').exists()).toBe(false); expect(editor(wrapper).get('.add-record').attributes('disabled')).toBeUndefined(); await composer(wrapper).get('input').setValue('20'); await saveRecord(wrapper); expect(api.recruitmentCommand.mock.calls.at(-1)[0].data.entries[0]).toMatchObject({ event_id: 'A', pull_span: 20 })
})
it('游戏错配只读；身份失效清弹窗，功能开关关闭时不读写', async () => {
  archives['acc-a'].game_mismatch = true; const wrapper = render(); await flushPromises(); await selectPool(wrapper); expect(editor(wrapper).get('.add-record').element.disabled).toBe(true); auth.accessToken = ''; auth.userInfo = null; await flushPromises(); expect(new DOMWrapper(document.body).find('.pool-editor[role=dialog]').exists()).toBe(false); expect(wrapper.find('.summary').exists()).toBe(false); expect(api.recruitmentCommand).not.toHaveBeenCalled(); wrapper.unmount()
  vi.clearAllMocks(); isFeatureEnabled.mockReturnValue(false); const closed = render(); await flushPromises(); expect(closed.text()).toContain('暂未开放'); expect(listAccounts).not.toHaveBeenCalled(); closed.unmount()
})
it('空目录仍可从页头导入，SSE/游戏/账号删除和卸载继续保持隔离', async () => {
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editRow(wrapper)
  await composer(wrapper).get('.pull-count-field input').setValue('12')
  archives['acc-a'].archive_revision++
  subscribeAccountEvents.mock.calls.at(-1)[0]({ event: 'recruitment_changed', data: { account_id: 'acc-a' } })
  await flushPromises()
  expect(composer(wrapper).get('.pull-count-field input').element.value).toBe('12')
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '账号', game: '如鸢' }]); subscribeAccountEvents.mock.calls.at(-1)[0]({ event: 'account_stream_open', data: { account_id: 'acc-a', reconnected: true } }); await flushPromises(); expect(new DOMWrapper(document.body).find('.pool-editor[role=dialog]').exists()).toBe(false); expect(api.getRecruitmentCatalog.mock.calls.at(-1)[0]).toBe('如鸢')
  listAccounts.mockResolvedValue([{ id: 'acc-b', name: '小号', game: '代号鸢' }]); subscribeAccountEvents.mock.calls.at(-1)[0]({ event: 'account_deleted', data: { account_id: 'acc-a' } }); await flushPromises(); expect(activeAccount.id).toBe('acc-b'); const dispose = subscribeAccountEvents.mock.results.at(-1).value; wrapper.unmount(); expect(dispose).toHaveBeenCalledOnce()
  archives['acc-b'].pools = []
  Object.assign(archives['acc-b'].summary, { event_count: 0, known_total_pulls: 0 })
  api.getRecruitmentCatalog.mockResolvedValue({ pools: [] })
  const empty = render({ RecruitmentExchange: false })
  await flushPromises()
  expect(empty.get('.tool-empty .is-primary').element.disabled).toBe(true)
  await button(empty, '导入/导出').trigger('click')
  await flushPromises()
  expect(button(new DOMWrapper(document.body), '选择文件').isVisible()).toBe(true)
})

it('切账号先检查具体卡池草稿，取消保留记录；提交期间禁用切换', async () => {
  const { dialog } = await import('../src/utils/dialog.js')
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValue(false)
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editor(wrapper).get('.remaining-field input').setValue('12')
  const context = wrapper.findComponent({ name: 'DataAccountContextBar' })
  expect(await context.props('beforeSwitch')('acc-b')).toBe(false)
  expect(confirm).toHaveBeenCalledTimes(1); expect(activeAccount.id).toBe('acc-a'); expect(editor(wrapper).exists()).toBe(true)
  const write = deferred(); api.recruitmentCommand.mockReturnValueOnce(write.promise)
  await editor(wrapper).get('.remaining-field input').trigger('keydown', { key: 'Enter' })
  await vi.waitFor(() => expect(api.recruitmentCommand).toHaveBeenCalledOnce())
  expect(context.props('switchDisabled')).toBe(true)
  wrapper.unmount(); write.resolve({ archive_revision: 4 }); await flushPromises()
})


it('时间线只读摘要，账号切换清统计并忽略A迟到响应；保存后刷新次数', async () => {
  archives['acc-a'].summary.most_permanent_gold_agents = [{ agent_id: 'char-a', name: 'A账号常驻绝密', count: 2 }]
  archives['acc-b'].summary.most_permanent_gold_agents = []
  const directory = recruitmentCatalog()
  directory.pools[0].up_agents = [{ id: 'slot-a', operator_id: 'char-a', name: '测试绝密' }]
  api.getRecruitmentCatalog.mockResolvedValue(directory)
  archives['acc-a'].pool_summaries = { 'pool-a': { known_total_pulls: 65, event_count: 2, up_agent_counts: { 'slot-a': 2 }, average_gold_pulls: 24, small_pity_win_rate: 66.7 } }
  archives['acc-b'].pool_summaries = { 'pool-a': { known_total_pulls: 9, event_count: 0, up_agent_counts: { 'slot-a': 0 } } }
  archives['acc-b'].pools[0].progress = 9
  archives['acc-b'].current_pool_id = 'missing-pool'
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('.pool-up-count').text()).toBe('×2')
  expect(wrapper.get('.pool-card').findAll('.pool-metrics b').map(item => item.text())).toEqual(['2', '65', '24', '66.7%'])
  expect(api.listRecruitmentEvents).not.toHaveBeenCalled()
  const late = deferred(), pendingB = deferred()
  api.getRecruitmentArchive.mockReturnValueOnce(late.promise).mockReturnValueOnce(pendingB.promise)
  wrapper.getComponent({ name: 'RecruitmentExchange' }).vm.$emit('committed'); await flushPromises()
  activeAccount.set('acc-b'); await flushPromises()
  expect(wrapper.find('.pool-up-count').exists()).toBe(false)
  expect(wrapper.find('.summary-most-permanent').exists()).toBe(false)
  pendingB.resolve(structuredClone(archives['acc-b'])); await flushPromises()
  expect(wrapper.get('.pool-up-count').text()).toBe('×0')
  late.resolve(structuredClone(archives['acc-a'])); await flushPromises()
  expect(wrapper.get('.pool-up-count').text()).toBe('×0')
  expect(wrapper.get('.summary-most-permanent .summary-empty').text()).toBe('暂无记录')
  expect(wrapper.get('.pool-card').findAll('.pool-metrics b').map(item => item.text())).toEqual(['0', '9', '—', '—'])
  expect(wrapper.text()).not.toContain('当前卡池')
  expect(wrapper.find('.current-badge, .is-current').exists()).toBe(false)
  wrapper.getComponent({ name: 'RecruitmentExchange' }).vm.$emit('committed'); await flushPromises()
  expect(wrapper.get('.pool-card').findAll('.pool-metrics b').map(item => item.text())).toEqual(['0', '9', '—', '—'])
  expect(api.listRecruitmentEvents).not.toHaveBeenCalled()
  api.recruitmentCommand.mockImplementation(async () => {
    archives['acc-b'].pool_summaries['pool-a'].up_agent_counts['slot-a'] = 1
    archives['acc-b'].archive_revision++
    return { archive_revision: archives['acc-b'].archive_revision }
  })
  await selectPool(wrapper); await addRecord(wrapper, 'slot-a', '17')
  await flushPromises()
  expect(wrapper.get('.pool-up-count').text()).toBe('×1')
  expect(api.listRecruitmentEvents).toHaveBeenCalledTimes(2)
  expect(api.listRecruitmentEvents.mock.calls[0][0].accountId).toBe('acc-b')
  wrapper.unmount()
})

it.each(['pool-a', 'missing-pool'])('旧指针 %s 不影响已结束池B的读取与保存，池A保持不变', async pointer => {
  const directory = recruitmentCatalog()
  directory.pools.push({ ...directory.pools[0], pool_id: 'catalog-b', name: '已结束池B', start_date: '2020-01-01', end_date: '2020-12-31' })
  api.getRecruitmentCatalog.mockResolvedValue(directory)
  archives['acc-a'].current_pool_id = pointer
  archives['acc-a'].pools.push({ pool_id: 'pool-b', snapshot: { name: '已结束池B', game: '代号鸢', catalog_pool_id: 'catalog-b' }, progress: 12 })
  archives['acc-a'].pool_summaries = { 'pool-a': { known_total_pulls: 48, event_count: 2 }, 'pool-b': { known_total_pulls: 33, event_count: 1 } }
  records['acc-a'].push({ ...recruitmentEvent('ended', 21, 'pool-b'), agent_snapshot: { agent_id: 'char-a', name: '测试绝密' } })
  api.listRecruitmentEvents.mockImplementation(({ accountId, poolId }) => Promise.resolve({ items: structuredClone(records[accountId].filter(event => event.pool_id === poolId)), next_cursor: null, archive_revision: archives[accountId].archive_revision }))
  const originalPoolA = structuredClone(archives['acc-a'].pools[0]), originalRecordsA = structuredClone(records['acc-a'].filter(event => event.pool_id === 'pool-a'))
  persistSubmittedRecord()
  const wrapper = render(); await flushPromises()
  expect(wrapper.text()).not.toContain('当前卡池')
  expect(wrapper.find('.current-badge, .is-current').exists()).toBe(false)
  const card = wrapper.findAll('.pool-card').find(item => item.get('.bn-name').text() === '已结束池B')
  expect(card.findAll('.pool-metrics b').map(item => item.text())).toEqual(['1', '33', '—', '—'])
  await card.get('.entry-label').trigger('click'); await vi.dynamicImportSettled(); await flushPromises()
  expect(editor(wrapper).get('h2').text()).toBe('已结束池B')
  expect(feed(wrapper)).toHaveLength(1)
  expect(editor(wrapper).get('.remaining-field input').element.value).toBe('28')
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
  await editor(wrapper).get('.remaining-field input').setValue('33')
  await addRecord(wrapper, 'char-a', '17'); await flushPromises()
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  expect(api.recruitmentCommand.mock.calls[0][0]).toMatchObject({ accountId: 'acc-a', operation: 'pool_records_save', data: { pool_id: 'pool-b', remaining_pulls: 33 } })
  expect(api.listRecruitmentEvents.mock.calls.every(([query]) => query.accountId === 'acc-a' && query.poolId === 'pool-b')).toBe(true)
  expect(archives['acc-a'].current_pool_id).toBe(pointer)
  expect(archives['acc-a'].pools[0]).toEqual(originalPoolA)
  expect(records['acc-a'].filter(event => event.pool_id === 'pool-a')).toEqual(originalRecordsA)
  expect(records['acc-a'].filter(event => event.pool_id === 'pool-b')).toHaveLength(2)
  expect(card.findAll('.pool-metrics b').map(item => item.text())).toEqual(['2', '45', '—', '—'])
  await editor(wrapper).get('.close-button').trigger('click'); await flushPromises()
  expect(document.activeElement).toBe(card.get('.entry-label').element)
  await card.get('.entry-label').trigger('click'); await flushPromises()
  expect(editor(wrapper).get('h2').text()).toBe('已结束池B')
  expect(feed(wrapper)).toHaveLength(2)
  expect(editor(wrapper).get('.remaining-field input').element.value).toBe('33')
  wrapper.unmount()
})

it('新账号可搜索非UP出货，未知间隔真实保存并回读；重复点不重复计数', async () => {
  firstRecordAccount(); persistSubmittedRecord()
  const catalog = recruitmentCatalog()
  catalog.pools[0] = { ...catalog.pools[0], up_status: 'verified', up_agent_ids: ['slot-up'], up_agents: [{ id: 'slot-up', operator_id: 'char-a', name: '测试绝密', active: true }] }
  api.getRecruitmentCatalog.mockResolvedValue(catalog)
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'char-a', name: '测试绝密', rarity: 5, games: ['代号鸢'] }, { id: 'char-b', name: '非UP密探', rarity: 5, games: ['代号鸢'] }] })
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('.entry-label').attributes('aria-label')).toContain('记一笔')
  await selectPool(wrapper)
  expect(editor(wrapper).get('.progress-card').isVisible()).toBe(true)
  expect(editor(wrapper).get('.entry-shortcuts').isVisible()).toBe(true)
  await button(editor(wrapper), '其他密探').trigger('click')
  await composer(wrapper).get('.agent-search input').setValue('非UP')
  await composer(wrapper).get('.agent-choice').trigger('click')
  await editor(wrapper).get('.remaining-field input').setValue('33')
  expect(composer(wrapper).get('.pull-count-field input').element.value).toBe('')
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
  await saveRecord(wrapper)
  const request = api.recruitmentCommand.mock.calls[0][0]
  expect(request.data.entries).toEqual([expect.objectContaining({ agent_id: 'char-b', pull_span: null, up_status: 'non_up' })])
  expect(confirmed(wrapper)).toBe(true)
  expect(editor(wrapper).find('.save-result').exists()).toBe(false)
  expect(editor(wrapper).text()).not.toContain('服务端已读回核对')
  expect(editor(wrapper).get('.gacha-record .record-detail').attributes('aria-label')).toContain('本笔已保存')
  await editor(wrapper).get('form').trigger('submit'); await flushPromises()
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  await button(editor(wrapper), '密探视图').trigger('click')
  expect(editor(wrapper).get('.agent-pull-badge').text()).toBe('未知')
  expect(editor(wrapper).get('.agent-record-card .agent-record-detail').attributes('aria-label')).toContain('本笔已保存')
  expect(archives['acc-a'].pool_summaries['pool-a']).toMatchObject({ known_total_pulls: 7, event_count: 1, up_agent_counts: {} })
  expect(confirmed(wrapper)).toBe(true)
})

it('普通未出绝密仅保存游戏距保底，读回数字突出且不生成事件', async () => {
  firstRecordAccount(); persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  expect(editor(wrapper).get('.entry-shortcuts').isVisible()).toBe(true)
  expect(editor(wrapper).get('.entry-placeholder input').element.disabled).toBe(true)
  const remaining = editor(wrapper).get('.remaining-field input')
  await remaining.setValue('31')
  await remaining.trigger('keydown', { key: 'Enter' }); await vi.waitFor(() => expect(confirmed(wrapper)).toBe(true))
  expect(api.recruitmentCommand.mock.calls[0][0].data).toEqual({ pool_id: 'pool-a', entries: [], deleted_event_ids: [], remaining_pulls: 31 })
  expect(records['acc-a']).toEqual([])
  expect(confirmed(wrapper)).toBe(true)
  expect(editor(wrapper).get('.progress-number strong').text()).toBe('31')
  expect(editor(wrapper).get('.progress-card').classes()).toContain('is-saved')
  await editor(wrapper).get('.remaining-field input').setValue('29')
  expect(editor(wrapper).get('.progress-card').classes()).not.toContain('is-saved')
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
})

it('普通请求成功但回读不一致时禁重复保存，重新核对后才高亮；不会显示泛泛成功', async () => {
  firstRecordAccount(); persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editor(wrapper).get('.quick-up-button').trigger('click')
  api.listRecruitmentEvents.mockResolvedValueOnce({ items: [], archive_revision: 4, next_cursor: null })
  await saveRecord(wrapper)
  expect(editor(wrapper).get('.save-result').text()).toContain('结果尚未确认')
  expect(editor(wrapper).find('.record-saved-check').exists()).toBe(false)
  expect(wrapper.get('.feedback').text()).not.toContain('已保存')
  expect(editor(wrapper).get('.quick-up-button').attributes('disabled')).toBeDefined()
  await editor(wrapper).get('form').trigger('submit'); await flushPromises()
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  await button(editor(wrapper), '重新核对本笔').trigger('click'); await flushPromises()
  expect(confirmed(wrapper)).toBe(true)
  expect(editor(wrapper).findAll('.record-saved-check')).toHaveLength(1)
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
})

it('已有记录可按密探名查找；两种视图筛选同一记录，清除筛选不重复计数', async () => {
  records['acc-a'][1].agent_snapshot = { agent_id: 'char-b', name: '另一位密探' }
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editor(wrapper).get('.record-search input').setValue('另一位')
  expect(feed(wrapper)).toHaveLength(1)
  expect(feed(wrapper)[0].get('.record-detail').attributes('aria-label')).toContain('另一位密探')
  await button(editor(wrapper), '密探视图').trigger('click')
  expect(editor(wrapper).findAll('.agent-record-card')).toHaveLength(1)
  await editor(wrapper).get('.record-search input').setValue('不存在')
  expect(editor(wrapper).text()).toContain('没有找到这位密探的记录')
  await editor(wrapper).get('.record-search input').setValue('')
  expect(editor(wrapper).findAll('.agent-record-card')).toHaveLength(2)
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
})

it('普通新增网络失败保留稳定ID和草稿，同内容重试沿用请求ID，读回后再继续', async () => {
  firstRecordAccount(); persistSubmittedRecord()
  api.recruitmentCommand.mockRejectedValueOnce(new Error('网络中断，保存未确认'))
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await editor(wrapper).get('.quick-up-button').trigger('click')
  await composer(wrapper).get('.pull-count-field input').setValue('20')
  await saveRecord(wrapper)
  const first = structuredClone(api.recruitmentCommand.mock.calls[0][0])
  expect(editor(wrapper).text()).toContain('网络中断')
  expect(editor(wrapper).find('.save-result').exists()).toBe(false)
  expect(editor(wrapper).findAll('.pending-mark')).toHaveLength(1)
  await editor(wrapper).get('.save-retry').trigger('click'); await flushPromises()
  expect(api.recruitmentCommand.mock.calls[1][0]).toEqual(first)
  expect(records['acc-a']).toHaveLength(1)
  expect(confirmed(wrapper)).toBe(true)
})

it('删除保存必须读取剩余分页，第一页缺少ID不提前确认；读完才显示真实删除', async () => {
  persistSubmittedRecord()
  const wrapper = render(); await flushPromises(); await selectPool(wrapper); await editRow(wrapper)
  vi.spyOn(dialog, 'confirm').mockResolvedValueOnce(true)
  api.listRecruitmentEvents.mockResolvedValueOnce({ items: [], next_cursor: 'deletion-check', archive_revision: 4 })
  const second = deferred(); api.listRecruitmentEvents.mockReturnValueOnce(second.promise)
  await button(composer(wrapper), '删除记录').trigger('click'); await flushPromises()
  expect(confirmed(wrapper)).toBe(false)
  expect(editor(wrapper).get('.close-button').element.disabled).toBe(true)
  expect(api.listRecruitmentEvents.mock.calls.at(-1)[0].cursor).toBe('deletion-check')
  second.resolve({ items: structuredClone(records['acc-a']), next_cursor: null, archive_revision: 4 }); await flushPromises()
  expect(confirmed(wrapper)).toBe(true)
  expect(records['acc-a'].map(event => event.event_id)).toEqual(['B'])
  expect(feed(wrapper)).toHaveLength(1)
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
})


it('隐藏目录刷新后历史入口保留，切换无历史账号不留下旧卡片', async () => {
  archives['acc-a'].pool_states = { 'pool-a': 'hidden' }
  api.getRecruitmentCatalog.mockResolvedValue({ pools: [], catalog_revision: 'hidden' })
  archives['acc-b'].pools = []; archives['acc-b'].pool_states = {}
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('.bn-status').text()).toContain('已隐藏')
  await selectPool(wrapper)
  expect(editor(wrapper).text()).toContain('此卡池已隐藏')
  expect(editor(wrapper).get('.add-record').element.disabled).toBe(true)
  await editor(wrapper).get('.close-button').trigger('click'); await flushPromises()
  activeAccount.set('acc-b'); await flushPromises()
  expect(wrapper.findAll('.pool-card')).toHaveLength(0)
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
})


it('历史插入读取完整105条分页，新增和排序分别提交后按完整顺序回读并在重开及两视图持续', async () => {
  records['acc-a'] = Array.from({ length: 105 }, (_, index) => ({ ...recruitmentEvent('e' + index, index === 50 ? null : 1), sort_order: index + 1, agent_snapshot: { agent_id: 'char-a', name: '测试绝密', rarity: 5 } }))
  api.listRecruitmentEvents.mockImplementation(({ accountId, cursor, order, limit }) => {
    expect(order).toBe('asc'); expect(limit).toBe(100)
    const start = cursor ? Number(cursor) : 0
    return Promise.resolve({ items: structuredClone(records[accountId].slice(start, start + 100)), next_cursor: records[accountId].length > start + 100 ? String(start + 100) : null, archive_revision: archives[accountId].archive_revision })
  })
  persistSubmittedRecord()
  const persist = api.recruitmentCommand.getMockImplementation()
  api.recruitmentCommand.mockImplementation(async request => {
    const { accountId, data } = request
    const result = await persist(request)
    if (data.ordered_event_ids) {
      const byId = new Map(records[accountId].map(event => [event.event_id, event]))
      records[accountId] = data.ordered_event_ids.map((id, index) => ({ ...byId.get(id), sort_order: index + 1 }))
    }
    return result
  })
  const w = render(); await flushPromises(); await selectPool(w)
  await editor(w).get('.add-record').trigger('click'); await composer(w).get('.agent-choice').trigger('click')
  await saveRecord(w)
  expect(api.recruitmentCommand.mock.calls[0][0]).toMatchObject({ operation: 'pool_records_save', data: { entries: [{ agent_id: 'char-a' }] } })
  expect(api.listRecruitmentEvents.mock.calls.at(-1)[0].cursor).toBe('100')
  expect(editor(w).findAll('.record-detail')).toHaveLength(106)
  const added = editor(w).get('.record-handle')
  for (let i = 0; i < 55; i++) await added.trigger('keydown', { key: 'ArrowDown' })
  await vi.waitFor(() => expect(api.recruitmentCommand).toHaveBeenCalledTimes(2), { timeout: 2500 })
  await flushPromises()
  expect(confirmed(w)).toBe(true)
  const ids = api.recruitmentCommand.mock.calls[1][0].data.ordered_event_ids
  expect(ids[51]).toBe('e50'); expect(records['acc-a'][51].pull_span).toBeNull()
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(2)
  await button(editor(w), '密探视图').trigger('click')
  expect(editor(w).findAll('.agent-record-detail')).toHaveLength(106)
  await editor(w).get('.close-button').trigger('click'); await selectPool(w)
  await button(editor(w), '继续加载记录').trigger('click'); await flushPromises()
  expect(editor(w).findAll('.agent-record-detail')).toHaveLength(106)
  await button(editor(w), '进度条视图').trigger('click')
  expect(editor(w).findAll('.record-detail')).toHaveLength(106)
  expect(records['acc-a'].map(event => event.event_id)).toEqual(ids)
  w.unmount()
})
it('全量排序分页失败保留单条输入，重试读完并保存后才允许排序；跨账号不接受旧分页', async () => {
  const next = deferred()
  api.listRecruitmentEvents.mockResolvedValueOnce({ items: records['acc-a'], next_cursor: 'next', archive_revision: 3 }).mockReturnValueOnce(next.promise)
  const w = render(); await flushPromises(); await selectPool(w)
  await editor(w).get('.add-record').trigger('click'); await composer(w).get('.agent-choice').trigger('click')
  await composer(w).get('.pull-count-field input').setValue('12')
  await button(editor(w), '读取全部后排序').trigger('click')
  expect(editor(w).get('.record-handle').attributes('data-sort-disabled')).toBe('true')
  next.reject(new Error('synthetic offline')); await flushPromises()
  expect(composer(w).get('.pull-count-field input').element.value).toBe('12')
  expect(editor(w).text()).toContain('synthetic offline')
  const third = { ...recruitmentEvent('C', null), agent_snapshot: { agent_id: 'char-a', name: '测试绝密' } }
  records['acc-a'] = [...records['acc-a'], third]
  api.listRecruitmentEvents.mockResolvedValueOnce({ items: [third], next_cursor: null, archive_revision: 3 })
  await button(editor(w), '重试读取全部记录').trigger('click'); await flushPromises()
  expect(composer(w).get('.pull-count-field input').element.value).toBe('12')
  persistSubmittedRecord()
  await saveRecord(w)
  expect(feed(w)).toHaveLength(4)
  expect(editor(w).get('.record-handle').attributes('data-sort-disabled')).toBe('false')
  const late = deferred()
  api.listRecruitmentEvents.mockReturnValueOnce(late.promise)
  w.findComponent({ name: 'PoolEditor' }).vm.$emit('retry'); await flushPromises()
  // Switching context externally still fences late responses; account-bar discard prompts are covered separately.
  activeAccount.set('acc-b'); await flushPromises(); await selectPool(w)
  late.resolve({ items: records['acc-a'], next_cursor: null, archive_revision: 3 }); await flushPromises()
  expect(api.recruitmentCommand).toHaveBeenCalledTimes(1)
  expect(editor(w).findAll('.record-detail')).toHaveLength(0)
  w.unmount()
})
it('排序分页重复ID明确失败，不将当前可见集合发送重排', async () => {
  api.listRecruitmentEvents.mockResolvedValueOnce({ items: records['acc-a'], next_cursor: 'next', archive_revision: 3 }).mockResolvedValueOnce({ items: records['acc-a'], next_cursor: null, archive_revision: 3 })
  const w = render(); await flushPromises(); await selectPool(w)
  await button(editor(w), '读取全部后排序').trigger('click'); await flushPromises()
  expect(editor(w).text()).toContain('记录分页不完整')
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
  expect(editor(w).findAll('.record-detail')).toHaveLength(2)
  w.unmount()
})

it('A账号全量分页迟到不阻塞B账号独立加载全部记录', async () => {
  const late = deferred()
  records['acc-b'] = Array.from({length:105}, (_, i) => ({ ...recruitmentEvent('b' + i, null), agent_snapshot:{agent_id:'char-a',name:'测试绝密'} }))
  api.listRecruitmentEvents.mockImplementation(({accountId,cursor}) => {
    if (accountId === 'acc-a' && cursor) return late.promise
    const start = cursor ? 100 : 0
    return Promise.resolve({ items:structuredClone(records[accountId].slice(start,start+100)), next_cursor:!cursor ? 'more' : null, archive_revision:3 })
  })
  const w=render(); await flushPromises(); await selectPool(w)
  await button(editor(w), '读取全部后排序').trigger('click')
  activeAccount.set('acc-b'); await flushPromises(); await selectPool(w)
  await button(editor(w), '读取全部后排序').trigger('click'); await flushPromises()
  expect(editor(w).findAll('.record-detail')).toHaveLength(105)
  expect(editor(w).get('.record-handle').attributes('data-sort-disabled')).toBe('false')
  late.resolve({items:[recruitmentEvent('foreign',7)], next_cursor:null, archive_revision:3}); await flushPromises()
  expect(editor(w).findAll('.record-detail')).toHaveLength(105)
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
  w.unmount()
})


it('主页面明细可见时读取已保存记录，草稿不泄露，保存后摘要和明细同步且不影响截图', async () => {
  vi.stubGlobal('IntersectionObserver', class { constructor(callback) { this.callback = callback } observe() { this.callback([{ isIntersecting: true }]) } disconnect() {} })
  records['acc-a'].forEach(event => { event.agent_snapshot.rarity = 5 })
  archives['acc-a'].pool_summaries = { 'pool-a': { known_total_pulls: 48, event_count: 2, four_star_count: 0, average_gold_pulls: 24, small_pity_win_rate: 50 } }
  persistSubmittedRecord({ average_gold_pulls: 20, small_pity_win_rate: 66.7 })
  const wrapper = render(); await flushPromises()
  expect(wrapper.findAll('.preview-record')).toHaveLength(0)
  expect(api.listRecruitmentEvents).not.toHaveBeenCalled()
  expect(wrapper.get('.average-metric .metric-label').text()).toBe('平均抽数')
  expect(wrapper.get('.average-metric b').text()).toBe('24')
  await wrapper.get('.batch-toggle').trigger('click'); await flushPromises()
  expect(wrapper.findAll('.preview-record')).toHaveLength(2)
  expect(wrapper.get('.average-metric').text()).toContain('24')
  expect(wrapper.get('.small-pity-metric b').text()).toBe('50%')
  await selectPool(wrapper)
  await editor(wrapper).get('.add-record').trigger('click')
  await composer(wrapper).get('.agent-choice[data-agent-id="char-a"]').trigger('click')
  await composer(wrapper).get('.pull-count-field input').setValue('12')
  expect(wrapper.findAll('.preview-record')).toHaveLength(2)
  expect(api.recruitmentCommand).not.toHaveBeenCalled()
  await saveRecord(wrapper)
  expect(confirmed(wrapper)).toBe(true)
  expect(wrapper.findAll('.preview-record')).toHaveLength(3)
  expect(wrapper.get('.total-pulls-metric .metric-label').text()).toBe('总抽数')
  expect(wrapper.get('.total-pulls-metric b').text()).toBe('60')
  expect(wrapper.get('.average-metric').text()).toContain('20')
  expect(wrapper.get('.small-pity-metric b').text()).toBe('66.7%')
  const previewIds = wrapper.findAll('.preview-record').map(item => item.attributes('data-event-id'))
  expect(editor(wrapper).get('.share-entry').text()).toBe('截图模式')
  await editor(wrapper).get('.share-entry').trigger('click'); await flushPromises()
  expect(editor(wrapper).classes()).toContain('is-screenshot')
  expect(wrapper.findAll('.preview-record').map(item => item.attributes('data-event-id'))).toEqual(previewIds)
  await editor(wrapper).get('.screenshot-exit').trigger('click')
  await editor(wrapper).get('.close-button').trigger('click'); await flushPromises()
  expect(document.activeElement).toBe(wrapper.get('.entry-label').element)
})
