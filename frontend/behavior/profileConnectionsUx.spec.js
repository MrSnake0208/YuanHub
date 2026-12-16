import { beforeEach, afterEach, expect, it, vi } from 'vitest'
import { createPinia } from 'pinia'
import { mount, flushPromises, RouterLinkStub, DOMWrapper } from '@vue/test-utils'
import ProfilePage from '../src/pages/user/profile.vue'
import { auth } from '../src/store/auth.js'
import { beta } from '../src/store/beta.js'
import { activeAccount } from '../src/store/activeAccount.js'
import { publishAccountList } from '../src/store/accountList.js'
import { listAccounts } from '../src/api/accounts.js'
import { MAAYUAN_REQUIRED_SCOPES, FALLBACK_DESCRIPTIONS } from '../src/utils/openApiToken.js'
import { dialog } from '../src/utils/dialog.js'
import { getConnectionFirstSync, getOpenApiTokens, getOpenApiTokenSecret, getOpenApiPermissions, updateOpenApiTokenScopes, deleteOpenApiToken, generateOpenApiToken } from '../src/api/openApi.js'

const body = new DOMWrapper(document.body)
const modal = () => body.get('.profile-connect-mask [role="dialog"]')
const openMaa = async wrapper => {
  await wrapper.get('#profile-connect-maayuan').trigger('click')
  await flushPromises()
}
const openApi = async wrapper => {
  const settings = wrapper.get('.dev-details')
  settings.element.open = true
  await settings.trigger('toggle')
  await settings.get('.btn-create-api').trigger('click')
  await flushPromises()
}
const createdToken = { account_id: 'acc-a', account_name: '大号', token_id: 'tok-new', token: 'synthetic-secret', remark: 'MaaYuan', scopes: MAAYUAN_REQUIRED_SCOPES }

vi.mock('../src/store/accountChoices.js', () => ({ accountChoices: { value: { owner: 'user-a', docs: { enabled: false } } } }))
const allowed = vi.hoisted(() => vi.fn(() => true))
vi.mock('../src/config/instanceFeatures.js', async importOriginal => ({ ...await importOriginal(), instanceAllows: allowed }))
const routeState = vi.hoisted(() => ({ query: {} }))
vi.mock('vue-router', () => ({ useRoute: () => routeState }))
vi.mock('../src/store/auth.js', async () => { const { reactive } = await import('vue'); return { auth: reactive({ userInfo: { id: 'user-a', user_name: '测试用户' }, isLoggedIn: true, adminAccess: null }) } })
vi.mock('../src/store/beta.js', () => ({ beta: { canUseBetaFeatures: true, loadMe: vi.fn().mockResolvedValue(null) } }))
vi.mock('../src/store/activeAccount.js', async () => {
  const { reactive } = await import('vue')
  return { normalizeAccountGame: game => game === '如鸢' ? '如鸢' : '代号鸢', activeAccount: reactive({ id: 'acc-a', gameFor: () => '代号鸢', syncAccounts: vi.fn(), set: vi.fn() }) }
})
vi.mock('../src/api/accounts.js', () => ({ listAccounts: vi.fn().mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }]) }))
vi.mock('../src/api/openApi.js', () => ({
  deleteOpenApiToken: vi.fn(), generateOpenApiToken: vi.fn(), getOpenApiPermissions: vi.fn().mockResolvedValue([]),
  getConnectionFirstSync: vi.fn(), getOpenApiTokens: vi.fn(), getOpenApiTokenSecret: vi.fn(), updateOpenApiTokenScopes: vi.fn()
}))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))

const token = { version: 'v1', token_id: 'tok-a', account_id: 'acc-a', account_name: '大号', remark: '旧连接', scopes: [] }
const render = (options = {}) => mount(ProfilePage, { ...options, global: { plugins: [createPinia()], stubs: { AccountChoices: true, ShareRevocation: true, AccountBackupCard: true, OperatorMatchConnection: true, IntegrationReaderConnection: true, RouterLink: RouterLinkStub, IslandSidebar: true, SiteFooter: true, BetaNotice: true, GameAccountManager: true }, directives: { reveal: () => {} } } })

beforeEach(() => {
  vi.clearAllMocks()
  allowed.mockReturnValue(true)
  routeState.query = {}
  routeState.hash = ''
  auth.userInfo = { id: 'user-a', user_name: '测试用户' }
  auth.adminAccess = null; auth.adminAccessLoaded = false
  activeAccount.id = 'acc-a'
  activeAccount.set.mockImplementation(id => { activeAccount.id = id || '' })
  beta.loadMe.mockResolvedValue(null)
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }])
  getOpenApiPermissions.mockResolvedValue([])
  getOpenApiTokens.mockResolvedValue([token])
  generateOpenApiToken.mockResolvedValue(createdToken)
  getOpenApiTokenSecret.mockResolvedValue({ token: 'synthetic-secret' })
  updateOpenApiTokenScopes.mockResolvedValue({})
  deleteOpenApiToken.mockResolvedValue({})
  dialog.confirm.mockResolvedValue(true)
  Element.prototype.scrollIntoView = vi.fn()
  window.scrollTo = vi.fn()
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: vi.fn().mockResolvedValue(undefined) } })
})
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals() })

it('摘要仅展示真实当前账号与总数，管理按需打开共享 Dialog，关闭后不残留 CRUD', async () => {
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }, { id: 'acc-b', name: '小号', game: '如鸢' }])
  const wrapper = render(); await flushPromises()
  const summary = wrapper.get('.game-account-summary')
  expect(summary.text()).toContain('代号鸢·大号')
  expect(summary.find('.account-summary-copy').exists()).toBe(false)
  expect(summary.text()).not.toContain('小号')
  expect(summary.findAll('ul, input, select, .more-trigger')).toHaveLength(0)
  expect(wrapper.findComponent({ name: 'GameAccountManager' }).exists()).toBe(false)
  activeAccount.id = 'acc-b'; await flushPromises()
  expect(summary.text()).toContain('如鸢·小号')
  publishAccountList([{ id: 'acc-b', name: '已改名', game: '代号鸢' }]); await flushPromises()
  expect(summary.text()).toContain('代号鸢·已改名')
  expect(summary.find('.account-summary-copy').exists()).toBe(false)
  expect(summary.text()).not.toContain('小号')
  await summary.get('.account-summary-manage').trigger('click')
  const manager = wrapper.findComponent({ name: 'GameAccountManager' })
  expect(manager.props()).toMatchObject({ presentation: 'dialog', initialView: 'list', accounts: expect.any(Array) })
  expect(summary.get('.account-summary-manage').attributes('aria-expanded')).toBe('true')
  manager.vm.$emit('close'); await flushPromises()
  expect(wrapper.findComponent({ name: 'GameAccountManager' }).exists()).toBe(false)
  expect(summary.get('.account-summary-manage').attributes('aria-expanded')).toBe('false')
  activeAccount.id = 'deleted'; await flushPromises()
  expect(summary.text()).toContain('尚未选择当前账号')
  expect(summary.text()).not.toContain('已改名')
  publishAccountList([]); activeAccount.id = ''; await flushPromises()
  expect(summary.text()).toContain('尚未创建游戏账号')
  expect(summary.text()).not.toContain('已改名')
  wrapper.unmount()
})

it('loading 不显示零账号；错误不伪装空态，重试后沿用现有当前账号回退', async () => {
  let fail
  listAccounts.mockImplementationOnce(() => new Promise((_, reject) => { fail = reject }))
  const wrapper = render(); await flushPromises()
  const summary = wrapper.get('.game-account-summary')
  expect(summary.get('[role="status"]').text()).toContain('正在读取游戏账号')
  expect(summary.text()).not.toContain('0 个')
  expect(summary.text()).not.toContain('尚未创建')
  expect(summary.get('.account-summary-manage').attributes()).toHaveProperty('disabled')
  fail(new Error('游戏账号读取失败')); await flushPromises()
  expect(summary.get('[role="alert"]').text()).toContain('游戏账号读取失败')
  expect(summary.text()).not.toContain('尚未创建')
  activeAccount.id = 'deleted'
  listAccounts.mockResolvedValueOnce([{ id: 'acc-b', name: '备用', game: '如鸢' }])
  await summary.get('.account-summary-error button').trigger('click'); await flushPromises()
  expect(activeAccount.id).toBe('acc-b')
  expect(summary.text()).toContain('如鸢·备用')
  expect(summary.find('.account-summary-copy').exists()).toBe(false)
  wrapper.unmount()
})

it('旧 hash 保留摘要目标但不自动打开 Dialog，空态入口直接打开 create', async () => {
  routeState.hash = '#game-accounts'
  listAccounts.mockResolvedValue([])
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('.game-account-summary').text()).toContain('尚未创建游戏账号')
  expect(wrapper.get('#game-accounts').exists()).toBe(true)
  expect(wrapper.findComponent({ name: 'GameAccountManager' }).exists()).toBe(false)
  await wrapper.get('.game-account-summary .account-summary-manage').trigger('click')
  expect(wrapper.findComponent({ name: 'GameAccountManager' }).props()).toMatchObject({ presentation: 'dialog', initialView: 'create' })
  wrapper.unmount()
})

it.each([
  ['普通用户', { permissions: [] }],
  ['管理员', { permissions: ['operator_catalog:write'] }],
  ['超级管理员', { superAdmin: true, permissions: ['admin:role:manage', 'admin:audit:read'] }],
])('%s 的个人工作区从游戏账号进入应用连接，不重复展示管理入口', async (_, access) => {
  auth.adminAccess = access; auth.adminAccessLoaded = true
  const wrapper = render()
  await flushPromises()
  const accounts = wrapper.get('.game-account-summary').element
  const connections = wrapper.get('.conn-card').element
  expect(accounts.compareDocumentPosition(connections) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  expect(wrapper.find('.admin-card').exists()).toBe(!!access.superAdmin)
  expect(wrapper.findAllComponents(RouterLinkStub).map(link => link.props('to'))).not.toContain('/manage')
  wrapper.unmount()
})

it('MaaYuan 弹窗在授权前提示扫描影响，创建后可复制连接码', async () => {
  const wrapper = render(); await flushPromises()
  await openMaa(wrapper)
  expect(modal().get('.cd-grant-col.is-allow').findAll('li')).toHaveLength(4)
  expect(modal().get('form .cd-warn-note').attributes('role')).toBe('note')
  await modal().get('form').trigger('submit'); await flushPromises()
  expect(generateOpenApiToken).toHaveBeenCalledWith({ expectedUserId: 'user-a', accountId: 'acc-a', remark: 'MaaYuan', scopes: MAAYUAN_REQUIRED_SCOPES })
  await modal().get('.cd-btn-copy').trigger('click'); await flushPromises()
  expect(navigator.clipboard.writeText).toHaveBeenCalledWith(createdToken.token)
  expect(modal().get('.cd-next-hint').text()).toContain('仅创建连接码不表示同步成功。')
  wrapper.unmount()
})

it('补权限与停止连接使用站内危险确认；取消或账号切换后不提交', async () => {
  getOpenApiTokens.mockResolvedValue([{ ...token, scopes: ['inventory:write', 'calendar:read'] }])
  let wrapper = render()
  await flushPromises()
  expect(wrapper.get('.conn-list').text()).not.toContain(token.token_id)
  dialog.confirm.mockResolvedValueOnce(false)
  await wrapper.get('.btn-upgrade').trigger('click')
  await flushPromises()
  expect(updateOpenApiTokenScopes).not.toHaveBeenCalled()
  expect(dialog.confirm).toHaveBeenCalledWith(expect.objectContaining({ type: 'danger' }))

  let resolveConfirm
  dialog.confirm.mockImplementationOnce(() => new Promise(resolve => { resolveConfirm = resolve }))
  await wrapper.get('.btn-upgrade').trigger('click')
  auth.userInfo = { id: 'user-b', user_name: '另一个用户' }
  resolveConfirm(true)
  await flushPromises()
  expect(updateOpenApiTokenScopes).not.toHaveBeenCalled()

  auth.userInfo = { id: 'user-a', user_name: '测试用户' }
  wrapper.unmount()
  wrapper = render()
  await flushPromises()
  dialog.confirm.mockResolvedValueOnce(true)
  await wrapper.get('.btn-upgrade').trigger('click')
  await flushPromises()
  expect(updateOpenApiTokenScopes).toHaveBeenCalledWith('tok-a', { expectedUserId: 'user-a', version: 'v1', grant: MAAYUAN_REQUIRED_SCOPES.slice(1), revoke: [] })
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  dialog.confirm.mockClear()
  dialog.confirm.mockResolvedValueOnce(false)
  await wrapper.get('.btn-stop').trigger('click'); await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledWith(expect.objectContaining({ type: 'danger' }))
  expect(deleteOpenApiToken).not.toHaveBeenCalled()
  await wrapper.get('.btn-stop').trigger('click')
  await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledTimes(2)
  expect(deleteOpenApiToken).toHaveBeenCalledWith('tok-a', 'v1', 'user-a')
  wrapper.unmount()
})

it('失败提示不自动消失；关闭后仍可查看最近失败记录', async () => {
  vi.useFakeTimers()
  generateOpenApiToken.mockRejectedValueOnce(new Error('请求失败'))
  const wrapper = render()
  await flushPromises()
  await openMaa(wrapper)
  await modal().get('form').trigger('submit')
  await flushPromises()
  expect(body.get('.profile-toast-pill[role="alert"]').text()).toContain('请求失败')
  await vi.advanceTimersByTimeAsync(5000)
  expect(body.get('.profile-toast-pill').text()).toContain('请求失败')
  await body.get('.profile-toast-close').trigger('click')
  expect(body.find('.profile-toast-pill').exists()).toBe(false)
  expect(wrapper.get('.failures-bar').text()).toContain('请求失败')
  auth.userInfo = { id: 'user-b', user_name: '另一个用户' }
  await flushPromises()
  expect(wrapper.find('.failures-bar').exists()).toBe(false)
  wrapper.unmount()
})

it('创建时完整显示一次，关闭后仍可在现有连接中复制', async () => {
  getOpenApiTokens.mockResolvedValueOnce([]).mockResolvedValue([{ ...token, token_id: 'tok-new', scopes: MAAYUAN_REQUIRED_SCOPES }])
  const wrapper = render()
  await flushPromises()
  await openMaa(wrapper)
  await modal().get('form').trigger('submit')
  await flushPromises()
  expect(modal().get('.cd-code-val').text()).toBe('synthetic-secret')
  expect(wrapper.find('.sub-row').exists()).toBe(false)
  await modal().get('.cd-foot button').trigger('click')
  expect(body.find('.cd-code-val').exists()).toBe(false)
  expect(dialog.confirm).not.toHaveBeenCalled()
  await wrapper.get('.sub-actions .btn-copy').trigger('click')
  await flushPromises()
  expect(getOpenApiTokenSecret).toHaveBeenCalledWith('tok-new', 'user-a')
  expect(navigator.clipboard.writeText).toHaveBeenCalledWith('synthetic-secret')
  expect(wrapper.text()).not.toContain('synthetic-secret')
  wrapper.unmount()
})

it('iOS/WebKit 异步取码会在点击手势内先启动 clipboard.write', async () => {
  let resolveSecret
  getOpenApiTokenSecret.mockImplementationOnce(() => new Promise(resolve => { resolveSecret = resolve }))

  const originalClipboardItem = Object.getOwnPropertyDescriptor(globalThis, 'ClipboardItem')
  class ClipboardItemMock {
    constructor(data) { this.data = data }
  }
  const writeText = vi.fn()
  const write = vi.fn(items => items[0].data['text/plain'].then(() => undefined))
  Object.defineProperty(globalThis, 'ClipboardItem', { configurable: true, value: ClipboardItemMock })
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { write, writeText } })

  let wrapper
  try {
    wrapper = render()
    await flushPromises()
    await wrapper.get('.sub-actions .btn-copy').trigger('click')

    expect(getOpenApiTokenSecret).toHaveBeenCalledWith('tok-a', 'user-a')
    expect(write).toHaveBeenCalledTimes(1)
    expect(writeText).not.toHaveBeenCalled()

    const clipboardItem = write.mock.calls[0][0][0]
    resolveSecret({ token: 'synthetic-secret' })
    await flushPromises()

    const blob = await clipboardItem.data['text/plain']
    expect(blob.type).toBe('text/plain')
    expect(blob.size).toBe('synthetic-secret'.length)
    expect(body.find('.profile-toast-pill[role="status"]').exists()).toBe(true)
    expect(wrapper.text()).not.toContain('synthetic-secret')
  } finally {
    wrapper?.unmount()
    if (originalClipboardItem) Object.defineProperty(globalThis, 'ClipboardItem', originalClipboardItem)
    else delete globalThis.ClipboardItem
  }
})

it('现有连接取码失败或登录用户切换时不复制明文', async () => {
  const wrapper = render()
  await flushPromises()
  getOpenApiTokenSecret.mockRejectedValueOnce(new Error('请求失败'))
  await wrapper.get('.sub-actions .btn-copy').trigger('click')
  await flushPromises()
  expect(body.get('.profile-toast-pill[role="alert"]').text()).toContain('请求失败')
  expect(navigator.clipboard.writeText).not.toHaveBeenCalled()

  let resolveSecret
  getOpenApiTokenSecret.mockImplementationOnce(() => new Promise(resolve => { resolveSecret = resolve }))
  await wrapper.get('.sub-actions .btn-copy').trigger('click')
  auth.userInfo = { id: 'user-b', user_name: '另一个用户' }
  resolveSecret({ token: 'other-secret' })
  await flushPromises()
  expect(navigator.clipboard.writeText).not.toHaveBeenCalled()
  expect(wrapper.text()).not.toContain('other-secret')
  wrapper.unmount()
})

it('剪贴板拒绝复制时不误报成功，也不在页面显示连接码', async () => {
  navigator.clipboard.writeText.mockRejectedValueOnce(new Error('denied'))
  const oldExecCommand = Object.getOwnPropertyDescriptor(document, 'execCommand')
  Object.defineProperty(document, 'execCommand', { configurable: true, value: vi.fn().mockReturnValue(false) })
  try {
    const wrapper = render()
    await flushPromises()
    await wrapper.get('.sub-actions .btn-copy').trigger('click')
    await flushPromises()
    expect(navigator.clipboard.writeText).toHaveBeenCalledWith('synthetic-secret')
    expect(body.find('.profile-toast-pill[role="alert"]').exists()).toBe(true)
    expect(body.find('.profile-toast-pill[role="status"]').exists()).toBe(false)
    expect(wrapper.find('.btn-copy.is-copied').exists()).toBe(false)
    expect(body.text()).not.toContain('synthetic-secret')
    wrapper.unmount()
  } finally {
    if (oldExecCommand) Object.defineProperty(document, 'execCommand', oldExecCommand)
    else delete document.execCommand
  }
})


it('顶部保留页面身份，连接弹窗可打开和取消且不提前创建连接', async () => {
  const wrapper = render({ attachTo: document.body }); await flushPromises()
  const opener = wrapper.get('#profile-connect-maayuan')
  expect(wrapper.find('h1').exists()).toBe(true)
  await openMaa(wrapper)
  expect(modal().get('select').element.value).toBe('acc-a')
  expect(opener.attributes('aria-expanded')).toBe('true')
  expect(document.activeElement).toBe(modal().get('h2').element)
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  await modal().get('.cd-foot .cd-btn-ghost').trigger('click'); await flushPromises()
  expect(body.find('.profile-connect-mask').exists()).toBe(false)
  expect(opener.attributes('aria-expanded')).toBe('false')
  expect(document.activeElement).toBe(opener.element)
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('取消放弃 API 凭证草稿会保留账号、权限和备注，不额外请求或创建连接', async () => {
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }, { id: 'acc-b', name: '小号', game: '如鸢' }])
  getOpenApiPermissions.mockResolvedValue(Object.keys(FALLBACK_DESCRIPTIONS).map(scope => ({ scope })))
  const wrapper = render({ attachTo: document.body }); await flushPromises()
  const tokenReads = getOpenApiTokens.mock.calls.length
  const accountReads = listAccounts.mock.calls.length
  await openApi(wrapper)
  expect(modal().findAll('input[type="checkbox"]').map(input => input.element.value).sort()).toEqual(
    Object.keys(FALLBACK_DESCRIPTIONS).filter(scope => scope !== 'operator:training-run:write').sort()
  )
  const scope = modal().get('input[value="calendar:read"]')
  await modal().get('select').setValue('acc-b')
  await scope.setValue(true)
  await modal().get('.cd-input').setValue('保留我的草稿')
  dialog.confirm.mockResolvedValueOnce(false)
  await modal().get('.cd-foot .cd-btn-ghost').trigger('click'); await flushPromises()
  expect(modal().get('select').element.value).toBe('acc-b')
  expect(scope.element.checked).toBe(true)
  expect(modal().get('.cd-input').element.value).toBe('保留我的草稿')
  expect(dialog.confirm).toHaveBeenCalledWith(expect.objectContaining({ type: 'danger' }))
  await modal().get('.cd-foot .cd-btn-ghost').trigger('click'); await flushPromises()
  expect(body.find('.profile-connect-mask').exists()).toBe(false)
  expect(document.activeElement).toBe(wrapper.get('.btn-create-api').element)
  await openApi(wrapper)
  expect(modal().get('input[value="calendar:read"]').element.checked).toBe(false)
  expect(modal().get('.cd-input').element.value).toBe('')
  expect(getOpenApiTokens).toHaveBeenCalledTimes(tokenReads)
  expect(listAccounts).toHaveBeenCalledTimes(accountReads)
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  expect(updateOpenApiTokenScopes).not.toHaveBeenCalled()
  expect(deleteOpenApiToken).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('权限详情保留完整授权信息，无法识别时提供重读且不冒充已授权', async () => {
  getOpenApiTokens.mockResolvedValue([
    token,
    { ...token, token_id: 'full', remark: 'MaaYuan', scopes: MAAYUAN_REQUIRED_SCOPES },
    { ...token, token_id: 'single', scopes: ['calendar:read'] },
  ])
  const wrapper = render(); await flushPromises()
  const settings = wrapper.get('.dev-details')
  settings.element.open = true
  const unknown = settings.get('#profile-permissions-tok-a-trigger')
  await unknown.trigger('click')
  const unknownDetails = settings.get('#profile-permissions-tok-a')
  expect(unknownDetails.find('ul').exists()).toBe(false)
  await unknownDetails.get('.perm-pop-list button').trigger('click'); await flushPromises()
  expect(getOpenApiTokens).toHaveBeenCalledTimes(2)
  const full = wrapper.get('#profile-permissions-full-trigger')
  expect(wrapper.get('#maayuan-app-title').element.closest('.app-block').contains(full.element)).toBe(true)
  await full.trigger('click')
  const granted = wrapper.get('#profile-permissions-full').findAll('li').map(item => item.text())
  expect(granted).toHaveLength(4)
  expect(new Set(granted).size).toBe(4)
  expect(granted.every(label => label.length > 0)).toBe(true)
  await settings.get('#profile-permissions-single-trigger').trigger('click')
  expect(settings.get('#profile-permissions-single').findAll('li')).toHaveLength(1)
  expect(updateOpenApiTokenScopes).not.toHaveBeenCalled()
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('连接区入口在没有游戏账号时引导创建，在无资格时保持关闭', async () => {
  listAccounts.mockResolvedValue([])
  const wrapper = render(); await flushPromises()
  await openMaa(wrapper)
  await modal().get('.cd-quick-create button').trigger('click')
  expect(wrapper.findComponent({ name: 'GameAccountManager' }).props()).toMatchObject({ presentation: 'dialog', initialView: 'create' })
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  wrapper.unmount()
  beta.canUseBetaFeatures = false
  try {
    const locked = render(); await flushPromises()
    await openMaa(locked)
    expect(body.find('.profile-toast-pill[role="alert"]').exists()).toBe(true)
    expect(generateOpenApiToken).not.toHaveBeenCalled()
    expect(body.find('.profile-connect-mask').exists()).toBe(false)
    locked.unmount()
  } finally { beta.canUseBetaFeatures = true }
})


it('今日一览的连接深链接打开并聚焦连接弹窗，不创建凭证', async () => {
  routeState.query = { connect: 'maayuan', from: 'today' }
  const wrapper = render({ attachTo: document.body }); await flushPromises()
  expect(body.find('.profile-connect-mask form').exists()).toBe(true)
  expect(document.activeElement).toBe(modal().get('h2').element)
  expect(modal().get('form [role="note"]').exists()).toBe(true)
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('连接默认当前账号且区分同名账号；用户主动改选后保留目标', async () => {
  const accounts = [{ id: 'acc-a', name: '同名', game: '代号鸢' }, { id: 'acc-b', name: '同名', game: '如鸢' }]
  listAccounts.mockResolvedValue(accounts)
  activeAccount.id = 'acc-b'
  const wrapper = render(); await flushPromises()
  await openMaa(wrapper)
  const select = modal().get('select')
  expect(select.element.value).toBe('acc-b')
  expect(select.findAll('option').map(option => option.text())).toEqual(['代号鸢 · 同名', '如鸢 · 同名'])
  activeAccount.id = 'acc-a'; await flushPromises()
  expect(select.element.value).toBe('acc-a')
  await select.setValue('acc-b')
  activeAccount.id = 'acc-b'; await flushPromises()
  activeAccount.id = 'acc-a'; await flushPromises()
  expect(select.element.value).toBe('acc-b')
  publishAccountList(accounts.slice())
  await flushPromises()
  expect(select.element.value).toBe('acc-b')
  publishAccountList([accounts[0]])
  await flushPromises()
  expect(select.element.value).toBe('acc-a')
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('无账号时创建目标后继续连接，取消说明不创建连接码', async () => {
  listAccounts.mockResolvedValue([])
  const wrapper = render(); await flushPromises()
  await openMaa(wrapper)
  await modal().get('.cd-quick-create button').trigger('click')
  expect(wrapper.findComponent({ name: 'GameAccountManager' }).props('initialView')).toBe('create')
  activeAccount.id = 'acc-new'
  publishAccountList([{ id: 'acc-new', name: '新账号', game: '如鸢' }])
  await flushPromises()
  expect(modal().get('select').element.value).toBe('acc-new')
  await modal().get('.cd-foot .cd-btn-ghost').trigger('click')
  expect(body.find('.profile-connect-mask form').exists()).toBe(false)
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('创建失败保留选定账号，重试和重复提交只生成一次在途请求', async () => {
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }, { id: 'acc-b', name: '小号', game: '如鸢' }])
  generateOpenApiToken.mockRejectedValueOnce(new Error('synthetic failure'))
  const wrapper = render(); await flushPromises()
  await openMaa(wrapper)
  await modal().get('select').setValue('acc-b')
  await modal().get('form').trigger('submit'); await flushPromises()
  expect(modal().get('select').element.value).toBe('acc-b')
  expect(modal().get('[role="alert"]').text()).toContain('synthetic failure')
  let finish
  generateOpenApiToken.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  await modal().get('form').trigger('submit')
  await modal().get('form').trigger('submit')
  expect(generateOpenApiToken).toHaveBeenCalledTimes(2)
  expect(generateOpenApiToken).toHaveBeenLastCalledWith(expect.objectContaining({ accountId: 'acc-b' }))
  expect(modal().get('select').attributes()).toHaveProperty('disabled')
  activeAccount.id = 'acc-a'; await flushPromises()
  expect(modal().get('select').element.value).toBe('acc-b')
  finish({ token: 'synthetic-secret', account_id: 'acc-b', account_name: '小号', token_id: 'tok-new' })
  await flushPromises()
  expect(body.find('.cd-code-val').exists()).toBe(true)
  wrapper.unmount()
})

it('生成连接码期间切换登录用户，不展示旧用户的晚到凭证', async () => {
  let finish
  generateOpenApiToken.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  const wrapper = render(); await flushPromises()
  await openMaa(wrapper)
  await modal().get('form').trigger('submit')
  auth.userInfo = { id: 'user-b', user_name: '另一测试用户' }
  finish({ ...createdToken, token: 'previous-user-secret', token_id: 'tok-old' })
  await flushPromises()
  expect(body.find('.cd-code-val').exists()).toBe(false)
  expect(body.text()).not.toContain('previous-user-secret')
  expect(getOpenApiTokens).toHaveBeenCalledTimes(2)
  wrapper.unmount()
})

it.each(['maayuan', 'advanced'])('%s 默认目标在在途切换当前账号并失败后仍保留', async mode => {
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }, { id: 'acc-b', name: '小号', game: '如鸢' }])
  getOpenApiPermissions.mockResolvedValue([{ scope: 'inventory:write', description: '上传库存' }])
  activeAccount.id = 'acc-b'
  let fail
  generateOpenApiToken.mockImplementationOnce(() => new Promise((_, reject) => { fail = reject }))
  const wrapper = render(); await flushPromises()
  if (mode === 'maayuan') { await openMaa(wrapper) }
  else {
    await openApi(wrapper)
    await modal().get('input[value="inventory:write"]').setValue(true)
  }
  const form = modal().get('form')
  const select = modal().get('select')
  expect(select.element.value).toBe('acc-b')
  await form.trigger('submit')
  activeAccount.id = 'acc-a'; await flushPromises()
  fail(new Error('合成创建失败')); await flushPromises()
  expect(select.element.value).toBe('acc-b')
  generateOpenApiToken.mockResolvedValueOnce({ token: 'synthetic-secret', account_id: 'acc-b', token_id: 'tok-new' })
  await form.trigger('submit'); await flushPromises()
  expect(generateOpenApiToken).toHaveBeenLastCalledWith(expect.objectContaining({ accountId: 'acc-b' }))
  wrapper.unmount()
})

it('生成结果展示与焦点处理期间切换身份，移除明文且不继续旧请求刷新', async () => {
  generateOpenApiToken.mockResolvedValueOnce({ ...createdToken, token: 'previous-user-secret', token_id: 'tok-old' })
  const wrapper = render({ attachTo: document.body }); await flushPromises()
  await openMaa(wrapper)
  const heading = modal().get('h2').element
  vi.spyOn(heading, 'focus').mockImplementationOnce(() => {
    expect(modal().get('.cd-code-val').text()).toBe('previous-user-secret')
    auth.userInfo = { id: 'user-b', user_name: '另一测试用户' }
  })
  await modal().get('form').trigger('submit'); await flushPromises()
  expect(body.find('.cd-code-val').exists()).toBe(false)
  expect(body.text()).not.toContain('previous-user-secret')
  expect(getOpenApiTokens).toHaveBeenCalledTimes(2)
  wrapper.unmount()
})

it('已生成凭证在切换身份后清除，旧身份的连接列表晚到也不展示', async () => {
  generateOpenApiToken.mockResolvedValueOnce({ ...createdToken, token: 'previous-user-secret', token_id: 'tok-old' })
  getOpenApiTokens.mockResolvedValueOnce([])
  let finishList
  getOpenApiTokens.mockImplementationOnce(() => new Promise(resolve => { finishList = resolve }))
  const wrapper = render(); await flushPromises()
  await openMaa(wrapper)
  await modal().get('form').trigger('submit'); await flushPromises()
  expect(modal().get('.cd-code-val').text()).toBe('previous-user-secret')
  void wrapper.vm.loadTokens(); await flushPromises()
  auth.userInfo = { id: 'user-b', user_name: '另一测试用户' }; await flushPromises()
  expect(body.find('.cd-code-val').exists()).toBe(false)
  finishList([{ ...token, remark: '旧身份连接列表' }]); await flushPromises()
  expect(wrapper.text()).not.toContain('旧身份连接列表')
  expect(body.text()).not.toContain('previous-user-secret')
  wrapper.unmount()
})

it('账号列表只接纳最新请求，旧请求不能覆盖更新结果或结束新请求的 loading', async () => {
  let resolveFirst, resolveSecond
  listAccounts.mockImplementationOnce(() => new Promise(resolve => { resolveFirst = resolve }))
  const wrapper = render(); await flushPromises()
  listAccounts.mockImplementationOnce(() => new Promise(resolve => { resolveSecond = resolve }))
  void wrapper.vm.loadAccounts(); await flushPromises()
  resolveFirst([{ id: 'old', name: '旧账号', game: '代号鸢' }]); await flushPromises()
  expect(wrapper.get('.game-account-summary').attributes('aria-busy')).toBe('true')
  expect(wrapper.get('.game-account-summary').text()).not.toContain('旧账号')
  resolveSecond([{ id: 'new', name: '新账号', game: '如鸢' }]); await flushPromises()
  expect(wrapper.get('.game-account-summary').text()).toContain('如鸢·新账号')
  expect(activeAccount.id).toBe('new')
  wrapper.unmount()
})

it('CRUD 发布的列表不被在途旧加载覆盖', async () => {
  let resolveList
  listAccounts.mockImplementationOnce(() => new Promise(resolve => { resolveList = resolve }))
  const wrapper = render(); await flushPromises()
  const latest = [{ id: 'created', name: '新创建', game: '如鸢' }]
  publishAccountList(latest); activeAccount.id = 'created'; await flushPromises()
  resolveList([{ id: 'old', name: '旧账号', game: '代号鸢' }]); await flushPromises()
  expect(wrapper.get('.game-account-summary').text()).toContain('如鸢·新创建')
  expect(wrapper.get('.game-account-summary').text()).not.toContain('旧账号')
  expect(wrapper.get('.game-account-summary').attributes('aria-busy')).toBe('false')
  wrapper.unmount()
})

it.each(['identity', 'roundtrip', 'unmount'])('列表请求期间 %s 变化，旧响应不修改当前账号', async change => {
  let resolveList
  listAccounts.mockImplementationOnce(() => new Promise(resolve => { resolveList = resolve }))
  const wrapper = render(); await flushPromises()
  if (change === 'unmount') wrapper.unmount()
  else {
    listAccounts.mockResolvedValue([])
    auth.userInfo = { id: 'user-b' }
    if (change === 'roundtrip') auth.userInfo = { id: 'user-a' }
    await flushPromises()
  }
  activeAccount.set('current-context'); activeAccount.set.mockClear(); activeAccount.syncAccounts.mockClear()
  resolveList([{ id: 'stale', name: '旧账号', game: '代号鸢' }]); await flushPromises()
  expect(activeAccount.set).not.toHaveBeenCalled()
  expect(activeAccount.syncAccounts).not.toHaveBeenCalled()
  expect(activeAccount.id).toBe('current-context')
})


it.each([390, 1440])('连接草稿在%s起步跨断点保持账号、权限、备注与焦点', async width => {
  const originalWidth = window.innerWidth
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }, { id: 'acc-b', name: '小号', game: '如鸢' }])
  getOpenApiPermissions.mockResolvedValue([{ scope: 'inventory:write', description: '上传库存' }])
  const wrapper = render({ attachTo: document.body }); await flushPromises()
  try {
    await openApi(wrapper)
    const panel = modal().element
    await modal().get('select').setValue('acc-b')
    await modal().get('input[type="checkbox"]').setValue(true)
    await modal().get('.cd-input').setValue('跨布局未保存连接')
    const input = modal().get('.cd-input').element
    input.focus()
    const accountReads = listAccounts.mock.calls.length
    const tokenReads = getOpenApiTokens.mock.calls.length
    for (const nextWidth of [640, 641, 767, 768, 820, 821, 1080, 1081, width]) {
      Object.defineProperty(window, 'innerWidth', { configurable: true, value: nextWidth })
      window.dispatchEvent(new Event('resize')); await flushPromises()
      expect(modal().get('.cd-input').element).toBe(input)
      expect(input.value).toBe('跨布局未保存连接')
      expect(document.activeElement).toBe(input)
      expect(modal().get('select').element.value).toBe('acc-b')
      expect(modal().get('input[type="checkbox"]').element.checked).toBe(true)
      expect(modal().element).toBe(panel)
      expect(body.findAll('.profile-connect-mask form')).toHaveLength(1)
    }
    expect(listAccounts).toHaveBeenCalledTimes(accountReads)
    expect(getOpenApiTokens).toHaveBeenCalledTimes(tokenReads)
    expect(generateOpenApiToken).not.toHaveBeenCalled()
    expect(updateOpenApiTokenScopes).not.toHaveBeenCalled()
  } finally {
    wrapper.unmount()
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: originalWidth })
  }
})

it('页头快捷切换更新默认连接目标，但保留手动绑定且不筛掉已有连接', async () => {
  listAccounts.mockResolvedValue([{ id: 'acc-a', name: '大号', game: '代号鸢' }, { id: 'acc-b', name: '小号', game: '如鸢' }])
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() }))
  const wrapper = render(); await flushPromises()
  await wrapper.get('.context-selector').trigger('click'); await flushPromises()
  document.querySelector('[data-account-id="acc-b"]').click(); await flushPromises()
  expect(activeAccount.id).toBe('acc-b')
  await openMaa(wrapper)
  expect(modal().get('select').element.value).toBe('acc-b')
  expect(wrapper.get('.dev-details .sub-account').text()).toBe(token.remark)
  await modal().get('select').setValue('acc-a')
  activeAccount.id = 'acc-a'; await flushPromises()
  activeAccount.id = 'acc-b'; await flushPromises()
  expect(modal().get('select').element.value).toBe('acc-a')
  expect(generateOpenApiToken).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('站点关闭时保留撤销和预设单项缩权，不再允许复制或创建', async () => {
  allowed.mockReturnValue(false)
  getOpenApiPermissions.mockResolvedValue([{ scope: 'inventory:read' }, { scope: 'inventory:write' }])
  getOpenApiTokens.mockResolvedValue([{ ...token, preset_kind: 'YUANASSIST', scopes: ['inventory:read'],
    granted_scopes: ['inventory:read', 'recruitment:sync:write'], stored_scopes: ['inventory:read'] }])
  const wrapper = render()
  await flushPromises()
  expect(wrapper.find('.btn-create-api').exists()).toBe(false)
  expect(wrapper.find('.btn-copy').exists()).toBe(false)
  expect(wrapper.find('.btn-stop').exists()).toBe(true)
  await wrapper.get('.btn-edit-scopes').trigger('click')
  await flushPromises()
  expect(modal().find('input[value="inventory:write"]').exists()).toBe(false)
  await modal().get('input[value="recruitment:sync:write"]').setValue(false)
  await modal().get('form').trigger('submit')
  await flushPromises()
  expect(updateOpenApiTokenScopes).toHaveBeenCalledWith('tok-a', {
    version: 'v1', expectedUserId: 'user-a', grant: [], revoke: ['recruitment:sync:write']
  })
  wrapper.unmount()
})

it('暂停上传保留已核实历史，其他档案的迟到结果不显示为同步成功', async () => {
  allowed.mockImplementation(key => key !== 'dataSync')
  getOpenApiTokens.mockResolvedValue([{ ...token, scopes: ['inventory:write'] }])
  const receipt = { connection_id: 'tok-a', account_id: 'acc-a', record_id: 'one', synced: true, synced_at: '2026-01-01T12:30:00Z' }
  getConnectionFirstSync.mockResolvedValueOnce(receipt).mockResolvedValueOnce({ ...receipt, account_id: 'acc-b' })
  const wrapper = render()
  await flushPromises()
  const row = wrapper.get('.sub-row')
  const verify = row.get('.sub-meta-line .btn-text-muted')
  await verify.trigger('click')
  await flushPromises()
  expect(getConnectionFirstSync).toHaveBeenCalledWith('tok-a', 'user-a')
  expect(row.text()).toContain('首次同步于')
  expect(row.text()).toContain('上传已暂停')
  await verify.trigger('click')
  await flushPromises()
  expect(row.text()).not.toContain('首次同步于')
  expect(row.text()).toContain('暂时无法确认同步记录')
  wrapper.unmount()
})
