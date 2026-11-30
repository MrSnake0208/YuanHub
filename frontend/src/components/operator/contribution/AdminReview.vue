<template>
  <section class="pcx-card pcx-review" aria-labelledby="pcx-review-title">
    <header class="pcx-card-head">
      <h3 id="pcx-review-title">待核对 · {{ receipt.image_count }} 张</h3>
      <span class="pcx-muted">{{ contributionDateTime(receipt.created_at) }}<template v-if="review.submitter_name"> · 玩家「{{ review.submitter_name }}」</template></span>
    </header>
    <div class="pcx-review-body">
      <ContributionImages :receipt="receipt" :mark="problem" :markable="askingReason" @zoom="$emit('zoom', $event)" @mark="problem = $event" />
      <dl class="pcx-review-facts">
        <div><dt>目标</dt><dd>{{ receipt.operator_name }} · {{ targetLabel(receipt.target_id) }}</dd></div>
        <div>
          <dt>投稿记录</dt>
          <dd>{{ cultivationLabel(review.cultivation) }}<template v-if="oddityMissing"> · 蝶未填</template></dd>
        </div>
        <div><dt>站务参考</dt><dd aria-live="polite">{{ referenceLabel }}</dd></div>
      </dl>
    </div>
    <form v-if="!askingReason" ref="cultivationForm" class="pcx-review-cultivation" @input="markEdited" @change="markEdited" @submit.prevent="recalculate">
      <fieldset :disabled="working">
        <legend>校正养成</legend>
        <div class="pcx-state-fields">
          <label>等级<input type="number" min="1" max="100" inputmode="numeric" :value="cultivation.level ?? ''" @input="setLevel($event.target.value)" /></label>
          <label>等级突破<select v-model="cultivation.level_breakthrough_stage" :disabled="!boundary">
            <option :value="null">未记录</option>
            <template v-if="boundary">
              <option :value="cultivation.level / 10 - 1">未突破</option>
              <option :value="cultivation.level / 10">已突破</option>
            </template>
            <option v-else-if="inferredBreakthrough != null" :value="inferredBreakthrough">上限 {{ (inferredBreakthrough + 1) * 10 }} 级</option>
          </select></label>
          <label>修为<input v-model.number="cultivation.elite" type="number" min="1" max="17" inputmode="numeric" /></label>
          <label>化极 stage<input type="number" min="1" max="25" inputmode="numeric" :value="cultivation.stage ?? ''" @input="setStage($event.target.value)" /></label>
          <label>觉醒<select v-model="cultivation.awakened" :disabled="cultivation.stage !== 25">
            <option :value="null">未记录</option><option :value="false">未觉醒</option><option :value="true">已觉醒</option>
          </select></label>
          <label>攻击蝶<input v-model.number="cultivation.oddity_attack" type="number" min="0" :max="MAX_CONTRIBUTION_ODDITY" inputmode="numeric" /></label>
          <label>生命蝶<input v-model.number="cultivation.oddity_hp" type="number" min="0" :max="MAX_CONTRIBUTION_ODDITY" inputmode="numeric" /></label>
        </div>
        <button type="submit" class="pcx-btn is-secondary is-sm">{{ calculating ? '重算中…' : '重算参考值' }}</button>
      </fieldset>
    </form>
    <details v-if="!askingReason" class="pcx-target-picker" open>
      <summary>截图对应项 · {{ targetSummary }}</summary>
      <div class="pcx-target-options">
        <label v-for="id in review.target_ids" :key="id">
          <input v-model="targets" type="checkbox" :value="id" :disabled="working" />
          {{ targetLabel(id) }} <small v-if="review.confirmed_ids.includes(id)">已确认</small>
        </label>
      </div>
    </details>
    <div v-if="!askingReason" class="pcx-review-actions">
      <button type="button" class="pcx-btn is-secondary" :disabled="working || !targets.length" @click="decide('accepted')">采用</button>
      <button type="button" class="pcx-btn is-secondary" :disabled="working" @click="askingReason = true">需补拍…</button>
      <button type="button" class="pcx-btn is-secondary" :disabled="working || !targets.length" @click="decide('duplicate')">重复，用于复核</button>
    </div>
    <form v-else class="pcx-reason" @submit.prevent="decide('reshoot')">
      <label for="pcx-reason-input">告诉玩家缺什么</label>
      <div class="pcx-reason-presets">
        <button v-for="preset in presets" :key="preset" type="button" class="pcx-chip" :aria-pressed="reason === preset" :disabled="busy" @click="reason = preset">{{ preset }}</button>
      </div>
      <input id="pcx-reason-input" v-model="reason" :disabled="busy" required maxlength="120" />
      <p class="pcx-muted">可点原图标记问题位置。<button v-if="problem" type="button" class="pcx-text-btn" :disabled="busy" @click="problem = null">清除标记</button></p>
      <div class="pcx-review-actions">
        <button type="button" class="pcx-btn is-secondary" :disabled="busy" @click="askingReason = false">返回</button>
        <button type="submit" class="pcx-btn is-secondary" :disabled="busy || !reason.trim()">发回补拍</button>
      </div>
    </form>
    <p v-if="error" class="pcx-inline-note is-danger" role="alert">{{ error }}</p>
  </section>
</template>

<script setup>
import { computed, reactive, ref } from 'vue'
import { recalculateContributionReference, reviewContribution } from '@/api/operatorContribution.js'
import { contributionDateTime } from '@/store/operatorContribution.js'
import { inferredLevelBreakthroughStage, isLevelBreakthroughBoundary } from '@/utils/operatorGrowthRules.js'
import ContributionImages from './ContributionImages.vue'
import { cultivationLabel, MAX_CONTRIBUTION_ODDITY, targetLabel } from './model.js'

const props = defineProps({ review: { type: Object, required: true } })
const emit = defineEmits(['zoom', 'reviewed'])
const receipt = computed(() => props.review.receipt)
const oddityMissing = computed(() => props.review.cultivation?.oddity_attack == null || props.review.cultivation?.oddity_hp == null)
const targets = ref(receipt.value.target_id.startsWith('level-') ? [receipt.value.target_id] : [...receipt.value.suggested_ids])
const targetSummary = computed(() => {
  if (!targets.value.length) return '请选择'
  if (targets.value.length > 1) return `已选 ${targets.value.length} 项`
  return targets.value.map(targetLabel).join('、')
})
const askingReason = ref(false)
const reason = ref('')
const problem = ref(null)
const busy = ref(false)
const calculating = ref(false)
const working = computed(() => busy.value || calculating.value)
const error = ref('')
const presets = ['请拍到完整的生命和攻击数值', '请把等级和标题一起拍进来', '请确认已卸下全部星石']

const cultivationForm = ref(null)
const cultivation = reactive({ level_breakthrough_stage: null, awakened: null, ...props.review.cultivation })
const boundary = computed(() => isLevelBreakthroughBoundary(cultivation.level))
const inferredBreakthrough = computed(() => inferredLevelBreakthroughStage(cultivation.level))
const edited = ref(false)
const referenceDirty = ref(false)
const reference = ref(props.review.reference)
const referenceLabel = computed(() => {
  if (calculating.value) return '正在重算…'
  if (referenceDirty.value) return '待重算'
  const result = reference.value
  return result ? `生命 ${result.hp} · 攻击 ${result.attack}` : '暂无参考，请人工判断'
})

function setLevel(value) {
  cultivation.level = value === '' ? null : Number(value)
  cultivation.level_breakthrough_stage = inferredBreakthrough.value
}

function setStage(value) {
  cultivation.stage = value === '' ? null : Number(value)
  if (cultivation.stage !== 25) cultivation.awakened = null
}

function markEdited() {
  edited.value = referenceDirty.value = true
}

function cultivationPayload() {
  return Object.fromEntries(Object.entries(cultivation).map(([key, value]) => [key, value === '' ? null : value]))
}

async function recalculate() {
  if (working.value) return
  calculating.value = true
  error.value = ''
  try {
    reference.value = await recalculateContributionReference(receipt.value.id, cultivationPayload())
    referenceDirty.value = false
  } catch (failure) {
    error.value = failure?.message || '参考值没算出，请重试。'
  } finally {
    calculating.value = false
  }
}

async function decide(decision) {
  if (working.value || (decision === 'accepted' && !cultivationForm.value?.reportValidity())) return
  busy.value = true
  error.value = ''
  try {
    await reviewContribution(receipt.value.id, {
      decision,
      target_ids: decision === 'reshoot' ? [] : targets.value,
      reason: decision === 'reshoot' ? reason.value.trim() : null,
      problem: decision === 'reshoot' ? problem.value : null,
      ...(decision === 'accepted' && edited.value ? { cultivation: cultivationPayload() } : {})
    })
    emit('reviewed')
  } catch (failure) {
    error.value = failure?.message || '核对结果未保存，请重试。'
  } finally {
    busy.value = false
  }
}
</script>
