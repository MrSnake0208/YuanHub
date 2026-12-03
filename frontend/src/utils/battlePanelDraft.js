import { BATTLE_DRAFT_MAX_BYTES, battleStorageScope } from './battleDraft.js'
import * as api from '../api/battlePanelDrafts.js'

const FORMAT = 'yuanhub-battle-panel-draft'
const fail = () => { throw new Error('入战面板草稿格式无效，原内容未覆盖。') }
const object = value => { if (!value || typeof value !== 'object' || Array.isArray(value)) fail(); return value }
const text = (value, max) => { if (typeof value !== 'string' || value.length > max) fail(); return value }
const scalar = value => { if (value !== null && !(typeof value === 'number' && Number.isFinite(value)) && !(typeof value === 'string' && value.length <= 32)) fail(); return value }
const list = (value, max) => { if (!Array.isArray(value) || value.length > max) fail(); return value }
const positive = value => Number.isInteger(value) && value > 0 && value <= 2147483647
const attrs = value => {
  const entries = Object.entries(object(value))
  if (entries.length > 4 || entries.some(([id]) => !/^\d+$/.test(id))) fail()
  return Object.fromEntries(entries.map(([id, amount]) => [id, scalar(amount)]))
}

export const createBattlePanelDraft = (counterDefault = null) => ({
  format: FORMAT, version: 1, title: '未命名配队', game: '代号鸢', rules_version: '',
  workspace: { slots: [], drafts: {}, imported: {}, active: 0, enemies: 1, starColor: 'all', hanLayers: counterDefault },
})

// 只保存试算输入与未决提示；数值暂未填完也能保存，不持久化预测结果或账号响应。
export function validateBattlePanelDraft(value) {
  const doc = object(value), workspace = object(doc.workspace)
  if (doc.format !== FORMAT || doc.version !== 1 || doc.game !== '代号鸢') fail()
  const slots = [...list(workspace.slots, 5)]
  if (slots.some(id => !positive(id)) || new Set(slots).size !== slots.length) fail()
  const rawMembers = Object.entries(object(workspace.drafts))
  if (rawMembers.length > 130) fail()
  const drafts = Object.fromEntries(rawMembers.map(([id, value]) => {
    const member = object(value)
    if (!positive(member.id) || String(member.id) !== id) fail()
    const discs = [...list(member.discs, 3)]
    if (discs.some(id => !positive(id)) || new Set(discs).size !== discs.length) fail()
    if (typeof member.awakened !== 'boolean' && member.awakened !== null) fail()
    return [id, { id: member.id, ...Object.fromEntries(['level', 'breakthrough', 'potential', 'star', 'energy_cap', 'entry_energy'].map(key => [key, scalar(member[key])])),
      awakened: member.awakened, discs, oddities: attrs(member.oddities), base_override: member.base_override === null ? null : attrs(member.base_override),
      stones: list(member.stones, 6).map(stone => { object(stone); return { id: scalar(stone.id), level: scalar(stone.level), breakthrough: scalar(stone.breakthrough) } }) }]
  }))
  if (slots.some(id => !Object.hasOwn(drafts, id))) fail()
  const rawImports = Object.entries(object(workspace.imported))
  if (rawImports.length > 130) fail()
  const imported = Object.fromEntries(rawImports.map(([id, value]) => {
    const item = object(value)
    if (!Object.hasOwn(drafts, id) || typeof item.training !== 'boolean' || ![null, 0, 1].includes(item.discIndex)) fail()
    return [id, { training: item.training, discIndex: item.discIndex, notes: list(item.notes, 20).map(note => text(note, 500)), missing: list(item.missing, 20).map(name => text(name, 500)) }]
  }))
  if (!Number.isInteger(workspace.active) || workspace.active < 0 || workspace.active > Math.min(4, slots.length)) fail()
  if (!['all', 'blue', 'purple', 'orange'].includes(workspace.starColor)) fail()
  return { format: FORMAT, version: 1, title: text(doc.title, 120), game: doc.game, rules_version: text(doc.rules_version, 100),
    workspace: { slots, drafts, imported, active: workspace.active, enemies: scalar(workspace.enemies), starColor: workspace.starColor, hanLayers: scalar(workspace.hanLayers) } }
}

const parse = raw => {
  if (typeof raw !== 'string' || new TextEncoder().encode(raw).length > BATTLE_DRAFT_MAX_BYTES) fail()
  return JSON.parse(raw)
}
export const battlePanelDraftModel = {
  game: '代号鸢', create: () => createBattlePanelDraft(), validate: validateBattlePanelDraft, error: () => '', api,
  localKey: (user, account) => 'yh_battle_panel_draft:v1:' + battleStorageScope(user, account),
  cacheKey: (user, account) => 'yh_battle_panel_cloud_draft:v1:' + battleStorageScope(user, account),
  encode: draft => JSON.stringify(validateBattlePanelDraft(draft)), decode: raw => validateBattlePanelDraft(parse(raw)),
  encodeCache: (id, revision, draft, pending) => JSON.stringify({ format: FORMAT + '-cache', version: 1, id, revision, pending, draft: validateBattlePanelDraft(draft) }),
  decodeCache: raw => {
    const doc = parse(raw)
    if (doc?.format !== FORMAT + '-cache' || doc.version !== 1 || typeof doc.id !== 'string' || !Number.isInteger(doc.revision) || doc.revision < 1) fail()
    return { id: doc.id, revision: doc.revision, pending: doc.pending !== false, draft: validateBattlePanelDraft(doc.draft) }
  },
}
