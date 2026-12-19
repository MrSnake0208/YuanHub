import { millisecondsUntilServerMidnight } from '../src/data/activityCalendar.js'
import { emptyHighlights, trainingReady } from '../test-support/todayOverview.js'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount, RouterLinkStub } from '@vue/test-utils'
import { routeLocationKey } from 'vue-router'
import TodayPage from '../src/pages/today/index.vue'
import TodayActivitySummary from '../src/components/today/TodayActivitySummary.vue'
import { auth } from '../src/store/auth.js'
import { activeAccount } from '../src/store/activeAccount.js'
import { listAccounts } from '../src/api/accounts.js'
import { getOperatorCurrentMock as getOperatorCurrent } from '../src/api/operator.js'
import { getCurrentMock as getCurrent } from '../src/api/inventory.js'
import { getCurrentStarStateMock as getCurrentStarState } from '../src/api/starState.js'
import { listTodayActivities } from '../src/api/activityCalendar.js'
import { calendarSubscriptionSummary, listCalendarSubscriptions } from '../src/api/activityCalendarSubscriptions.js'
import { getTodayPreferences } from '../src/api/todayPreferences.js'
import { FEATURE_KEYS, isFeatureEnabled } from '../src/config/features.js'

vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ isLoggedIn: false, accessToken: '', userInfo: null }) }
})
vi.mock('../src/components/IslandSidebar.vue', () => ({ default: { name: 'IslandSidebar', template: '<nav />' } }))
vi.mock('../src/components/SiteFooter.vue', () => ({ default: { template: '<footer />' } }))
// This suite owns calendar refresh timers; Lobby clock behavior has its own suite.
vi.mock('../src/components/today/TodayLobby.vue', () => ({ default: { template: '<header><h1>今日一览</h1><slot /></header>' } }))
vi.mock('../src/api/todayPreferences.js', () => ({ getTodayPreferences: vi.fn(), saveTodayPreferences: vi.fn() }))
vi.mock('../src/api/accounts.js', () => ({ getTodaySummary: vi.fn(async account => { throw Object.assign(new Error('请求资源 v1/accounts/' + encodeURIComponent(account) + '/today-summary 不存在'), { status: 404 }) }), listAccounts: vi.fn() }))
vi.mock('../src/api/operator.js', () => {
  const getOperatorCurrentMock = vi.fn()
  return { getOperatorCurrentMock, getOperatorCurrent: async (query, options) => {
    const data = await getOperatorCurrentMock(query, options)
    return options?.select ? options.select(data) : data
  } }
})
vi.mock('../src/api/inventory.js', () => {
  const getCurrentMock = vi.fn()
  return { getCatalog: vi.fn(async () => ({ entities: [] })), getCurrentMock, getCurrent: async (query, options) => {
    const data = await getCurrentMock(query, options)
    return options?.select ? options.select(data) : data
  } }
})
vi.mock('../src/api/starState.js', () => {
  const getCurrentStarStateMock = vi.fn()
  return { getCurrentStarStateMock, getCurrentStarState: async (query, options) => {
    const data = await getCurrentStarStateMock(query, options)
    return options?.select ? options.select(data) : data
  } }
})
vi.mock('../src/api/activityCalendar.js', () => ({ listTodayActivities: vi.fn() }))
vi.mock('../src/api/activityCalendarSubscriptions.js', () => ({ calendarSubscriptionSummary: vi.fn(), listCalendarSubscriptions: vi.fn(async () => ({ items: [], unavailable_items: [], subscribed_count: 0 })), getCalendarSubscription: vi.fn(), saveCalendarProgress: vi.fn() }))
vi.mock('../src/api/calendarPrivateItems.js', () => ({ listTodayPrivateItems: vi.fn(async () => ({ items: [] })) }))
vi.mock('../src/config/features.js', async importOriginal => ({ ...(await importOriginal()), isFeatureEnabled: vi.fn(() => true) }))

const today = '2026-10-03'
const item = (patch = {}) => ({ id: 'evt-a', game: '如鸢', title: '今日公开活动', category: 'ACTIVITY', start_date: today, end_date: today, ...patch })
const accounts = [
  { id: 'acc-a', name: '大号', game: '代号鸢' },
  { id: 'acc-b', name: '小号', game: '如鸢' },
  { id: 'acc-c', name: '同游戏账号', game: '如鸢' },
]
function deferred() {
  let resolve, reject
  const promise = new Promise((res, rej) => { resolve = res; reject = rej })
  return { promise, resolve, reject }
}
function signIn(values = accounts) {
  auth.isLoggedIn = true
  auth.isAdmin = false
  auth.accessToken = 'test-only'
  auth.userInfo = { id: 'synthetic-owner', user_name: '测试殿下' }
  listAccounts.mockResolvedValue(values)
}
const render = (component = TodayPage, props = {}) => mount(component, {
  attachTo: document.body, props,
  global: {
    provide: { [routeLocationKey]: { fullPath: '/today' } },
    stubs: {
      RouterLink: RouterLinkStub, RewardEntryWorkspace: true, TodayTrainingPlans: trainingReady,
      TodayRedeemCodes: emptyHighlights, TodayRecentHarvest: true,
    },
  },
})
// 这些场景不挂载私人事项。按首次午夜刷新识别活动回调，排除年度回顾和首页摘要的计时器。
function trackActivityTimers() {
  const firstDelay = millisecondsUntilServerMidnight() + 100
  const scheduled = vi.spyOn(globalThis, 'setTimeout')
  const cleared = vi.spyOn(globalThis, 'clearTimeout')
  return () => {
    const refresh = scheduled.mock.calls.find(([, delay]) => delay === firstDelay)?.[0]
    return scheduled.mock.calls.filter(([callback], index) =>
      callback === refresh && !cleared.mock.calls.some(([timer]) => timer === scheduled.mock.results[index].value))
  }
}
const card = wrapper => wrapper.get('.today-activity-summary')
const link = wrapper => card(wrapper).getComponent(RouterLinkStub)

beforeEach(() => {
  vi.resetAllMocks()
  getTodayPreferences.mockImplementation(async mode => ({ layout_mode: mode, schema_version: 1, version: 0, hidden_modules: [] }))
  vi.useFakeTimers()
  vi.setSystemTime(new Date('2026-10-03T04:00:00Z'))
  auth.isLoggedIn = false
  auth.isAdmin = false
  auth.accessToken = ''
  auth.userInfo = null
  activeAccount.clear()
  activeAccount.games = {}
  isFeatureEnabled.mockReturnValue(true)
  listAccounts.mockResolvedValue([])
  getOperatorCurrent.mockResolvedValue({ entries: { '1001': { level: 1, star_level: 1 } } })
  getCurrent.mockResolvedValue({ entries: { coin: { count: 3 } } })
  getCurrentStarState.mockResolvedValue({ inventory: [{ instance_id: 'star-a' }] })
  listTodayActivities.mockResolvedValue({ items: [item()] })
  calendarSubscriptionSummary.mockResolvedValue({ items: [], subscribed_count: 0, total_pending: 0 })
  listCalendarSubscriptions.mockResolvedValue({ items: [], unavailable_items: [], subscribed_count: 0 })
})
afterEach(() => { vi.restoreAllMocks(); delete document.visibilityState })

it('无子账号管理员读全部游戏当日摘要，保留导航与建档', async () => {
  // Even a persisted selection is not a valid current account for these users.
  activeAccount.set('acc-a')
  activeAccount.setGame('代号鸢', 'acc-a')
  signIn([])
  const wrapper = render()
  await flushPromises()
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
  expect(listTodayActivities).toHaveBeenCalledWith('', today, expect.any(Function))
  expect(card(wrapper).get('.activity-heading p').text()).toContain('全部游戏')
  expect(card(wrapper).text()).toContain('今日公开活动')
  expect(link(wrapper).props('to')).toEqual({ path: '/calendar', query: {} })
  expect(wrapper.find('.today-alert').exists()).toBe(false)
  // The lobby redesign leaves tool navigation in IslandSidebar, outside this calendar suite.
  expect(wrapper.findComponent({ name: 'IslandSidebar' }).exists()).toBe(true)
  expect(wrapper.get('.today-content').exists()).toBe(true)
  expect(wrapper.get('.gs-card .gs-create-account').exists()).toBe(true)
  const sections = wrapper.findAll('.today-content section')
  expect(sections.findIndex(node => node.classes().includes('gs-card'))).toBeLessThan(sections.findIndex(node => node.classes().includes('today-activity-summary')))
})

it('有效当前账号按game筛选并传给日历链接，换到同游戏账号不重复读取', async () => {
  signIn()
  activeAccount.set('acc-b')
  const wrapper = render()
  await flushPromises()
  expect(listTodayActivities.mock.lastCall.slice(0, 2)).toEqual(['如鸢', today])
  expect(card(wrapper).get('.activity-heading p').text()).toContain('如鸢')
  expect(link(wrapper).props('to')).toEqual({ path: '/calendar', query: { game: '如鸢' } })
  expect(wrapper.get('.data-account-context-bar').text()).toContain('小号')
  const calls = listTodayActivities.mock.calls.length
  activeAccount.set('acc-c')
  await flushPromises()
  expect(listTodayActivities).toHaveBeenCalledTimes(calls)
  expect(wrapper.get('.data-account-context-bar').text()).toContain('同游戏账号')
})

it.each(['success', 'failure'])('账号/game切换立即重读，旧响应%s不覆盖新摘要', async outcome => {
  signIn()
  const late = deferred()
  listTodayActivities.mockImplementation(game => game === '代号鸢'
    ? late.promise : Promise.resolve({ items: [item({ title: '如鸢新摘要' })] }))
  const wrapper = render()
  await flushPromises()
  expect(card(wrapper).text()).toContain('正在读取')
  activeAccount.set('acc-b')
  await flushPromises()
  expect(listTodayActivities.mock.lastCall[0]).toBe('如鸢')
  expect(card(wrapper).text()).toContain('如鸢新摘要')
  if (outcome === 'success') late.resolve({ items: [item({ game: '代号鸢', title: '旧账号结果' })] })
  else late.reject(new Error('旧账号失败'))
  await flushPromises()
  expect(card(wrapper).text()).toContain('如鸢新摘要')
  expect(card(wrapper).text()).not.toContain('旧账号')
  expect(card(wrapper).find('[role=alert]').exists()).toBe(false)
  expect(link(wrapper).props('to').query).toEqual({ game: '如鸢' })
})

it('当前账号game变化重读；失效账号、清空选择退回全部游戏，登出隐藏摘要', async () => {
  signIn()
  const wrapper = render()
  await flushPromises()
  activeAccount.setGame('如鸢', 'acc-a')
  await flushPromises()
  expect(listTodayActivities.mock.lastCall[0]).toBe('如鸢')
  activeAccount.set('not-in-account-list')
  await flushPromises()
  expect(listTodayActivities.mock.lastCall[0]).toBe('')
  expect(link(wrapper).props('to').query).toEqual({})
  activeAccount.set('acc-b')
  await flushPromises()
  activeAccount.clear()
  await flushPromises()
  expect(listTodayActivities.mock.lastCall[0]).toBe('')
  activeAccount.set('acc-b')
  await flushPromises()
  const calls = listTodayActivities.mock.calls.length
  auth.isLoggedIn = false
  await flushPromises()
  expect(wrapper.find('.today-activity-summary').exists()).toBe(false)
  expect(listTodayActivities).toHaveBeenCalledTimes(calls)
})

it('日历局部失败/重试不改变dashboard错误，也不重新请求dashboard', async () => {
  signIn()
  listTodayActivities.mockRejectedValue(new Error('日历网络失败'))
  const wrapper = render()
  await flushPromises()
  expect(card(wrapper).get('[role=alert]').text()).toContain('游戏活动暂时无法读取')
  expect(wrapper.find('.today-alert').exists()).toBe(false)
  expect(link(wrapper).props('to').query).toEqual({ game: '代号鸢' })
  const dashboardCalls = getOperatorCurrent.mock.calls.length
  listTodayActivities.mockResolvedValue({ items: [item({ game: '代号鸢' })] })
  await card(wrapper).get('button').trigger('click')
  await flushPromises()
  expect(card(wrapper).find('[role=alert]').exists()).toBe(false)
  expect(card(wrapper).text()).toContain('今日公开活动')
  expect(getOperatorCurrent).toHaveBeenCalledTimes(dashboardCalls)
  expect(wrapper.find('.today-alert').exists()).toBe(false)
})

it('今日条目按截止日期优先，未来7天可见并有可定位的日历链接', async () => {
  listTodayActivities.mockResolvedValue({ items: [
    item({ id: 'long', title: '长期活动', start_date: '2026-10-01', end_date: '2026-10-20' }),
    item({ id: 'soon', title: '明日结束', start_date: '2026-10-01', end_date: '2026-10-04' }),
    item({ id: 'end', title: '今天结束', start_date: '2026-10-01' }),
    item({ id: 'future', title: '七天内开始', start_date: '2026-10-10', end_date: '2026-10-11' }),
    item({ id: 'too-far', title: '超出窗口', start_date: '2026-10-11', end_date: '2026-10-12' })
  ] })
  const wrapper = render(TodayActivitySummary, { game: '如鸢' }); await flushPromises()
  expect(wrapper.findAll('[aria-label="游戏活动预览"] .activity-title').map(node => node.text())).toEqual(['今天结束', '明日结束', '长期活动'])
  expect(wrapper.get('.activity-emblem').text()).toBe('活动')
  expect(wrapper.get('.activity-detail').text()).toBe('今天截止（仅日期）')
  expect(wrapper.text()).toContain('七天内开始')
  expect(wrapper.text()).not.toContain('超出窗口')
  await wrapper.get('.activity-next').trigger('click')
  expect(wrapper.get('.activity-preview').getComponent(RouterLinkStub).props('to')).toEqual({ path: '/calendar', query: { game: '如鸢', view: 'month', date: '2026-10-10', event: 'future' } })
  expect(wrapper.find('.today-subscriptions').exists()).toBe(false)
})

it('已知精确截止触发本地预览更新，日期未知时间不伪造完成或实时状态', async () => {
  listTodayActivities.mockResolvedValue({ items: [item({ title: '即将结束', end_at: '2026-10-03T04:00:01Z' })] })
  const wrapper = render(TodayActivitySummary); await flushPromises()
  expect(wrapper.text()).toContain('即将结束')
  await vi.advanceTimersByTimeAsync(1100); await flushPromises()
  expect(wrapper.text()).not.toContain('即将结束')
  expect(wrapper.text()).toContain('暂无公开活动')
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
  wrapper.unmount(); expect(vi.getTimerCount()).toBe(0)
})

it('真实状态分段切换有界预览，不重复请求或展示全部未来列表', async () => {
  listTodayActivities.mockResolvedValue({ items: [item(), ...[1, 2, 3, 4].map(index => item({
    id: 'future-' + index, title: '未来活动' + index, start_date: `2026-10-0${index + 3}`, end_date: '2026-10-10'
  }))] })
  const wrapper = render(TodayActivitySummary, { game: '如鸢' }); await flushPromises()
  expect(wrapper.findAll('.activity-counts button').map(node => node.text())).toEqual(['进行中 1', '今日结束 1', '即将开始 4'])
  expect(wrapper.findAll('.activity-preview li')).toHaveLength(1)
  expect(wrapper.get('.activity-next').text()).toContain('未来活动1')
  expect(wrapper.get('.activity-detail').text()).toContain('（仅日期）')
  await wrapper.findAll('.activity-counts button')[2].trigger('click')
  expect(wrapper.findAll('.activity-preview .activity-title').map(node => node.text())).toEqual(['未来活动1', '未来活动2', '未来活动3'])
  expect(wrapper.text()).toContain('另有 1 项')
  expect(wrapper.findAll('.activity-counts button')[2].attributes('aria-pressed')).toBe('true')
  expect(wrapper.get('.activity-status').text()).toBe('即将开始')
  expect(wrapper.get('.activity-detail').text()).toBe('10/4开始（仅日期）')
  await wrapper.findAll('.activity-counts button')[1].trigger('click')
  expect(wrapper.findAll('.activity-preview li')).toHaveLength(1)
  expect(wrapper.get('.activity-status').text()).toBe('今日结束')
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
  expect(wrapper.getComponent(RouterLinkStub).props('to')).toEqual({ path: '/calendar', query: { game: '如鸢' } })
})

it('dashboard已有错误在日历失败和重试后保持原样', async () => {
  signIn()
  getOperatorCurrent.mockRejectedValue(new Error('密探读取失败'))
  listTodayActivities.mockRejectedValue(new Error('日历失败'))
  const wrapper = render()
  await flushPromises()
  const dashboardError = wrapper.get('.gs-step.is-unknown')
  expect(dashboardError.find('button').exists()).toBe(true)
  listTodayActivities.mockResolvedValue({ items: [] })
  await card(wrapper).get('button').trigger('click')
  await flushPromises()
  expect(wrapper.get('.gs-step.is-unknown').element).toBe(dashboardError.element)
  expect(card(wrapper).text()).toContain('暂无公开活动')
})

it.each(['public', 'private'])('%s失败不吞掉另一类活动内容；数据摘要重试不重读日历', async failed => {
  signIn(); auth.userInfo = { id: 'synthetic-owner' }
  if (failed === 'public') listTodayActivities.mockRejectedValue(new Error('公开日程失败'))
  else {
    calendarSubscriptionSummary.mockRejectedValue(new Error('个人订阅失败'))
    listTodayActivities.mockResolvedValue({ items: [item({ game: accounts[0].game })] })
  }
  if (failed === 'public') {
    listCalendarSubscriptions.mockResolvedValue({
      items: [{ event_id: 'mine', subscribed: true, version: 1, item: item({ title: '个人临期事项' }), checklist: [] }], unavailable_items: [], subscribed_count: 1
    })
    calendarSubscriptionSummary.mockResolvedValue({ subscribed_count: 1, total_pending: 1 })
  }
  getOperatorCurrent.mockRejectedValue(new Error('摘要失败'))
  const wrapper = render(); await flushPromises()
  expect(wrapper.text()).toContain(failed === 'public' ? '个人临期事项' : '今日公开活动')
  expect(wrapper.get(failed === 'public' ? '.activity-error' : '.today-subscriptions [role=alert]').exists()).toBe(true)
  const calls = listTodayActivities.mock.calls.length
  getOperatorCurrent.mockResolvedValue({ entries: { one: { star_level: 1 } } })
  await wrapper.get('.gs-step.is-unknown button').trigger('click'); await flushPromises()
  expect(wrapper.find('.gs-step.is-unknown').exists()).toBe(false)
  expect(listTodayActivities).toHaveBeenCalledTimes(calls)
})

it('flag=false不显示卡片、不请求API、不注册刷新，Today既有数据和导航继续可用', async () => {
  isFeatureEnabled.mockReturnValue(false)
  signIn()
  const activityTimers = trackActivityTimers()
  const wrapper = render()
  await flushPromises()
  expect(wrapper.find('.today-activity-summary').exists()).toBe(false)
  expect(listTodayActivities).not.toHaveBeenCalled()
  expect(getOperatorCurrent).toHaveBeenCalled()
  expect(wrapper.findComponent({ name: 'IslandSidebar' }).exists()).toBe(true)
  expect(wrapper.vm.realSummary.operatorCount).toBe(1)
  expect(wrapper.find('.account-data-summary').exists()).toBe(false)
  expect(wrapper.get('.data-account-context-bar').text()).toContain('大号')
  await vi.dynamicImportSettled()
  expect(activityTimers()).toHaveLength(0)
  const standalone = render(TodayActivitySummary)
  await flushPromises()
  window.dispatchEvent(new Event('pageshow'))
  await vi.advanceTimersByTimeAsync(millisecondsUntilServerMidnight() + 100)
  expect(standalone.find('section').exists()).toBe(false)
  expect(listTodayActivities).not.toHaveBeenCalled()
  expect(activityTimers()).toHaveLength(0)
})

it.each([true, false])('进行中含今日开始/结束，今日结束为子集，去重且预览最多3项（仅同日=%s）', async sameDayOnly => {
  signIn([])
  const sameDay = item({ id: 'same', title: '同日活动' })
  listTodayActivities.mockResolvedValue({ items: sameDayOnly ? [sameDay, { ...sameDay }] : [
    sameDay, item({ id: 'ongoing', start_date: '2026-10-02', end_date: '2026-10-04' }),
    item({ id: 'start', end_date: '2026-10-04' }),
    item({ id: 'end', start_date: '2026-10-02' }),
    item({ id: 'extra', start_date: '2026-10-01', end_date: '2026-10-04' }),
    { ...sameDay }, item({ id: 'past', title: '历史项', start_date: '2026-10-01', end_date: '2026-10-02' }),
    item({ id: 'future', title: '未来项', start_date: '2026-10-04', end_date: '2026-10-05' }),
    { id: 'invalid' },
  ] })
  const wrapper = render()
  await flushPromises()
  expect(card(wrapper).findAll('.activity-counts button').map(node => node.text())).toEqual(sameDayOnly
    ? ['进行中 1', '今日结束 1', '即将开始 0'] : ['进行中 5', '今日结束 2', '即将开始 1'])
  expect(card(wrapper).findAll('[aria-label="游戏活动预览"] li')).toHaveLength(sameDayOnly ? 1 : 3)
  expect(card(wrapper).text()).toContain('今日结束')
  expect(card(wrapper).text()).not.toContain('历史项')
  if (!sameDayOnly) expect(card(wrapper).text()).toContain('未来项')
  if (sameDayOnly) expect(card(wrapper).text()).not.toContain('另有')
  else expect(card(wrapper).text()).toContain('另有 2 项')
})

it('服务器午夜只刷新当日摘要，卸载清理定时器与恢复事件', async () => {
  signIn([])
  vi.setSystemTime(new Date('2026-10-02T15:59:59Z'))
  listTodayActivities.mockResolvedValueOnce({ items: [item({ title: '昨日活动', start_date: '2026-10-02', end_date: '2026-10-02' })] })
  const activityTimers = trackActivityTimers()
  const wrapper = render()
  await flushPromises()
  expect(card(wrapper).text()).toContain('昨日活动')
  expect(activityTimers()).toHaveLength(1)
  await vi.advanceTimersByTimeAsync(1000)
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
  await vi.advanceTimersByTimeAsync(100)
  await flushPromises()
  expect(listTodayActivities).toHaveBeenCalledTimes(2)
  expect(listTodayActivities.mock.lastCall.slice(0, 2)).toEqual(['', today])
  expect(card(wrapper).text()).not.toContain('昨日活动')
  expect(card(wrapper).text()).toContain('今日公开活动')
  expect(activityTimers()).toHaveLength(1)
  wrapper.unmount()
  expect(activityTimers()).toHaveLength(0)
  window.dispatchEvent(new Event('pageshow'))
  document.dispatchEvent(new Event('visibilitychange'))
  await flushPromises()
  expect(listTodayActivities).toHaveBeenCalledTimes(2)
})

it('visibility/pageshow同日不重读，翌日恢复只重读一次且不新增重复计时器', async () => {
  signIn([])
  const activityTimers = trackActivityTimers()
  const wrapper = render()
  await flushPromises()
  Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'visible' })
  document.dispatchEvent(new Event('visibilitychange'))
  window.dispatchEvent(new Event('pageshow'))
  await flushPromises()
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
  vi.setSystemTime(new Date('2026-10-04T04:00:00Z'))
  Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'hidden' })
  document.dispatchEvent(new Event('visibilitychange'))
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
  Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'visible' })
  document.dispatchEvent(new Event('visibilitychange'))
  window.dispatchEvent(new Event('pageshow'))
  await flushPromises()
  expect(listTodayActivities).toHaveBeenCalledTimes(2)
  expect(listTodayActivities.mock.lastCall.slice(0, 2)).toEqual(['', '2026-10-04'])
  expect(activityTimers()).toHaveLength(1)
  await vi.advanceTimersByTimeAsync(millisecondsUntilServerMidnight() + 100)
  expect(listTodayActivities).toHaveBeenCalledTimes(3)
  expect(listTodayActivities.mock.lastCall.slice(0, 2)).toEqual(['', '2026-10-05'])
})

it('卸载时尚未返回的请求不再处理，不遗留计时器', async () => {
  signIn([])
  const late = deferred()
  listTodayActivities.mockReturnValue(late.promise)
  const wrapper = render()
  await flushPromises()
  expect(card(wrapper).text()).toContain('正在读取')
  wrapper.unmount()
  late.resolve({ items: [item()] })
  await flushPromises()
  expect(vi.getTimerCount()).toBe(0)
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
})


it('访客不请求活动摘要，保留首页导航与登录提示', async () => {
  const wrapper = render(); await flushPromises()
  expect(wrapper.find('.today-activity-summary').exists()).toBe(false)
  expect(listTodayActivities).not.toHaveBeenCalled()
  expect(wrapper.findComponent({ name: 'IslandSidebar' }).exists()).toBe(true)
  window.dispatchEvent(new Event('pageshow')); await flushPromises()
  expect(listTodayActivities).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('普通用户可读活动摘要，退出登录清理计时器并丢弃迟到响应', async () => {
  signIn([])
  const late = deferred()
  listTodayActivities.mockReturnValue(late.promise)
  const activityTimers = trackActivityTimers()
  const wrapper = render(); await flushPromises()
  expect(card(wrapper).text()).toContain('正在读取')
  expect(activityTimers()).toHaveLength(1)
  auth.isLoggedIn = false; auth.accessToken = ''; auth.userInfo = null
  await flushPromises()
  late.resolve({ items: [item()] }); await flushPromises()
  expect(wrapper.find('.today-activity-summary').exists()).toBe(false)
  expect(activityTimers()).toHaveLength(0)
  await vi.advanceTimersByTimeAsync(millisecondsUntilServerMidnight() + 100)
  window.dispatchEvent(new Event('pageshow'))
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
  wrapper.unmount()
})

it('仅开启养成时不保留账号详情或空的活动侧栏', async () => {
  isFeatureEnabled.mockImplementation(key => key !== FEATURE_KEYS.ACTIVITY_CALENDAR)
  signIn()
  const wrapper = render(); await flushPromises()
  expect(wrapper.find('.today-training').exists()).toBe(true)
  expect(wrapper.find('.today-workspace .today-activity-summary').exists()).toBe(false)
  expect(wrapper.find('.today-private-items').exists()).toBe(false)
  expect(wrapper.find('.account-data-summary').exists()).toBe(false)
  expect(listTodayActivities).not.toHaveBeenCalled()
})

it('今日原地换账号同步清空摘要，不让A数量冒充B', async () => {
  signIn(); activeAccount.set('acc-a')
  const wrapper = render(); await flushPromises()
  expect(wrapper.vm.realSummary.operatorCount).toBe(1)
  const readB = deferred(); getOperatorCurrent.mockReturnValueOnce(readB.promise)
  activeAccount.set('acc-b')
  expect(wrapper.vm.realSummary.operatorCount).toBeNull()
  await flushPromises()
  expect(wrapper.vm.summaryLoading).toBe(true)
  expect(wrapper.vm.realSummary.operatorCount).toBeNull()
  readB.resolve({ entries: {} }); await flushPromises()
  expect(wrapper.vm.realSummary.operatorCount).toBe(0)
  expect(wrapper.vm.summaryLoading).toBe(false)
  expect(wrapper.find('.account-data-summary').exists()).toBe(false)
  expect(wrapper.get('.data-account-context-bar').text()).toContain('小号')
})

it('持续活动保留在今日摘要，排序不报错且展示持续进行', async () => {
  signIn([])
  listTodayActivities.mockResolvedValue({ items: [
    item({ id: 'open', title: '持续活动', start_date: '2026-09-01', end_date: null }),
    item({ id: 'closed', title: '今日截止' }),
  ] })
  const wrapper = render(); await flushPromises()
  expect(card(wrapper).text()).toContain('持续活动')
  expect(card(wrapper).text()).toContain('持续进行')
  expect(card(wrapper).text()).not.toContain('截止 null')
  expect(card(wrapper).findAll('.activity-counts button').map(node => node.text())).toEqual(['进行中 2', '今日结束 1', '即将开始 0'])
  expect(card(wrapper).findAll('[aria-label="游戏活动预览"] li')[0].text()).toContain('今日截止')
})

it('今日稍后开始归于即将开始，精确起止边界更新状态且无需重新请求', async () => {
  listTodayActivities.mockResolvedValue({ items: [item({
    id: 'later-today', title: '今日稍后招募', category: 'RECRUITMENT', source_type: 'RECRUITMENT_POOL',
    start_at: '2026-10-03T04:00:01Z', end_at: '2026-10-03T04:00:03Z'
  })] })
  const wrapper = render(TodayActivitySummary); await flushPromises()
  expect(wrapper.findAll('.activity-counts button').map(node => node.text())).toEqual(['进行中 0', '今日结束 0', '即将开始 1'])
  expect(wrapper.get('.activity-status').text()).toBe('即将开始')
  expect(wrapper.get('.activity-emblem').text()).toBe('招募')
  expect(wrapper.get('.activity-detail').text()).toBe('今天 12:00开始 · 北京时间')
  await vi.advanceTimersByTimeAsync(1100); await flushPromises()
  expect(wrapper.findAll('.activity-counts button').map(node => node.text())).toEqual(['进行中 1', '今日结束 1', '即将开始 0'])
  expect(wrapper.get('.activity-status').text()).toBe('今日结束')
  await vi.advanceTimersByTimeAsync(2000); await flushPromises()
  expect(wrapper.find('.activity-preview').exists()).toBe(false)
  expect(wrapper.text()).toContain('暂无公开活动')
  expect(listTodayActivities).toHaveBeenCalledTimes(1)
})

it('截止显示按北京时间换算，不用来源时区日期制造今日结束', async () => {
  listTodayActivities.mockResolvedValue({ items: [item({
    title: '跨时区截止', start_date: '2026-10-01', end_date: today,
    end_at: '2026-10-03T23:30:00-07:00', time_zone: 'America/Los_Angeles'
  })] })
  const wrapper = render(TodayActivitySummary); await flushPromises()
  expect(wrapper.findAll('.activity-counts button').map(node => node.text())).toEqual(['进行中 1', '今日结束 0', '即将开始 0'])
  expect(wrapper.get('.activity-status').text()).toBe('进行中')
  expect(wrapper.get('.activity-detail').text()).toBe('10/4 14:30截止 · 北京时间')
  await wrapper.findAll('.activity-counts button')[1].trigger('click')
  expect(wrapper.text()).toContain('今天没有即将结束的活动')
  expect(wrapper.find('.activity-preview').exists()).toBe(false)
})


it('偏好默认开启不能绕过日历与养成全局开关，建档与导航保留', async () => {
  signIn([])
  isFeatureEnabled.mockReturnValue(false)
  const wrapper = render(); await flushPromises()
  expect(wrapper.find('.today-activity-summary').exists()).toBe(false)
  expect(wrapper.find('.today-training').exists()).toBe(false)
  expect(wrapper.find('.today-subscriptions').exists()).toBe(false)
  expect(wrapper.find('.today-private-items').exists()).toBe(false)
  expect(wrapper.findComponent({ name: 'IslandSidebar' }).exists()).toBe(true)
  expect(wrapper.find('.gs-card').exists()).toBe(true)
  expect(listTodayActivities).not.toHaveBeenCalled()
  expect(calendarSubscriptionSummary).not.toHaveBeenCalled()
})
