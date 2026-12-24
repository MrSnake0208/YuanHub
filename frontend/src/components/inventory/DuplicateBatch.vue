<template>
  <Teleport to="body">
    <div class="db-mask" v-on="backdropClose">
      <section ref="panel" class="db" :inert="!!join" role="dialog" aria-modal="true" aria-label="补重复次数" tabindex="-1">
        <header class="db-head">
          <div>
            <h3>补重复次数</h3>
            <p v-if="pace" class="sh-num">按你有记录的 {{ pace.count }} 位推的，多数每月捡 {{ month(pace.low) }}–{{ month(pace.high) }} 片</p>
            <p v-else-if="snapshot.join_date">有记录的密探还太少，推不出来</p>
            <p v-else>填了入坑日期，能帮你推<button type="button" class="sh-btn-text" :disabled="busy" aria-haspopup="dialog" @click="join = $event.currentTarget">填入坑日期</button></p>
          </div>
          <button type="button" class="db-close touch-target" :disabled="busy" aria-label="关闭" @click="requestClose"><X :size="18" /></button>
        </header>
        <p v-if="!join && (error || invalid)" role="alert" class="sh-edit-error">{{ error || invalid }}</p>
        <div class="db-body sh-num" tabindex="0" role="region" aria-label="密探列表">
          <template v-for="group in groups" :key="group.title">
            <h4 v-if="group.rows.length">{{ group.title }}<i>{{ group.rows.length }} 位</i></h4>
            <div v-for="row in group.rows" :key="row.id" class="db-row" :class="{ 'is-ask': row.guess.best == null }">
              <AgentIcon :row="row" />
              <span class="db-name"><strong>{{ row.name }}</strong><small>共 {{ row.total }} 片</small></span>
              <span class="db-picks" role="group" :aria-label="row.name + '重复几次'">
                <button v-for="item in row.guess.near" :key="item.count" type="button" :disabled="busy"
                  :aria-pressed="!row.other && row.pick === item.count" @click="choose(row, item.count)">
                  {{ item.count }} 次<small v-if="row.guess.best == null">{{ shortPace(item.daysPerPiece) || '捡 ' + item.picked + ' 片' }}</small>
                </button>
                <button v-if="row.guess.max >= 5" type="button" :disabled="busy" :aria-pressed="row.other"
                  @click="choose(row, row.pick ?? 0, true)">其他</button>
                <PlannerLedgerStepper v-if="row.other" :label="row.name + '重复抽到次数'" :value="row.pick" :disabled="busy"
                  @change="row.pick = $event" />
              </span>
              <span v-if="row.guess.best != null" class="db-result">{{ result(row) }}</span>
            </div>
          </template>
          <p v-if="autoCount" class="db-auto">另外 {{ autoCount }} 位不到 80 片，没有重复过，已按 0 次算</p>
        </div>
        <footer class="db-foot">
          <span class="sh-num">{{ !list.length ? '没有需要补的密探' : left ? '还有 ' + left + ' 位没选，可以先空着' : '都选好了' }}</span>
          <button type="button" class="sh-btn-ghost" :disabled="busy" @click="requestClose">取消</button>
          <button type="button" class="sh-btn-primary sh-num" :disabled="busy || !chosen.length || !!invalid" @click="submit()">
            {{ busy && !join ? '保存中…' : chosen.length ? '保存 ' + chosen.length + ' 位' : '保存' }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
  <JoinDateEditor v-if="join" nested :anchor="join" :today="snapshot.today" :busy="busy" :error="error"
    @close="closeJoin" @save="submit($event)" />
</template>

<script setup>
import { computed, nextTick, ref, shallowRef } from 'vue'
import { X } from '@lucide/vue'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { candidates, commonPace, missingDraws, shortPace } from '../../data/inventory/duplicateEstimate.js'
import { dialog } from '../../utils/dialog.js'
import PlannerLedgerStepper from '../operator/PlannerLedgerStepper.vue'
import AgentIcon from './HeartScheduleIcon.vue'
import JoinDateEditor from './JoinDateEditor.vue'
import { AGENT_MAP } from './inventoryLedger.js'

const props = defineProps({ batch: Object, save: Function })
const emit = defineEmits(['close'])
const panel = ref(null)
const busy = ref(false)
const join = shallowRef(null)
const error = ref('')
const snapshot = shallowRef(props.batch)
const pace = computed(() => commonPace(snapshot.value.items))
const autoCount = computed(() => Object.values(snapshot.value.items).filter(info => info.auto && info.total < 80).length)
const list = ref([])
const groups = computed(() => [
  { title: pace.value ? '推不准，请你选' : '请你选', rows: list.value.filter(row => row.guess.best == null) },
  { title: '推好了，看一眼对不对', rows: list.value.filter(row => row.guess.best != null) }
])
const chosen = computed(() => list.value.filter(row => row.pick != null))
const left = computed(() => list.value.length - chosen.value.length)
const invalid = computed(() => {
  if (chosen.value.length > 200) return '一次最多保存 200 位'
  const row = chosen.value.find(row => !Number.isInteger(row.pick) || row.pick < 0 || row.pick > row.guess.max)
  return row ? row.name + '的重复次数要填 0 到 ' + row.guess.max + ' 之间的整数' : ''
})
const month = value => Math.round(value * 30)
function result(row) {
  if (row.pick == null) return '先空着'
  const item = row.guess.option(row.pick)
  const label = shortPace(item.daysPerPiece)
  return '平时 ' + item.picked + ' 片' + (label ? ' · ' + label : '')
}

// 只在打开、补入坑日或冲突重读后重新分组，点选不会改变行的位置。
function rebuild(conflict = false) {
  const previous = new Map(list.value.map(row => [row.id, row]))
  snapshot.value = props.batch
  list.value = Object.entries(snapshot.value.items).filter(([, info]) => missingDraws(info)).map(([id, info]) => {
    const agent = AGENT_MAP[id] || { id, name: id }
    const guess = candidates(info, pace.value)
    const old = previous.get(id)
    const keep = old && (conflict || old.manual)
    const pick = keep ? (old.pick > guess.max ? null : old.pick) : guess.best
    const other = pick != null && !guess.near.some(item => item.count === pick)
    return { id, agent, name: agent.name, total: info.total, basis: info.basis, guess, pick, other, manual: keep && old.manual }
  })
}
rebuild()
function choose(row, count, other = false) {
  row.pick = row.other === other && row.pick === count ? null : count
  row.other = other && row.pick != null
  row.manual = true
}
function closeJoin() {
  join.value = null
  error.value = ''
}
async function submit(date) {
  if (busy.value || (date == null && (!chosen.value.length || invalid.value))) return
  busy.value = true
  error.value = ''
  const change = date != null ? { action: 'join', join_date: date } : {
    action: 'draws_batch',
    items: chosen.value.map(row => ({ operator_id: row.id, basis: row.basis, total: row.pick }))
  }
  try {
    await props.save({ ...change, expected_revision: snapshot.value.revision })
    if (date == null) return emit('close')
    await nextTick()
    rebuild()
    closeJoin()
  } catch (e) {
    if (e?.status === 409) {
      await nextTick()
      if (join.value) closeJoin()
      if (snapshot.value === props.batch) {
        error.value = '记录变了，没读到最新盘点，请重试。'
      } else {
        rebuild(true)
        error.value = '记录变了，请重新核对。'
      }
    } else error.value = '这次没保存，请重试。'
  } finally {
    busy.value = false
  }
}
async function requestClose() {
  if (busy.value || join.value) return
  if (list.value.some(row => row.manual && (row.pick != null || row.guess.best != null)) &&
    !await dialog.confirm({ title: '放弃未保存的修改？', message: '这次填写的内容会丢失。', confirmText: '放弃修改', cancelText: '继续编辑' })) return
  emit('close')
}
const backdropClose = useBackdropClose(requestClose, { busy })
useBodyScrollLock(true)
useModalFocus(() => true, panel, {
  initialFocus: () => panel.value, onEscape: requestClose, preventScroll: true, shouldRestoreFocus: () => false
})
</script>

<style scoped>
.db-mask { position: fixed; z-index: var(--z-overlay-panel); inset: 0; display: grid; place-items: center; background: var(--theme-overlay, rgba(var(--theme-shadow-rgb, 73, 59, 44), .38)); }
.db { outline: 0; display: flex; flex-direction: column; box-sizing: border-box; width: min(680px, calc(100vw - 32px)); height: min(660px, calc(100dvh - 64px)); border: 1px solid var(--line); border-radius: 14px; background: var(--surface); color: var(--ink); overflow: hidden; }
.db-head { display: flex; justify-content: space-between; gap: 12px; padding: 14px 16px 12px; border-bottom: 1px solid var(--line); }
.db-head h3 { margin: 0; font: 900 18px var(--font-s); }
.db-head p { margin: 3px 0 0; color: var(--ink-60); font-size: 12.5px; }
.db-head p .sh-btn-text { margin-left: 6px; }
.db-close { display: grid; flex: none; place-items: center; width: 32px; height: 32px; min-height: 0; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); cursor: pointer; }
.db-body { scroll-padding-top: 42px; flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
.db-body h4 { position: sticky; top: 0; z-index: 1; margin: 0; padding: 12px 16px 6px; background: var(--surface); font: 900 15px var(--font-s); }
.db-body h4 i { margin-left: 7px; color: var(--ink-60); font: 700 11.5px var(--font-b); }
.db-row { display: grid; grid-template-columns: 28px 128px minmax(0, 1fr) auto; align-items: center; gap: 10px; min-height: 44px; padding: 0 16px; border-top: 1px solid var(--line); font-size: 13px; }
h4 + .db-row { border-top: 0; }
.db-row.is-ask { grid-template-columns: 28px 128px minmax(0, 1fr); min-height: 56px; background: color-mix(in srgb, var(--yellow) 18%, var(--surface)); }
.db-name { display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px; min-width: 0; overflow-wrap: anywhere; }
.db-name small, .db-result { color: var(--ink-60); font-size: 12px; white-space: nowrap; }
.db-picks { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
.db-picks > button { position: relative; min-width: 46px; height: 28px; min-height: 0; padding: 0 8px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font-size: 12.5px; font-weight: 800; white-space: nowrap; cursor: pointer; }
.db-picks > button::after { content: ''; position: absolute; inset: -7px -3px; }
.is-ask .db-picks > button { display: grid; place-content: center; justify-items: center; min-width: 70px; height: 42px; line-height: 1.25; }
.db-picks small { color: var(--ink-60); font-size: 11px; font-weight: 700; }
.db-picks [aria-pressed='true'] { border-color: var(--accent); background: var(--yellow); }
.db-picks [aria-pressed='true'] small { color: var(--ink); }
.db-auto { margin: 0; padding: 14px 16px; border-top: 1px solid var(--line); color: var(--ink-60); font-size: 12px; }
.db-foot { display: flex; align-items: center; gap: 8px; padding: 10px 16px; border-top: 1px solid var(--line); font-size: 12.5px; }
.db-foot span { flex: 1; color: var(--ink-60); }
.db-foot button { height: 34px; }
.db-row:has(.ledger-stepper) { padding-block: 9px; }
.is-ask .db-picks > button::after { inset-block: -2px; }
@media (max-width: 767px) {
  .db-mask { place-items: end stretch; }
  .db { width: 100%; height: 92dvh; border-width: 1px 0 0; border-radius: 18px 18px 0 0; }
  .db-row, .db-row.is-ask { grid-template-columns: 28px minmax(0, 1fr) auto; gap: 6px 10px; padding-block: 9px; }
  .db-picks { grid-column: 2 / -1; grid-row: 2; }
  .is-ask .db-picks > button { flex: 0 1 74px; min-width: 70px; padding: 0 4px; }
  .db-foot { padding-bottom: calc(10px + env(safe-area-inset-bottom)); }
}
</style>
