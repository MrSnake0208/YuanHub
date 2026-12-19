import { expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { renderDesktopCart, addFirst } from '../test-support/cartWorkspace.js'
import { ledgerFixture } from '../test-support/ledgerCatalog.js'
import { campaignEnds } from '../src/data/rewards.js'

vi.mock('../src/api/ledgerCatalog.js', () => ({ getLedgerCatalog: vi.fn(async () => { const data = ledgerFixture(); data.campaigns = [{ ...data.campaigns[0], starts_at: '2026-04-01T00:00:00Z', ends_at: campaignEnds.track1 }]; return data }) }))

vi.mock('../src/store/auth.js', () => ({ auth: { isLoggedIn: false } }))

it('活动到期后显示结束态且不再提示下一档可领取', async () => {
  vi.useFakeTimers()
  vi.setSystemTime(Date.parse(campaignEnds.track1) - 1000)
  const wrapper = renderDesktopCart()
  await flushPromises()
  await addFirst(wrapper)
  await wrapper.get('.wb-goal.is-active').trigger('click')
  expect(wrapper.get('.wb-camp-tag.is-live').text()).toBe('进行中')
  expect(wrapper.get('.wb-tier-row.is-next .wb-tier-state').text()).toBe('差40')
  expect(wrapper.get('.wb-camp-block .wb-hist-note').text()).toContain('剩余:')
  vi.advanceTimersByTime(1000)
  await flushPromises()
  await wrapper.get('.wb-goal.is-inactive').trigger('click')
  expect(wrapper.get('.wb-hist-badge').text()).toBe('活动已结束')
  expect(wrapper.get('.wb-tiers-pane').text()).not.toContain('剩余:')
  expect(wrapper.find('.wb-goal.is-active').exists()).toBe(false)
  expect(wrapper.find('.wb-tier-row.is-next').exists()).toBe(false)
  expect(wrapper.find('.mobile-bar-goal').exists()).toBe(false)
  await wrapper.get('.wb-hist-summary').trigger('click')
  expect(wrapper.get('.wb-hist-body').text()).toContain('不代表当前可领取奖励')
})
