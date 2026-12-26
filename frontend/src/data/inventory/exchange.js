export const MAX_STAMINA_COST = 2147483647

function owns(object, key) {
  return Object.prototype.hasOwnProperty.call(object || {}, key)
}

function recordValue(record, snakeKey, camelKey) {
  if (owns(record, camelKey)) return record[camelKey]
  return record && record[snakeKey]
}

export function isDispatchReward(record) {
  const recordType = recordValue(record, 'record_type', 'recordType')
  const channel = recordValue(record, 'acquisition_channel', 'acquisitionChannel')
  return recordType === 'reward_delta' && typeof channel === 'string' && channel.includes('派遣')
}

function optionalNumber(record, snake, camel, label) {
  const wire = owns(record, snake) ? record[snake] : undefined
  const value = owns(record, camel) ? record[camel] : undefined
  if (wire !== undefined && value !== undefined && wire !== value) throw new TypeError(label + '字段值不一致')
  return value === undefined ? wire : value
}

function staminaField(record) {
  return optionalNumber(record, 'stamina_cost', 'staminaCost', '消耗体力')
}

function hoursField(record) {
  return optionalNumber(record, 'dispatch_hours', 'dispatchHours', '派遣时长')
}

export function validateInventoryRecord(record) {
  const stamina = staminaField(record)
  if (!isDispatchReward(record) && stamina !== undefined) {
    throw new TypeError('仅派遣奖励可以填写消耗体力数')
  }
  if (stamina !== undefined && (!Number.isInteger(stamina) || stamina < 0 || stamina > MAX_STAMINA_COST)) {
    throw new TypeError('消耗体力必须是 0 至 2147483647 的整数')
  }
  const hours = hoursField(record)
  if (hours !== undefined && (!Number.isInteger(hours) || hours < 1 || stamina === undefined || stamina < 9 * hours || stamina > 10 * hours)) {
    throw new TypeError('派遣时长须为正整数，且每小时消耗 9 至 10 点体力')
  }
  return record
}

export function validateInventoryExchangeDocument(document) {
  const records = document && document.records
  if (!Array.isArray(records)) return document
  records.forEach(validateInventoryRecord)
  return document
}

export function serializeInventoryRecord(record) {
  const serialized = Object.assign({}, record)
  const stamina = staminaField(record)
  delete serialized.staminaCost
  if (stamina !== undefined) serialized.stamina_cost = stamina
  else delete serialized.stamina_cost
  const hours = hoursField(record)
  delete serialized.dispatchHours
  if (hours !== undefined) serialized.dispatch_hours = hours
  else delete serialized.dispatch_hours
  validateInventoryRecord(serialized)
  return serialized
}

export function serializeInventoryExchangeDocument(document) {
  if (!document || typeof document !== 'object') return document
  const serialized = Object.assign({}, document)
  if (Array.isArray(document.records)) {
    serialized.records = document.records.map(serializeInventoryRecord)
  }
  return serialized
}

export function deserializeInventoryRecord(record) {
  if (!record || typeof record !== 'object') return record
  const deserialized = Object.assign({}, record)
  if (owns(record, 'stamina_cost')) deserialized.staminaCost = record.stamina_cost
  delete deserialized.stamina_cost
  if (owns(record, 'dispatch_hours')) deserialized.dispatchHours = record.dispatch_hours
  delete deserialized.dispatch_hours
  return deserialized
}

export function deserializeInventoryRecordPage(page) {
  if (!page || typeof page !== 'object') return page
  const deserialized = Object.assign({}, page)
  if (Array.isArray(page.items)) deserialized.items = page.items.map(deserializeInventoryRecord)
  return deserialized
}

export function deserializeInventoryExchangeDocument(document) {
  if (!document || typeof document !== 'object') return document
  const deserialized = Object.assign({}, document)
  if (Array.isArray(document.records)) {
    deserialized.records = document.records.map(deserializeInventoryRecord)
  }
  return deserialized
}

export function staminaCostOf(record) {
  if (!isDispatchReward(record)) return undefined
  const stamina = staminaField(record)
  if (!Number.isInteger(stamina) || stamina < 0 || stamina > MAX_STAMINA_COST) return undefined
  return stamina
}
