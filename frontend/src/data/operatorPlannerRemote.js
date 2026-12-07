import { createUuid } from '../utils/createUuid.js'
import { DISPATCH_SETTINGS_FEATURE, ROUTINE_PERIODS_FEATURE } from './plannerRoutinePeriods.js'
import { PLAN_LIFECYCLE_FEATURE, legacyDefaultTrainingWorkspace, normalizeTrainingWorkspace, readTrainingWorkspace, trainingWorkspaceKey, trainingPlanMemberIds } from './operatorTrainingPlans.js'
import { PLANNER_RULES, normalizePlannerSnapshot, plannerStorageKey } from './cultivationPlanner.js'
import { BUSINESS_TIMEZONE, dateInZone } from '../utils/businessDay.js'
import { CUSTOM_DAILY_SPENDS_FEATURE } from './customPlannerSpends.js'
import { scheduleCachePrefix, writeWithCacheEviction } from './plannerCacheStorage.js'

// Only schema fields change case. Resource IDs, date keys and operator IDs stay intact.
const fields = ['activePlanId', 'trainingLevels', 'operatorIds', 'excludedOperatorIds', 'starLevel', 'agentOrder', 'purchaseCount',
  'manualPlans', 'startDate', 'baselineDate', 'initialState', 'requiredState', 'progressRows', 'plannedYield',
  'etaDays', 'lastProgressDay', 'costPer', 'groupId', 'stageLevel', 'colorKey', 'defaultValue', 'costCoins',
  'totalCoins', 'initialExtra', 'dailyCoins', 'beforePercent', 'todayPercent', 'startRemaining', 'planBaselines', 'awaitingRecalculation',
  'displayStartDate', 'fromDate', 'completionDays', 'agentDays', 'staminaSources', 'routineDefaults', 'monthlyCard', 'fixedSources',
  'dailyEnabled', 'shopEnabled', 'dailyAmount', 'shopAmount', 'endDate', 'sourcePeriods', 'customSpendRules', 'customSpendOverrides', 'routinePeriods',
  'luoyangHours', 'shouchunHours', 'feiyunLocation', 'pausedAt', 'pausePeriods']
const snake = Object.fromEntries(fields.map(key => [key, key.replace(/[A-Z]/g, c => '_' + c.toLowerCase())]))
const camel = Object.fromEntries(Object.entries(snake).map(([a, b]) => [b, a]))
const clone = value => JSON.parse(JSON.stringify(value))
function mapFields(value, names) {
  if (Array.isArray(value)) return value.map(item => mapFields(item, names))
  if (!value || typeof value !== 'object') return value
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [names[key] || key, mapFields(item, names)]))
}
export function workspaceBody(workspace, revision = workspace.revision) {
  return { schema_version: 1, expected_revision: revision, client_features: [ROUTINE_PERIODS_FEATURE, PLAN_LIFECYCLE_FEATURE], ...mapFields({
    activePlanId: workspace.activePlanId, trainingLevels: workspace.trainingLevels,
    ...(workspace.staminaSources ? { staminaSources: workspace.staminaSources } : {}),
    ...(workspace.routineDefaults ? { routineDefaults: workspace.routineDefaults } : {}),
    plans: workspace.plans.map(({ status, ...plan }) => ({ ...plan, ...(status && status !== 'active' ? { status } : {}), targets: plan.source === 'favorites' ? {} : Object.fromEntries(
      Object.entries(plan.targets).map(([id, target]) => [id, { level: target.level, elite: target.elite, ...(target.huaji ? { huaji: target.huaji } : { starLevel: target.starLevel }) }])) }))
  }, snake) }
}
export function workspaceFromRemote(data, accountId) {
  if (data.schema_version !== 1 || data.account_id !== accountId) throw new Error('云端培养计划版本或子账号不匹配')
  return normalizeTrainingWorkspace({ ...mapFields(data, camel), version: 1, accountId, updatedAt: data.updated_at }, accountId)
}
// Planner dates use the site's fixed business timezone. The optional boundary
// keeps this helper useful for existing midnight-based compatibility checks.
export function plannerTimezone() { return BUSINESS_TIMEZONE }
export function plannerDateInZone(timezone, value = new Date(), dayStartHour = 0) {
  return dateInZone(timezone, value, dayStartHour)
}
export function scheduleBody(snapshot, revision = snapshot.revision || 0) {
  const schedule = snapshot.schedule && { ...snapshot.schedule }
  if (schedule) delete schedule.pausePeriods
  return { schema_version: 1, rules_version: PLANNER_RULES.version, expected_revision: revision, client_features: [CUSTOM_DAILY_SPENDS_FEATURE, ROUTINE_PERIODS_FEATURE, DISPATCH_SETTINGS_FEATURE, PLAN_LIFECYCLE_FEATURE],
    timezone: snapshot.timezone || BUSINESS_TIMEZONE, ...mapFields({ strategy: snapshot.strategy, agentOrder: snapshot.agentOrder,
      preferences: snapshot.preferences, manualPlans: snapshot.manualPlans, schedule }, snake) }
}
export function scheduleFromRemote(data, accountId) {
  if (data.schema_version !== 1 || data.rules_version !== PLANNER_RULES.version || data.account_id !== accountId) throw new Error('云端日程版本或子账号不匹配，请更新页面后重试')
  // Saved snapshots must not be normalized by newer simulation rules on read.
  return { ...mapFields(data, camel), version: 1, accountId, revision: data.revision,
    timezone: data.revision ? data.timezone || BUSINESS_TIMEZONE : BUSINESS_TIMEZONE, updatedAt: data.updated_at }
}
export const migrationKey = accountId => 'yuanhub:planner-cloud-migration:v1:' + accountId
export const scheduleCacheKey = (accountId, planId) => scheduleCachePrefix + encodeURIComponent(accountId) + ':' + encodeURIComponent(planId)
export function readScheduleCache(storage, accountId, planId) {
  if (!storage || !accountId || !planId) return null
  try {
    const cached = JSON.parse(storage.getItem(scheduleCacheKey(accountId, planId)) || 'null')
    return cached?.version === 1 && cached.rulesVersion === PLANNER_RULES.version
      && cached.accountId === accountId && cached.planId === planId
      && cached.snapshot?.version === 1 && cached.snapshot.accountId === accountId ? cached.snapshot : null
  } catch (_) { return null }
}
export function writeScheduleCache(storage, accountId, planId, snapshot) {
  if (!storage || !accountId || !planId || !snapshot) return
  try {
    const value = JSON.stringify({ version: 1, rulesVersion: PLANNER_RULES.version, accountId, planId, snapshot, cachedAt: Date.now() })
    writeWithCacheEviction(storage, scheduleCacheKey(accountId, planId), value)
  } catch (_) {}
}
export function readLocalPlannerBundle(storage, accountId) {
  const hasWorkspace = storage.getItem(trainingWorkspaceKey(accountId)) != null
  const workspace = hasWorkspace ? readTrainingWorkspace(storage, accountId) : legacyDefaultTrainingWorkspace(accountId)
  const schedules = {}
  for (const plan of workspace.plans) {
    const raw = storage.getItem(plannerStorageKey(accountId) + ':plan:' + encodeURIComponent(plan.id))
      || (plan.id === 'favorites' ? storage.getItem(plannerStorageKey(accountId)) : null)
    if (!raw) continue
    const parsed = JSON.parse(raw)
    if (parsed.version !== 1 || parsed.accountId !== accountId) throw new Error('本机日程版本或子账号不匹配，原数据已保留')
    const normalized = normalizePlannerSnapshot(parsed, accountId)
    if (parsed.schedule && !normalized.schedule) throw new Error('本机固定日程无法读取，原数据已保留')
    schedules[plan.id] = { ...normalized, timezone: parsed.timezone || BUSINESS_TIMEZONE }
  }
  return hasWorkspace || Object.keys(schedules).length ? { workspace, schedules } : null
}
// Existing cloud plans are retained. Local favorites become an independent custom
// plan so importing one browser cannot change the cloud's live favorites membership.
export function buildPlannerMigration(local, remote, favoriteIds, targets, uuid = createUuid) {
  const empty = remote.revision === 0
  const workspace = clone(empty ? local.workspace : remote)
  const schedules = {}
  const planMap = {}
  if (empty) {
    for (const plan of workspace.plans) planMap[plan.id] = plan.id
  } else for (const localPlan of local.workspace.plans) {
    const id = uuid()
    const plan = clone(localPlan)
    plan.id = id
    plan.name = (plan.name + '（本机导入）').slice(0, 40)
    plan.source = 'custom'
    plan.operatorIds = [...trainingPlanMemberIds(localPlan, favoriteIds)]
    plan.excludedOperatorIds = []
    if (localPlan.source === 'favorites') plan.targets = Object.fromEntries(plan.operatorIds.map(id => [id, {
      level: targets[id]?.level ?? 100, elite: targets[id]?.elite ?? 17, starLevel: targets[id]?.starLevel ?? 7
    }]))
    workspace.plans.push(plan)
    planMap[localPlan.id] = id
  }
  for (const [id, snapshot] of Object.entries(local.schedules)) schedules[planMap[id]] = scheduleBody(snapshot, 0)
  return { migration_id: uuid(), workspace: workspaceBody(workspace, remote.revision), schedules }
}
