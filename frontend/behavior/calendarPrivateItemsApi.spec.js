import { calendarOrigin } from '../src/api/calendarOrigin.js'
import { CALENDAR_PRIVATE_ITEMS_UPDATED } from '../src/data/calendarPrivateItems.js'
import { beforeEach, expect, it, vi } from 'vitest'
import { request } from '../src/api/request.js'
import { createCalendarPrivateItem, deleteCalendarPrivateItem, getCalendarPrivateItem, listCalendarPrivateItems, updateCalendarPrivateItem } from '../src/api/calendarPrivateItems.js'
vi.mock('../src/api/request.js', () => ({ request: vi.fn() }))
vi.mock('../src/store/auth.js', () => ({ auth: { userInfo: { id: 'new-user' } } }))
const headers = { 'X-Calendar-Origin': calendarOrigin }
beforeEach(() => vi.clearAllMocks())
it('every private request binds the original user and account; only update and delete carry CAS', async () => {
  const body = { account_id: 'a', title: '领取奖励', start_date: '2026-10-15', end_date: '2026-10-20', time: '09:00', note: '' }
  const onRevalidated = vi.fn()
  await listCalendarPrivateItems({ account_id: 'a', from: '2026-10-01', to: '2026-10-31' }, 'owner', onRevalidated)
  expect(request.mock.lastCall).toEqual(['/v1/activity-calendar/private-items?account_id=a&from=2026-10-01&to=2026-10-31', { auth: true, expectedUserId: 'owner', onRevalidated, fresh: false }])
  const source = {}
  const notification = vi.spyOn(window, 'dispatchEvent')
  request.mockResolvedValueOnce({ id: 'pci_one', version: 0 })
  await createCalendarPrivateItem(body, 'owner', source)
  const updates = notification.mock.calls.filter(([event]) => event.type === CALENDAR_PRIVATE_ITEMS_UPDATED)
  expect(updates.map(([event]) => event.detail)).toEqual([{ userId: 'owner', accountId: 'a', source }])
  expect(updates[0][0].detail.source).toBe(source)
  expect(request.mock.lastCall).toEqual(['/v1/activity-calendar/private-items', { auth: true, expectedUserId: 'owner', headers, method: 'POST', body }])
  await getCalendarPrivateItem('pci_a/b', 'a', 'owner')
  expect(request.mock.lastCall).toEqual(['/v1/activity-calendar/private-items/pci_a%2Fb?account_id=a', { auth: true, expectedUserId: 'owner', fresh: true }])
  await updateCalendarPrivateItem('pci_one', { ...body, expected_version: 2 }, 'owner')
  expect(request.mock.lastCall).toEqual(['/v1/activity-calendar/private-items/pci_one', { auth: true, expectedUserId: 'owner', headers, method: 'PUT', body: { ...body, expected_version: 2 } }])
  await deleteCalendarPrivateItem('pci_one', 'a', 3, 'owner')
  expect(request.mock.lastCall).toEqual(['/v1/activity-calendar/private-items/pci_one?account_id=a&expected_version=3', { auth: true, expectedUserId: 'owner', headers, method: 'DELETE' }])
  expect(request.mock.calls.every(([url]) => !url.includes('/subscriptions'))).toBe(true)
})
it('one-period deletion binds the series id, date, original user and CAS', async () => {
  await deleteCalendarPrivateItem('pci_series', 'a', 4, 'owner', '2026-11-01')
  expect(request.mock.lastCall).toEqual(['/v1/activity-calendar/private-items/pci_series?account_id=a&expected_version=4&occurrence_date=2026-11-01', { auth: true, expectedUserId: 'owner', headers, method: 'DELETE' }])
})
