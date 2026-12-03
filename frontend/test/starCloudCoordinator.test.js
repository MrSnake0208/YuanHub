import test from 'node:test'
import assert from 'node:assert/strict'
import { createStarCloudCoordinator } from '../src/pages/star/starCloudCoordinator.js'

const storage = () => {
  const values = new Map()
  return { getItem: key => values.get(key) ?? null, setItem: (key, value) => values.set(key, value), removeItem: key => values.delete(key) }
}
const local = () => ({ inventory: [{ starInstanceId: 'main.1', kind: '主星', name: '天府', quality: '橙', level: 20 }], planTargets: { 'main.1': 40 }, bag: { currentCount: 1, capacity: 40 }, experience: { orange: 2, purple: null, white: null } })
const remote = (generation = 2, revision = 5) => ({ generation, revision, inventory: [{ instance_id: 'main.1', kind: 'main', name: '天府', quality: 'orange', level: 20 }], plan_targets: { 'main.1': 40 }, bag: { current_count: 1, capacity: 40 }, experience: { orange: 2, purple: null, white: null } })
const handle = () => ({ getCloudBusinessSnapshot: async () => local(), applyCloudBusinessSnapshot: async () => {} })
const tick = () => new Promise(resolve => setTimeout(resolve, 0))
const deferred = () => { let resolve; return { promise: new Promise(done => { resolve = done }), resolve } }

for (const committedBeforeLoss of [false, true]) test(`uncertain JSON rebuild fences a second POST and reload reads authority (${committedBeforeLoss})`, async () => {
  let current = remote(), posts = 0; const persistent = storage()
  const options = { selectedHostAccount: () => ({accountId:'a'}), storage: persistent,
    getState: async () => current, rebuildState: async () => {
      posts++; if (committedBeforeLoss) current = remote(3,6)
      throw new TypeError('lost response')
    } }
  const c = createStarCloudCoordinator(options); await c.enter(handle())
  await assert.rejects(c.replaceImport(local()), error => error.code === 'star_rebuild_uncertain')
  await assert.rejects(c.replaceImport(local()), /未完成/)
  assert.equal(posts, 1); assert.equal(c.committed({accountId:'a', snapshot:local()}), false)
  assert.equal(c.completionScope('fake','如鸢'),null)
  const remount = createStarCloudCoordinator(options); await remount.enter(handle())
  assert.equal(remount.needsRetry(), !committedBeforeLoss)
  assert.equal(posts,1,'reload never retries POST')
  assert.equal(!!persistent.getItem('yuanhub.star-rebuild-pending:a'), !committedBeforeLoss)
})

test('explicit JSON rejection leaves no uncertain rebuild lock', async () => {
  const persistent = storage()
  const c = createStarCloudCoordinator({ selectedHostAccount: () => ({accountId:'a'}), storage:persistent,
    getState:async()=>remote(), rebuildState:async()=>{throw Object.assign(Error('invalid'),{status:422})} })
  await c.enter(handle()); await assert.rejects(c.replaceImport(local()), /invalid/)
  assert.equal(c.state().error,undefined);assert.equal(persistent.getItem('yuanhub.star-rebuild-pending:a'),null)
})

for (const status of [400,401,403,404,409,422]) test(`explicit OCR ${status} releases the intent and allows another attempt after reload`, async () => {
  let rejected = true, posts = 0
  const persistent = storage(), error = Object.assign(new Error('rebuild rejected'), { status })
  const options = { selectedHostAccount: () => ({accountId:'a'}), storage: persistent, getState: async () => remote(),
    rebuildState: async () => { posts++; if (rejected) throw error; return { state: { ...remote(3,6), plan_targets: {} } } } }
  const c = createStarCloudCoordinator(options); await c.enter(handle())
  await assert.rejects(c.rebuildOcr(local(), 'point'), e => e === error)
  assert.equal(persistent.getItem('yuanhub.star-rebuild-pending:a'), null)
  const remount = createStarCloudCoordinator(options); await remount.enter(handle())
  assert.equal(remount.needsRetry(), false)
  rejected = false; await remount.rebuildOcr(local(), 'point')
  assert.equal(posts, 2); assert.equal(remount.state().generation, 3)
})

test('identity-changed OCR responses remain uncertain and cannot release the original command', async () => {
  const persistent = storage()
  const c = createStarCloudCoordinator({ selectedHostAccount: () => ({accountId:'a'}), storage: persistent,
    getState: async () => remote(), rebuildState: async () => { throw Object.assign(new Error('identity changed'), {status:401,code:'request_identity_changed'}) } })
  await c.enter(handle()); await assert.rejects(c.rebuildOcr(local(), 'point'), e => e.code === 'star_rebuild_uncertain')
  assert.ok(persistent.getItem('yuanhub.star-rebuild-pending:a'))
  assert.equal(c.needsRetry(), true)
})

test('failed local rollback retains the cloud intent and blocks another OCR command', async t => {
  const previous = globalThis.indexedDB
  globalThis.indexedDB = { open() { const request = {}; queueMicrotask(() => { request.error = Error('storage fault'); request.onerror() }); return request } }
  t.after(() => { if (previous === undefined) delete globalThis.indexedDB; else globalThis.indexedDB = previous })
  let posts = 0
  const persistent = storage(), c = createStarCloudCoordinator({ selectedHostAccount: () => ({accountId:'a'}), storage: persistent,
    getState: async () => remote(), rebuildState: async () => { posts++; throw Object.assign(Error('rejected'), {status:422}) } })
  await c.enter(handle()); await assert.rejects(c.rebuildOcr(local(), 'point'), /storage fault/)
  assert.ok(persistent.getItem('yuanhub.star-rebuild-pending:a')); assert.equal(c.needsRetry(), true)
  await assert.rejects(c.rebuildOcr(local(), 'point'), /未完成/); assert.equal(posts, 1)
})

test('lost restore response blocks repeat until authority is read', async () => {
  let posts=0;const c=createStarCloudCoordinator({selectedHostAccount:()=>({accountId:'a'}),storage:storage(),getState:async()=>remote(),
    restorePoint:async()=>{posts++;throw new TypeError('lost')} })
  await c.enter(handle()); await assert.rejects(c.restorePoint('point'),e=>e.code==='star_restore_uncertain')
  await assert.rejects(c.restorePoint('point'),/未完成/);assert.equal(posts,1)
})

test('one StarState writer hydrates and sends generation fenced PATCH', async () => {
  const writes = []
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(),
    getState: async () => remote(), patchState: async (_account, body) => {
      writes.push(body)
      return { state: { ...remote(), revision: 6, bag: body.bag } }
    } })
  assert.equal(await coordinator.enter(handle()), true)
  const changed = local(); changed.bag.currentCount = 2
  assert.equal(coordinator.committed({ accountId: 'a', snapshot: changed }), true)
  await tick(); await tick()
  assert.equal(writes.length, 1)
  assert.equal(writes[0].expected_generation, 2)
  assert.equal(writes[0].expected_revision, 5)
  assert.deepEqual(writes[0].inventory.map(item => item.instance_id), ['main.1'])
  assert.equal(coordinator.state().writer.state().revision, 6)
})

test('network failure retains one account bound draft for retry', async () => {
  let fail = true
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(),
    getState: async () => remote(), patchState: async (_account, body) => {
      if (fail) throw new Error('network down')
      return { state: { ...remote(), revision: 6, bag: body.bag } }
    } })
  await coordinator.enter(handle())
  const changed = local(); changed.bag.currentCount = 2
  coordinator.committed({ accountId: 'a', snapshot: changed })
  await tick(); await tick()
  assert.equal(coordinator.needsRetry(), true)
  assert.equal(coordinator.state().writer.state().pending.bag.currentCount, 2)
  fail = false
  assert.equal(await coordinator.retry(), true)
  assert.equal(coordinator.needsRetry(), false)
})

test('inflight account A PATCH remains bound to A and its late response cannot replace account B state', async () => {
  let selected = 'a'
  const started = deferred(), response = deferred(), writes = [], states = []
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: selected }), storage: storage(),
    getState: async account => account === 'a' ? remote(2, 5) : remote(7, 11),
    patchState: async (account, body) => { writes.push({ account, body }); started.resolve(); return response.promise },
    onState: state => states.push(state) })
  assert.equal(await coordinator.enter(handle()), true)
  const changed = local(); changed.bag.currentCount = 2
  assert.equal(coordinator.committed({ accountId: 'a', snapshot: changed }), true)
  await started.promise
  selected = 'b'
  assert.equal(await coordinator.enter(handle()), true)
  response.resolve({ state: { ...remote(2, 6), bag: { current_count: 2, capacity: 40 } } })
  await tick(); await tick()
  assert.equal(writes.length, 1)
  assert.equal(writes[0].account, 'a')
  assert.equal(writes[0].body.expected_generation, 2)
  assert.equal(coordinator.state().accountId, 'b')
  assert.equal(coordinator.state().generation, 7)
  assert.equal(coordinator.state().writer.state().revision, 11)
  assert.equal(states.at(-1).accountId, 'b')
  assert.equal(coordinator.committed({ accountId: 'a', snapshot: changed }), false)
})

test('failed account A write retries only A and refuses a newer generation', async () => {
  let selected = 'a', fail = true, newerGeneration = false
  const writes = []
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: selected }), storage: storage(),
    getState: async account => account === 'b' ? remote(8, 3) : newerGeneration ? remote(3, 7) : remote(2, 5),
    patchState: async (account, body) => {
      writes.push({ account, body })
      if (fail) throw new Error('network down')
      return { state: { ...remote(2, 6), bag: body.bag } }
    } })
  await coordinator.enter(handle())
  const changed = local(); changed.bag.currentCount = 2
  coordinator.committed({ accountId: 'a', snapshot: changed })
  await tick(); await tick()
  assert.equal(coordinator.needsRetry(), true)
  selected = 'b'
  await coordinator.enter(handle())
  assert.equal(coordinator.needsRetry(), false)
  selected = 'a'
  await coordinator.enter(handle())
  assert.equal(coordinator.needsRetry(), true)
  fail = false
  assert.equal(await coordinator.retry(), true)
  assert.equal(writes.length, 2)
  assert.ok(writes.every(write => write.account === 'a' && write.body.expected_generation === 2))
  assert.equal(coordinator.needsRetry(), false)

  const next = local(); next.bag.currentCount = 3
  fail = true
  coordinator.committed({ accountId: 'a', snapshot: next })
  await tick(); await tick()
  assert.equal(coordinator.needsRetry(), true)
  const beforeRetry = writes.length
  newerGeneration = true
  assert.equal(await coordinator.retry(), false)
  assert.equal(writes.length, beforeRetry)
  assert.equal(coordinator.needsRetry(), true)
})

test('OCR rebuild clears plan before deferred inheritance and adopts generation without PATCH', async () => {
  let body = null, patches = 0
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(),
    getState: async () => remote(), patchState: async () => { patches++; throw new Error('unexpected PATCH') },
    rebuildState: async (_account, request) => { body = request; return { state: { ...remote(3, 6), plan_targets: {} } } } })
  await coordinator.enter(handle())
  const productResult = await coordinator.rebuildOcr(local(), 'point-1')
  assert.deepEqual(Object.keys(productResult).sort(), ['bag', 'experience', 'inventory', 'planTargets'])
  assert.equal(body.reason, 'pre_ocr_rebuild')
  assert.equal(body.expected_generation, 2)
  assert.equal(body.recovery_point_id, 'point-1')
  assert.deepEqual(body.plan_targets, {})
  assert.equal(coordinator.state().generation, 3)
  assert.equal(patches, 0)
})

test('JSON replacement and restore use rebuild or restore with generation CAS', async () => {
  const requests = []
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(),
    getState: async () => remote(), rebuildState: async (_account, body) => {
      requests.push(body)
      return { state: remote(3, 6), recovery_point: { recovery_point_id: 'safety' } }
    }, restorePoint: async (_account, pointId, body) => {
      requests.push({ pointId, ...body })
      return { state: remote(4, 7), recovery_summary: { restored_slots: 2 }, recovery_point: { recovery_point_id: 'restore-safety' } }
    } })
  await coordinator.enter(handle())
  const importResult = await coordinator.replaceImport(local())
  assert.equal(importResult.recovery_point.recovery_point_id, 'safety')
  assert.equal(requests[0].reason, 'import_data_safety')
  const restored = await coordinator.restorePoint('old')
  assert.equal(requests[1].pointId, 'old')
  assert.equal(requests[1].expected_generation, 3)
  assert.equal(restored.summary.restored_slots, 2)
  assert.equal(restored.snapshot.generation, 4)
  assert.equal(restored.recovery_point.recovery_point_id, 'restore-safety')
})

test('local restore exposes Backend safety RecoveryPoint ID', async () => {
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(),
    getState: async () => remote(), rebuildState: async (_account, body) => ({
      state: { ...remote(3, 6), inventory: body.inventory.map(star => ({ ...star, breakthrough_stage: null })) },
      recovery_point: { recovery_point_id: 'local-restore-safety' }, recovery_summary: { skipped_invalid_slots: 1 } }) })
  await coordinator.enter(handle())
  const restored = await coordinator.restoreLocal(local())
  assert.equal(restored.recovery_point.recovery_point_id, 'local-restore-safety')
  assert.equal(restored.summary.skipped_invalid_slots, 1)
  assert.equal(restored.snapshot.inventory[0].breakthroughStage, null)
})

test('recovery point list normalizes cloud metadata including absent historical loadout', async () => {
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(),
    getState: async () => remote(), listPoints: async () => [{ recovery_point_id: 'old', reason: 'pre_ocr_rebuild',
      created_at: '2026-09-19T00:00:00Z', source_generation: 2, inventory_count: 1, planned_count: 1,
      bag: { current_count: 1, capacity: 40 }, loadout_available: false, slot_count: null }] })
  await coordinator.enter(handle())
  assert.deepEqual(await coordinator.listRecoveryPoints(), [{ restorePointId: 'old', reason: 'pre_ocr_rebuild',
    createdAt: '2026-09-19T00:00:00Z', workspaceRevision: 2, inventoryCount: 1, plannedCount: 1,
    bagCurrentCount: 1, bagCapacity: 40, loadoutCount: null, loadoutOperatorCount: null, historicalLoadoutAvailable: false }])
})


test('expired OCR scope refuses a newer version before POST', async () => {
  let posts=0;
  const c=createStarCloudCoordinator({selectedHostAccount:()=>({accountId:'a'}),storage:storage(),getState:async()=>remote(),rebuildState:async()=>{posts++;}});
  await c.enter(handle());
  await assert.rejects(()=>c.rebuildOcr(local(),'point',{accountId:'a',generation:2,revision:4}),/版本已变化/);
  assert.equal(posts,0);
});

test('lost OCR response adopts exact authoritative readback without a second POST', async () => {
  let current=remote(),posts=0;
  const c=createStarCloudCoordinator({selectedHostAccount:()=>({accountId:'a'}),storage:storage(),getState:async()=>current,
    rebuildState:async()=>{posts++;current={...remote(3,6),plan_targets:{}};throw new Error('lost response');}});
  await c.enter(handle());
  const result=await c.rebuildOcr(local(),'point',c.ocrRebuildScope());
  assert.deepEqual(result.planTargets,{});assert.equal(c.state().generation,3);assert.equal(posts,1);
});

test('wrong OCR readback blocks confirmation and leaves local handoff uncommitted', async () => {
  let current=remote();
  const c=createStarCloudCoordinator({selectedHostAccount:()=>({accountId:'a'}),storage:storage(),getState:async()=>current,
    rebuildState:async()=>{current={...remote(3,6),plan_targets:{'main.1':40}};return {state:current};}});
  await c.enter(handle());
  await assert.rejects(()=>c.rebuildOcr(local(),'point'),/无法确认.*保存成功/);
  assert.equal(c.needsRetry(),true);assert.throws(()=>c.ocrRebuildScope(),/未完成/);
  assert.equal(c.committed({accountId:'a',snapshot:local()}),false);
});

test('old first readback remains uncertain and remount cannot repeat POST', async () => {
  let current=remote(),posts=0;const persistent=storage();
  const options={selectedHostAccount:()=>({accountId:'a'}),storage:persistent,getState:async()=>current,rebuildState:async()=>{posts++;throw new Error('lost');}};
  const c=createStarCloudCoordinator(options);await c.enter(handle());
  await assert.rejects(()=>c.rebuildOcr(local(),'point'),/无法确认.*保存成功/);
  await assert.rejects(()=>c.rebuildOcr(local(),'point'),/未完成/);
  const remount=createStarCloudCoordinator(options);await remount.enter(handle());
  await assert.rejects(()=>remount.rebuildOcr(local(),'point'),/未完成/);assert.equal(posts,1);
  current={...remote(3,6),plan_targets:{}};await remount.enter(handle());assert.equal(remount.needsRetry(),false);assert.equal(remount.state().generation,3);
});

test('account switch during OCR cannot adopt late account A response in B', async () => {
  let selected='a';const pending=deferred();
  const c=createStarCloudCoordinator({selectedHostAccount:()=>({accountId:selected}),storage:storage(),getState:async account=>account==='a'?remote():remote(7,9),rebuildState:async()=>pending.promise});
  await c.enter(handle());const rebuilding=c.rebuildOcr(local(),'point');selected='b';await c.enter(handle());pending.resolve({state:{...remote(3,6),plan_targets:{}}});
  await assert.rejects(()=>rebuilding,/账号已切换/);assert.equal(c.state().accountId,'b');assert.equal(c.state().generation,7);
});

test('only-plan recovery patches current generation and preserves inventory resources', async () => {
  let patch=null,posts=0;
  const c=createStarCloudCoordinator({selectedHostAccount:()=>({accountId:'a'}),storage:storage(),getState:async()=>({...remote(),plan_targets:{}}),
    patchState:async(_account,body)=>{patch=body;return {state:remote(2,6)};},rebuildState:async()=>{posts++;}});
  await c.enter(handle());const result=await c.applyRecoveredPlan(local(),c.ocrRebuildScope());
  assert.deepEqual(Object.keys(result).sort(),['bag','experience','inventory','planTargets']);
  assert.equal(patch.expected_generation,2);assert.equal(patch.expected_revision,5);assert.equal(posts,0);assert.equal(c.state().generation,2);
  assert.deepEqual(patch.inventory,remote().inventory);assert.deepEqual(patch.experience,remote().experience);
});

test('only-plan recovery rejects inventory changes and stale scope', async () => {
  let writes=0;
  const c=createStarCloudCoordinator({selectedHostAccount:()=>({accountId:'a'}),storage:storage(),getState:async()=>remote(),patchState:async()=>{writes++;}});
  await c.enter(handle())
  await assert.rejects(() => c.applyRecoveredPlan({ ...local(), inventory: [] }, c.ocrRebuildScope()), { status: 409 })
  assert.equal(writes, 0)
});

test('breakthrough hydrates and PATCH distinguishes explicit null from an old missing field', async () => {
  let hydrated, body
  const state = remote()
  state.inventory[0].breakthrough_stage = 2
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(),
    getState: async () => state, patchState: async (_account, value) => {
      body = value
      return { state: { ...state, revision: 6, inventory: value.inventory } }
    } })
  await coordinator.enter({ ...handle(), applyCloudBusinessSnapshot: async value => { hydrated = value } })
  assert.equal(hydrated.inventory[0].breakthroughStage, 2)
  const changed = local(); changed.inventory[0].breakthroughStage = null
  coordinator.committed({ accountId: 'a', snapshot: changed }); await tick(); await tick()
  assert.equal(body.inventory[0].breakthrough_stage, null)
  delete changed.inventory[0].breakthroughStage; changed.bag.currentCount = 3
  coordinator.committed({ accountId: 'a', snapshot: changed }); await tick(); await tick()
  assert.equal(Object.hasOwn(body.inventory[0], 'breakthrough_stage'), false)
})

test('OCR accepts a valid inherited gate only for matching undeclared instances, including a lost response', async () => {
  for (const [declared, lost, accepted] of [[undefined, false, true], [undefined, true, true], [1, false, false]]) {
    const persistent = storage(), snapshot = local()
    snapshot.inventory[0].starInstanceId = 'scan.1'
    if (declared !== undefined) snapshot.inventory[0].breakthroughStage = declared
    let current = remote()
    const c = createStarCloudCoordinator({ selectedHostAccount: () => ({accountId:'a'}), storage:persistent,
      getState: async () => current, rebuildState: async (_account, body) => {
        current = { ...remote(3, 6), plan_targets: {}, inventory: body.inventory.map(s => ({...s, breakthrough_stage: 2})) }
        if (lost) throw new TypeError('response lost')
        return {state:current}
      } })
    await c.enter(handle())
    if (accepted) {
      const result = await c.rebuildOcr(snapshot, 'point')
      assert.equal(result.inventory[0].breakthroughStage, 2)
      assert.equal(persistent.getItem('yuanhub.star-rebuild-pending:a'), null)
    } else {
      await assert.rejects(c.rebuildOcr(snapshot, 'point'), e => e.code === 'star_rebuild_uncertain')
    }
  }
})

for (const level of [20, 21]) test(`JSON rebuild reconciles inferred or unknown breakthrough at level ${level}`, async () => {
  const persistent = storage(), snapshot = local(); snapshot.inventory[0].level = level
  const coordinator = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: persistent,
    getState: async () => remote(), rebuildState: async (_account, body) => ({ state: {
      ...remote(3, 6), inventory: body.inventory.map(star => ({ ...star, breakthrough_stage: level === 20 ? null : 2 }))
    } }) })
  await coordinator.enter(handle())
  const result = await coordinator.replaceImport(snapshot)
  assert.equal(result.snapshot.inventory[0].breakthroughStage, level === 20 ? null : 2)
  assert.equal(coordinator.needsRetry(), false)
  assert.equal(persistent.getItem('yuanhub.star-rebuild-pending:a'), null)
})

for (const via of ['OCR response', 'OCR readback', 'JSON response', 'JSON reload']) {
  test(`omitted checkpoint stages adopt the inherited value via ${via}`, async () => {
    const persistent = storage(), key = 'yuanhub.star-rebuild-pending:a'
    const savedStage = 2
    let current = remote(), reads = 0, posts = 0
    current.inventory[0].breakthrough_stage = savedStage
    const options = {
      selectedHostAccount: () => ({ accountId: 'a' }), storage: persistent,
      getState: async () => { reads++; return current },
      rebuildState: async (_account, body) => {
        posts++
        assert.equal(Object.hasOwn(body.inventory[0], 'breakthrough_stage'), false)
        current = { ...remote(3, 6), plan_targets: body.plan_targets,
          inventory: [{ ...body.inventory[0], breakthrough_stage: savedStage }] }
        if (!via.endsWith('response')) throw new TypeError('lost response')
        return { state: current }
      },
    }
    let coordinator = createStarCloudCoordinator(options), adopted
    await coordinator.enter(handle())
    if (via === 'JSON reload') {
      await assert.rejects(coordinator.replaceImport(local()), { code: 'star_rebuild_uncertain' })
      coordinator = createStarCloudCoordinator(options)
      await coordinator.enter({ ...handle(), applyCloudBusinessSnapshot: async snapshot => { adopted = snapshot } })
    } else if (via === 'JSON response') {
      adopted = (await coordinator.replaceImport(local())).snapshot
    } else {
      adopted = await coordinator.rebuildOcr(local(), 'point')
    }
    assert.equal(adopted.inventory[0].breakthroughStage, savedStage)
    assert.equal(coordinator.state().writer.state().base.inventory[0].breakthroughStage, savedStage)
    assert.equal(persistent.getItem(key), null)
    assert.equal(coordinator.needsRetry(), false)
    assert.equal(posts, 1)
    assert.equal(reads, via.endsWith('response') ? 1 : 2)
  })
}

for (const [level, requested, returned] of [[20, null, 2], [20, 1, 2], [20, undefined, 0], [21, undefined, 1]]) {
  test(`OCR keeps the intent on a conflicting stage at level ${level} (${requested} -> ${returned})`, async () => {
    const persistent = storage(), snapshot = local()
    snapshot.inventory[0].level = level
    if (requested !== undefined) snapshot.inventory[0].breakthroughStage = requested
    let current = remote()
    const c = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: persistent,
      getState: async () => current, rebuildState: async (_account, body) => {
        current = { ...remote(3, 6), plan_targets: body.plan_targets, inventory: [{ ...body.inventory[0], breakthrough_stage: returned }] }
        return { state: current }
      } })
    await c.enter(handle())
    await assert.rejects(c.rebuildOcr(snapshot, 'point'), { code: 'star_rebuild_uncertain' })
    assert.ok(persistent.getItem('yuanhub.star-rebuild-pending:a'))
  })
}

test('explicit calibration sends a PATCH and missing stages reconcile a later lost PATCH', async () => {
  let current = remote(), writes = 0
  const c = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(),
    getState: async () => current, patchState: async (_account, body) => {
      writes++
      const stage = body.inventory[0].breakthrough_stage ?? current.inventory[0].breakthrough_stage
      current = { ...current, revision: current.revision + 1, bag: body.bag, inventory: [{ ...body.inventory[0], breakthrough_stage: stage }] }
      if (writes === 2) throw new TypeError('lost response')
      return { state: current }
    } })
  await c.enter(handle())
  const explicit = local(); explicit.inventory[0].breakthroughStage = 2
  c.committed({ accountId: 'a', snapshot: explicit }); await tick()
  assert.equal(writes, 1)
  const legacy = local(); legacy.bag.capacity++
  c.committed({ accountId: 'a', snapshot: legacy }); await tick()
  assert.equal(c.needsRetry(), true)
  assert.equal(await c.retry(), true)
  assert.equal(c.state().writer.state().base.inventory[0].breakthroughStage, 2)
  assert.equal(writes, 2)
})

for (const operation of ['ocr', 'import']) for (const result of ['saved', 'rejected']) {
  for (const [generation, revision] of [[3, 7], [4, 7]]) {
    test(`late ${operation} ${result} cannot clear a newer intent (${generation}/${revision})`, async () => {
      const persistent = storage(), reply = deferred(), key = 'yuanhub.star-rebuild-pending:a'
      let posts = 0
      const c = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: persistent,
        getState: async () => remote(), rebuildState: async () => { posts++; return reply.promise } })
      await c.enter(handle())
      const pending = operation === 'ocr' ? c.rebuildOcr(local(), 'point') : c.replaceImport(local())
      const expected = JSON.parse(persistent.getItem(key))
      const newer = JSON.stringify({ ...expected, generation, revision })
      persistent.setItem(key, newer)
      if (result === 'saved') reply.resolve({ state: { ...remote(3, 6), plan_targets: expected.planTargets } })
      else reply.resolve(Promise.reject(Object.assign(new Error('rejected'), { status: 422 })))
      await assert.rejects(pending, error => error.code === 'star_rebuild_uncertain')
      assert.equal(persistent.getItem(key), newer)
      assert.equal(c.state().generation, 2, 'the stale reply is not adopted')
      assert.equal(c.committed({ accountId: 'a', snapshot: local() }), false)
      assert.throws(() => c.ocrRebuildScope(), /未完成/)
      assert.equal(posts, 1)
    })
  }
}

test('uncertain OCR recovery keeps old or unreadable authority locked, then reconciles the exact commit', async () => {
  let current = remote(), readFails = false, posts = 0
  const persistent = storage(), key = 'yuanhub.star-rebuild-pending:a'
  const c = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: persistent,
    getState: async () => { if (readFails) throw new Error('offline'); return current },
    rebuildState: async () => { posts++; throw Object.assign(new Error('server result unknown'), { status: 500 }) } })
  await c.enter(handle())
  await assert.rejects(c.rebuildOcr(local(), 'point'), error => error.code === 'star_rebuild_uncertain')
  const intent = persistent.getItem(key)
  for (let i = 0; i < 2; i++) {
    assert.equal(await c.enter(handle()), true)
    assert.equal(c.needsRetry(), true)
    assert.equal(persistent.getItem(key), intent, 'an old read cannot prove the POST failed')
  }
  readFails = true
  assert.equal(await c.enter(handle()), false)
  assert.equal(persistent.getItem(key), intent)
  assert.equal(c.state().ready, false)
  readFails = false; current = { ...remote(3, 6), plan_targets: {} }
  let hydrated
  assert.equal(await c.enter({ ...handle(), applyCloudBusinessSnapshot: async value => { hydrated = value } }), true)
  assert.equal(persistent.getItem(key), null)
  assert.equal(c.needsRetry(), false)
  assert.equal(hydrated.generation, 3)
  assert.equal(posts, 1, 'all recovery attempts read; none replays rebuild')
})

for (const [generation, revision] of [[3, 7], [4, 6]]) {
  test(`re-entry cannot confirm a rebuild using a different authority version (${generation}/${revision})`, async () => {
    let current = remote()
    const persistent = storage(), key = 'yuanhub.star-rebuild-pending:a'
    const options = { selectedHostAccount: () => ({ accountId: 'a' }), storage: persistent,
      getState: async () => current, rebuildState: async () => { throw new TypeError('lost') } }
    const c = createStarCloudCoordinator(options); await c.enter(handle())
    await assert.rejects(c.rebuildOcr(local(), 'point'), error => error.code === 'star_rebuild_uncertain')
    const intent = persistent.getItem(key)
    current = { ...remote(generation, revision), plan_targets: {} }
    const remount = createStarCloudCoordinator(options); await remount.enter(handle())
    assert.equal(persistent.getItem(key), intent)
    assert.equal(remount.needsRetry(), true)
    assert.throws(() => remount.ocrRebuildScope(), /未完成/)
  })
}

test('late authority read and old completion lease cannot release another account pending rebuild', async () => {
  let selected = 'a', delayed = false
  const reply = deferred(), persistent = storage()
  const expectedB = { generation: 8, revision: 10, ...local() }
  const keyB = 'yuanhub.star-rebuild-pending:b', intentB = JSON.stringify(expectedB)
  const c = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: selected, gameVersion: '如鸢' }), storage: persistent,
    getState: async account => account === 'b' ? remote(7, 9) : delayed ? reply.promise : remote() })
  await c.enter(handle())
  const lease = c.beginCompletion(c.completionScope('owner', '如鸢'))
  delayed = true
  const oldRead = c.enter(handle())
  selected = 'b'; persistent.setItem(keyB, intentB)
  await c.enter(handle())
  reply.resolve(remote(3, 6)); assert.equal(await oldRead, false)
  lease.release()
  assert.equal(c.state().accountId, 'b')
  assert.equal(c.state().generation, 7)
  assert.equal(persistent.getItem(keyB), intentB)
  assert.equal(c.needsRetry(), true)
  selected = 'a'; delayed = false
  await c.enter(handle())
  assert.equal(c.needsRetry(), false)
  assert.equal(persistent.getItem(keyB), intentB)
})

test('rejected OCR rechecks its intent after asynchronous local rollback', async t => {
  const previous = globalThis.indexedDB, persistent = storage(), key = 'yuanhub.star-rebuild-pending:a'
  let newer
  globalThis.indexedDB = { open() { throw new Error('must not create a database') }, async databases() {
    newer = JSON.stringify({ ...JSON.parse(persistent.getItem(key)), generation: 4, revision: 7 })
    persistent.setItem(key, newer)
    return []
  } }
  t.after(() => { if (previous === undefined) delete globalThis.indexedDB; else globalThis.indexedDB = previous })
  const c = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: persistent,
    getState: async () => remote(), rebuildState: async () => { throw Object.assign(new Error('rejected'), { status: 422 }) } })
  await c.enter(handle())
  await assert.rejects(c.rebuildOcr(local(), 'point'), error => error.code === 'star_rebuild_uncertain')
  assert.equal(persistent.getItem(key), newer)
  assert.equal(c.needsRetry(), true)
})

test('unreadable local intent after a successful POST stays uncertain and blocks another write', async () => {
  const persistent = storage(), reply = deferred(), key = 'yuanhub.star-rebuild-pending:a'
  let unavailable = false, posts = 0
  const c = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }),
    storage: { ...persistent, getItem(name) { if (unavailable && name === key) throw new Error('storage unavailable'); return persistent.getItem(name) } },
    getState: async () => remote(), rebuildState: async () => { posts++; return reply.promise } })
  await c.enter(handle())
  const pending = c.replaceImport(local()), intent = persistent.getItem(key)
  unavailable = true; reply.resolve({ state: remote(3, 6) })
  await assert.rejects(pending, error => error.code === 'star_rebuild_uncertain')
  assert.equal(persistent.getItem(key), intent)
  assert.equal(c.needsRetry(), true)
  await assert.rejects(c.replaceImport(local()), /未完成/)
  assert.equal(posts, 1)
})

test('manual import lease refuses a malformed cloud read before applying a default empty backpack', async () => {
  let read = remote(), applied = 0
  const product = { ...handle(), applyCloudBusinessSnapshot: async () => { applied++ } }
  const c = createStarCloudCoordinator({ selectedHostAccount: () => ({ accountId: 'a' }), storage: storage(), getState: async () => read })
  await c.enter(product)
  applied = 0
  const lease = c.beginCompletion(c.ocrRebuildScope())
  read = { generation: 3, revision: 6 }
  await assert.rejects(lease.refresh(), /不完整/)
  assert.equal(applied, 0)
  lease.fail(new Error('unconfirmed import')); lease.release()
  assert.throws(() => c.ocrRebuildScope(), /未完成/)
})
