<template>
  <button type="button" class="adm-btn touch-target" :disabled="disabled" @click="open">
    <Calculator :size="16" aria-hidden="true" />成长反推
  </button>
  <Teleport to="body">
    <div v-show="visible" class="adm-mask growth-mask" :class="{ 'adm-mask-short': shortViewport }" :style="viewportStyle">
      <section ref="panel" class="adm-dialog growth" role="dialog" aria-modal="true" aria-labelledby="growth-heading"
        tabindex="-1" @focusin="revealFocusedControl">
        <header class="adm-dialog-head">
          <div>
            <h2 id="growth-heading">密探成长反推</h2>
            <p>服务端计算 · 仅保留本页录入，操作记入审计</p>
          </div>
          <button type="button" aria-label="关闭成长反推" class="adm-icon" @click="close"><X :size="18" /></button>
        </header>
        <div ref="body" class="adm-dialog-body">
          <p v-if="failure" class="adm-alert" role="alert">
            {{ failure }} <button class="adm-btn adm-btn-sm" type="button" @click="connect">重新载入</button>
            <button v-if="context && samples.length" class="adm-btn adm-btn-sm" type="button" @click="remove(samples.length - 1)">移除末条记录</button>
          </p>
          <p v-if="loading" role="status">正在读取可用选项…</p>
          <template v-else-if="context">
            <div class="target">
              <label class="adm-field"><span>选择密探</span>
                <select ref="picker" v-model="target" :disabled="!!samples.length">
                  <option value="">手动指定稀有度和职业</option>
                  <optgroup label="公共图鉴">
                    <option v-for="row in rows" :key="row.id" :value="row.id">{{ row.name }} · {{ row.id }}</option>
                  </optgroup>
                </select>
              </label>
              <label class="adm-field"><span>稀有度</span>
                <select v-model="rarity" :disabled="!!samples.length || !!selectedTier">
                  <option v-for="r in [5, 4, 3]" :key="r" :value="r">{{ OPERATOR_RARITY_LABELS[r] }}</option>
                </select>
              </label>
              <label class="adm-field"><span>职业</span>
                <select v-model="job" :disabled="!!samples.length || selectedJobs.length === 1">
                  <option value="" disabled>请选择</option>
                  <option v-for="code in (selectedJobs.length ? selectedJobs : jobs)" :key="code" :value="code">{{ canonicalSubProf(code) }}</option>
                </select>
              </label>
            </div>
            <p v-if="!job">请先选定一个职业，再录入面板或查看对照密探。</p>
            <p v-else-if="samples.length">移除本轮记录后可切换密探。关闭弹窗保留本页记录，刷新后清空。</p>
            <p v-if="pending" role="status">正在匹配实测记录…</p>
            <div v-if="result" class="workspace">
              <section class="intake">
                <h3>录入实测面板</h3>
                <p>保持一星零节点、修为 +1，不带星石与奇闻加成。直接填面板总值，无需扣除初始值。</p>
                <p class="baseline">1 级生命 <b>{{ result.base[0] }}</b>　攻击 <b>{{ result.base[1] }}</b></p>
                <form v-if="!unique || editing" @submit.prevent="add">
                  <div class="numbers">
                    <label class="adm-field"><span>等级</span><input v-model.number="level" type="number" inputmode="numeric" min="1" max="100" required :readonly="editing" @input="after = false"></label>
                    <label class="adm-field"><span>生命</span><input ref="hpInput" v-model.number="hp" type="number" inputmode="numeric" required min="1" max="1000000"></label>
                    <label class="adm-field"><span>攻击</span><input v-model.number="attack" type="number" inputmode="numeric" required min="1" max="1000000"></label>
                  </div>
                  <label v-if="isLevelBreakthroughBoundary(level)" class="check">
                    <input v-model="after" :disabled="editing" type="checkbox">已完成 {{ level }} 级突破
                  </label>
                  <button type="submit" class="adm-btn adm-btn-primary">{{ duplicate ? '更新这条记录' : '加入记录并反推' }}</button>
                  <button v-if="editing" type="button" class="adm-btn" @click="resetInputs">取消更改</button>
                </form>
                <ul v-if="samples.length" class="samples">
                  <li v-for="(sample, i) in samples" :key="sample.level + '-' + sample.stage">
                    <button type="button" @click="edit(sample)">
                      <b>{{ sample.level }} 级{{ boundaryLabel(sample.level, sample.stage) }}</b>
                      <span>生命 {{ sample.hp }} · 攻击 {{ sample.attack }}</span>
                    </button>
                    <button type="button" class="adm-icon" :aria-label="'移除 ' + sample.level + ' 级' + boundaryLabel(sample.level, sample.stage) + '记录'" @click="remove(i)"><Trash2 :size="15" /></button>
                  </li>
                </ul>
              </section>

              <section class="results">
                <div role="status" class="result" :class="{ 'adm-alert': !result.count }">
                  <template v-if="!result.count">
                    <strong>没有完全匹配的参数</strong>
                    <p>点选记录核对面板和突破时点。若数据无误，可能超出当前模型范围。</p>
                  </template>
                  <template v-else-if="unique">
                    <strong>已匹配唯一成长曲线</strong>
                    <p>请用未参与筛选的养成状态核对预测。</p>
                  </template>
                  <template v-else>
                    <strong>{{ samples.length ? '剩余 ' + result.count + ' 组候选' : '从 ' + result.count + ' 组参数中筛选' }}</strong>
                    <p v-if="next">建议{{ samples.length ? '下一次' : '首次' }}记录 <b>{{ next.level }} 级{{ boundaryLabel(next.level, stageFor(next.level, next.after)) }}</b> 的生命和攻击。</p>
                    <p v-else>后续等级无法继续区分，请补充之前留存的面板。</p>
                  </template>
                </div>
                <label class="adm-field"><span>对照密探 · 独立于反推结果</span>
                  <select v-model="referenceName">
                    <option value="">选择对照密探</option>
                    <option v-for="r in context.references" :key="r.name" :value="r.name">{{ r.name }} · {{ OPERATOR_RARITY_LABELS[r.rarity] }}{{ canonicalSubProf(r.job) }}</option>
                  </select>
                </label>

              </section>
            </div>
            <GrowthPrediction v-if="result && !editing && (unique || reference)" :key="predictionKey"
              :query="query" :reference="reference" :unique="unique" :operator="operator"
              :known="known" :can-export="context.can_export" />
          </template>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, nextTick, ref, shallowRef, watch } from 'vue'
import { Calculator, Trash2, X } from '@lucide/vue'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { canonicalSubProf, OPERATOR_RARITY_LABELS, subProfList } from '@/utils/operatorFilters.js'
import { isLevelBreakthroughBoundary } from '@/utils/operatorGrowthRules.js'
import { growthRequest, stageFor } from './growthInference.js'
import GrowthPrediction from './GrowthPrediction.vue'

const props = defineProps({ rows: Array, selectedId: String, disabled: Boolean })
const visible = ref(false)
const panel = ref(null)
const body = ref(null)
const picker = ref(null)
const editing = ref(false)
const hpInput = ref(null)
const context = shallowRef(null)
const result = shallowRef(null)
const loading = ref(false)
const pending = ref(false)
const failure = ref('')
const target = ref('')
const rarity = ref(5)
const job = ref('')
const samples = ref([])
const level = ref(5)
const after = ref(false)
const hp = ref('')
const attack = ref('')
const referenceName = ref('')

const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(visible, body, panel)
useBodyScrollLock(visible)
useModalFocus(() => visible.value, panel, {
  initialFocus: () => panel.value, onEscape: close, preventRestoreScroll: true,
})

function open() {
  if (!samples.value.length && !hp.value && !attack.value && props.selectedId) target.value = props.selectedId
  visible.value = true
  if (!loading.value) connect()
}

function close() {
  visible.value = false
}

async function connect() {
  failure.value = ''
  loading.value = true
  result.value = null
  try {
    context.value = await growthRequest('context', {})
  } catch (error) {
    context.value = null
    failure.value = error.message || '无法读取服务端模型。'
  } finally {
    loading.value = false
    await nextTick()
    if (visible.value && !picker.value?.disabled) picker.value?.focus()
  }
}

const operator = computed(() => props.rows.find(r => r.id === target.value))
const selectedTier = computed(() => [3, 4, 5].includes(Number(operator.value?.rarity)) ? Number(operator.value.rarity) : null)
const jobs = computed(() => context.value?.jobs || [])
const selectedJobs = computed(() => jobs.value.filter(code => subProfList(operator.value).includes(canonicalSubProf(code))))
const known = computed(() => context.value?.references.find(r =>
  r.name === operator.value?.name && r.job === job.value && r.rarity === rarity.value))
const reference = computed(() => context.value?.references.find(r => r.name === referenceName.value))
const stage = computed(() => stageFor(level.value, after.value))
const duplicate = computed(() => samples.value.find(s => s.level === level.value && s.stage === stage.value))
const unique = computed(() => result.value?.count === 1)
const next = computed(() => result.value?.next)
const query = computed(() => ({
  version: context.value?.version, rarity: rarity.value, job: job.value,
  samples: samples.value.map(s => ({ ...s })),
}))
const predictionKey = computed(() => JSON.stringify([target.value, query.value, unique.value ? null : referenceName.value]))

watch([context, target], () => {
  if (!context.value || samples.value.length) return
  if (selectedTier.value) rarity.value = selectedTier.value
  if (target.value) job.value = selectedJobs.value.length === 1 ? selectedJobs.value[0] : ''
})
watch([job, rarity, target], () => {
  samples.value = []
  referenceName.value = ''
  resetInputs()
})

watch([query, visible, loading], async ([input, open, connecting], _, onCleanup) => {
  result.value = null
  pending.value = false
  if (!input.job || !input.version || !open || connecting) return
  const controller = new AbortController()
  onCleanup(() => controller.abort())
  pending.value = true
  failure.value = ''
  try {
    const data = await growthRequest('resolve', input, controller.signal)
    if (controller.signal.aborted) return
    result.value = data
    if (!editing.value && hp.value === '' && attack.value === '') resetInputs()
    await nextTick()
    if (visible.value && samples.value.length && next.value) hpInput.value?.focus()
  } catch (error) {
    if (!controller.signal.aborted) failure.value = error.message || '反推失败，请重试。'
  } finally {
    if (!controller.signal.aborted) pending.value = false
  }
})

function resetInputs() {
  editing.value = false
  level.value = next.value?.level ?? (samples.value.length ? '' : 5)
  after.value = next.value?.after || false
  hp.value = ''
  attack.value = ''
}

function add() {
  const entry = { level: level.value, stage: stage.value, hp: hp.value, attack: attack.value }
  if (duplicate.value) Object.assign(duplicate.value, entry)
  else samples.value.push(entry)
  resetInputs()
}

function remove(i) {
  samples.value.splice(i, 1)
  resetInputs()
}

function edit(sample) {
  editing.value = true
  level.value = sample.level
  after.value = sample.stage === sample.level / 10
  hp.value = sample.hp
  attack.value = sample.attack
  nextTick(() => hpInput.value?.focus())
}

function boundaryLabel(lv, step) {
  if (!isLevelBreakthroughBoundary(lv)) return ''
  return step === lv / 10 ? '（突破后）' : '（突破前）'
}

</script>

<style scoped src="./growth.css"></style>
