import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { parse, compileScript } from '@vue/compiler-sfc'
import { JSDOM } from 'jsdom'
import { plannerProgressRows, settlePlannerDay, createSpend } from '../src/data/cultivationPlanner.js'

const dom = new JSDOM('<!doctype html><html><body></body></html>')
for (const key of ['window', 'document', 'Element', 'HTMLElement', 'SVGElement', 'Node']) globalThis[key] = dom.window[key]
const { createSSRApp } = await import('vue')
const { renderToString } = await import('vue/server-renderer')
const { mount } = await import('@vue/test-utils')

const file = new URL('../src/components/operator/CultivationProgress.vue', import.meta.url)
const { descriptor } = parse(readFileSync(file, 'utf8'))
const compiled = compileScript(descriptor, { id: 'planner-progress-test', inlineTemplate: true })
const source = compiled.content
  .replace('../../store/itemCatalog.js', new URL('../../store/itemCatalog.js', file).href)
  .replaceAll(/from (["'])vue\1/g, 'from ' + JSON.stringify(import.meta.resolve('vue')))
const { default: Progress } = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'))

test('培养推进只展示材料名称、满足进度和当日产出，不展示明细', async () => {
  const initial = { a: { shuijing: 10, xinghanjing: 1 } }
  const day = { start: initial, ...settlePlannerDay(initial, { gains: [{ id: 'natural', kind: 'energy', value: 408 }], spends: [createSpend('yinyang', { stageLevel: 12 })] }) }
  const rows = plannerProgressRows(initial, initial, day).map(row => ({ ...row, name: row.id }))
  const html = await renderToString(createSSRApp(Progress, { rows, dateLabel: '9月12日' }))
  assert.match(html, /class="resource-list"/)
  assert.equal((html.match(/<article class="resource(?: complete)?"/g) || []).length, 2)
  assert.match(html, /产出.*\+60/)
  assert.match(html, /还差 <b>0/)
  assert.match(html, /aria-valuenow="100"/)
  assert.doesNotMatch(html, /resource-detail|起点库存|目标需要|当日补缺|当日富余|日末还差/)
  assert.equal(rows[0].used, 10)
  assert.equal(rows[0].surplus, 50)
  assert.doesNotMatch(html, /<header|<footer|class="source-list"|class="coverage"|class="toggle"/)
})

test('零产出材料保留进度，超过六项可展开，切换日期不重置展开状态', async () => {
  const initial = { a: { shuijing: 10, xinghanjing: 1 } }
  const day = { start: initial, ...settlePlannerDay(initial, { gains: [], spends: [] }) }
  const rows = plannerProgressRows(initial, initial, day).map(row => ({ ...row, name: row.id }))
  const wrapper = mount(Progress, { props: { rows, today: true } })
  try {
    assert.equal(wrapper.find('.materials-toggle').exists(), false)
    assert.equal(wrapper.findAll('.resource').length, 2)
    assert.equal(wrapper.findAll('.resource-summary strong').every(item => item.text() === '+0'), true)
    assert.equal(wrapper.findAll('[role="progressbar"]').length, 2)
    assert.equal(wrapper.findAll('[role="progressbar"]').every(item => item.attributes('aria-valuenow') === '0'), true)
    assert.equal(wrapper.find('.material-legend').exists(), true)
    const more = Array.from({ length: 7 }, (_, i) => ({ ...rows[0], id: String(i), name: '材料' + i }))
    await wrapper.setProps({ rows: more })
    assert.equal(wrapper.findAll('.resource').length, 6)
    const toggle = wrapper.get('.materials-toggle')
    assert.equal(toggle.attributes('aria-expanded'), 'false')
    await toggle.trigger('click')
    await wrapper.setProps({ today: false, rows: [...more] })
    assert.equal(toggle.attributes('aria-expanded'), 'true')
    assert.deepEqual(wrapper.findAll('.resource-title > b').map(item => item.text()), more.map(item => item.name))
    await toggle.trigger('click')
    assert.equal(toggle.attributes('aria-expanded'), 'false')
    assert.equal(wrapper.findAll('.resource').length, 6)
  } finally { wrapper.unmount() }
})

test('展示起点已满、当日补满、尚缺材料和伴随掉落', async () => {
  const rows = [
    { id: 'old', name: '起点已满', required: 10, startRemaining: 0, remaining: 0, used: 0, produced: 5, percent: 100 },
    { id: 'today', name: '当日补满', required: 10, startRemaining: 10, remaining: 0, used: 10, produced: 10, percent: 100, icon: '/inventory-icons/items/shuijing.webp' },
    { id: 'almost', name: '尚缺一点', required: 10000, startRemaining: 1, remaining: 1, used: 0, produced: 0, percent: 99 },
    { id: 'side', name: '伴随掉落', required: 0, startRemaining: 0, remaining: 0, produced: 45, percent: null }
  ]
  const html = await renderToString(createSSRApp(Progress, { rows }))
  assert.match(html, /inventory-icons\/items\/shuijing.webp/)
  const wrapper = mount(Progress, { props: { rows } })
  try {
    assert.deepEqual(wrapper.findAll('.resource-title > b').map(item => item.text()), rows.map(item => item.name))
    assert.equal(wrapper.findAll('.resource.complete').length, 2)
    assert.equal(wrapper.findAll('.resource-summary')[2].get('b').text(), '1')
    assert.equal(wrapper.findAll('.resource-percent')[3].text(), '伴随产出')
    assert.equal(wrapper.find('.materials-toggle').exists(), false)
  } finally { wrapper.unmount() }
})
