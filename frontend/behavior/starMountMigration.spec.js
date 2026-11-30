import { expect, it, vi } from 'vitest'
import { flushPromises, shallowMount } from '@vue/test-utils'
import StarPage from '../src/pages/star/index.vue'
import { activeAccount } from '../src/store/activeAccount.js'
import { listAccounts } from '../src/api/accounts.js'
import { getCurrentStarState } from '../src/api/starState.js'
import { loadEmbedModule } from '../src/pages/star/embedResources.js'
import { migrateLegacyYuanStarHostAccount } from '../src/pages/star/legacyHostAccountMigration.js'

vi.mock('vue-router', async original => ({ ...await original(), onBeforeRouteLeave: vi.fn() }))
vi.mock('../src/store/auth.js', () => ({ auth: { isLoggedIn: true, userInfo: { id: 'owner' } } }))
vi.mock('../src/api/accounts.js', () => ({ listAccounts: vi.fn() }))
vi.mock('../src/api/starState.js', async original => ({ ...await original(), getCurrentStarState: vi.fn() }))
vi.mock('../src/pages/star/embedResources.js', () => ({ loadEmbedModule: vi.fn() }))
vi.mock('../src/pages/star/legacyHostAccountMigration.js', () => ({ migrateLegacyYuanStarHostAccount: vi.fn() }))

it('星石初次挂载只检查一次迁移，切号重新检查，云读取等待账号就绪', async () => {
  activeAccount.set('a')
  listAccounts.mockResolvedValue([{ id: 'a', name: 'A', game: '如鸢' }, { id: 'b', name: 'B', game: '如鸢' }])
  const snapshot = { inventory: [], planTargets: {}, bag: { currentCount: null, capacity: null }, experience: { orange: null, purple: null, white: null } }
  getCurrentStarState.mockResolvedValue({ ...snapshot, generation: 0, revision: 0 })
  let ready
  const handle = {
    setHostAccount: vi.fn().mockReturnValueOnce(new Promise(resolve => { ready = resolve })),
    setActiveTab: vi.fn(), getCloudBusinessSnapshot: () => snapshot, dispose: vi.fn()
  }
  loadEmbedModule.mockResolvedValue({ mountYuanStar: () => handle })
  const wrapper = shallowMount(StarPage, { global: { stubs: { RouterLink: true } } })
  await flushPromises()
  expect(migrateLegacyYuanStarHostAccount.mock.calls.map(([host]) => host.accountId)).toEqual(['a'])
  expect(handle.setHostAccount).toHaveBeenCalledWith(expect.objectContaining({ accountId: 'a' }))
  expect(getCurrentStarState).not.toHaveBeenCalled()
  ready(); await flushPromises()
  activeAccount.set('b'); await flushPromises()
  expect(migrateLegacyYuanStarHostAccount.mock.calls.map(([host]) => host.accountId)).toEqual(['a', 'b'])
  expect(getCurrentStarState.mock.calls.map(([id]) => id)).toEqual(['a', 'b'])
  wrapper.unmount()
})
