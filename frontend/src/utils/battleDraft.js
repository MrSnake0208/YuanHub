import { BATTLE_ACTIONS, BATTLE_INTERACTION, BATTLE_MAIN_TARGET, BATTLE_MAX_ROUND_ROWS, BATTLE_MAX_TEAM_SLOTS, BATTLE_NOTES, BATTLE_ROUND_LABEL_MAX_LENGTH, BATTLE_STARTER_SLOTS, BATTLE_STATS, battleDraftDiscError } from './battleImages.js'

export const BATTLE_DRAFT_MAX_BYTES = 1024 * 1024
export const battleStorageScope = (userId, accountId) => JSON.stringify(userId ? [String(userId), String(accountId || '')] : ['guest'])
export function battleDraftKey(userId, accountId) {
  return 'yh_battle_draft:v1:' + battleStorageScope(userId, accountId)
}

const fail = label => { throw new Error('攻略格式无效：' + label) }
const object = (item, label) => {
  if (!item || typeof item !== 'object' || Array.isArray(item)) fail(label)
  return item
}
const text = (item, max, label) => {
  if (typeof item !== 'string' || item.length > max) fail(label)
  return item
}
const list = (item, min, max, label) => {
  if (!Array.isArray(item) || item.length < min || item.length > max) fail(label)
  return item
}
const index = (item, max, label) => {
  if (!Number.isInteger(item) || item < 0 || item > max) fail(label)
  return item
}

export function validateBattleOperator(value) {
  const op = object(value, '密探')
  return {
    id: text(op.id ?? '', 128, '密探 ID'), name: text(op.name, 40, '密探名称'),
    ...Object.fromEntries(BATTLE_STATS.map(([key]) => [key, text(op[key], 30, '练度')])),
    ...Object.fromEntries(BATTLE_NOTES.map(([key]) => [key, text(op[key], 300, '配装')])),
    panelNote: text(op.panelNote ?? '', 200, '面板来源'),
    discIndex: index(op.discIndex ?? 0, 1, '命盘组合'),
    discLoadouts: list(op.discLoadouts ?? [], 0, 2, '命盘组合').map(item => {
      const loadout = object(item, '命盘组合')
      return { name: text(loadout.name, 300, '命盘组合名称'), discNames: list(loadout.discNames, 0, 3, '命盘词条').map(name => text(name, 90, '命盘词条')) }
    }),
  }
}

// Rebuild only editor fields; account identity and private API fields never enter a portable draft.
export function validateBattleDraft(value) {
  const draft = object(value, '正文')
  if (!['如鸢', '代号鸢'].includes(draft.game)) fail('游戏')
  const hasSplit = Array.isArray(draft.rounds) && draft.rounds.some((row, index) => index > 0 && row?.joined === true)
  const rounds = list(draft.rounds, 1, BATTLE_MAX_ROUND_ROWS, hasSplit ? '回合行数' : '回合数').map((item, rowIndex) => {
    const round = object(item, '回合')
    if (round.joined !== undefined && typeof round.joined !== 'boolean') fail('回合续行标记')
    return {
      remark: text(round.remark, 2000, '回合备注'),
      actions: list(round.actions, 0, 50, '回合动作数').map(item => {
        const action = object(item, '动作')
        if (action.type === BATTLE_INTERACTION.type) return { type: action.type }
        if (!BATTLE_ACTIONS.some(({ type }) => action.type === type)) fail('动作类型')
        return { slot: index(action.slot, BATTLE_STARTER_SLOTS - 1, '密探槽位'), type: action.type, target: index(action.target, 4, '目标槽位') }
      }),
      ...(round.joined !== undefined ? { joined: rowIndex > 0 && round.joined } : {}),
      ...(round.label !== undefined ? { label: text(round.label, BATTLE_ROUND_LABEL_MAX_LENGTH, '行标题（最多 20 字）') } : {}),
    }
  })
  const usedTargets = new Set(rounds.flatMap(round => round.actions.map(action => action.target)))
  const absentTargets = [...new Set(list(draft.absentTargets ?? [], 0, 4, '缺席敌人').map(item => index(item, 4, '缺席敌人')))]
    .filter(target => target !== BATTLE_MAIN_TARGET && !usedTargets.has(target))
  return {
    title: text(draft.title, 120, '标题'), author: text(draft.author, 60, '署名'),
    game: draft.game, note: text(draft.note, 2000, '说明'),
    operators: list(draft.operators, BATTLE_STARTER_SLOTS, BATTLE_MAX_TEAM_SLOTS, '阵容人数').map(validateBattleOperator),
    targets: list(draft.targets, 5, 5, '敌方目标').map(name => text(name, 20, '敌方名称')),
    rounds,
    absentTargets,
  }
}

export function encodeBattleDraft(draft) {
  const validated = validateBattleDraft(draft)
  const error = battleDraftDiscError(validated)
  if (error) throw new Error(error)
  return JSON.stringify({ format: 'yuanhub-battle-draft', version: 1, draft: validated }, null, 2)
}

export function decodeBattleDraft(text) {
  if (new TextEncoder().encode(text).length > BATTLE_DRAFT_MAX_BYTES) throw new Error('攻略文件不能超过 1 MB。')
  let doc
  try { doc = JSON.parse(text) } catch { throw new Error('无法读取攻略，请选择有效的 JSON 文件。') }
  if (doc?.format !== 'yuanhub-battle-draft' || doc.version !== 1) throw new Error('不支持此攻略格式或版本。')
  // 旧版允许自由文本超限；完整恢复供修正，保存和出图另行阻止非法携带配置。
  return validateBattleDraft(doc.draft)
}

// 云草稿的本机缓存：只保存当前打开的那份及其云端版本号，用于断网/未同步时恢复与冲突判断。
export function battleCloudCacheKey(userId, accountId) {
  return 'yh_battle_cloud_draft:v1:' + JSON.stringify([String(userId), String(accountId)])
}

export function encodeBattleCloudCache(id, revision, draft, pending) {
  const validated = validateBattleDraft(draft)
  const error = battleDraftDiscError(validated)
  if (error) throw new Error(error)
  return JSON.stringify({ format: 'yuanhub-battle-cloud-cache', version: 1, id: String(id), revision, pending, draft: validated })
}

export function decodeBattleCloudCache(text) {
  const doc = JSON.parse(text)
  if (doc?.format !== 'yuanhub-battle-cloud-cache' || doc.version !== 1 || typeof doc.id !== 'string' || !Number.isInteger(doc.revision)) throw new Error('invalid cache')
  // 旧缓存没有同步标记，保留到与云端核对或玩家明确放弃。
  return { id: doc.id, revision: doc.revision, pending: doc.pending !== false, draft: validateBattleDraft(doc.draft) }
}
