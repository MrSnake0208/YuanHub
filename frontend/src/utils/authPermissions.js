export const ADMIN_PERMISSIONS = Object.freeze({
  LEDGER_CATALOG_WRITE: 'ledger_catalog:write',
  BETA_MANAGE: 'beta:manage',
  ARCHIVE_ACCESS: 'archive:access',
  OPERATOR_PANEL_USE: 'operator_panel:use',
  OPERATOR_RELATIONSHIP_USE: 'operator_relationship:use',
  OPERATOR_RESERVE_USE: 'operator_reserve:use',
  OPERATOR_TRAINING_RUN_USE: 'operator_training_run:use',
  OPERATOR_CATALOG_WRITE: 'operator_catalog:write',
  RECRUITMENT_CATALOG_WRITE: 'recruitment_catalog:write',
  ACHIEVEMENT_CATALOG_WRITE: 'achievement_catalog:write',
  BOND_CATALOG_WRITE: 'bond_catalog:write',
  RECRUITMENT_ACCESS_MANAGE: 'recruitment_access:manage',
  LEVEL_CATALOG_WRITE: 'level_catalog:write',
  ACTIVITY_CALENDAR_WRITE: 'activity_calendar:write',
  ACTIVITY_REWARD_WRITE: 'activity_reward:write',
  CHANGELOG_WRITE: 'changelog:write',
  CHANGELOG_REVIEW: 'changelog:review',
  HELP_CENTER_WRITE: 'help_center:write',
  ROLE_MANAGE: 'admin:role:manage',
  FEEDBACK_ACCESS_MANAGE: 'admin:feedback_access:manage',
  AUDIT_READ: 'admin:audit:read'
})

export const ADMIN_ROLES = Object.freeze(['PLATFORM_ADMIN', 'CHANGELOG_EDITOR', 'CHANGELOG_REVIEWER', 'HELP_CENTER_EDITOR', 'ACTIVITY_CALENDAR_EDITOR', 'ACTIVITY_REWARD_EDITOR', 'MAAYUAN_DIAGNOSTICS_READER', 'ARCHIVE_USER', 'OPERATOR_PANEL_USER', 'ACHIEVEMENT_CATALOG_EDITOR', 'BOND_CATALOG_EDITOR', 'LEDGER_CATALOG_EDITOR', 'OPERATOR_CATALOG_EDITOR', 'RECRUITMENT_CATALOG_EDITOR', 'LEVEL_CATALOG_EDITOR', 'SUPER_ADMIN'])
export const FEEDBACK_AREAS = Object.freeze([
  'INVENTORY',
  'OPERATOR',
  'LEDGER',
  'PLAZA',
  'ACCOUNT',
  'UI',
  'OTHER'
])

function uniqueStrings(value) {
  if (!Array.isArray(value) && !(value instanceof Set)) return []
  return Array.from(new Set(Array.from(value).filter(function (item) {
    return typeof item === 'string' && item.length > 0
  })))
}

function firstPermissionCollection(...values) {
  const collections = values.filter(function (value) {
    return Array.isArray(value) || value instanceof Set
  })
  return collections.find(function (value) {
    return value.length > 0 || value.size > 0
  }) || collections[0] || []
}

export function emptyAdminAccess() {
  return {
    roles: [],
    permissions: [],
    receiveAreas: [],
    manageAreas: [],
    feedbackRoles: [],
    operatorAreas: [],
    ownerAreas: [],
    superAdmin: false
  }
}

export function normalizeAdminAccess(value) {
  if (!value || typeof value !== 'object') return emptyAdminAccess()
  return {
    roles: uniqueStrings(value.roles),
    permissions: uniqueStrings(value.permissions),
    receiveAreas: uniqueStrings(firstPermissionCollection(
      value.receiveCategories,
      value.receive_categories,
      value.receiveAreas,
      value.receive_areas
    )),
    manageAreas: uniqueStrings(firstPermissionCollection(
      value.manageCategories,
      value.manage_categories,
      value.manageAreas,
      value.manage_areas
    )),
    feedbackRoles: uniqueStrings(value.feedbackRoles ?? value.feedback_roles),
    ownerAreas: uniqueStrings(value.ownerAreas ?? value.owner_areas),
    operatorAreas: uniqueStrings(value.operatorAreas ?? value.operator_areas),
    superAdmin: value.superAdmin === true || value.super_admin === true
  }
}

export function hasPermission(access, permission) {
  return access && Array.isArray(access.permissions)
    ? access.permissions.includes(permission)
    : false
}

export function canManageAnyFeedback(access) {
  return !!(access && (access.superAdmin || access.operatorAreas?.length))
}

export function canManageFeedbackArea(access, area) {
  return !!(area && access && Array.isArray(access.manageAreas) && access.manageAreas.includes(area))
}

export function hasAnyAdminCapability(access) {
  return !!(
    access &&
    ((Array.isArray(access.permissions) && access.permissions.some(permission =>
      permission !== ADMIN_PERMISSIONS.ARCHIVE_ACCESS && permission !== ADMIN_PERMISSIONS.OPERATOR_PANEL_USE &&
      permission !== ADMIN_PERMISSIONS.OPERATOR_RELATIONSHIP_USE &&
      permission !== ADMIN_PERMISSIONS.OPERATOR_RESERVE_USE &&
      permission !== ADMIN_PERMISSIONS.OPERATOR_TRAINING_RUN_USE)) || canManageAnyFeedback(access))
  )
}
