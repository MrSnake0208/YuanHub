// 统一子账号（库存 × 密探共用）类型声明 —— /v1/accounts
// 响应元素与旧 InventoryAccountResponse / OperatorAccountResponse 同构。

export interface SubAccount {
  id: string
  name: string
  game?: '代号鸢' | '如鸢'
  operator_panel_auto_fill?: boolean
  created_at?: string
  updated_at?: string
}

export function findLoadedAccountName(accountId: string): string
export function listAccounts(expectedUserId?: string, onRevalidated?: () => void): Promise<SubAccount[]>
export function createAccount(name: string, game?: '代号鸢' | '如鸢'): Promise<SubAccount>
export function checkAccountGame(accountId: string, patch: { name?: string; game: '代号鸢' | '如鸢' }): Promise<{
  name: string; game: string; requires_revocation: boolean; version: string; revocation_version?: string
}>
export function updateAccount(accountId: string, patch: { name?: string; game?: '代号鸢' | '如鸢'; operator_panel_auto_fill?: boolean }, version?: string): Promise<SubAccount>
export function renameAccount(accountId: string, name: string): Promise<SubAccount>
export function updateAccountGame(accountId: string, game: '代号鸢' | '如鸢', version: string): Promise<SubAccount>
export function deleteAccount(accountId: string): Promise<unknown>

export function getTodaySummary(accountId: string, options?: { fresh?: boolean; onRevalidated?: () => void }): Promise<{
  account_id: string
  operator_count: number | null
  star_count: number | null
}>
