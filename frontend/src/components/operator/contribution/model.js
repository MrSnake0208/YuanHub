// 采集清单：一位可觉醒普通密探 154 项（等级 100 + 突破 9 + 修为 16 + 化极 24 + 升星觉醒 5）
const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i)
const STARS = ['一', '二', '三', '四']

export const GROUPS = [
  {
    key: 'level',
    label: '等级',
    sub: '1→100 级，第 1 格是初始面板',
    cols: 10,
    items: range(1, 100).map((n) => ({ id: `level-${n}`, n, short: `${n}`, label: n === 1 ? '初始面板（1 级）' : `${n} 级面板` }))
  },
  {
    key: 'break',
    label: '等级突破',
    sub: '每到整十级、突破前的预览',
    cols: 9,
    items: range(1, 9).map((i) => ({ id: `break-${i * 10}`, n: i * 10, short: `${i * 10}`, label: `${i * 10} 级突破预览` }))
  },
  {
    key: 'xiuwei',
    label: '修为',
    sub: '100 级时逐阶修炼 +2→+17',
    cols: 8,
    items: range(2, 17).map((n) => ({ id: `xiuwei-${n}`, n, short: `+${n}`, label: `修为 +${n}` }))
  },
  {
    key: 'huaji',
    label: '化极',
    sub: '每排先拍节点说明，再逐个点亮',
    cols: 6,
    items: STARS.flatMap((s, row) => [
      { id: `huaji-${row + 1}-0`, n: row * 6, short: '说明', label: `${s}星整排节点说明` },
      ...range(1, 5).map((k) => ({ id: `huaji-${row + 1}-${k}`, n: row * 6 + k, short: `${k}`, label: `${s}星第 ${k} 个节点` }))
    ])
  },
  {
    key: 'star',
    label: '升星与觉醒',
    sub: '升整星和觉醒前后的面板',
    cols: 5,
    items: [...range(2, 5).map((n) => ({ id: `star-${n}`, n, short: `${n}星`, label: `升到${STARS[n - 1] || '五'}星` })), { id: 'star-awake', n: 6, short: '觉醒', label: '觉醒' }]
  }
]

const currentGroup = {
  key: 'current',
  label: '当前面板实拍',
  sub: '按现在的养成截下等级、生命和攻击',
  cols: 3,
  items: [
    ...range(13, 19).map(stage => currentTarget('high', stage)),
    ...[1, 7, 13, 19].map(stage => currentTarget('max', stage))
  ]
}
GROUPS.push(currentGroup)

function currentTarget(preset, stage) {
  const star = STARS[Math.floor((stage - 1) / 6)]
  const node = (stage - 1) % 6
  const starLabel = `${star}星`
  const short = preset === 'max' ? `满级 · ${starLabel}` : node ? `${starLabel} · ${node}` : starLabel
  return {
    id: `current-${preset}-${stage}`,
    stage,
    short,
    label: preset === 'max' ? `100 级 · +17 · ${starLabel}` : node ? `化极${starLabel}第 ${node} 个节点` : `化极${starLabel}`,
    fullGrowth: preset === 'max'
  }
}

export const TARGETS = Object.fromEntries(GROUPS.flatMap(group => group.items.map(item => [item.id, { ...item, group: group.key }])))
export const PRESETS = [
  { id: 'full', label: '完整清单（154 项）' },
  { id: 'high', label: '高星级（7 项）' },
  { id: 'max', label: '满级满修为（4 项）' },
  { id: 'custom', label: '自定义' }
]
export const GAMES = ['代号鸢', '如鸢']

export function presetTargets(preset) {
  if (preset === 'full') return Object.values(TARGETS).filter(item => item.group !== 'current').map(item => item.id)
  return currentGroup.items.filter(item => item.id.startsWith(`current-${preset}-`)).map(item => item.id)
}

export const FILLED = ['staff', 'player', 'mine']
export const isFilled = (state) => FILLED.includes(state)

export const countDone = (items) => items.filter((it) => isFilled(it.state)).length

// 这一项需要的游戏状态（不依赖玩家记录）
export function requirementOf(item) {
  switch (item.group) {
    case 'current': return item.label
    case 'level': return item.n === 1 ? '刚获得、1 级' : `Lv.${item.n - 1}（拍升级预览右列）或 Lv.${item.n}（拍当前面板）`
    case 'break': return `${item.n}/${item.n}，到了 ${item.n} 级但还没突破`
    case 'xiuwei': return `100 级、修为 +${item.n - 1}，还没修炼到 +${item.n}`
    case 'huaji': return item.short === '说明' ? '点亮这一排之前' : '点亮这个节点的前后'
    default: return '升星或觉醒之前'
  }
}

// 拍法：三步以内
export function stepsOf(item, name) {
  switch (item.group) {
    case 'current':
      return ['打开密探的养成界面。', '截下当前面板，等级、生命和攻击都要入镜。', '提交前核对这次拍摄的养成状态。']
    case 'level':
      if (item.n === 1) return [`打开${name}的养成界面。`, '截下初始面板，等级、生命和攻击都要入镜。']
      return [`在${name}的养成界面点「升级」，看 Lv.${item.n - 1} → Lv.${item.n} 的预览。`, '拍预览时，两列的生命和攻击都要入镜。', `已经到了 ${item.n} 级，可以直接拍当前面板，带上等级、生命和攻击。`]
    case 'break':
      return [`在${name}的养成界面点「升级」。`, `截图里要有「突破等级上限 ${item.n + 10}」，以及突破前、突破后两列的生命和攻击。`, '拍完就可以返回，不用真的突破。']
    case 'xiuwei':
      return ['打开修为界面的修炼预览。', `截图里要有 +${item.n - 1} → +${item.n} 前后两列的生命和攻击。`, '修炼后再拍一张实际面板更好，可以一起提交。']
    case 'huaji':
      return item.short === '说明'
        ? ['打开化极界面，停在这一排。', '五个节点的文字说明都要入镜。', '拍完再开始点亮。']
        : ['点亮前先拍一张面板。', '点亮后再拍一张实际的生命和攻击。', '两张一起提交。']
    default:
      return ['升星或觉醒前拍一张面板。', '完成后再拍一张。', '两张一起提交。']
  }
}

const emptyStones = { label: '主辅星全空', hint: '卸下全部星石' }
const noButterflies = { label: '攻击蝶、生命蝶为 0', hint: '没有喂过蝶' }
const noNodes = { label: '一星零节点', hint: '化极一个都没点' }

export function conditionsOf(item) {
  const panel = [emptyStones, noButterflies]
  if (item.group === 'current') return panel
  if (item.group === 'xiuwei') return [{ label: '100 级', hint: '等级已升满' }, noNodes, ...panel]
  if (item.group === 'huaji' || item.group === 'star') return [{ label: '100 级、修为 +17', hint: '等级和修为都已满' }, ...panel]
  return [{ label: '修为 +1', hint: '还没修炼过' }, noNodes, ...panel]
}

// 一张图能对上的项：预览截图同屏有两列
export function coveredBy(item) {
  if (item.group === 'break') return [`level-${item.n}`, item.id]
  if (item.group === 'level' && item.n > 1) return [`level-${item.n - 1}`, item.id]
  return [item.id]
}

// 按玩家记录的养成判断这一项现在能不能拍：now / later / past / unknown
export function fitOf(item, mine) {
  if (!mine || !mine.level) return 'unknown'
  const L = mine.level
  if (item.group === 'current') {
    if (mine.stage == null || mine.elite == null) return 'unknown'
    if (mine.stage === item.stage && (!item.fullGrowth || (L === 100 && mine.elite === 17))) return 'now'
    return mine.stage > item.stage ? 'past' : 'later'
  }
  if (item.group === 'level') {
    if (L === item.n || L === item.n - 1) return 'now'
    return L < item.n ? 'later' : 'past'
  }
  if (item.group === 'break') {
    if (L === item.n && mine.level_breakthrough_stage == null) return 'unknown'
    if (L === item.n && mine.level_breakthrough_stage === item.n / 10 - 1) return 'now'
    return L < item.n ? 'later' : 'past'
  }
  if (item.group === 'xiuwei') {
    if (L < 100) return 'later'
    if (mine.elite == null) return 'unknown'
    if (mine.elite === item.n - 1) return 'now'
    return mine.elite < item.n - 1 ? 'later' : 'past'
  }
  return L < 100 ? 'later' : 'unknown'
}

// 把连续的等级缺口合成「37–41 级」这样的段
export function segments(items) {
  const out = []
  for (const it of items) {
    const last = out[out.length - 1]
    if (last && it.group === last.group && it.n === last.to + 1) { last.to = it.n; last.items.push(it) } else out.push({ group: it.group, from: it.n, to: it.n, items: [it] })
  }
  return out
}

// 模拟截图的标题和两列标签
export function shotPropsOf(item) {
  switch (item.group) {
    case 'current': return { title: '当前面板', single: true, lv: { before: item.label } }
    case 'break': return { title: `突破等级上限 ${item.n + 10}`, lv: { before: `Lv.${item.n}/${item.n}`, after: `Lv.${item.n}/${item.n + 10}` }, afterHead: '突破后', button: '突破' }
    case 'level': return item.n === 1 ? { title: '初始面板', single: true, lv: { before: 'Lv.1' } } : { title: '升级预览', lv: { before: `Lv.${Math.max(1, item.n - 1)}`, after: `Lv.${item.n}` }, afterHead: '升级后', button: '升级' }
    case 'xiuwei': return { title: `修炼 +${item.n - 1} → +${item.n}`, lv: { before: `修为 +${item.n - 1}`, after: `修为 +${item.n}` }, afterHead: '修炼后', button: '修炼' }
    default: return { title: item.label, lv: { before: '之前', after: '之后' }, afterHead: '之后', button: '确认' }
  }
}

export const RECEIPT_LABEL = { pending: '待核对', reshoot: '需补拍', accepted: '已采用', duplicate: '已用于复核' }

export function targetLabel(id) {
  return TARGETS[id]?.label || id
}

export function receiptTarget(receipt) {
  return receipt.adopted_ids[0] || receipt.repeated_ids[0] || receipt.target_id
}

export function receiptState(receipt, id) {
  if (!receipt) return null
  if (receipt.adopted_ids.includes(id)) return 'accepted'
  if (receipt.repeated_ids.includes(id)) return 'duplicate'
  if (['pending', 'reshoot'].includes(receipt.status) && (receipt.target_id === id || receipt.suggested_ids.includes(id))) return receipt.status
  return null
}

export function buildOperator(operator, record, receipts) {
  const groups = GROUPS.map(group => ({
    ...group,
    items: group.items.filter(item => operator.entry.target_ids.includes(item.id)).map(item => {
      const progress = operator.progress[item.id]
      const receipt = receipts.find(row => receiptState(row, item.id))
      const status = receiptState(receipt, item.id)
      const fourStarMax = group.key === 'current' && item.stage === 19 && operator.rarity === 3
      const label = fourStarMax ? item.label.replace('四星', '四星满') : item.label
      const short = fourStarMax ? item.short.replace('四星', '四星满') : item.short
      return { ...item, label, short, group: group.key, progress, receipt, status, state: progress?.source || (status === 'pending' || status === 'reshoot' ? status : 'missing') }
    })
  })).filter(group => group.items.length)
  const items = groups.flatMap(group => group.items)
  const now = items.filter(item => !isFilled(item.state) && item.state !== 'pending' && fitOf(item, record) === 'now')
  return { ...operator, id: operator.entry.operator_id, game: operator.entry.game, record, groups, items, now, done: countDone(items) }
}

export function cultivationLabel(record, rarity) {
  if (!record) return '未记录'
  const { level, elite, stage, level_breakthrough_stage: breakthrough, awakened } = record
  const star = stage == null ? null : ['一', '二', '三', '四', '五'][Math.floor((stage - 1) / 6)]
  const parts = [
    level && `Lv.${level}${breakthrough == null ? '' : `/${(breakthrough + 1) * 10}`}`,
    elite != null && `修为 +${elite}`,
    star && (awakened ? '已觉醒' : stage === 19 && rarity === 3 ? '化极四星满' : `化极${star}星 ${(stage - 1) % 6} 节点`)
  ]
  return parts.filter(Boolean).join(' · ') || '未记录'
}

export function contributionRoute(op, item) {
  return { path: '/operator', query: { contribute: op?.id || '1', ...(op ? { contribute_game: op.game } : {}), ...(item ? { item: item.id } : {}) } }
}
