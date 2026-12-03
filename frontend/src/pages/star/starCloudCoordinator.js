import { createUuid } from '../../utils/createUuid.js'
import { getCurrentStarLoadout } from '../../api/starLoadout.js'
import { getCurrentStarState, patchCurrentStarState, rebuildStarState, listStarRecoveryPoints, restoreStarRecoveryPoint } from '../../api/starState.js'
import { createPlannerSnapshotWriter } from '../../data/plannerSnapshotWriter.js'
import { rollbackRejectedStarPlanIntent } from './starPlanIntentRecovery.js'
import { starBreakthroughOptions } from '../../domain/starBreakthrough.js'

const clone = value => JSON.parse(JSON.stringify(value))
const uncertainRebuild = message => Object.assign(new Error(message), { code: 'star_rebuild_uncertain' })
const explicitlyRejected = error => [400,401,403,404,409,422].includes(error?.status) && error?.code !== 'request_identity_changed'
const stable = value => JSON.stringify(value, (_key, item) => item && !Array.isArray(item) && typeof item === 'object'
  ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b))) : item)
const inventoryKind = { '主星': 'main', '辅星': 'support' }
const localKind = { main: '主星', support: '辅星' }
const inventoryQuality = { '橙': 'orange', '紫': 'purple', '蓝': 'blue', '绿': 'green', '白': 'white' }
const localQuality = { orange: '橙', purple: '紫', blue: '蓝', green: '绿', white: '白' }
const record = value => value && typeof value === 'object' && !Array.isArray(value) ? value : {}
const number = value => Number.isInteger(value) && value >= 0 ? value : 0
const pick = (value, snake, camel) => value?.[snake] ?? value?.[camel]

export function cloudInventory(snapshot) {
  return snapshot.inventory.map(item => ({
    instance_id: item.starInstanceId, kind: inventoryKind[item.kind], name: item.name,
    quality: inventoryQuality[item.quality], level: item.level,
    ...(Object.hasOwn(item, 'breakthroughStage') ? { breakthrough_stage: item.breakthroughStage } : {}),
  })).sort((left, right) => left.instance_id.localeCompare(right.instance_id))
}

function businessState(remote) {
  const bag = record(remote?.bag), experience = record(remote?.experience)
  return {
    generation: number(remote?.generation), revision: number(remote?.revision),
    inventory: (Array.isArray(remote?.inventory) ? remote.inventory : []).map(item => ({
      starInstanceId: String(item.instance_id ?? item.instanceId ?? ''), kind: localKind[item.kind],
      name: String(item.name ?? ''), quality: localQuality[item.quality], level: item.level,
      ...(Object.hasOwn(item, 'breakthrough_stage') ? { breakthroughStage: item.breakthrough_stage }
        : Object.hasOwn(item, 'breakthroughStage') ? { breakthroughStage: item.breakthroughStage } : {}),
    })),
    planTargets: clone(record(remote?.plan_targets ?? remote?.planTargets)),
    experience: { orange: experience.orange ?? null, purple: experience.purple ?? null, white: experience.white ?? null },
    bag: { currentCount: bag.current_count ?? bag.currentCount ?? null, capacity: bag.capacity ?? null },
  }
}

function draftState(snapshot, generation, revision) {
  return { generation, revision, inventory: clone(snapshot.inventory), planTargets: clone(record(snapshot.planTargets)),
    experience: clone(snapshot.experience), bag: clone(snapshot.bag) }
}

/** Compare only the current inventory fields that YuanStar round-trips for plan inheritance. */
export function samePlanInventory(left, right) {
  const inventory = state => cloudInventory(state).map(({ breakthrough_stage, ...item }) => item)
  return stable([inventory(left), left.experience, left.bag]) === stable([inventory(right), right.experience, right.bag])
}

function businessSame(remote, expected, readback) {
  const actual = cloudInventory(remote)
  const requested = cloudInventory(expected)
  if (readback) {
    const replies = new Map(actual.map(star => [star.instance_id, star]))
    for (const star of requested) {
      const reply = replies.get(star.instance_id)
      if (Object.hasOwn(star, 'breakthrough_stage') || !reply || !Object.hasOwn(reply, 'breakthrough_stage')) continue
      const options = starBreakthroughOptions(star)
      const stage = reply.breakthrough_stage
      star.breakthrough_stage = readback === 'inherited' && options.includes(stage)
        ? stage : options.length === 1 ? options[0] : null
    }
  }
  return remote.generation === expected.generation &&
    stable([actual, remote.planTargets, remote.experience, remote.bag]) ===
    stable([requested, expected.planTargets, expected.experience, expected.bag])
}

function matchesRebuild(saved, expected) {
  const canInherit = expected.reason === 'pre_ocr_rebuild' || expected.reason === 'import_data_safety' || expected.scanned === true
  return saved.revision === expected.revision && businessSame(saved, expected, canInherit ? 'inherited' : 'inferred')
}

// CAS metadata belongs to the coordinator; the product receives business only.
function productSnapshot(state) {
  const { inventory, planTargets, experience, bag } = state
  return { inventory, planTargets, experience, bag }
}

function stateBody(value, expectedRevision) {
  const bulk = value.bulkPatch
  if (bulk && (bulk.generation !== value.generation || bulk.revision !== expectedRevision)) {
    throw Object.assign(new Error('背包数据已变化，请重新加载核对。'), { status: 409 })
  }
  return { expected_generation: value.generation, expected_revision: expectedRevision,
    ...(bulk?.loadoutRevision != null && { expected_loadout_revision: bulk.loadoutRevision }),
    ...(bulk?.slots?.length && { restore_slots: bulk.slots }),
    inventory: cloudInventory(value), plan_targets: clone(value.planTargets), experience: clone(value.experience),
    bag: { current_count: value.bag.currentCount, capacity: value.bag.capacity } }
}

/** One account-bound CAS writer for current-generation star business state. */
export function createStarCloudCoordinator({
  selectedHostAccount, getState = getCurrentStarState, patchState = patchCurrentStarState, getLoadout = getCurrentStarLoadout,
  rebuildState = rebuildStarState, listPoints = listStarRecoveryPoints, restorePoint = restoreStarRecoveryPoint,
  storage = globalThis.localStorage, onState = () => {},
} = {}) {
  let active = null, sequence = 0
  const writerKey = accountId => 'yuanhub.star-state:' + accountId
  function hasCommandPending(accountId) {
    try { return ['yuanhub.star-rebuild-pending:', 'yuanhub.star-plan-pending:'].some(prefix => storage.getItem(prefix + accountId) !== null) }
    catch { return true } // Unreadable protection records cannot authorize a write/discard.
  }
  function current(session) { return active === session && selectedHostAccount()?.accountId === session.accountId }
  function assertCurrent(session) {
    if (!current(session)) throw new Error('账号或页面已变化，请重新加载当前账号。')
  }
  async function readBusiness(accountId, fresh = true) {
    const raw = await getState(accountId, { fresh })
    // Never turn a malformed/partial recovery read into an empty backpack.
    const isRecord = value => value && typeof value === 'object' && !Array.isArray(value)
    const count = value => value === null || Number.isInteger(value) && value >= 0
    const plan = raw?.plan_targets ?? raw?.planTargets
    if (!Number.isInteger(raw?.generation) || raw.generation < 0 || !Number.isInteger(raw?.revision) || raw.revision < 0 ||
      !Array.isArray(raw.inventory) || !isRecord(raw.bag) || !isRecord(raw.experience) || !isRecord(plan) ||
      !count(Object.hasOwn(raw.bag, 'current_count') ? raw.bag.current_count : raw.bag.currentCount) || !count(raw.bag.capacity) ||
      !['orange', 'purple', 'white'].every(key => count(raw.experience[key]))) throw new Error('云端星石数据不完整，请保留本机记录并重试。')
    return businessState(raw)
  }
  function canReloadCloud() {
    if (!active?.ready || !current(active) || !active.writer.isActive() || active.replacing || active.error || hasCommandPending(active.accountId)) return false
    const writer = active.writer.state()
    return !writer.saving && Boolean(writer.pending)
  }
  function emit() {
    if (!active) return onState({ accountId: '', loading: false, ready: false, needsRetry: false, recoveryRequired: false })
    const writer = active.writer?.state() || {}
    return onState({ accountId: active.accountId, loading: active.loading, ready: active.ready, writer,
      replacing: Boolean(active.replacing), recovering: Boolean(active.reloading), readOnlyReload: Boolean(active.readOnlyReload), error: active.error, commandPending: hasCommandPending(active.accountId), canReloadCloud: canReloadCloud(),
      needsRetry: Boolean(active.ready && (writer.pending || writer.error || active.error)),
      recoveryRequired: Boolean(active.ready && (active.error || writer.error || (!writer.saving && writer.pending))) })
  }
  function sessionFor(accountId, initial, handle) {
    const session = { accountId, generation: initial.generation, handle, ready: false, loading: false, replacing: false, writer: null }
    let latestRead
    session.writer = createPlannerSnapshotWriter({
      initial, storage, key: writerKey(accountId), requireFullDraft: true, isCurrent: () => current(session),
      read: async () => {
        latestRead = await readBusiness(accountId)
        return latestRead
      },
      write: async body => {
        assertCurrent(session)
        if (hasCommandPending(accountId)) throw Object.assign(new Error('背包替换或计划保存仍待核对，请重新加载。'), { status: 409 })
        return businessState((await patchState(accountId, body)).state)
      },
      // The writer compares draft/base before saving and GET/draft when reconciling a lost PATCH.
      body: stateBody, equals: (a, b) => businessSame(a, b, a === latestRead ? 'inherited' : undefined),
      sameVersion: (a, b) => a.generation === b.generation && a.revision === b.revision, onChange: emit,
      onSaved: saved => { session.readOnlyReload = false; session.generation = saved.generation; emit() },
    })
    return session
  }
  async function enter(handle, { readOnly = false, fresh = false, isCurrent = () => true } = {}) {
    active?.writer?.stop()
    const host = selectedHostAccount?.()
    if (!host?.accountId) { active = null; ++sequence; emit(); return false }
    const accountId = host.accountId, token = ++sequence
    active = { accountId, loading: true, ready: false, writer: null }; emit()
    try {
      const recovery = fresh || readOnly || hasCommandPending(accountId) || storage.getItem(writerKey(accountId)) !== null
      const [cloud, local] = await Promise.all([readBusiness(accountId, recovery), handle.getCloudBusinessSnapshot()])
      if (token !== sequence || !isCurrent() || selectedHostAccount()?.accountId !== accountId) return false
      const next = cloud.revision > 0 ? cloud : draftState(local, cloud.generation, cloud.revision)
      if (cloud.revision > 0) await handle.applyCloudBusinessSnapshot(next)
      if (token !== sequence || !isCurrent() || selectedHostAccount()?.accountId !== accountId) return false
      const session = sessionFor(accountId, cloud, handle)
      for (const prefix of ['yuanhub.star-rebuild-pending:','yuanhub.star-plan-pending:']) {
        const pendingRaw=storage.getItem(prefix + accountId)
        if (!pendingRaw) continue
        const expected=JSON.parse(pendingRaw)
        const confirmed = prefix === 'yuanhub.star-rebuild-pending:' ? matchesRebuild(cloud, expected)
          : cloud.revision === expected.revision &&
            businessSame(cloud, expected, expected.reason === 'apply_recovered_plan' ? 'inherited' : undefined)
        if (confirmed) storage.removeItem(prefix + accountId)
        else session.error=new Error('上次保存结果仍待确认，请重新加载核对，不要重复替换背包或登记完成。')
      }
      session.readOnlyReload = readOnly; session.ready = true; active = session; emit()
      if (!readOnly && !session.error && !session.writer.state().pending && cloud.revision === 0 && !businessSame(next, cloud)) void session.writer.save(next)
      return true
    } catch (error) {
      if (token === sequence) { active = { accountId, loading: false, ready: false, error, writer: null }; emit() }
      return false
    }
  }
  function committed(event) {
    const session = active
    if (!session?.ready || !session.writer.isActive() || (session.replacing && !session.reloading) || session.error || hasCommandPending(session.accountId) || event.accountId !== session.accountId || selectedHostAccount()?.accountId !== event.accountId) return false
    session.commitVersion = (session.commitVersion || 0) + 1
    const draft = draftState(event.snapshot, session.generation, session.writer.state().revision)
    if (event.bulkPatch) {
      const { stages, ...patch } = event.bulkPatch
      if (stages) for (const star of draft.inventory) {
        if (Object.hasOwn(stages, star.starInstanceId)) star.breakthroughStage = stages[star.starInstanceId]
      }
      draft.bulkPatch = patch
      return session.writer.save(draft)
    }
    void session.writer.save(draft)
    return true
  }
  // Internal lossless reconciliation remains available; the page never uses it to resubmit discarded edits.
  function retry() {
    const session = active
    if (!session?.ready || !current(session) || session.replacing || session.error || hasCommandPending(session.accountId)) return Promise.resolve(false)
    return session.writer.retry()
  }
  async function discardAndReload({ isCurrent = () => true } = {}) {
    if (!canReloadCloud()) return false
    const session = active, commitVersion = session.commitVersion || 0
    session.replacing = true; session.reloading = true; emit()
    try {
      return await session.writer.discard({ beforeDiscard: async remote => {
        const assertSafe = () => {
          assertCurrent(session)
          if (!isCurrent() || (session.commitVersion || 0) !== commitVersion) throw new Error('恢复期间账号或本机修改已变化，待同步记录已保留。')
          if (hasCommandPending(session.accountId)) throw new Error('识别重建或计划继承仍待核对，不能放弃普通修改。')
          const base = session.writer.state().base
          if (remote.generation < base.generation || remote.revision < base.revision) throw new Error('云端版本已过期，请重新读取。')
        }
        assertSafe()
        const pendingRaw = storage.getItem(writerKey(session.accountId))
        const local = await session.handle.getCloudBusinessSnapshot()
        assertSafe()
        if (storage.getItem(writerKey(session.accountId)) !== pendingRaw) throw new Error('本机待保存记录已变化，请重新核对。')
        const backupKey = 'yuanhub.star-state-backup:' + session.accountId + ':' + createUuid()
        const backup = JSON.stringify({ accountId: session.accountId, savedAt: new Date().toISOString(), pendingRaw, pending: session.writer.state().pending, local, cloud: remote })
        storage.setItem(backupKey, backup)
        if (storage.getItem(backupKey) !== backup) throw new Error('未能保留本机备份，已停止重新加载。')
        await session.handle.applyCloudBusinessSnapshot(remote)
        assertSafe()
        const hydrated = await session.handle.getCloudBusinessSnapshot()
        assertSafe()
        const localState = draftState(hydrated, remote.generation, remote.revision)
        if (session.writer.state().pending?.bulkPatch) {
          // The embed omits cloud-only stages on readback. Check any stages it does declare.
          const stages = new Map(remote.inventory.map(star => [star.starInstanceId, star.breakthroughStage]))
          for (const star of localState.inventory) {
            const stage = stages.get(star.starInstanceId)
            if (!Object.hasOwn(star, 'breakthroughStage') && stage !== undefined) star.breakthroughStage = stage
          }
        }
        if (!businessSame(remote, localState, 'inherited')) throw new Error('背包读取结果不一致，本机待保存记录已保留。')
      } })
    } finally { session.replacing = false; session.reloading = false; if (current(session)) emit() }
  }
  function commandSession() {
    const session = active
    if (!session?.ready || selectedHostAccount()?.accountId !== session.accountId) throw new Error('星石云端状态尚未就绪，请重新加载后重试。')
    const writer = session.writer.state()
    if (!session.writer.isActive() || session.replacing || session.error || writer.pending || writer.saving || writer.error || hasCommandPending(session.accountId)) {
      throw Object.assign(new Error('存在未完成的星石云端保存，请重新加载后重试。'), { status: 409 })
    }
    return session
  }
  async function rebuild(snapshot, reason, recoveryPointId = null, scope = null) {
    const session = commandSession()
    if (scope && (scope.accountId !== session.accountId || scope.generation !== session.generation || scope.revision !== session.writer.state().revision)) throw new Error('云端版本已变化，请重新预览继承计划。')
    session.replacing = true; emit()
    try {
      const body = { ...stateBody(draftState(snapshot, session.generation, session.writer.state().revision), session.writer.state().revision), reason }
      if (recoveryPointId) body.recovery_point_id = recoveryPointId
      if (reason === 'pre_ocr_rebuild') body.plan_targets = {}
      const expected = businessState({ generation: body.expected_generation + 1, revision: body.expected_revision + 1,
        inventory: body.inventory, plan_targets: body.plan_targets, experience: body.experience, bag: body.bag })
      for (const star of expected.inventory) {
        star.name = star.name.trim()
        if (expected.planTargets[star.starInstanceId] === star.level) delete expected.planTargets[star.starInstanceId]
      }
      expected.reason = reason
      const pendingKey='yuanhub.star-rebuild-pending:' + session.accountId
      const pendingRaw = JSON.stringify(expected)
      storage.setItem(pendingKey, pendingRaw)
      // Another session may start a newer rebuild while this response is in flight.
      // Only the persisted intent belonging to this request may be adopted/cleared.
      const assertPendingOwner = () => {
        let matches = false
        try { matches = storage.getItem(pendingKey) === pendingRaw } catch { /* Cannot prove ownership without the durable record. */ }
        if (!matches) {
          session.error = uncertainRebuild('本次保存状态仍待核对，请重新加载，不要重复替换背包。')
          throw session.error
        }
      }
      const clearPending = () => { assertPendingOwner(); storage.removeItem(pendingKey) }
      async function submitRebuild() {
        const response = await rebuildState(session.accountId, body)
        if (!matchesRebuild(businessState(response?.state), expected)) throw new Error('云端重建回读与确认结果不一致。')
        return response
      }
      let response
      if (reason !== 'pre_ocr_rebuild') {
        try { response = await submitRebuild() }
        catch (error) {
          if (explicitlyRejected(error)) clearPending()
          else {
            session.error = uncertainRebuild('背包替换结果尚未确认，请先重新加载核对，不要重复导入或恢复。')
            throw session.error
          }
          throw error
        }
      }
      else {
        try {
          response = await submitRebuild()
        } catch (error) {
          if (explicitlyRejected(error)) {
            assertPendingOwner()
            session.error = error
            await rollbackRejectedStarPlanIntent({ operation: 'ocr', accountId: session.accountId, snapshot, recoveryPointId,
              scope: { generation: body.expected_generation, revision: body.expected_revision } })
            clearPending()
            session.error = undefined
            throw error
          }
          // A lost POST response may already have committed. Read before any retry;
          // the exact generation/revision and complete snapshot fence double rebuilds.
          let raw, remote
          try { raw = await getState(session.accountId, { fresh: true }); remote = businessState(raw) }
          catch { session.error = uncertainRebuild('还无法确认新背包是否保存成功。原截图和旧计划已保留，请先重新加载并核对背包，不要再次完整识别。'); throw session.error }
          if (matchesRebuild(remote, expected)) response = { state: raw }
          else {
            session.error = uncertainRebuild('还无法确认新背包是否保存成功。原截图和旧计划已保留，请先重新加载并核对背包，不要再次完整识别。')
            throw session.error
          }
        }
      }
      if (active !== session || selectedHostAccount()?.accountId !== session.accountId) throw new Error('账号已切换，请重新加载星石状态。')
      assertPendingOwner()
      if (!session.writer.adopt(businessState(response.state))) throw new Error('云端版本已变化，请重新加载星石状态。')
      clearPending()
      return response
    } finally { session.replacing = false; if (active === session) emit() }
  }
  async function restore(pointId) {
    const session = commandSession()
    session.replacing = true; emit()
    try {
      const response = await restorePoint(session.accountId, pointId, {
        expected_generation: session.generation, expected_revision: session.writer.state().revision,
      })
      if (active !== session || selectedHostAccount()?.accountId !== session.accountId) throw new Error('账号已切换，请重新加载星石状态。')
      if (!session.writer.adopt(businessState(response.state))) throw new Error('云端版本已变化，请重新加载星石状态。')
      return { snapshot: businessState(response.state), summary: response.recovery_summary ?? response.recoverySummary,
        recovery_point: response.recovery_point ?? response.recoveryPoint }
    } catch (error) {
      if (![400,401,403,404,409,422].includes(error?.status) || error?.code === 'request_identity_changed') {
        session.error = Object.assign(new Error('恢复结果尚未确认，请重新加载核对，不要重复恢复。', { cause: error }), { code: 'star_restore_uncertain' })
        throw session.error
      }
      throw error
    } finally { session.replacing = false; if (active === session) emit() }
  }
  return { enter, committed,
    async prepareBulkDelete(accountId, ids, undo) {
      const session = commandSession(), base = session.writer.state().base
      if (accountId !== session.accountId || (undo && (undo.accountId !== accountId || undo.patch.generation !== base.generation))) {
        throw new Error('账号或背包已变化，请重新加载核对。')
      }
      const patch = { generation: base.generation, revision: base.revision }
      const removed = new Set(ids)
      const selected = base.inventory.filter(star => removed.has(star.starInstanceId))
      if (selected.length !== (undo ? 0 : removed.size)) throw new Error('云端星石已变化，请重新加载核对。')
      if (undo && !undo.slots.length) return { ...undo, patch: { ...patch, stages: undo.stages } }

      const loadout = await getLoadout(accountId)
      if (commandSession() !== session || session.writer.state().revision !== base.revision ||
          (loadout.account_id ?? loadout.accountId) !== accountId || !Number.isSafeInteger(loadout.revision) ||
          !loadout.loadouts || (loadout.revision > 0 && loadout.generation !== base.generation)) {
        throw new Error('背包或佩戴关系已变化，请重新选择星石。')
      }
      if (undo) {
        if (undo.slots.some(({ operator_id, slot }) => !Object.hasOwn(loadout.loadouts, operator_id) || loadout.loadouts[operator_id][slot] != null)) {
          throw new Error('原佩戴槽已变化，本次未撤销。')
        }
        return { ...undo, patch: { ...patch, stages: undo.stages, slots: undo.slots } }
      }
      const stages = Object.fromEntries(selected.filter(star => Object.hasOwn(star, 'breakthroughStage'))
        .map(star => [star.starInstanceId, star.breakthroughStage]))
      const slots = []
      for (const [operator_id, assignments] of Object.entries(loadout.loadouts)) {
        for (const [slot, instance_id] of Object.entries(assignments)) {
          if (removed.has(instance_id)) slots.push({ operator_id, slot, instance_id })
        }
      }
      return { accountId, ids, stages, slots, patch: { ...patch, loadoutRevision: loadout.revision } }
    },
    completionScope(userId, game) {
      const session = active
      if (!userId || !session?.ready || session.error || selectedHostAccount()?.accountId !== session.accountId || selectedHostAccount()?.gameVersion !== game) return null
      const state = session.writer.state()
      if (state.pending || state.saving || state.error) return null
      return { userId, accountId: session.accountId, game, generation: session.generation, revision: state.revision }
    },
    beginCompletion(scope) {
      const session = commandSession()
      if (scope.accountId !== session.accountId || scope.generation !== session.generation || scope.revision !== session.writer.state().revision) throw new Error('云端版本已变化，请重新确认。')
      session.replacing = true; emit()
      const pendingKey = 'yuanhub.star-plan-pending:' + session.accountId
      let protectedPlan = null
      const assertPlanOwner = () => {
        assertCurrent(session)
        if (!protectedPlan || storage.getItem(pendingKey) !== protectedPlan) throw new Error('计划保护记录已变化，请重新加载核对。')
      }
      // Lease is session-bound: an old account response cannot unlock/adopt a new one.
      return {
        protectPlan(context) {
          assertCurrent(session)
          if (context.account_id !== session.accountId || hasCommandPending(session.accountId)) throw new Error('计划保存仍待核对，请重新加载。')
          protectedPlan = JSON.stringify(businessState(context.state))
          storage.setItem(pendingKey, protectedPlan)
          assertPlanOwner()
        },
        async completePlan(context, adoptLocal) {
          assertPlanOwner()
          const next = businessState(context.state), expected = JSON.parse(protectedPlan)
          if (context.account_id !== session.accountId || next.revision !== expected.revision || !businessSame(next, expected)) throw new Error('计划回执与保护记录不一致，请重新加载核对。')
          await adoptLocal(productSnapshot(next))
          assertPlanOwner()
          const local = await session.handle.getCloudBusinessSnapshot()
          assertPlanOwner()
          if (!samePlanInventory(next, local) || stable(next.planTargets) !== stable(local.planTargets)) throw new Error('云端计划已保存，本机尚未采用，请重新加载核对。')
          if (!session.writer.adopt(next)) throw new Error('云端版本无法采用，请重新加载核对。')
          assertPlanOwner()
          storage.removeItem(pendingKey)
          protectedPlan = null
        },
        cancelPlan() {
          assertPlanOwner()
          storage.removeItem(pendingKey)
          protectedPlan = null
        },
        isCurrent() { return active === session && selectedHostAccount()?.accountId === session.accountId && session.writer.isActive() },
        adopt(context) {
          if (active !== session || selectedHostAccount()?.accountId !== session.accountId || context.account_id !== session.accountId) throw new Error('账号已切换，原操作仍待恢复。')
          const next = businessState(context.state)
          if (next.generation < session.generation || (next.generation === session.generation && next.revision < session.writer.state().revision)) throw new Error('回执版本已过期，请重新读取。')
          if (!session.writer.adopt(next)) throw new Error('云端版本无法采用，请恢复原操作。')
        },
        async refresh() {
          assertCurrent(session)
          const next = await readBusiness(session.accountId)
          assertCurrent(session)
          if (next.generation < session.generation || (next.generation === session.generation && next.revision < session.writer.state().revision)) throw new Error('云端回执版本已过期，请重新核对。')
          await session.handle.applyCloudBusinessSnapshot(next)
          assertCurrent(session)
          if (!session.writer.adopt(next)) throw new Error('云端已保存，本机版本尚未采用，请重新加载核对。')
        },
        fail(error) { if (active === session) { session.error = error; emit() } },
        release() { session.replacing = false; if (active === session) emit() },
      }
    },
    retry, discardAndReload, canReloadCloud,
    leave() { active?.writer?.stop(); active = null; ++sequence; emit() },
    needsRetry: () => Boolean(active?.ready && (active.error || active.writer?.state().pending || active.writer?.state().error)),
    ocrRebuildScope() { const session = commandSession(); return { accountId: session.accountId, generation: session.generation, revision: session.writer.state().revision } },
    async applyRecoveredPlan(snapshot, scope) {
      const session = commandSession()
      if (!scope || scope.accountId !== session.accountId || scope.generation !== session.generation || scope.revision !== session.writer.state().revision) throw new Error('云端版本已变化，请重新预览。')
      session.replacing = true; emit()
      const pendingKey = 'yuanhub.star-plan-pending:' + session.accountId
      let pendingRaw, writeStarted = false
      try {
        const current = await readBusiness(session.accountId)
        assertCurrent(session)
        if (current.generation !== scope.generation || current.revision !== scope.revision ||
            !samePlanInventory(current, snapshot) || hasCommandPending(session.accountId)) {
          throw Object.assign(new Error('当前背包或云端版本已变化，计划尚未保存，请重新加载后预览。'), { status: 409 })
        }
        if (!Object.keys(snapshot.planTargets).length || stable(current.planTargets) === stable(snapshot.planTargets)) {
          return productSnapshot(current)
        }
        // Only plan targets come from the preview. The current cloud bag owns all other fields.
        const incoming = { ...current, planTargets: clone(snapshot.planTargets) }
        pendingRaw = JSON.stringify({ ...incoming, revision: scope.revision + 1, reason: 'apply_recovered_plan' })
        storage.setItem(pendingKey, pendingRaw)
        writeStarted = true
        const response = await patchState(session.accountId, stateBody(incoming, scope.revision))
        const saved = businessState(response.state)
        assertCurrent(session)
        if (storage.getItem(pendingKey) !== pendingRaw || saved.generation !== scope.generation || !businessSame(saved, incoming, 'inherited')) {
          throw new Error('计划保存结果尚未确认，请重新加载核对，不要重复继承。')
        }
        if (!session.writer.adopt(saved)) throw new Error('云端版本无法采用，请重新加载。')
        storage.removeItem(pendingKey)
        return productSnapshot(saved)
      } catch (error) {
        if (!writeStarted || explicitlyRejected(error)) {
          session.error = error
          await rollbackRejectedStarPlanIntent({ operation: 'plan', accountId: session.accountId, snapshot, scope })
          if (pendingRaw && storage.getItem(pendingKey) === pendingRaw) storage.removeItem(pendingKey)
        }
        session.error = storage.getItem(pendingKey)
          ? Object.assign(new Error('计划保存结果尚未确认，请重新加载核对，不要重复继承。', { cause: error }), { code: 'star_plan_uncertain' }) : error
        throw session.error
      }
      finally { session.replacing = false; if (active === session) emit() }
    },
    rebuildOcr: async (snapshot, recoveryPointId, scope) => productSnapshot(businessState((await rebuild(snapshot, 'pre_ocr_rebuild', recoveryPointId, scope)).state)),
    replaceImport: async snapshot => {
      const response = await rebuild(snapshot, 'import_data_safety')
      return { ...response, snapshot: businessState(response.state) }
    },
    restoreLocal: async snapshot => {
      const response = await rebuild(snapshot, 'restore_local')
      return { snapshot: businessState(response.state), summary: response.recovery_summary ?? response.recoverySummary,
        recovery_point: response.recovery_point ?? response.recoveryPoint }
    },
    listRecoveryPoints: async () => {
      const session = active
      if (!session) throw new Error('当前星石账号尚未就绪。')
      assertCurrent(session)
      const points = await listPoints(session.accountId)
      assertCurrent(session)
      return points.map(point => ({
        restorePointId: pick(point, 'recovery_point_id', 'recoveryPointId'), reason: point.reason,
        createdAt: pick(point, 'created_at', 'createdAt'),
        workspaceRevision: pick(point, 'source_generation', 'sourceGeneration'),
        inventoryCount: pick(point, 'inventory_count', 'inventoryCount'),
        plannedCount: pick(point, 'planned_count', 'plannedCount'),
        bagCurrentCount: pick(point.bag, 'current_count', 'currentCount'), bagCapacity: point.bag?.capacity,
        loadoutCount: pick(point, 'slot_count', 'slotCount') ?? null,
        loadoutOperatorCount: pick(point, 'operator_count', 'operatorCount') ?? null,
        historicalLoadoutAvailable: pick(point, 'loadout_available', 'loadoutAvailable') ?? false,
      }))
    },
    restorePoint: restore, state: () => active }
}
