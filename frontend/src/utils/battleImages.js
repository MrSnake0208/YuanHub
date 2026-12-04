import { AGENT_CATALOG } from '../data/inventory/catalog.js'
import { DISC_SELECTION_LIMIT, discNameOf } from './operatorDiscLoadouts.js'
import { subProfList } from './operatorFilters.js'
import { battleStarFields } from './battleEditor.js'

export const BATTLE_ACTIONS = Object.freeze([
  { type: 'attack', symbol: 'A', label: '普攻' },
  { type: 'ultimate', symbol: '↑', label: '大招' },
  { type: 'defense', symbol: '↓', label: '防御' },
  { type: 'sp', symbol: '圈', label: '特殊行动' },
])
export const BATTLE_SPECIAL_OPERATOR_IDS = Object.freeze([
  'char_101_lvbu', 'char_107_guonvwang', 'char_124_simafu', 'char_085_shizimiaosp',
])
// 关卡内互动（玩家口中的“箱”、MaaYuan 的局内工具箱）：不属于任何密探、无目标，只占全队出手顺序中的一步。
// 数据只存 { type: 'interaction' }，与作业协议的 interaction 动作同义；表格与出图中挂在紧邻的密探格内显示。
export const BATTLE_INTERACTION = Object.freeze({ type: 'interaction', symbol: '互', label: '场景交互' })
export const isBattleInteraction = action => action?.type === BATTLE_INTERACTION.type
export const BATTLE_STATS = Object.freeze([
  ['hp', '生命'], ['attack', '攻击'], ['level', '等级'], ['elite', '修为'], ['huaji', '化极'],
])
export const BATTLE_NOTES = Object.freeze([
  ['discs', '携带命盘'], ['requiredDiscs', '必须命盘'], ['forbiddenDiscs', '禁用命盘'], ['stars', '星石 / 辅星'],
])
// 目标色：浅色作底，深一档作动作块与站位图例的描边。
// 主位无色，下标 2 的颜色不用于动作，保留以对齐目标下标。
export const TARGET_COLORS = ['#dce8f1', '#f6e4bb', '#edd6d0', '#deead6', '#e4dcf0']
export const TARGET_ACCENTS = ['#5b8db8', '#d4a017', '#c8644f', '#6a9f55', '#8b6cc0']
export const BATTLE_MAIN_TARGET = 2
export const BATTLE_STARTER_SLOTS = 5
export const BATTLE_MAX_TEAM_SLOTS = 10
export const BATTLE_MAX_ROUND_ROWS = 50
export const BATTLE_ROUND_LABEL_MAX_LENGTH = 20
export const BATTLE_IMAGE_MAX_PIXELS = 16_000_000
const BATTLE_IMAGE_BASE_WIDTH = 1080
const BATTLE_IMAGE_SCALE = 4 / 3
const agents = new Map(AGENT_CATALOG.map(agent => [agent.name, agent.id]))
const ZHAOYUN_FIRE_FORM = { id: 'char_125_zhaoyun', disc: '火随风起' }
const FENGGONG_IDS = new Set(['char_110_fenggongzhu', 'char_111_fenggongjiu'])

export function battleTargetShortName(name) {
  if (/^作业目标\d+$/.test(name)) return name.slice(2)
  const chars = Array.from(name)
  return chars.length > 4 ? chars.slice(0, 4).join('') + '…' : name
}

export function battleOperatorId(name) {
  return agents.get(String(name || '').trim()) || ''
}

export const battleOperatorHasSpecial = member => BATTLE_SPECIAL_OPERATOR_IDS.includes(member?.id || battleOperatorId(member?.name))

// 操作记录和出图共用显示列，动作仍按原号位存储。
export function battleDisplayColumns(operators, mergeFenggong = true) {
  const ids = mergeFenggong ? operators.map(operator => operator.id || battleOperatorId(operator.name)) : []
  const columns = []
  for (let slot = 0; slot < operators.length; slot++) {
    const operator = operators[slot]
    const merged = FENGGONG_IDS.has(ids[slot]) && FENGGONG_IDS.has(ids[slot + 1]) && ids[slot] !== ids[slot + 1]
    columns.push({
      slots: merged ? [slot, slot + 1] : [slot],
      operators: merged ? [operator, operators[slot + 1]] : [operator],
      name: merged ? '酆公兄妹' : operator.name,
      merged,
    })
    if (merged) slot++
  }
  return columns
}

export function battleColumnEntries(row, { slots, merged }) {
  return merged ? slots.flatMap(slot => row.slots[slot]).sort((a, b) => a.order - b.order) : row.slots[slots[0]]
}

export const sameBattleOperator = (member, agent) => Boolean(member?.name) && (member.id ? member.id === agent.id : member.name === agent.name)

export function createBattleOperator(name = '', id = '') {
  return { id, name, ...Object.fromEntries([...BATTLE_STATS, ...BATTLE_NOTES].map(([key]) => [key, ''])), discLoadouts: [], discIndex: 0, panelNote: '' }
}

export function createBattleDraft() {
  return {
    title: '', author: '', game: '如鸢', note: '',
    operators: Array.from({ length: BATTLE_STARTER_SLOTS }, () => createBattleOperator()),
    targets: ['左二', '左一', 'BOSS', '右一', '右二'],
    rounds: [{ actions: [], remark: '' }],
    absentTargets: [],
  }
}

export function battleDiscNames(value) {
  return String(value ?? '').split(/\r\n?|\n/).map(name => name.trim()).filter(Boolean)
}

export function battleDiscError(value) {
  const names = battleDiscNames(value)
  if (names.length > DISC_SELECTION_LIMIT) return `携带命盘最多 ${DISC_SELECTION_LIMIT} 项，当前 ${names.length} 项，请移除多余词条。`
  if (new Set(names).size !== names.length) return '携带命盘不能重复，请移除重复词条。'
  return ''
}

export function battleDraftDiscError(draft) {
  for (const [index, operator] of draft.operators.entries()) {
    const error = battleDiscError(operator.discs)
    if (error) return `${index + 1} 号位${operator.name ? '（' + operator.name + '）' : ''}：${error}`
  }
  return ''
}

// 下载文件名：带攻略标题，去掉系统不允许的字符并限制长度。
export function battleFileName(title, suffix, extension) {
  const stem = String(title ?? '').replace(/[\\/:*?"<>|\u0000-\u001f]+/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 40).trim()
  return `YuanHub-${stem ? stem + '-' : ''}${suffix}.${extension}`
}

// 场景交互（互）跟随同一行紧邻其前的密探，行开头则跟随其后第一位出手的密探。
// 整行只有场景交互时放在前五位中第一位已选密探处，数据中仍是独立一步。
function battleBoxHost(actions, index, fallback) {
  for (let i = index - 1; i >= 0; i--) if (!isBattleInteraction(actions[i])) return actions[i].slot
  for (let i = index + 1; i < actions.length; i++) if (!isBattleInteraction(actions[i])) return actions[i].slot
  return fallback
}

// 回合分组保留草稿中的行下标，end 不含在内。
export function battleRoundGroups(rounds) {
  const groups = []
  for (const [index, row] of rounds.entries()) {
    if (index === 0 || row.joined !== true) groups.push({ start: index, end: index + 1 })
    else groups.at(-1).end = index + 1
  }
  return groups
}

export function battleRoundRows(rounds, operators = []) {
  const fallback = Math.max(0, operators.slice(0, BATTLE_STARTER_SLOTS).findIndex(operator => String(operator?.name || '').trim()))
  return battleRoundGroups(rounds).flatMap(({ start, end }, roundIndex) => rounds.slice(start, end).map((row, index) => {
    const entries = row.actions.map((action, order) => isBattleInteraction(action)
      ? { slot: battleBoxHost(row.actions, order, fallback), entry: { order: order + 1, symbol: BATTLE_INTERACTION.symbol, target: null, box: true } }
      : { slot: action.slot, entry: { order: order + 1, symbol: BATTLE_ACTIONS.find(item => item.type === action.type)?.symbol || '?', target: action.target } })
    return {
      round: roundIndex + 1, line: index + 1, lineCount: end - start, label: row.label?.trim() || '', remark: row.remark,
      slots: Array.from({ length: BATTLE_STARTER_SLOTS }, (_, slot) => entries.filter(item => item.slot === slot).map(item => item.entry)),
    }
  }))
}

// used 为用到的目标序号（升序）；主位固定无色，multi 表示存在需要上色的目标。
export function battleTargetUsage(rows) {
  const targets = new Set()
  for (const entry of rows.flatMap(row => row.slots.flat())) if (!entry.box && entry.target != null) targets.add(entry.target)
  const used = [...targets].sort((a, b) => a - b)
  return { used, main: BATTLE_MAIN_TARGET, multi: used.some(index => index !== BATTLE_MAIN_TARGET) }
}

// 化极文本来自导入时的固定格式（如“5 星 · 3 节点 · 已觉醒”）；手填的其它写法保留原文。
export function battleHuajiProgress(value) {
  const match = String(value ?? '').trim().match(/^([1-5])\s*(?:星|★)(?:\s*·\s*([0-5])\s*节点)?(?:\s*·\s*(已觉醒|未觉醒|觉醒待确认))?$/)
  if (!match) return null
  return { stars: Number(match[1]), nodes: match[2] == null ? null : Number(match[2]), awakened: match[3] === '已觉醒', status: match[3] || '' }
}

export function battleHuajiLabel(value) {
  const text = String(value ?? '').trim()
  const progress = battleHuajiProgress(text)
  if (progress?.status === '已觉醒') return '觉醒'
  if (progress?.status === '觉醒待确认' || progress?.status === '未觉醒') return `${progress.stars} 星`
  return text
}

// 出图星石与编辑器同一解析：按槽位写成“天相60”，未知等级只写名字，无法识别的行原样保留。
export function battleStarStones(value) {
  const fields = battleStarFields(value)
  const parsed = new Set(fields.map(star => star.line).filter(line => line >= 0))
  const stone = star => star.name ? { name: star.name, label: star.name + star.level } : null
  return {
    main: fields.slice(0, 3).map(stone), support: fields.slice(3).map(stone),
    other: String(value ?? '').split('\n').filter((line, index) => !parsed.has(index) && line.trim()).map(line => line.trim()),
  }
}

const DISC_COLOR_ORDER = { 金: 0, 紫: 1, 蓝: 2 }
// 出图用图鉴里的简称与品质色；图鉴未加载或词条不在图鉴时保留原名并用中性色。
export function battleDiscTerms(value, discs = []) {
  const terms = new Map(discs.map(disc => [discNameOf(disc), disc]))
  return battleDiscNames(value).map(name => {
    const disc = terms.get(name)
    return { name, label: disc?.abbreviation || name, color: disc?.color || '' }
  }).sort((a, b) => (DISC_COLOR_ORDER[a.color] ?? 3) - (DISC_COLOR_ORDER[b.color] ?? 3))
}

export function buildBattleImageModel(draft, catalog = [], kind = 'team') {
  // 配队图保留中间空位，仅裁尾部空扩展位；操作图只生成前五位的卡头。
  const count = kind === 'actions' ? BATTLE_STARTER_SLOTS : Math.max(BATTLE_STARTER_SLOTS, draft.operators.findLastIndex(operator => operator.name.trim()) + 1)
  return {
    title: draft.title.trim(), game: draft.game,
    author: draft.author.trim(), note: draft.note.trim(),
    operators: draft.operators.slice(0, count).map(operator => {
      const id = operator.id || battleOperatorId(operator.name)
      const entry = (id && (catalog.find(item => item.id === id) || AGENT_CATALOG.find(item => item.id === id))) || {}
      const fields = Object.fromEntries([...BATTLE_STATS, ...BATTLE_NOTES].map(([key]) => [key, String(operator[key] ?? '').trim()]))
      const isZhaoyunFire = id === ZHAOYUN_FIRE_FORM.id && ['discs', 'requiredDiscs'].some(key => battleDiscNames(fields[key]).includes(ZHAOYUN_FIRE_FORM.disc))
      return {
        id, name: operator.name.trim(), panelNote: operator.panelNote || '', ...fields,
        prof: isZhaoyunFire ? '火' : (Array.isArray(entry.prof) ? entry.prof[0] : entry.prof || ''), job: subProfList(entry)[0] || '',
        huajiProgress: battleHuajiProgress(fields.huaji),
        starStones: battleStarStones(fields.stars),
        discTerms: Object.fromEntries(['discs', 'requiredDiscs', 'forbiddenDiscs'].map(key => [key, battleDiscTerms(fields[key], entry.discs || [])])),
      }
    }),
    targets: draft.targets.map((name, index) => String(name).trim() || ['左二', '左一', 'BOSS', '右一', '右二'][index]),
    absentTargets: draft.absentTargets ?? [],
    rows: battleRoundRows(draft.rounds, draft.operators),
  }
}

export function battleImageError(draft, kind) {
  const operators = kind === 'actions' ? draft.operators.slice(0, BATTLE_STARTER_SLOTS) : draft.operators
  const discError = battleDraftDiscError({ operators })
  if (discError) return discError
  if (!operators.some(operator => operator.name.trim())) {
    return kind === 'actions' && draft.operators.length > BATTLE_STARTER_SLOTS ? '请先在前 5 位填写至少一位密探。' : '请先填写至少一位密探。'
  }
  if (kind === 'actions' && !draft.rounds.some(round => round.actions.length)) return '请先记录至少一个动作。'
  if (kind === 'actions' && draft.rounds.some(round => round.actions.some(action => !isBattleInteraction(action) && !operators[action.slot]?.name.trim()))) {
    return '有动作对应的槽位尚未填写密探，请先补全配队。'
  }
  return ''
}

export function battleImageGeometry(element) {
  const width = element.offsetWidth || BATTLE_IMAGE_BASE_WIDTH
  const height = Math.max(element.scrollHeight, Math.ceil(element.getBoundingClientRect().height))
  // 宽配队图遇到超长说明时按像素预算缩放，五列操作图继续按回合拆分。
  const scale = width > BATTLE_IMAGE_BASE_WIDTH
    ? Math.min(BATTLE_IMAGE_SCALE, Math.sqrt(BATTLE_IMAGE_MAX_PIXELS / (width * height)))
    : BATTLE_IMAGE_SCALE
  return { width, scale }
}
