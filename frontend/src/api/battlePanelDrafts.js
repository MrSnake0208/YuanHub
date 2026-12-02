import { battleDraftApi } from './battleDrafts.js'

export const { listBattleDrafts, getBattleDraft, createBattleDraft, saveBattleDraft, deleteBattleDraft } = battleDraftApi('/v1/operator/panel/battle/drafts')
