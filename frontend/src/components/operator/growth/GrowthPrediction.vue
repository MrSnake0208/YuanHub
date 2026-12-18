<template>
  <section class="prediction">
    <h3>{{ unique ? '预测面板 · ' + (operator?.name || '手动指定') : '对照面板 · ' + reference.name }}</h3>
    <p>不含星石和奇闻。对照密探不参与反推。更改养成状态后只请求当前面板。</p>
    <div class="settings">
      <label class="adm-field"><span>等级</span>
        <input v-model.number="level" type="number" min="1" max="100" inputmode="numeric">
      </label>
      <label class="adm-field"><span>修为</span>
        <select v-model="elite"><option v-for="i in maxElite" :key="i" :value="i">+{{ i }}</option></select>
      </label>
      <label class="adm-field"><span>化极</span>
        <select v-model="star">
          <option v-for="i in stars" :key="i" :value="i">{{ starLabel(i) }}</option>
        </select>
      </label>
      <label v-if="isLevelBreakthroughBoundary(level)" class="check">
        <input v-model="after" type="checkbox">已完成 {{ level }} 级突破
      </label>
      <label v-if="rarity !== 3 && star === 25" class="check"><input v-model="awakened" type="checkbox">已觉醒</label>
    </div>
    <div v-if="unique" class="choices">
      <label class="check"><input type="checkbox" v-model="alternate">使用备用升星分支</label>
      <label class="check" v-if="rarity === 5 && !operator"><input type="checkbox" v-model="sparse">仅整星节点（SP）</label>
    </div>
    <p v-if="failure" class="adm-alert" role="alert">{{ failure }}
      <button type="button" class="adm-btn adm-btn-sm" @click="retry++">重试</button>
    </p>
    <p v-else-if="loading" role="status">正在计算…</p>
    <div v-else-if="prediction" aria-live="polite">
      <div class="panel-values">
        <span>{{ unique ? '预测' : '对照' }} · 突破 {{ stage }} 阶</span>
        <span>生命 <b>{{ prediction.hp }}</b></span>
        <span>攻击 <b>{{ prediction.attack }}</b></span>
      </div>
      <div v-if="otherPanel" class="panel-values">
        <span>对照 · {{ reference.name }}</span>
        <span>生命 <b>{{ otherPanel.hp }}</b></span>
        <span>攻击 <b>{{ otherPanel.attack }}</b></span>
      </div>
      <p v-else-if="unique && reference">{{ reference.name }} 不支持当前化极或觉醒状态。</p>
    </div>
    <p v-else class="adm-alert">请核对等级（1～100）和当前养成状态。</p>
    <div class="observed">
      <label class="adm-field"><span>实测生命</span><input v-model.number="actualHp" type="number" inputmode="numeric" min="1" placeholder="选填"></label>
      <label class="adm-field"><span>实测攻击</span><input v-model.number="actualAttack" type="number" inputmode="numeric" min="1" placeholder="选填"></label>
      <p role="status">{{ comparison }}</p>
    </div>

    <details v-if="unique && canExport">
      <summary>导出单名密探规则 JSON</summary>
      <p>导出当前分支的全部养成阶段，供人工审核后合入规则包。不会写入或启用规则。</p>
      <p>请先在图鉴登记密探。导出仅对另行授权的账号开放，操作记入审计。</p>
      <form @submit.prevent="save">
        <div class="export-fields">
          <label class="adm-field"><span>图鉴 ID</span>
            <input v-model.trim="operatorId" required :readonly="!!operator" pattern="[A-Za-z0-9_]+" placeholder="char_…">
          </label>
          <label class="adm-field"><span>规则编号 sourceId</span>
            <input v-model.trim="sourceId" required inputmode="numeric" pattern="[0-9]{1,12}" maxlength="12" placeholder="1～12 位数字">
          </label>
          <label class="adm-field"><span>规则版本</span>
            <input v-model.trim="version" required maxlength="64" pattern="[a-zA-Z0-9_\-]{1,64}" title="字母、数字、下划线或连字符">
          </label>
        </div>
        <p v-if="exportError" role="alert" class="adm-alert">{{ exportError }}</p>
        <button type="submit" class="adm-btn" :disabled="saving || !prediction || loading || !!failure">{{ saving ? '正在导出…' : '下载规则 JSON' }}</button>
      </form>
    </details>
  </section>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { getMaxEliteForLevel, isLevelBreakthroughBoundary } from '@/utils/operatorGrowthRules.js'
import { downloadJson } from '@/utils/downloadFile.js'
import { growthRequest, stageFor, starLabel } from './growthInference.js'

const props = defineProps({
  query: Object, unique: Boolean, canExport: Boolean,
  reference: Object, known: Object, operator: Object,
})
const defaults = props.unique ? props.known : props.reference
const rarity = props.unique ? props.query.rarity : props.reference.rarity
const alternate = ref(!!defaults?.alternate)
const sparse = ref(!!(defaults?.sparse || (props.unique && props.operator?.spOf)))
const level = ref(props.unique ? Math.min(100, Math.max(...props.query.samples.map(x => x.level)) + 1) : 1)
const maxElite = computed(() => getMaxEliteForLevel(level.value))
const elite = ref(1)
const after = ref(false)
const star = ref(1)
const stars = computed(() => Array.from({ length: rarity === 3 ? 19 : 25 }, (_, i) => i + 1)
  .filter(i => !sparse.value || (i - 1) % 6 === 0))
const awakened = ref(false)
const stage = computed(() => stageFor(level.value, after.value))
const actualHp = ref('')
const actualAttack = ref('')
const failure = ref('')
const retry = ref(0)
const loading = ref(false)
const prediction = ref(null)
const otherPanel = ref(null)

watch(level, () => {
  after.value = false
  elite.value = Math.max(1, Math.min(maxElite.value, elite.value))
})
watch(star, () => { awakened.value = false })
watch(sparse, () => { star.value = 1 })
watch([level, after, elite, star, awakened], () => {
  actualHp.value = ''
  actualAttack.value = ''
})

watch([level, stage, elite, star, awakened, alternate, sparse, () => props.reference, retry], (_, __, onCleanup) => {
  failure.value = ''
  prediction.value = null
  otherPanel.value = null
  loading.value = false
  if (!Number.isInteger(level.value) || level.value < 1 || level.value > 100) return
  const controller = new AbortController()
  loading.value = true
  const timer = setTimeout(async () => {
    try {
      const result = await growthRequest('preview', {
        query: props.query, reference: props.reference?.name ?? null,
        level: level.value, stage: stage.value, elite: elite.value, star: star.value,
        awakened: awakened.value, alternate: alternate.value, sparse: sparse.value,
      }, controller.signal)
      if (controller.signal.aborted) return
      prediction.value = props.unique ? result.prediction : result.comparison
      otherPanel.value = props.unique ? result.comparison : null
    } catch (error) {
      if (!controller.signal.aborted) failure.value = error.message || '预览失败。'
    } finally {
      if (!controller.signal.aborted) loading.value = false
    }
  }, 300)
  onCleanup(() => {
    clearTimeout(timer)
    controller.abort()
  })
}, { immediate: true })

const comparison = computed(() => {
  if (!prediction.value) return ''
  if (props.unique && elite.value === 1 && star.value === 1 &&
      props.query.samples.some(s => s.level === level.value && s.stage === stage.value)) {
    return '该面板已用于反推，请另选等级或养成状态核对。'
  }
  const values = [actualHp.value, actualAttack.value]
  if (values.some(v => v === '')) return '填入另一组实测值核对，不参与筛选。'
  if (!values.every(v => Number.isSafeInteger(v) && v > 0)) return '生命和攻击须为正整数。'
  const hp = prediction.value.hp - actualHp.value
  const atk = prediction.value.attack - actualAttack.value
  const sign = n => n > 0 ? '+' + n : String(n)
  return hp || atk ? '预测减实测：生命 ' + sign(hp) + '，攻击 ' + sign(atk) : '此组生命和攻击完全一致'
})

const operatorId = ref(props.operator?.id || '')
const sourceId = ref('')
const version = ref('panel_draft_v1')
const exportError = ref('')
const saving = ref(false)
const download = new AbortController()
onBeforeUnmount(() => download.abort())

async function save() {
  if (!props.canExport || saving.value || !props.unique) return
  saving.value = true
  exportError.value = ''
  try {
    const rule = await growthRequest('export', {
      query: props.query, version: version.value, operator_id: operatorId.value, source_id: sourceId.value,
      alternate: alternate.value, sparse: sparse.value,
    }, download.signal)
    if (!download.signal.aborted) downloadJson(rule, 'growth-rule-' + rule.id.replaceAll(':', '-') + '.json')
  } catch (error) {
    exportError.value = error.message || '导出失败。'
  } finally {
    saving.value = false
  }
}
</script>
