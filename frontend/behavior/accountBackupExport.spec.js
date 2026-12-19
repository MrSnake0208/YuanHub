import { expect, it, vi } from 'vitest'
import { flushPromises, shallowMount } from '@vue/test-utils'
import AccountBackupCard from '../src/components/account/AccountBackupCard.vue'
import { request } from '../src/api/request.js'
import { activeAccount } from '../src/store/activeAccount.js'
import { downloadBlob } from '../src/utils/downloadFile.js'

vi.mock('vue-router', () => ({ useRoute: () => ({}) }))
vi.mock('../src/store/auth.js', () => ({ auth: { isLoggedIn: true, userInfo: { id: 'owner' }, accessToken: 'fixture' } }))
vi.mock('../src/api/request.js', async original => ({ ...await original(), request: vi.fn() }))
vi.mock('../src/utils/downloadFile.js', () => ({ downloadBlob: vi.fn() }))

it('全部模块读取失败可以重试，部分成功才下载并列出缺项', async () => {
  activeAccount.set('main')
  request.mockRejectedValue(new Error('断网'))
  const wrapper = shallowMount(AccountBackupCard, { props: { account: { id: 'main', name: '大号', game: '如鸢' } } })
  const backup = wrapper.get('button.btn-backup-export')
  await backup.trigger('click'); await flushPromises()
  expect(downloadBlob).not.toHaveBeenCalled()
  expect(wrapper.get('[role="alert"]').text()).toContain('重试')
  expect(backup.text()).toBe('重试备份')
  expect(backup.element.disabled).toBe(false)
  request.mockResolvedValueOnce({ format: 'myshare-operator-exchange', version: 5, records: [] })
  await backup.trigger('click'); await flushPromises()
  expect(downloadBlob).toHaveBeenCalledTimes(1)
  expect(wrapper.get('[role="status"]').text()).toContain('已包含：密探')
  expect(wrapper.get('[role="status"]').text()).toContain('库存（暂时读取失败')
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)
})
