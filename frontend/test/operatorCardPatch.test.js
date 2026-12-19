import test from 'node:test'
import assert from 'node:assert/strict'
import { buildOperatorCardPatch } from '../src/components/operator/operatorCardPatch.js'

function cardSnapshot() {
  return {
    entry: {
      id: 'op', name: '测试密探', rarity: 4, starLevel: 8,
      huaji: { owned: true, stage: 8, awakened: false },
      combatStats: { oddities: {
        attack: { current: 10, max: 300 }, hp: { current: 20, max: 1560 }, special: { current: 3.2, max: 9 },
      } },
    },
    growth: {
      revision: 3, level: 90, levelBreakthroughStage: null, elite: 15, star: 8, awakened: false,
      discLoadouts: [
        { id: 'disc_1', discNames: ['新命盘甲'], status: 'reroll', targetDiscNames: ['目标'] },
        { id: 'disc_2', discNames: ['新命盘乙'] },
      ],
      starStones: [{ type: 'main', name: '新星石', level: 10 }, { type: 'stone2', name: '', level: 0 }],
    },
    combat: { attack: null, hp: null, oddityAttack: 10, oddityHp: 20 },
    baseline: { attack: null, hp: null },
    stones: { main: { name: '新星石', level: 10, quality: 'orange', breakthroughStage: 1 } },
  }
}

test('单卡修正只提交养成字段，保留双命盘和第三项奇闻，不重写化极或扣库存', () => {
  const snapshot = cardSnapshot()
  snapshot.combat.oddityAttack = 300
  const before = structuredClone(snapshot)
  assert.deepEqual(buildOperatorCardPatch(snapshot), {
    error: '',
    patch: {
      expected_revision: 3, reason: 'manual_correction', level: 90, level_breakthrough_stage: 8, elite: 15,
      disc_loadouts: [
        { id: 'disc_1', name: '新命盘甲', discs: [{ ot_name: '新命盘甲' }], status: 'reroll', target_discs: [{ ot_name: '目标' }] },
        { id: 'disc_2', name: '新命盘乙', discs: [{ ot_name: '新命盘乙' }], status: 'unmarked', target_discs: [] },
      ],
      star_stones: [{ type: 'main', name: '新星石', level: 10 }],
      combat_stats: {
        manual_attack: null, manual_hp: null, display_mode: { attack: null, hp: null },
        oddities: { attack: { current: 300 }, hp: { current: 20 }, special: { current: 3.2 } },
      },
    },
  })
  assert.deepEqual(snapshot, before)
})

test('攻击和生命奇闻按顺序校验，失败不给出可提交正文', () => {
  for (const [attack, hp, error] of [
    [0.5, 0.5, '攻击力奇闻必须填写整数'],
    [10, 0.5, '生命值奇闻必须填写整数'],
    [null, 20, '攻击力奇闻请填写有效数值'],
    [10, -1, '生命值奇闻需为非负数'],
    [301, 20, '攻击力奇闻不能超过公共图鉴上限 300'],
    [10, 1561, '生命值奇闻不能超过公共图鉴上限 1560'],
  ]) {
    const snapshot = cardSnapshot()
    snapshot.combat.oddityAttack = attack
    snapshot.combat.oddityHp = hp
    assert.deepEqual(buildOperatorCardPatch(snapshot), { error, patch: null })
  }
})

test('手填攻击与自动生命独立，观测签名使用已确认的等级与星石突破', () => {
  const snapshot = cardSnapshot()
  snapshot.growth.levelBreakthroughStage = 9
  snapshot.baseline.attack = 9000
  snapshot.combat.attack = 9500
  for (const hp of [null, 'auto']) {
    snapshot.growth.modes = { attack: 'manual', hp }
    const { patch } = buildOperatorCardPatch(snapshot)
    const stats = patch.combat_stats
    assert.equal(stats.manual_attack, 9500)
    assert.equal(stats.manual_hp, null)
    assert.deepEqual(stats.display_mode, { attack: 'manual', hp })
    assert.equal(stats.source, 'manual')
    const signature = stats.combat_input_signature
    assert.deepEqual(JSON.parse(signature), {
      operatorName: '测试密探', level: 90, levelBreakthroughStage: 9, elite: 15, starLevel: 8,
      huaji: snapshot.entry.huaji, stones: [['main', '新星石', 10, 'orange', 1]],
      oddities: [['attack', 10], ['hp', 20], ['special', 3.2]], curios: [],
    })
    assert.deepEqual(stats.observed_inputs, {
      level: 90, level_breakthrough_stage: 9, elite: 15, star_level: 8, huaji: snapshot.entry.huaji,
      oddities_signature: signature, equipped_star_stones_signature: signature,
    })
  }
})

test('只改生命也记录手填，攻击保留自动模式和旧手填值，第三项奇闻按上限提交', () => {
  const snapshot = cardSnapshot()
  snapshot.growth.modes = { attack: 'auto', hp: 'manual' }
  snapshot.baseline.attack = 111
  snapshot.combat.attack = 111
  snapshot.combat.hp = 1111
  snapshot.entry.combatStats.oddities.special.max = 3
  const { patch } = buildOperatorCardPatch(snapshot)
  const stats = patch.combat_stats
  assert.equal(stats.manual_attack, 111)
  assert.equal(stats.manual_hp, 1111)
  assert.deepEqual(stats.display_mode, { attack: 'auto', hp: 'manual' })
  assert.equal(stats.source, 'manual')
  assert.equal(stats.oddities.special.current, 3)
  assert.equal(snapshot.entry.combatStats.oddities.special.current, 3.2)
})

test('满级满修为确认觉醒，原手填未改或全部清空时不重签观测', () => {
  const snapshot = cardSnapshot()
  Object.assign(snapshot.growth, { level: 100, elite: 17, star: 25, awakened: true })
  snapshot.baseline.attack = 1000
  for (const attack of [1000, null]) {
    snapshot.combat.attack = attack
    const { patch } = buildOperatorCardPatch(snapshot)
    assert.equal(patch.level, 100)
    assert.equal(patch.elite, 17)
    assert.equal(patch.level_breakthrough_stage, 9)
    assert.deepEqual(patch.huaji, { owned: true, stage: 25, awakened: true })
    assert.ok(!('star_level' in patch))
    assert.equal(patch.combat_stats.manual_attack, attack)
    for (const key of ['source', 'observed_inputs', 'combat_input_signature']) {
      assert.ok(!(key in patch.combat_stats))
    }
  }
})

test('SP 调整到三星不覆盖历史觉醒，改为未拥有时觉醒为空', () => {
  const snapshot = cardSnapshot()
  Object.assign(snapshot.entry, { rarity: 5, spOf: 'base', huaji: { owned: true, stage: 7, awakened: true } })
  Object.assign(snapshot.growth, { star: 3, awakened: true })
  assert.deepEqual(buildOperatorCardPatch(snapshot).patch.huaji, { owned: true, stage: 13 })
  assert.equal(snapshot.entry.huaji.awakened, true)
  snapshot.growth.star = 0
  snapshot.growth.awakened = null
  assert.deepEqual(buildOperatorCardPatch(snapshot).patch.huaji, { owned: false, stage: 0, awakened: null })
})
