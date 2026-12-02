<template>
  <div v-if="plan || run || error" class="training-run">
    <div v-if="run" role="status">
      <strong>{{ run.plan_name }}</strong>
      <span v-if="run.status === 'active'">MaaYuan 刷取中：已完成 {{ completed }} / {{ total }} 次</span>
      <span v-else>{{ run.status === 'completed' ? '刷取已完成' : '刷取已停止' }} · {{ completed }} / {{ total }} 次</span>
    </div>
    <div class="actions">
      <button v-if="plan" type="button" :disabled="!!reason || busy" @click="start">交给 MaaYuan 刷取</button>
      <button v-if="run?.status === 'active'" type="button" :disabled="busy || !ready || !!batch" @click="stop">停止</button>
    </div>
    <p v-if="plan && reason && !error" role="status">{{ reason }}</p>
    <div v-if="needsResolution" class="resolution">
      <strong>上次刷取结果未确认</strong>
      <span>{{ batchGroup }}第 {{ batch.stage_level }} {{ batch.group_id === 'experience' ? '档' : '层' }}，已领取 {{ batch.runs }} 次。请先确认游戏内已结束刷取。</span>
      <div class="actions">
        <label>实际完成次数
          <input v-model.number="actual" type="number" inputmode="numeric" min="0" :max="batch.runs" step="1"
            :disabled="busy" @keydown.enter.prevent="resolve" />
        </label>
        <button type="button" :disabled="busy || !ready || !validActual" @click="resolve">确认次数</button>
      </div>
    </div>
    <p v-if="error" role="alert">{{ error }} <button v-if="!ready" type="button" :disabled="busy" @click="load">重新读取进度</button></p>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { cancelTrainingRun, getTrainingRun, putTrainingRun, resolveTrainingBatch } from '../../api/operatorTrainingRun.js'
import { TRAINING_GROUPS } from '../../data/operatorTraining.js'
import { dialog } from '../../utils/dialog.js'

const props = defineProps({
  accountId: { type: String, required: true },
  active: Boolean,
  plan: Object,
  revision: Number,
  groups: { type: Array, default: () => [] },
  unavailable: String
})
const emit = defineEmits(['reserve-changed'])
const run = ref(null), ready = ref(false), busy = ref(false), error = ref('')
const actual = ref(''), staleClaim = ref(false)
let generation = 0, timer
const batch = computed(() => run.value?.open_batch)
const batchGroup = computed(() => TRAINING_GROUPS.find(group => group.id === batch.value?.group_id)?.name)
const needsResolution = computed(() => batch.value && (batch.value.status === 'uncertain' || staleClaim.value))
const validActual = computed(() => Number.isInteger(actual.value) && actual.value >= 0 && actual.value <= batch.value?.runs)
const completed = computed(() => run.value?.entries.reduce((sum, entry) => sum + entry.completed_runs, 0))
const total = computed(() => run.value?.entries.reduce((sum, entry) => sum + entry.planned_runs, 0))
const entries = computed(() => props.groups.flatMap(group => group.stages.map(stage => ({
  group_id: group.id, stage_level: stage.level, runs: stage.runs
}))))
const reason = computed(() => {
  if (!ready.value) return '正在读取 MaaYuan 刷取进度。'
  if (batch.value) return '当前批次结束后可停止或替换计划。'
  if (props.unavailable) return props.unavailable
  if (!entries.value.length) return '当前没有可交给 MaaYuan 的历练次数。'
  if (entries.value.some(entry => entry.runs > 999)) return '单层超过 999 次，请减少培养目标后保存。'
  return ''
})

watch([batch, () => props.active], ([value, active]) => {
  clearTimeout(timer)
  staleClaim.value = false
  if (!active || value?.status !== 'claimed') return
  const delay = Date.parse(value.claimed_at) + 30 * 60_000 - Date.now()
  if (delay <= 0) staleClaim.value = true
  else timer = setTimeout(() => { staleClaim.value = true }, delay)
}, { immediate: true })
watch(() => batch.value?.execution_id, () => { actual.value = '' })

function accept(response) {
  if (response?.account_id !== props.accountId || !Object.hasOwn(response, 'run')) throw new Error('刷取进度响应不匹配，请重新读取。')
  run.value = response.run
  ready.value = true
}

async function load() {
  const current = ++generation
  ready.value = false
  error.value = ''
  try {
    const response = await getTrainingRun(props.accountId)
    if (current === generation) accept(response)
  } catch (failure) {
    if (current === generation) error.value = failure.message || '刷取进度读取失败。'
  }
}

async function update(action) {
  if (busy.value || !ready.value || !props.active) return
  const current = generation
  busy.value = true
  error.value = ''
  try {
    const response = await action()
    if (current === generation) accept(response)
  } catch (failure) {
    if (current !== generation) return
    error.value = failure.message || '刷取计划更新失败，请重新读取进度。'
    if (failure.code === 'reserve_changed') emit('reserve-changed')
    ready.value = false
  } finally {
    if (current === generation) busy.value = false
  }
}

async function start() {
  if (reason.value || busy.value) return
  const current = generation
  const body = { reserve_plan_id: props.plan.id, reserve_revision: props.revision, entries: entries.value }
  const stages = props.groups.map(group => group.name + '：' + group.stages.map(stage =>
    '第 ' + stage.level + (group.id === 'experience' ? ' 档' : ' 层') + ' × ' + stage.runs + ' 次').join('、')).join('；')
  const replace = run.value?.status === 'active' ? '将替换进行中的「' + run.value.plan_name + '」。' : ''
  const ok = await dialog.confirm({
    title: '交给 MaaYuan 刷取「' + props.plan.name + '」？',
    message: stages + '。' + replace + '只刷经验和修为历练。请为该账号的 MaaYuan 连接码同时勾选「按储备方案自动刷历练」和「库存数据写入」，以便领取刷取任务并将奖励记入库存。',
    confirmText: '确认交给 MaaYuan'
  })
  if (!ok || current !== generation) return
  if (reason.value || props.plan?.id !== body.reserve_plan_id || props.revision !== body.reserve_revision || entries.value !== body.entries) {
    error.value = reason.value || '刷取安排已变化，请重新确认。'
    return
  }
  await update(() => putTrainingRun(props.accountId, body))
}
async function stop() {
  const current = generation
  if (await dialog.confirm({ title: '停止「' + run.value.plan_name + '」的刷取？', message: '已完成的次数会保留。', confirmText: '停止刷取' }) &&
    current === generation) await update(() => cancelTrainingRun(props.accountId))
}
function resolve() {
  if (needsResolution.value && validActual.value) return update(() => resolveTrainingBatch(props.accountId, batch.value.execution_id, actual.value))
}

watch([() => props.accountId, () => props.active], ([account, active], previous) => {
  generation++
  busy.value = false
  ready.value = false
  if (previous?.[0] !== account) run.value = null
  if (account && active) load()
}, { immediate: true })
onBeforeUnmount(() => { generation++; clearTimeout(timer) })
</script>

<style scoped>
.training-run, .resolution { display: grid; gap: 8px; }
.training-run p { margin: 0; }
.training-run strong, .training-run span { overflow-wrap: anywhere; }
.training-run strong { display: block; }
.actions, .actions label { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
.training-run button, .training-run input { font: inherit; color: inherit; border: 1px solid var(--line); border-radius: 7px; padding: 7px 12px; background: var(--surface); }
.training-run button { cursor: pointer; }
.training-run button:disabled { opacity: .6; cursor: default; }
.training-run input { box-sizing: border-box; width: 5em; }
</style>
