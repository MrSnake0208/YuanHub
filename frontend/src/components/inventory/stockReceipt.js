export function classifyStockReceipt({ result, error }) {
  if (error) return [400, 401, 403, 404, 409, 422].includes(error.status) ? 'rejected' : 'unknown'
  if (result?.superseded) return 'superseded'
  return result?.accepted > 0 || result?.duplicates > 0 ? 'success' : 'unknown'
}

export function validateCurrentStock({ data, accountId, entityType }) {
  const list = Array.isArray(data) ? data : [data]
  const doc = list[0]
  if (list.length > 1 || (list.length && (!doc || typeof doc !== 'object'))) {
    return { kind: 'invalid-response' }
  }
  if (doc && (!doc.entries || typeof doc.entries !== 'object' || Array.isArray(doc.entries) ||
    (doc.account_id && doc.account_id !== accountId) ||
    (doc.entity_type && doc.entity_type !== entityType))) {
    return { kind: 'mismatch' }
  }
  const entries = doc ? doc.entries : {}
  if (Object.values(entries).some(entry => !Number.isSafeInteger(entry?.count) || entry.count < 0)) {
    return { kind: 'invalid-count' }
  }
  return { kind: 'valid', entries, fullBaselineAt: doc ? doc.full_baseline_at : null }
}
