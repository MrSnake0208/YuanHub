<template>
  <Teleport to="body">
    <div class="db-mask" v-on="backdropClose">
      <section ref="panel" class="db" :inert="!!join" role="dialog" aria-modal="true" aria-label="补抽到次数" tabindex="-1">
        <header class="db-head">
          <div>
            <h3>补抽到次数</h3>
            <p v-if="!list.length">去招募记录自选后，再来核对心纸</p>
            <p v-else-if="snapshot.join_date && pace">次数选对了，速度就会和最近扫描到的差不多</p>
            <p v-else-if="snapshot.join_date">扫描满 30 天的密探还不到 5 位，推不出来</p>
            <p v-else>填了入坑日期，能帮你推<button type="button" class="sh-btn-text" :disabled="busy" aria-haspopup="dialog" @click="join = $event.currentTarget">填入坑日期</button></p>
          </div>
          <button type="button" class="db-close touch-target" :disabled="busy" aria-label="关闭" @click="requestClose"><X :size="18" /></button>
        </header>
        <p v-if="!join && (error || invalid)" role="alert" class="sh-edit-error">{{ error || invalid }}</p>
        <div class="db-body sh-num" tabindex="0" role="region" aria-label="密探列表">
          <p v-for="item in snapshot.unclaimed_choices" :key="item.pool_id" class="db-choice">
            <span>「{{ item.name }}」抽满 {{ item.pulls }}，{{ item.missing === item.pulls / 300 ? '还没记自选了谁' : '还有 ' + item.missing + ' 个自选没记' }}</span>
            <button type="button" class="sh-btn-text touch-target" :disabled="busy" @click="goRecruitment">去招募补上<ArrowUpRight :size="13" /></button>
          </p>
          <template v-for="group in groups" :key="group.title">
            <h4 v-if="group.rows.length">{{ group.title }}<i>{{ group.rows.length }} 位</i></h4>
            <div v-for="row in group.rows" :key="row.id" class="db-row" :class="{ 'is-ask': row.guess.best == null }">
              <AgentIcon :row="row" />
              <span class="db-name"><strong>{{ row.name }}</strong><small>{{ row.guess.anchor || '共 ' + row.total + ' 片' }}</small></span>
              <div class="db-options" role="group" :aria-label="row.name + '抽到几次'">
                <div class="db-picks" :class="{ 'is-hidden': row.other }" :inert="row.other">
                  <button v-for="item in row.guess.near" :key="item.count" type="button" :disabled="busy"
                    :aria-pressed="!row.other && row.pick === item.count" @click="choose(row, item.count)">
                    {{ row.guess.missing ? (item.count === row.current ? '现在 ' : '改成 ') : '' }}{{ item.count + 1 }} 次
                    <small><span>{{ item.pace }}</span><b v-if="item.judge && (row.guess.missing || row.guess.best == null)"
                      :class="{ 'is-danger': item.judge.tone === 'danger' }">{{ item.judge.verdict }}</b></small>
                  </button>
                </div>
                <div v-if="row.other" class="db-custom">
                  <span>抽到</span>
                  <OperatorStepper :min="1" :max="row.guess.max + 1" :label="row.name + '抽到次数'" :model-value="row.pick + 1"
                    :inert="busy" @update:model-value="row.pick = $event - 1" />
                  <span>次</span>
                </div>
              </div>
              <button v-if="row.guess.missing || row.guess.max >= 4 || row.other" type="button" class="sh-btn-text db-other touch-target"
                :aria-label="row.name + '其他次数'" :disabled="busy" :aria-pressed="row.other"
                @click="choose(row, row.pick ?? 0, true)">{{ row.other ? '取消' : '其他' }}</button>
            </div>
          </template>
          <p v-if="autoCount" class="db-auto">另外 {{ autoCount }} 位不到 80 片，已按抽到 1 次算</p>
        </div>
        <footer class="db-foot">
          <span class="sh-num">{{ !list.length ? '没有需要补的密探' : left ? '还有 ' + left + ' 位没选，可以先空着' : '都选好了' }}</span>
          <button type="button" class="sh-btn-ghost touch-target" :disabled="busy" @click="requestClose">取消</button>
          <button type="button" class="sh-btn-primary sh-num touch-target" :disabled="busy || !chosen.length || !!invalid" @click="submit()">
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
import { useRouter } from 'vue-router'
import { ArrowUpRight, X } from '@lucide/vue'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { candidates, commonPace, missingDraws, pickupPieces } from '../../data/inventory/duplicateEstimate.js'
import { dialog } from '../../utils/dialog.js'
import OperatorStepper from '../operator/editor/OperatorStepper.vue'
import AgentIcon from './HeartScheduleIcon.vue'
import JoinDateEditor from './JoinDateEditor.vue'
import { AGENT_MAP } from './inventoryLedger.js'

const props = defineProps({ batch: Object, save: Function })
const emit = defineEmits(['close'])
const router = useRouter()
const panel = ref(null)
const busy = ref(false)
const join = shallowRef(null)
const error = ref('')
const snapshot = shallowRef(props.batch)
const pace = computed(() => commonPace(snapshot.value.items))
const autoCount = computed(() => Object.values(snapshot.value.items).filter(info => info.auto && pickupPieces(info, 0) < 80).length)
const list = ref([])
const groups = computed(() => [
  { title: '可能漏记了', rows: list.value.filter(row => row.guess.missing) },
  { title: pace.value ? '推不准，请你选' : '请你选', rows: list.value.filter(row => row.guess.best == null) },
  { title: '推好了，看一眼对不对', rows: list.value.filter(row => !row.guess.missing && row.guess.best != null) }
])
const chosen = computed(() => list.value.filter(row => row.pick != null))
const left = computed(() => list.value.length - chosen.value.length)
const invalid = computed(() => {
  if (chosen.value.length > 200) return '一次最多保存 200 位'
  const row = chosen.value.find(row => !Number.isInteger(row.pick) || row.pick < 0 || row.pick > row.guess.max)
  return row ? row.name + '的抽到次数要填 1 到 ' + (row.guess.max + 1) + ' 之间的整数' : ''
})
// 只在打开、补入坑日或冲突重读后重新分组，点选不会改变行的位置。
function rebuild(conflict = false) {
  const previous = new Map(list.value.map(row => [row.id, row]))
  snapshot.value = props.batch
  list.value = Object.entries(snapshot.value.items).flatMap(([id, info]) => {
    const guess = candidates(info, pace.value)
    if (!missingDraws(info) && !guess.missing) return []
    const agent = AGENT_MAP[id] || { id, name: id }
    const old = previous.get(id)
    const keep = old && (conflict || old.manual)
    const pick = keep ? (old.pick > guess.max ? null : old.pick) : guess.best
    const other = pick != null && ((keep && old.other) || !guess.near.some(item => item.count === pick))
    return { id, agent, name: agent.name, current: info.duplicates, total: info.total, basis: info.basis, guess, pick, other, manual: keep && old.manual }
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
  return true
}
async function goRecruitment() {
  if (await requestClose()) router.push({ name: 'recruitment' })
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
.db-row { display: grid; grid-template-columns: 28px 124px minmax(0, 1fr); align-items: center; gap: 10px; min-height: 58px; padding: 6px 16px; border-top: 1px solid var(--line); font-size: 13px; }
h4 + .db-row { border-top: 0; }
.db-row.is-ask { background: color-mix(in srgb, var(--yellow) 18%, var(--surface)); }
.db-name strong { display: block; font-size: 14px; }
.db-name small { color: var(--ink-60); font-size: 12px; white-space: nowrap; }
.db-options { position: relative; min-width: 0; }
.db-picks { display: flex; gap: 6px; }
.db-picks.is-hidden { visibility: hidden; }
.db-custom { position: absolute; inset: 0; display: flex; align-items: center; gap: 6px; }
.db-custom .num-stepper { width: 128px; }
.db-other { grid-column: 4; grid-row: 1; }
.db-picks span, .db-picks b { white-space: nowrap; }
.db-picks b { font-weight: inherit; }
.db-picks b::before { content: '，'; color: var(--ink-60); }
.db-picks button { position: relative; min-width: 0; min-height: 44px; padding: 4px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font-size: 13px; font-weight: 800; line-height: 1.3; white-space: normal; cursor: pointer; }
.db-picks small { display: flex; flex-wrap: wrap; justify-content: center; color: var(--ink-60); font-size: 11.5px; font-weight: 700; }
.db-picks b.is-danger { color: var(--theme-danger-text, var(--rouge)); }
.db-picks [aria-pressed='true'] { border-color: var(--accent); background: var(--yellow); }
.db-picks [aria-pressed='true'] small { color: var(--ink); }
.db-choice { display: flex; align-items: center; justify-content: space-between; gap: 10px; margin: 0; padding: 10px 16px; border-bottom: 1px solid var(--line); background: color-mix(in srgb, var(--yellow) 26%, var(--surface)); font-size: 13px; font-weight: 700; }
.db-choice button { flex: none; }
.db-auto { margin: 0; padding: 14px 16px; border-top: 1px solid var(--line); color: var(--ink-60); font-size: 12px; }
.db-foot { display: flex; align-items: center; gap: 8px; padding: 10px 16px; border-top: 1px solid var(--line); font-size: 12.5px; }
.db-foot span { flex: 1; color: var(--ink-60); }
.db-foot button { height: 34px; }
@media (max-width: 767px) {
  .db-mask { place-items: end stretch; }
  .db { width: 100%; height: 92dvh; border-width: 1px 0 0; border-radius: 18px 18px 0 0; }
  .db-row { grid-template-columns: 28px minmax(0, 1fr) auto; gap: 7px 10px; padding-block: 10px; }
  .db-name { display: flex; flex-wrap: wrap; align-items: baseline; gap: 8px; }
  .db-options { grid-column: 1 / -1; }
  .db-other { grid-column: 3; }
  .db-picks button { flex: 1 1 0; min-width: 0; max-width: 50%; padding: 4px 2px; }
  .db-picks:has(> :nth-child(3)) b { width: 100%; }
  .db-picks:has(> :nth-child(3)) b::before { content: none; }
  .db-foot { padding-bottom: calc(10px + env(safe-area-inset-bottom)); }
}
</style>
