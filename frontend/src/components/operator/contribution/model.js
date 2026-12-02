// 完整清单：等级 100 项、突破 9 项、修为 16 项。
const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i)
const STARS = ['一', '二', '三', '四']
export const MAX_CONTRIBUTION_ODDITY = 2_147_483_647
export const CONTRIBUTION_IMAGE_GROUPS = [
  { kind: 'level', title: '等级截图', label: '等级' },
  { kind: 'xiuwei', title: '修为截图', label: '修为' },
  { kind: 'star', title: '星级截图', label: '星级' },
  { kind: 'oddity', title: '漆园蝶截图', label: '漆园蝶' }
]

// 这一项「变化的那张」：修为项换修为截图，其余换等级截图
export function mainKindOf(item) {
  return item?.group === 'xiuwei' ? 'xiuwei' : 'level'
}

export const levelPageGuide = {
  title: '当前等级页',
  image: '/examples/operator-contribution/level-preview.webp',
  mark: { left: '6%', top: '30%', width: '88%', height: '26%' },
  caption: '养成界面，拍到当前等级、生命和攻击。'
}

export const contributionImageKind = kind => !kind || kind === 'panel' ? 'level' : kind

export function missingImageGroups(images) {
  return CONTRIBUTION_IMAGE_GROUPS.filter(group => !images.some(image => image.kind === group.kind))
}

export const GROUPS = [
  {
    key: 'level',
    label: '等级',
    cols: 10,
    items: range(1, 100).map((n) => ({ id: `level-${n}`, n, short: `${n}`, label: n === 1 ? '初始面板（1 级）' : `${n} 级面板` }))
  },
  {
    key: 'break',
    label: '等级突破',
    cols: 9,
    items: range(1, 9).map((i) => ({ id: `break-${i * 10}`, n: i * 10, short: `${i * 10}`, label: `${i * 10} 级突破预览` }))
  },
  {
    key: 'xiuwei',
    label: '修为',
    cols: 8,
    items: range(2, 17).map((n) => ({ id: `xiuwei-${n}`, n, short: `+${n}`, label: `修为 +${n}` }))
  }
]

const currentGroup = {
  key: 'current',
  label: '当前面板实拍',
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

export function staffTargetGroups(targetIds, rarity) {
  return GROUPS.map(group => ({
    ...group,
    items: group.items.filter(item => targetIds.includes(item.id)).map(item => {
      return group.key === 'current' && item.stage === 19 && rarity === 3
        ? { ...item, label: item.label.replace('四星', '四星满'), short: item.short.replace('四星', '四星满') }
        : item
    })
  })).filter(group => group.items.length)
}
export const PRESETS = [
  { id: 'full', label: '完整清单（125 项）' },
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
    case 'xiuwei': return `修为 +${item.n - 1}，还没修炼到 +${item.n}`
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
      return ['打开修为界面的修炼预览。', `截图里要有 +${item.n - 1} → +${item.n} 前后两列的生命和攻击。`, '确认两列数值都清楚后再提交。']
  }
}

// 按玩家记录的养成判断这一项现在能不能拍：now / later / past / unknown
export function fitOf(item, mine) {
  if (item.group === 'xiuwei') {
    if (mine?.elite == null) return 'unknown'
    if (mine.elite === item.n - 1) return 'now'
    return mine.elite < item.n - 1 ? 'later' : 'past'
  }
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
  return 'unknown'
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

const xiuweiPreviewImage = '/examples/operator-contribution/xiuwei-preview.webp'

export const DEFAULT_SHOT_CAPTION = '请拍到黄框内的标题和数值。'

export const starGuide = {
  title: '化极页',
  image: '/examples/operator-contribution/huaji-page.webp',
  mark: { left: '6%', top: '6%', width: '88%', height: '17%' },
  caption: '拍下化极页的当前星级节点。'
}

export const currentXiuweiGuide = {
  title: '当前修为',
  image: xiuweiPreviewImage,
  mark: { left: '15%', top: '8%', width: '18%', height: '10%' },
  caption: '修为页，拍到左边的当前修为。'
}

export const oddityGuide = {
  title: '奇闻属性',
  image: '/examples/operator-contribution/oddity-page.webp',
  imagePosition: '50% 76%',
  mark: { left: '10%', top: '23%', width: '80%', height: '55%' },
  caption: '属性详情页，拍到奇闻攻击力和生命值。'
}

export function shotPropsOf(item) {
  switch (item.group) {
    case 'current':
      return { title: '当前面板', single: true, lv: { before: item.label }, caption: '养成界面截下当前面板，拍全等级、生命和攻击。' }
    case 'break':
      return {
        title: `突破等级上限 ${item.n + 10}`,
        lv: { before: `Lv.${item.n}/${item.n}`, after: `Lv.${item.n}/${item.n + 10}` },
        afterHead: '突破后',
        button: '突破',
        caption: '拍到「突破等级上限」标题以及前后两列数值。'
      }
    case 'level':
      if (item.n === 1) return { title: '初始面板', single: true, lv: { before: 'Lv.1' }, caption: '拍到初始 1 级面板的生命和攻击。' }
      return {
        title: '升级预览',
        lv: { before: `Lv.${Math.max(1, item.n - 1)}`, after: `Lv.${item.n}` },
        afterHead: '升级后',
        button: '升级',
        image: '/examples/operator-contribution/level-preview.webp',
        mark: { left: '6%', top: '30%', width: '88%', height: '26%' },
        caption: '拍到黄框内的等级与生命、攻击变化。'
      }
    case 'xiuwei':
      return {
        title: `修炼 +${item.n - 1} → +${item.n}`,
        lv: { before: `修为 +${item.n - 1}`, after: `修为 +${item.n}` },
        afterHead: '修炼后',
        button: '修炼',
        image: xiuweiPreviewImage,
        mark: { left: '6%', top: '8%', width: '88%', height: '43%' },
        caption: '拍到黄框内的修为与生命、攻击变化。'
      }
    default:
      return { title: '面板截图', single: true, lv: { before: item.label } }
  }
}

export const RECEIPT_LABEL = { pending: '待核对', reshoot: '需补拍', accepted: '已采用', duplicate: '已用于复核', withdrawn: '已撤回' }

export function targetLabel(id) {
  return TARGETS[id]?.label || id
}

export function coveredTargetLabels(receipt, operator) {
  return receipt.suggested_ids.filter(id => id !== receipt.target_id && operator?.entry.target_ids.includes(id))
    .map(id => targetLabel(id).replace(/面板$/, '')).join('、')
}

export function receiptTarget(receipt) {
  return receipt.adopted_ids[0] || receipt.repeated_ids[0] || receipt.target_id
}

export function buildOperator(operator, record) {
  const latestByTarget = new Map()
  for (const submission of operator.latest_submissions || []) {
    for (const id of [submission.target_id, ...submission.suggested_ids]) {
      if (!latestByTarget.has(id)) latestByTarget.set(id, submission)
    }
  }
  const groups = GROUPS.map(group => ({
    ...group,
    items: group.items.filter(item => operator.entry.target_ids.includes(item.id)).map(item => {
      const progress = operator.progress[item.id]
      const submission = latestByTarget.get(item.id)
      const status = submission?.status
      const fourStarMax = group.key === 'current' && item.stage === 19 && operator.rarity === 3
      const label = fourStarMax ? item.label.replace('四星', '四星满') : item.label
      const short = fourStarMax ? item.short.replace('四星', '四星满') : item.short
      return { ...item, label, short, group: group.key, progress, submission, status, state: progress?.source || (status === 'pending' || status === 'reshoot' ? status : 'missing') }
    })
  })).filter(group => group.items.length)
  const items = groups.flatMap(group => group.items)
  const now = items.filter(item => !isFilled(item.state) && item.state !== 'pending' && fitOf(item, record) === 'now')
  return { ...operator, id: operator.entry.operator_id, game: operator.entry.game, record, groups, items, now, done: countDone(items) }
}

export function cultivationLabel(record, rarity) {
  if (!record) return '未记录'
  const { level, elite, stage, level_breakthrough_stage: breakthrough, awakened, oddity_attack: attack, oddity_hp: hp } = record
  const star = stage == null ? null : ['一', '二', '三', '四', '五'][Math.floor((stage - 1) / 6)]
  const parts = [
    level && `Lv.${level}${breakthrough == null ? '' : `/${(breakthrough + 1) * 10}`}`,
    elite != null && `修为 +${elite}`,
    star && (awakened ? '已觉醒' : stage === 19 && rarity === 3 ? '化极四星满' : `化极${star}星 ${(stage - 1) % 6} 节点`),
    (attack > 0 || hp > 0) && `攻击蝶 ${attack ?? '—'} / 生命蝶 ${hp ?? '—'}`
  ]
  return parts.filter(Boolean).join(' · ') || '未记录'
}

export function contributionRoute(op, item) {
  return { path: '/operator', query: { contribute: op?.id || '1', ...(op ? { contribute_game: op.game } : {}), ...(item ? { item: item.id } : {}) } }
}
