import { expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import BaseHarvestReport from '../src/components/inventory/BaseHarvestReport.vue'
import { baseHarvest } from '../src/components/inventory/inventoryLedger.js'

it('据点报表的洛阳总价值和每小时收益排除月卡白金币及茱萸', () => {
  const reward = (channel, coin, fruit) => ({
    record_id: channel, entity_type: 'item', record_type: 'reward_delta', acquisition_channel: channel,
    effective_at: '2026-09-30T12:00:00+08:00',
    entries: [{ id: 'baijinbi', count: coin }, { id: 'zhuyu', count: fruit }],
  })
  const base = baseHarvest([
    { ...reward('派遣-洛阳', 20, 1), stamina_cost: 18 },
    reward('月卡奖励', 60, 2),
  ], ['2026-09-30'], [])
  const wrapper = mount(BaseHarvestReport, { props: { base } })
  const value = wrapper.get('[aria-label="据点派遣核心收益"] .sh-kpi-cell')
  expect(value.get('strong').text()).toBe('70')
  expect(value.get('b').text()).toBe('35.0')
})
