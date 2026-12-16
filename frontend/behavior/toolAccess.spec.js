import { expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { allowsTools, showToolEntry } from '../src/config/toolAccess.js'
import { accountChoices } from '../src/store/accountChoices.js'
import { getTrainingRun, resolveTrainingBatch } from '../src/api/operatorTrainingRun.js'
import OperatorTrainingRunControls from '../src/components/operator/OperatorTrainingRunControls.vue'

vi.mock('../src/config/instanceFeatures.js', () => ({ instanceAllows: () => true }))
vi.mock('../src/store/auth.js', () => ({ auth: { userInfo: { id: 'owner' } } }))
vi.mock('../src/store/accountChoices.js', () => ({ accountChoices: { value: null } }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn(async () => true) } }))
vi.mock('../src/api/operatorTrainingRun.js', () => ({ getTrainingRun: vi.fn(), resolveTrainingBatch: vi.fn() }))
vi.mock('../src/api/openApi.js', () => ({ getOpenApiTokens: vi.fn() }))

it('cannot use a previous owner, a missing confirmation or a pending tools review', () => {
  const state = { restricted: false, review: [] }
  accountChoices.value = null
  expect(showToolEntry()).toBe(true)
  expect(allowsTools()).toBe(false)
  for (const value of [null, { owner: 'other', state }, { owner: 'owner', error: true },
    { owner: 'owner', state: { ...state, review: ['tools'] } }, { owner: 'owner', state: { ...state, restricted: true } }]) {
    accountChoices.value = value
    expect(allowsTools()).toBe(false)
  }
  accountChoices.value = { owner: 'owner', state }
  expect(allowsTools()).toBe(true)
})

it('pending review keeps a player settlement without creation or implicit full completion', async () => {
  accountChoices.value = { owner: 'owner', state: { restricted: true, review: [] } }
  const run = { plan_name: 'plan', status: 'active', entries: [{ completed_runs: 0, planned_runs: 4 }],
    open_batch: { status: 'uncertain', execution_id: 'batch', group_id: 'experience', stage_level: 1, runs: 4 } }
  getTrainingRun.mockResolvedValue({ account_id: 'a', run })
  resolveTrainingBatch.mockResolvedValue({ account_id: 'a', run: { ...run, status: 'cancelled', open_batch: null },
    last_result: { status: 'completed', actual_runs: 2 } })
  const wrapper = mount(OperatorTrainingRunControls, { props: { accountId: 'a', active: true, reviewOnly: true } })
  await flushPromises()
  expect(wrapper.find('select').exists()).toBe(false)
  expect(wrapper.get('.resolution input').element.value).toBe('')
  expect(wrapper.get('.resolution button').element.disabled).toBe(true)
  await wrapper.get('.resolution input').setValue(2)
  await wrapper.get('.resolution button').trigger('click')
  await flushPromises()
  expect(resolveTrainingBatch).toHaveBeenCalledWith('a', 'batch', 2)
  expect(wrapper.find('.resolution').exists()).toBe(false)
  expect(wrapper.text()).toContain('上次已记录 2 次')
})
