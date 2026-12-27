<template>
  <section class="hp" aria-label="平时捡到的心纸">
    <div v-if="loading" class="hp-loading" role="status"><span class="sh-muted">读取中…</span></div>
    <div v-else-if="info.unowned" class="hp-unowned">
      抽到后开始算升星日期
      <button type="button" class="sh-btn-text hp-edit" @click="emit('update-operator')">已经抽到了</button>
    </div>
    <template v-else>
      <div class="hp-main">
        <div class="hp-col">
          <span class="hp-label">
            {{ issue && issue !== 'awaken' && issue !== 'draws' && info.as_of ? '上次算出' : unrecorded ? '一共拿到' : '平时约捡到' }}
            <span v-if="info.total != null" class="sh-tip-wrap" @keydown.esc="tip = false">
              <button type="button" class="sh-tip-btn hp-tip-btn" aria-label="怎么算的" :aria-expanded="tip"
                @click="tip = !tip" @blur="tip = false"><CircleHelp :size="14" /></button>
              <span v-if="tip" class="sh-tip-box hp-tip">
                升星用掉的 {{ info.spent }} 片，加上持有的 {{ info.holding }} 片<template v-if="info.post_scan_gained > 0">，减去盘点后新记的 {{ info.post_scan_gained }} 片</template><template v-if="!unrecorded">，减去抽卡送的 {{ info.drawn }} 片（第一次和自选都算，从第二次起每次送 80 片）<template v-if="info.rumor">，再减去传闻送的 10 片</template></template>。<template v-if="!unrecorded && !manual && !info.auto">次数按招募记录估算，漏记一次会多算 80 片。</template>
              </span>
            </span>
            <span v-if="info.as_of || latest" class="hp-asof">截至 {{ short(info.as_of || latest.date) }}</span>
          </span>
          <strong class="hp-val" :class="{ 'is-off': unknown }">
            <template v-if="unknown">—</template>
            <template v-else>{{ unrecorded ? info.total : info.picked }}<small>片</small></template>
          </strong>
          <span class="hp-sub" :class="{ 'is-warn': mismatch || suspect }">
            <template v-if="issue === 'awaken'">觉醒要用 100 片</template>
            <template v-else-if="mismatch">{{ info.picked < 0 && !info.rumor ? '抽卡送的比心纸还多' : '请核对抽到次数' }}</template>
            <template v-else-if="info.total == null">还没算出片数</template>
            <template v-else-if="unrecorded">含抽卡送的</template>
            <template v-else-if="target.full || info.picked < 0">分解过的话会偏低</template>
            <template v-else-if="suspect">约 {{ review.guess.near[0].pace }}<template v-if="review.guess.near[0].judge"> · {{ review.guess.near[0].judge.verdict }}</template></template>
            <template v-else>{{ paceLabel(info.days_per_piece) || (info.picked ? (info.start ? '起算日晚于盘点' : '还没填入坑日期') : '还没捡到过') }}</template>
          </span>
        </div>

        <!-- 数据对不上时，右侧只问一件事 -->
        <div v-if="ask" class="hp-col">
          <span class="hp-label" :class="{ 'hp-bag-title': issue === 'bag' }">{{ ask.title }}</span>
          <form v-if="issue === 'bag'" class="hp-actions hp-count" @submit.prevent="saveCount">
            <input v-model="count" type="text" inputmode="numeric" aria-label="现在有几片" placeholder="现在几片"
              :disabled="busy || !!heartSave" :aria-invalid="!!count && !validCount"
              :aria-describedby="panelError ? errorId : undefined" @input="countError = ''"
              @focus="isPhone && $event.target.scrollIntoView({ block: 'center', behavior: 'smooth' })" />
            <button type="submit" class="sh-btn-ghost hp-fill" :disabled="busy || !validCount" :aria-busy="busy">
              {{ heartSave?.doc ? '重试' : '保存' }}
            </button>
          </form>
          <span v-else class="hp-actions">
            <button v-for="[label, run] in ask.actions" :key="label" type="button" class="sh-btn-ghost hp-fill"
              :disabled="busy" @click="run($event.currentTarget)">{{ label }}</button>
          </span>
          <button v-if="ask.confirm" class="sh-btn-text hp-edit" type="button" :disabled="busy" @click="ask.confirm">{{ ask.note }}</button>
          <span v-else class="hp-sub">{{ ask.note }}</span>
        </div>
        <div v-else class="hp-col">
          <span class="hp-label">{{ target.gap > 0 ? '预计到 ' + target.label : '目标 ' + (target.label || '觉醒') }}
            <span v-if="suspect && info.eta" class="hp-suspect-pill">可能偏早</span>
          </span>
          <strong v-if="target.full" class="hp-val is-text">已满</strong>
          <strong v-else-if="target.gap === 0" class="hp-val is-text sh-pos">现在就能升</strong>
          <strong v-else-if="info.eta" class="hp-val" :class="{ 'is-suspect': suspect }"><small v-if="eta.prefix" class="hp-year">{{ eta.prefix }}</small>{{ eta.day }}</strong>
          <strong v-else class="hp-val is-off">—</strong>
          <span class="hp-sub">
            <template v-if="target.full || target.gap === 0" />
            <template v-else-if="info.eta">{{ info.wait_days === 0 ? '预计今天凑齐' : info.picked < 10 ? '捡到还少，仅供参考' : '约 ' + info.wait_days + ' 天后' }}</template>
            <template v-else-if="unrecorded">选好抽到次数就能算</template>
            <template v-else-if="!info.picked">捡到后开始估算</template>
          </span>
        </div>
      </div>

      <HeartDrawReview v-if="review" :before="review.before" :guess="review.guess" :today="today"
        :busy="busy" :done="!!acted" :undone="acted?.undone" :count="duplicates" @pick="pick" @undo="undo"
        @edit="edit('draws', $event)" @batch="emit('batch', $event)" />

      <div class="hp-foot sh-num" :class="{ 'has-review': review, 'is-long': longFoot }">
        <span v-if="info.total != null || pending || info.later || missed" class="hp-sum">
          <template v-if="pending || info.later">新记的 {{ pending + (info.later || 0) }} 次还没算进</template>
          <template v-else-if="manual?.since">手填 {{ manual.total + 1 }} 次 + 新记 {{ manual.since }} 次</template>
          <template v-else-if="missed">{{ short(info.missed) }} 没扫到，按上次的算</template>
          <template v-else>共 {{ info.total }} 片<template v-if="info.drawn">，抽卡送 {{ info.drawn }} 片</template></template>
        </span>
        <button type="button" v-if="info.as_of" :disabled="busy" class="sh-btn-text hp-edit" aria-haspopup="dialog" aria-label="修改抽到次数"
          @click="edit('draws', $event.currentTarget)">
          {{ unrecorded ? (pending || info.later ? '核对次数' : '填抽到次数') : '抽到 ' + (duplicates + 1) + ' 次' }}<Pencil :size="11" aria-hidden="true" />
        </button>
        <button v-if="info.start" :disabled="busy" type="button" class="sh-btn-text hp-edit hp-start" aria-haspopup="dialog"
          aria-label="修改入坑日期" @click="edit('join', $event.currentTarget)">
          {{ info.launched ? '上线' : '入坑' }} {{ review ? short(info.start) : start }}<Pencil :size="11" aria-hidden="true" />
        </button>
      </div>
      <div v-if="typeof batch.rumor_set === 'boolean' && (info.rumor || rumorPieces != null)" class="hr-line sh-num">
        <label :class="{ 'is-off': !canRumor }">
          <input type="checkbox" :checked="info.rumor" :disabled="busy || !canRumor" @click.prevent="submit({ action: 'rumor', claimed: !info.rumor })" />
          <span>领过传闻送的 10 片<small>{{ info.rumor ? '已扣掉' : canRumor ? '满 12 条送' : '还没捡到 10 片' }}</small></span>
        </label>
        <button type="button" class="sh-btn-text hp-edit" :disabled="busy" aria-haspopup="dialog" @click="emit('rumor', $event.currentTarget)">一起选</button>
      </div>
    </template>
    <p v-if="panelError && !editor" :id="errorId" class="sh-edit-error" role="alert">{{ panelError }}</p>
    <DrawsEditor v-if="editor?.type === 'draws'" v-bind="editorProps" :name="name"
      :info="editor.info" :items="editor.items" @batch="openBatch"
      @close="close" @save="submit($event.auto ? { action: 'auto' } : { action: 'draws', ...$event })" />
    <StageEditor v-if="editor?.type === 'stage'" v-bind="editorProps" :range="editor.info.range"
      :day="editor.info.latest.date" @close="close" @save="submit({ action: 'stage', stage: $event })" />
    <JoinDateEditor v-if="editor?.type === 'join'" v-bind="editorProps" :value="editor.join"
      @close="close" @save="submit({ action: 'join', join_date: $event || null })" />
  </section>
</template>


<script setup>
import { computed, nextTick, ref, shallowRef, useId, watch } from 'vue'
import { CircleHelp, Pencil } from '@lucide/vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { pickupQuestion } from '../../data/inventory/heartSchedule.js'
import { dayParts, paceLabel } from '../../data/inventory/heartPickup.js'
import { heartTargetStageLabel } from '../../data/operatorHeartGap.js'
import { candidates, commonPace, missingDraws, pickupPieces, RUMOR, rumorCount } from '../../data/inventory/duplicateEstimate.js'
import HeartDrawReview from './HeartDrawReview.vue'
import DrawsEditor from './DrawsEditor.vue'
import StageEditor from './StageEditor.vue'
import JoinDateEditor from './JoinDateEditor.vue'

const props = defineProps({
  info: Object, target: Object, batch: Object, operatorId: String, name: String, loading: Boolean, save: Function,
  saveHeartCount: Function, heartSave: Object
})
const emit = defineEmits(['update-operator', 'count-hearts', 'fix-holding', 'batch', 'focus-list', 'rumor'])
const { isPhone } = useViewportTier()
const tip = ref(false)
const saving = ref(false)
const busy = computed(() => saving.value || !!props.heartSave?.busy)
const error = ref('')
const errorId = useId()
const count = ref(String(props.heartSave?.count ?? ''))
const countError = ref('')
const validCount = computed(() => /^\d+$/.test(count.value) && Number(count.value) <= 2147483647)
const editor = shallowRef(null)
const today = computed(() => props.batch?.today)
const editorProps = computed(() => ({ anchor: editor.value?.anchor, today: today.value, busy: busy.value, error: error.value }))
const target = computed(() => ({ label: heartTargetStageLabel(props.target), gap: props.target?.gap, full: props.target?.state === 'full' }))
const short = day => dayParts(day, today.value).short
const issue = computed(() => props.info?.issue)
const panelError = computed(() => {
  if (issue.value !== 'bag') return error.value
  return props.heartSave?.doc ? '结果未确认，请原样重试' : countError.value || error.value
})
watch(issue, value => {
  if (value == null || value === 'bag') return
  countError.value = ''
  count.value = ''
}, { immediate: true })
const latest = computed(() => props.info?.latest)
const pending = computed(() => props.info?.pending || 0)
const manual = computed(() => props.info?.manual)
const duplicates = computed(() => props.info?.duplicates)
const unrecorded = computed(() => duplicates.value == null)
const rumorPieces = computed(() => rumorCount(props.info))
const canRumor = computed(() => props.info.rumor || rumorPieces.value >= RUMOR)
const mismatch = computed(() => issue.value === 'draws')
const unknown = computed(() => mismatch.value || issue.value === 'awaken' || props.info?.total == null)
const missed = computed(() => !issue.value && props.info?.missed)
const eta = computed(() => props.info?.eta ? dayParts(props.info.eta, today.value) : null)
const start = computed(() => {
  const { prefix, day } = dayParts(props.info.start, today.value)
  return prefix + day
})

const acted = shallowRef(null)
watch(() => props.info, (info, old) => {
  const saved = acted.value
  if (!saved) return
  if (info?.basis !== saved.before.basis) acted.value = null
  else if (props.batch.revision !== saved.revision) {
    // 单独或批量改了领取状态，仍可撤销刚才填的次数。
    acted.value = props.batch.revision === saved.revision + 1 && info.rumor !== old.rumor && info.duplicates === old.duplicates
      ? { ...saved, revision: props.batch.revision } : null
  }
})
const review = computed(() => {
  const saved = acted.value
  const before = saved ? { ...saved.before, rumor: props.info.rumor } : props.info
  if (before?.total == null) return null
  if (saved && before.duplicates != null) before.picked = pickupPieces(before)
  const guess = candidates(before, commonPace(props.batch.items))
  return saved || guess.missing || missingDraws(before) ? { before, guess } : null
})
const longFoot = computed(() => {
  const before = review.value?.before
  return before && (before.manual?.since || before.missed || before.later || (before.start && short(before.start).length > 5))
})
const suspect = computed(() => review.value?.guess.missing && !acted.value)
function pick(total) {
  submit({ action: 'draws', total, included: false })
}
function undo() {
  const { before } = acted.value
  submit(before.manual ? { action: 'draws', total: before.duplicates, included: false } : { action: 'auto' }, true)
}

function edit(type, anchor) {
  error.value = ''
  editor.value = { type, anchor, info: props.info, items: props.batch.items, revision: props.batch.revision, join: props.batch.join_date }
}
async function openBatch() {
  const anchor = editor.value.anchor
  close()
  await nextTick()
  emit('batch', anchor)
}
function close() {
  const anchor = editor.value?.anchor
  editor.value = null
  error.value = ''
  if (anchor) nextTick(() => {
    if (anchor.isConnected) anchor.focus({ preventScroll: true })
    else emit('focus-list')
  })
}
async function saveCount() {
  if (busy.value || !validCount.value) return
  saving.value = true
  countError.value = ''
  try {
    await props.saveHeartCount({ id: props.operatorId, name: props.name, count: Number(count.value) })
    count.value = ''
  } catch (e) {
    if (issue.value === 'bag') countError.value = e.message
  } finally {
    saving.value = false
  }
}
async function submit(change, undoing = false) {
  if (busy.value) return
  saving.value = true
  error.value = ''
  const previous = review.value
  const original = editor.value
  const body = { ...change, expected_revision: original?.revision ?? props.batch.revision }
  if (change.action !== 'join') {
    body.operator_id = props.operatorId
    body.basis = (original?.info || props.info).basis
  }
  try {
    await props.save(body)
    if (previous && change.action === 'draws' && props.batch.revision === body.expected_revision + 1 && props.info.basis === body.basis) {
      // 撤销手填也会成为新的确认，保留原位反馈到离开详情。
      acted.value = { before: previous.before, revision: body.expected_revision + 1, undone: undoing }
    } else if (change.action !== 'rumor') {
      acted.value = null
    }
    close()
  } catch (e) {
    error.value = e?.status === 409 ? '记录变了，请关闭后按最新盘点重新核对。' : '这次没保存，请重试。'
  } finally {
    saving.value = false
  }
}

const ask = computed(() => {
  const { info } = props
  const title = pickupQuestion(info, today.value)
  const draws = anchor => edit('draws', anchor)
  const bag = () => emit('count-hearts')
  if (issue.value === 'operator') {
    const stage = info.candidate?.stage
    return { title,
      actions: [['更新密探资料', () => emit('update-operator')]],
      note: stage ? '已核对，星级没变' : '更新后接着算',
      confirm: stage && (() => submit({ action: 'stage', stage })) }
  }
  if (issue.value === 'bag') return { title, confirm: bag, note: '重新盘点全部' }
  if (issue.value === 'stage') return { title, actions: [['选当时的进度', anchor => edit('stage', anchor)]], note: '盘点前后都可能升过' }
  if (issue.value === 'holding') {
    const decrease = info.holding - latest.value.holding
    return { title,
      actions: [['没错', () => submit({ action: 'holding' })], latest.value.explicit ? ['修正', () => emit('fix-holding')] : ['重新盘点', bag]],
      note: decrease > 0 ? '比上次少了 ' + decrease + ' 片' : '请核对当时的持有数' }
  }
  if (issue.value === 'awaken') return { title, actions: [['觉醒了', () => submit({ action: 'awaken', awakened: true })], ['还没有', () => submit({ action: 'awaken', awakened: false })]] }
  if (mismatch.value) return { title, actions: [['核对抽到次数', draws]], note: info.stale_total != null ? '请按这次盘点确认' : '分解过心纸也会这样' }
  if (unrecorded.value && pending.value) return { title, actions: [['核对抽到次数', draws]], note: '请确认盘点时是否已拿到' }
  if (info.wait_days < 0) return { title, actions: [['重新盘点心纸', bag]], note: '盘点后接着算' }
  if (!info.start && target.value.gap > 0) return { title: '预计到 ' + target.value.label, actions: [['填入坑日期', anchor => edit('join', anchor)]], note: '只填一次，所有密探通用' }
  return null
})
</script>

<style scoped>
.hp { padding: 10px 14px 6px; border-bottom: 1px solid var(--line); background: color-mix(in srgb, var(--yellow) 16%, var(--surface)); }
.hp-loading { display: grid; place-items: center; min-height: 101px; font-size: 12px; }
.hp-unowned { display: flex; align-items: center; justify-content: space-between; gap: 4px; color: var(--ink-60); font-size: 12px; }
.hp-unowned .hp-edit, .hp-bag-title { white-space: nowrap; }
.hp-main { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 14px; }
.hp-col { display: grid; grid-template-rows: 20px 32px 17px; justify-items: start; align-items: center; min-width: 0; }
.hp-label { display: inline-flex; align-items: center; color: var(--ink-60); font-size: 12px; font-weight: 700; }
.hp-tip-btn { margin-block: -4px; }
.hp-tip { top: calc(100% + 4px); right: auto; left: -62px; width: min(270px, calc(100vw - 60px)); }
.hp-val { color: var(--ink); font: 900 24px/1 var(--font-d); font-variant-numeric: tabular-nums; white-space: nowrap; }
.hp-val small { margin-left: 3px; font: 700 12px var(--font-b); }
.hp-val .hp-year { margin: 0 2px 0 0; font: 800 14px var(--font-d); }
.hp-val.is-text { font: 900 18px/1 var(--font-s); }
.hp-val.is-text.sh-pos { color: var(--theme-accent-text, var(--accent-strong)); }
.hp-val.is-off { color: var(--ink-35); }
.hp-sub { color: var(--ink-60); font-size: 11.5px; line-height: 17px; white-space: nowrap; }
.hp-sub.is-warn { color: var(--theme-danger-text, var(--rouge)); font-weight: 700; }
.hp-suspect-pill { margin-left: 5px; padding: 1px 5px; border-radius: 5px; background: color-mix(in srgb, var(--rouge) 14%, var(--surface)); color: var(--theme-danger-text, var(--rouge)); font-size: 11px; font-weight: 800; line-height: 1.3; white-space: nowrap; }
.hp-val.is-suspect { text-decoration: underline dashed color-mix(in srgb, var(--rouge) 65%, transparent); text-underline-offset: 4px; }
.hp-asof { margin-left: 4px; color: var(--ink-60); font: 600 11.5px var(--font-b); white-space: nowrap; }
.hp-actions { display: flex; gap: 6px; }
.hp-count { width: 100%; max-width: 162px; min-width: 0; gap: 4px; }
.hp-count input { flex: 1; width: 0; min-width: 0; height: 28px; min-height: 0; padding: 0 5px; font-size: 16px; }
.hp-count input::placeholder { font-size: 13px; }
.hp-count .hp-fill { padding-inline: 7px; }
.hp-count + .hp-edit { padding-block: 0; margin-left: -5px; }
.hp-count + .hp-edit::after { inset: 0 0 -7px; }
.hp .sh-edit-error { overflow-wrap: anywhere; }
.hp-edit, .hp-fill { position: relative; }
.hp-edit::after, .hp-fill::after { content: ''; position: absolute; inset: -3px 0; }
.hp-fill { height: 28px; }
.hp-foot { display: flex; align-items: center; min-height: 26px; margin-top: 4px; color: var(--ink-60); font-size: 11.5px; white-space: nowrap; }
.hp-edit { padding: 3px 5px; font-size: 11.5px; }
.hp-edit:first-child { margin-left: -5px; }
.hp-start { margin-left: auto; margin-right: -5px; }
.hp-foot.has-review { display: grid; grid-template-columns: auto auto 1fr; margin-top: 8px; }
.hp-foot.has-review .hp-sum { min-width: 0; white-space: normal; }
.hp-foot.has-review .hp-edit { white-space: nowrap; }
.hr-line { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 30px; margin-top: 4px; border-top: 1px dashed var(--line); font-size: 12.5px; }
.hr-line label { position: relative; display: inline-flex; align-items: center; gap: 7px; color: var(--ink); font-weight: 700; cursor: pointer; }
.hr-line label::after { content: ''; position: absolute; inset: -9px 0; }
.hr-line input { width: 16px; height: 16px; min-height: 0; margin: 0; }
.hr-line small { margin-left: 7px; color: var(--ink-60); font-size: 11.5px; font-weight: 400; }
.hr-line .is-off { color: var(--ink-60); cursor: default; }
.hr-line .hp-edit { margin-right: -5px; }
@media (max-width: 767px) {
  .hp { padding-inline: 12px; }
  .hp-main { display: flex; flex-wrap: wrap; gap: 8px; }
  .hp-col { flex: 1 1 126px; min-width: min-content; grid-template-rows: minmax(20px, auto) 32px minmax(17px, auto); align-content: start; }
  .hp-col:first-child .hp-label { white-space: nowrap; }
  .hp-asof { margin-left: 0; }
  .hp-sub, .hp-tip { white-space: normal; }
  .hp-val { font-size: 22px; }
  .hp-val .hp-year { font-size: 13px; }
  .hp-foot { flex-wrap: wrap; }
  .hp-foot.is-long { grid-template-columns: auto 1fr; }
  .hp-foot.is-long .hp-sum { grid-column: 1 / -1; }
}
</style>
