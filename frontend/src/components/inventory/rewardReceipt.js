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
  // 扣减已确认后，即使入账明确拒绝，也要保留原单，只续办奖励。
  if (error) return deducted && document ? 'retry-reward' : rejection(error.status) ?? 'unknown'
  const complete = response && ['accepted', 'duplicates', 'history_only', 'superseded']
    .every(key => Number.isInteger(response[key]) && response[key] >= 0)
  if (!complete) return deducted ? 'retry-reward' : 'incomplete'
  if (deducted && response.accepted + response.duplicates !== document.records.length) return 'retry-reward'
  return 'success'
}
