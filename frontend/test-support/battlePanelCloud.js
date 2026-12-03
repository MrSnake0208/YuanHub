import { vi } from 'vitest'

const rows = new Map()
let sequence = 0
const copy = value => JSON.parse(JSON.stringify(value))
const error = code => Object.assign(new Error(code), { code })
const owned = (user, account, id) => {
  const row = rows.get(id)
  if (!row || row.user !== user || row.account !== account) throw error('battle_draft_not_found')
  return row
}
const view = row => ({ id: row.id, title: row.draft.title, game: row.draft.game, draft: copy(row.draft), revision: row.revision })
export const panelCloud = {
  rows,
  reset() {
    rows.clear(); sequence = 0
    for (const [key, fn] of Object.entries(implementation)) this.api[key].mockReset().mockImplementation(fn)
  },
}
const implementation = {
  listBattleDrafts: async (user, account) => ({ limit: 100, drafts: [...rows.values()].filter(row => row.user === user && row.account === account).map(view) }),
  getBattleDraft: async (user, account, id) => view(owned(user, account, id)),
  createBattleDraft: async (user, account, draft) => {
    const row = { id: 'draft-' + ++sequence, user, account, draft: copy(draft), revision: 1 }
    rows.set(row.id, row)
    return view(row)
  },
  saveBattleDraft: async (user, account, id, revision, draft) => {
    const row = owned(user, account, id)
    if (row.revision !== revision) throw error('battle_draft_revision_conflict')
    row.draft = copy(draft); row.revision++
    return view(row)
  },
  deleteBattleDraft: async (user, account, id) => { owned(user, account, id); rows.delete(id); return { deleted: true } },
}
panelCloud.api = Object.fromEntries(Object.entries(implementation).map(([key, fn]) => [key, vi.fn(fn)]))
