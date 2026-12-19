function rejection(status) {
  if (status === 409) return 'conflict'
  if ([400, 401, 403, 404, 422].includes(status)) return 'rejected'
}

export function classifyDeductionReceipt({ targetAccount, body, response, error }) {
  if (error) return rejection(error.status) ?? 'retry-deduction'
  if (response?.account_id !== targetAccount || response.record_id !== `yuanhub:draw:${body.operation_id}` ||
    response.record_type !== 'resource_delta' || !Array.isArray(response.entries) ||
    (body.occurred_at && Date.parse(response.effective_at) !== Date.parse(body.occurred_at))) return 'retry-deduction'

  for (const entry of response.entries) {
    if (entry == null) return 'retry-deduction'
    if (entry.id === 'jizhi' && entry.count === -body.quantity) return 'deducted'
  }
  return 'retry-deduction'
}

export function classifyRewardReceipt({ document, deducted, response, error }) {
  if (error) {
    const rejected = rejection(error.status)
    if (!deducted || !document) return rejected ?? 'unknown'
    // 401 也可能来自会话变化，无法据此确认原单是否已入账。
    return rejected && error.status !== 401 ? 'reward-rejected' : 'retry-reward'
  }
  const complete = response && ['accepted', 'duplicates', 'history_only', 'superseded']
    .every(key => Number.isInteger(response[key]) && response[key] >= 0)
  if (!complete) return deducted ? 'retry-reward' : 'incomplete'
  if (deducted && response.accepted + response.duplicates !== document.records.length) return 'retry-reward'
  return 'success'
}
