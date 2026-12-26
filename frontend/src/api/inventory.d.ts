import type {
  InventoryExchangeDocument,
  InventoryExchangeRecord,
  InventoryExchangeWireRecord,
  InventoryRecordPage
} from '../data/inventory/exchange.js'

type ImportDocument = InventoryExchangeDocument<InventoryExchangeRecord | InventoryExchangeWireRecord>

interface InventoryAccount {
  id: string
  name: string
  game?: '代号鸢' | '如鸢'
  created_at?: string
  updated_at?: string
}

interface InventoryImportResult {
  accepted: number
  duplicates: number
  history_only?: number
  superseded?: number
  warnings?: string[]
}

export function listAccounts(expectedUserId?: string, onRevalidated?: () => void): Promise<InventoryAccount[]>
export function createAccount(name: string, game?: '代号鸢' | '如鸢'): Promise<InventoryAccount>
export function updateAccountGame(accountId: string, game: '代号鸢' | '如鸢'): Promise<InventoryAccount>
export function renameAccount(accountId: string, name: string): Promise<InventoryAccount>
export function deleteAccount(accountId: string): Promise<unknown>
export function listAgentFavorites(accountId?: string, onRevalidated?: () => void): Promise<unknown>
export function addAgentFavorite(accountId: string | undefined, agentId: string, options?: { expectedUserId?: string }): Promise<unknown>
export function removeAgentFavorite(accountId: string | undefined, agentId: string, options?: { expectedUserId?: string }): Promise<unknown>
export function getCatalog(options?: { fresh?: boolean }): Promise<unknown>
export function importInventory(document: ImportDocument, options?: { expectedUserId?: string }): Promise<InventoryImportResult>
export function importInventoryOpenApi(document: ImportDocument, token: string): Promise<InventoryImportResult>
export function getCurrent(options?: { accountId?: string; entityType?: 'item' | 'agent'; summary?: boolean }, requestOptions?: { expectedUserId?: string; fresh?: boolean; onRevalidated?: () => void; select?: (data: unknown) => unknown }): Promise<unknown>
export function getAcquired(options: { accountId: string; entityType: 'item' | 'agent'; from: string; to: string }, readOptions?: { fresh?: boolean; expectedUserId?: string }): Promise<unknown>
export function listRecords(options?: {
  accountId?: string
  entityType?: 'item' | 'agent'
  from?: string
  to?: string
  cursor?: string | null
  limit?: number
  item?: string | string[]
  source?: string
  searchSource?: string
  kind?: 'gain' | 'use' | 'grow' | 'count' | 'delta'
  recordId?: string
  details?: boolean
  includeTotal?: boolean
}, readOptions?: { fresh?: boolean; expectedUserId?: string }): Promise<InventoryHistoryPage>
interface InventoryHistoryPage extends InventoryRecordPage {
  items: Array<InventoryRecordPage['items'][number] & {
    paired_record_id?: string | null
    previous_snapshot_at?: string | null
    entries: Array<InventoryRecordPage['items'][number]['entries'][number] & {
      previous_count?: number | null
      original_count?: number | null
    }>
  }>
  total?: number | null
}
export function readInventoryMailbox(accountId: string, expectedUserId: string): Promise<{
  white_coin_mails: Array<{ count: number; coins_per_mail: number }>
  fu_chuan_mail_count: number
}>
export function exportInventory(options: {
  accountId?: string
  scope?: 'all'
  include?: string
  from?: string
  to?: string
}): Promise<InventoryExchangeDocument<InventoryExchangeWireRecord>>
export function changeRewardCounts(
  accountId: string, recordId: string,
  entries: Array<{ id: string; count: number; expected_count: number }>,
  expectedUserId: string
): Promise<{ entries: InventoryHistoryPage['items'][number]['entries']; inventory_revision: number }>
export function deleteRecord(recordId: string, accountId?: string): Promise<unknown>
