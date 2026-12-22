<template>
  <article class="pcx-card pcs-detail-card" aria-labelledby="pcs-detail-title">
    <header class="pcs-detail-head">
      <div class="pcs-detail-title-group">
        <OperatorAvatar class="pcx-av-36" :avatar="operator?.avatar || ''" :name="receipt.operator_name" :rarity="operator?.rarity ?? 3" />
        <div class="pcs-detail-title-text">
          <div class="pcs-detail-title-line">
            <h2 id="pcs-detail-title" tabindex="-1">{{ receipt.operator_name }} · {{ targetLabel(receipt.target_id) }}</h2>
            <span v-if="legacy" class="pcs-meta-chip">旧格式</span>
            <span v-if="allCandidatesConfirmed" class="pcs-meta-chip is-info">投稿候选项已确认</span>
          </div>
          <p class="pcs-detail-sub">
            {{ review.submitter_name ? '玩家「' + review.submitter_name + '」 · ' : '' }}{{ contributionDateTime(receipt.created_at) }} · {{ receipt.image_count }} 张图
            <span>· 快照：{{ cultivationLabel(review.cultivation, operator?.rarity) }}<template v-if="oddityMissing"> · 蝶未填</template></span>
          </p>
        </div>
      </div>
    </header>

    <section class="pcs-section" aria-label="投稿截图">
      <div v-if="askingReason" class="pcs-mark-banner">
        <Crosshair :size="14" aria-hidden="true" />
        <span>{{ problem ? '已标记第 ' + (problem.image + 1) + ' 张截图' : '点击完整截图标记问题位置（选填）' }}</span>
        <button v-if="problem" type="button" class="pcx-text-btn" :disabled="working" @click="problem = null">清除标记</button>
      </div>
      <ContributionImages v-if="review !== finishedReview" :receipt="receipt" :mark="problem" :markable="askingReason" :disabled="working" for-review
        @zoom="$emit('zoom', $event)" @mark="problem = $event" />
    </section>

    <section class="pcs-section pcs-cultivation-box" aria-labelledby="pcs-cult-title">
      <div class="pcs-section-head">
        <h3 id="pcs-cult-title">校正养成与参考值</h3>
        <div v-if="edited" class="pcs-section-tools">
          <span class="pcs-edited-flag">已改动，采用时一并保存</span>
          <button type="button" class="pcx-text-btn" :disabled="working || askingReason" @click="resetCultivation">恢复快照</button>
        </div>
      </div>
      <form ref="cultivationForm" class="pcs-cult-form" @submit.prevent>
        <fieldset class="pcs-cult-fieldset" :disabled="working || askingReason">
          <div class="pcs-cult-fields">
            <label class="pcs-field">
              <span>等级</span>
              <input type="number" min="1" max="100" inputmode="numeric" :value="cultivation.level ?? ''" @input="setLevel($event.target.value)" />
            </label>
            <label class="pcs-field">
              <span>等级突破</span>
              <select v-model="cultivation.level_breakthrough_stage" :disabled="!boundary">
                <option :value="null">未记录</option>
                <template v-if="boundary">
                  <option :value="cultivation.level / 10 - 1">未突破（上限 {{ cultivation.level }}）</option>
                  <option :value="cultivation.level / 10">已突破（上限 {{ cultivation.level + 10 }}）</option>
                </template>
                <option v-else-if="inferredBreakthrough != null" :value="inferredBreakthrough">上限 {{ (inferredBreakthrough + 1) * 10 }} 级</option>
              </select>
            </label>
            <label class="pcs-field">
              <span>修为</span>
              <input type="number" min="1" max="17" inputmode="numeric" :value="cultivation.elite ?? ''" @input="setNumber('elite', $event.target.value)" />
            </label>
            <div class="pcs-field pcs-field-huaji">
              <span>化极</span>
              <div class="pcs-huaji-pair">
                <select aria-label="化极星级" :value="star" @change="setStar(Number($event.target.value))">
                  <option :value="0">未记录</option>
                  <option v-for="(label, index) in starLabels" :key="label" :value="index + 1">{{ label }}</option>
                </select>
                <select aria-label="化极节点" :value="node" :disabled="!star || !maxNode"
                  @change="setStage(star, Number($event.target.value))">
                  <option v-for="n in maxNode + 1" :key="n" :value="n - 1">{{ n - 1 }} 节点{{ star && !maxNode ? '（满）' : '' }}</option>
                </select>
              </div>
            </div>
            <label class="pcs-field">
              <span>觉醒</span>
              <select v-model="cultivation.awakened" :disabled="cultivation.stage !== 25">
                <option :value="null">未记录</option>
                <option :value="false">未觉醒</option>
                <option :value="true">已觉醒</option>
              </select>
            </label>
            <label v-for="(label, key) in oddityFields" :key="key" class="pcs-field">
              <span>{{ label }}</span>
              <input type="number" min="0" :max="MAX_CONTRIBUTION_ODDITY" inputmode="numeric" :value="cultivation[key] ?? ''" @input="setNumber(key, $event.target.value)" />
            </label>
          </div>

          <div class="pcs-ref-bar" aria-live="polite">
            <div class="pcs-ref-values">
              <span class="pcs-ref-title">站务参考</span>
              <span v-if="calculating" class="pcs-ref-status">正在重算参考值…</span>
              <template v-else-if="reference">
                <span class="pcs-ref-metric" :class="{ 'is-stale': referenceDirty }"><em>生命</em><strong>{{ formatNumber(reference.hp) }}</strong></span>
                <span class="pcs-ref-sep" aria-hidden="true">·</span>
                <span class="pcs-ref-metric" :class="{ 'is-stale': referenceDirty }"><em>攻击</em><strong>{{ formatNumber(reference.attack) }}</strong></span>
              </template>
              <span v-else class="pcs-ref-empty">暂无参考，请人工判断</span>
              <span v-if="referenceDirty && !calculating" class="pcs-ref-dirty">养成已改，请手动重算</span>
            </div>
            <button type="button" class="pcx-btn is-secondary is-sm" @click="recalculate">
              <RefreshCw :size="13" :class="{ 'pcx-spin': calculating }" aria-hidden="true" />
              {{ calculating ? '重算中…' : '重算参考值' }}
            </button>
          </div>
        </fieldset>
      </form>
      <p v-if="referenceError" class="pcx-inline-note is-danger" role="alert">{{ referenceError }}</p>
    </section>

    <section class="pcs-section" aria-labelledby="pcs-target-pick-title">
      <div class="pcs-section-head">
        <h3 id="pcs-target-pick-title">截图对应项 <span class="pcs-picked-summary">{{ targetSummary }}</span></h3>
        <div class="pcs-section-tools">
          <button v-if="suggested.length" type="button" class="pcx-text-btn" :disabled="working || askingReason" @click="targets = [...suggested]">恢复建议项</button>
          <button v-if="targets.length" type="button" class="pcx-text-btn" :disabled="working || askingReason" @click="targets = []">清空已选</button>
        </div>
      </div>
      <ReviewTargetGrid v-model="targets" :groups="groups" :confirmed-ids="review.confirmed_ids" :suggested-ids="receipt.suggested_ids"
        :target-id="receipt.target_id" :disabled="working || askingReason" />
    </section>

    <footer class="pcs-action-dock">
      <p v-if="error" class="pcx-inline-note is-danger" role="alert">{{ error }}</p>
      <template v-if="!askingReason">
        <p class="pcs-dock-hint">
          {{ allCandidatesConfirmed ? '投稿候选项均已确认，可按投稿目标记为仅复核。' : '校正养成随采用一并保存。' }}
        </p>
        <div class="pcs-dock-actions">
          <button type="button" class="pcx-btn is-secondary" :disabled="working || !targets.length" @click="decide('accepted')">采用（{{ targets.length }} 项）· 记进度</button>
          <button ref="reshootButton" type="button" class="pcx-btn is-secondary" :disabled="working" @click="openReshoot">需补拍 · 退回重拍…</button>
          <button type="button" class="pcx-btn is-secondary" :disabled="working || (!targets.length && !allCandidatesConfirmed)" @click="decide('duplicate')">仅复核 · 不计进度</button>
        </div>
      </template>
      <form v-else class="pcs-reshoot-drawer" @submit.prevent="decide('reshoot')">
        <label for="pcs-reason-input">补拍原因（必填，将直接发给玩家）</label>
        <div class="pcx-reason-presets">
          <button v-for="preset in presets" :key="preset" type="button" class="pcx-chip" :aria-pressed="reason === preset" :disabled="working" @click="reason = preset">{{ preset }}</button>
        </div>
        <input id="pcs-reason-input" ref="reasonInput" v-model="reason" class="pcs-reason-input" :disabled="working" maxlength="120" required />
        <div class="pcs-dock-actions">
          <button type="button" class="pcx-btn is-secondary" :disabled="working" @click="cancelReshoot">返回审核</button>
          <button type="submit" class="pcx-btn is-secondary" :disabled="working || !reason.trim()">发回补拍 · 通知玩家重拍</button>
        </div>
      </form>
    </footer>
  </article>
</template>

<script setup>
import { computed, nextTick, onScopeDispose, reactive, ref, shallowRef, watch } from 'vue'
import { Crosshair, RefreshCw } from '@lucide/vue'
import { discardContributionImages, recalculateContributionReference, reviewContribution } from '@/api/operatorContribution.js'
import OperatorAvatar from '@/components/operator/OperatorAvatar.vue'
import { contributionDateTime } from '@/store/operatorContribution.js'
import { inferredLevelBreakthroughStage, isLevelBreakthroughBoundary } from '@/utils/operatorGrowthRules.js'
import { operatorHuajiMax } from '@/utils/operatorHuaji.js'
import ContributionImages from './ContributionImages.vue'
import ReviewTargetGrid from './ReviewTargetGrid.vue'
import { cultivationLabel, MAX_CONTRIBUTION_ODDITY, staffTargetGroups, targetLabel } from './model.js'

const props = defineProps({ review: { type: Object, required: true }, operator: Object, disabled: Boolean, legacy: Boolean })
const busy = defineModel('busy', { type: Boolean, required: true })
const emit = defineEmits(['zoom', 'reviewed', 'conflict'])
const receipt = computed(() => props.review.receipt)
const finishedReview = shallowRef(null)
let disposed = false
onScopeDispose(() => { disposed = true })
const groups = computed(() => staffTargetGroups(props.review.target_ids, props.operator?.rarity))
const selectable = computed(() => new Set(props.review.target_ids.filter(id => !props.review.confirmed_ids.includes(id))))
const suggested = computed(() => receipt.value.suggested_ids.filter(id => selectable.value.has(id)))
const allCandidatesConfirmed = computed(() => {
  const candidates = new Set([...receipt.value.suggested_ids, receipt.value.target_id])
  return [...candidates].every(id => props.review.confirmed_ids.includes(id))
})
const targets = ref([...suggested.value])
watch(selectable, allowed => { targets.value = targets.value.filter(id => allowed.has(id)) })
const targetSummary = computed(() => targets.value.length ? '已选 ' + targets.value.length + ' 项' : '未选')

const askingReason = ref(false)
const reason = ref('')
const problem = ref(null)
const reasonInput = ref(null)
const reshootButton = ref(null)
const calculating = ref(false)
const working = computed(() => props.disabled || busy.value || calculating.value)
const error = ref('')
const referenceError = ref('')
const presets = ['请拍到完整的生命和攻击数值', '请把等级和标题一起拍进来', '请确认已卸下全部星石', '截图有缺失或看不清']

const cultivationForm = ref(null)
const submitted = props.review.cultivation ?? {}
const snapshot = {
  level: null, elite: null, stage: null, awakened: null, oddity_attack: null, oddity_hp: null,
  ...submitted,
  level_breakthrough_stage: submitted.level_breakthrough_stage ?? inferredLevelBreakthroughStage(submitted.level)
}
const cultivation = reactive({ ...snapshot })
const oddityFields = { oddity_attack: '攻击蝶', oddity_hp: '生命蝶' }
const oddityMissing = submitted.oddity_attack == null || submitted.oddity_hp == null
const boundary = computed(() => isLevelBreakthroughBoundary(cultivation.level))
const inferredBreakthrough = computed(() => inferredLevelBreakthroughStage(cultivation.level))
const maxStage = computed(() => operatorHuajiMax(props.operator))
const starLabels = computed(() => maxStage.value === 19
  ? ['一星', '二星', '三星', '四星（满）']
  : ['一星', '二星', '三星', '四星', '五星'])
const star = computed(() => cultivation.stage ? Math.floor((cultivation.stage - 1) / 6) + 1 : 0)
const node = computed(() => cultivation.stage ? (cultivation.stage - 1) % 6 : 0)
const nodesFor = value => value ? Math.min(5, maxStage.value - ((value - 1) * 6 + 1)) : 0
const maxNode = computed(() => Math.max(0, nodesFor(star.value)))

const reference = ref(props.review.reference)
const referenceInput = ref(snapshot)
const differsFrom = value => Object.keys(snapshot).some(key => cultivation[key] !== value[key])
const edited = computed(() => differsFrom(snapshot))
const referenceDirty = computed(() => differsFrom(referenceInput.value))
const formatNumber = value => Number(value).toLocaleString('zh-CN')

function setNumber(key, value) {
  cultivation[key] = value === '' ? null : Number(value)
}

function setLevel(value) {
  setNumber('level', value)
  cultivation.level_breakthrough_stage = inferredBreakthrough.value
}

function setStage(nextStar, nextNode) {
  cultivation.stage = nextStar ? (nextStar - 1) * 6 + nextNode + 1 : null
  if (cultivation.stage !== 25) cultivation.awakened = null
}

function setStar(nextStar) {
  setStage(nextStar, Math.min(node.value, nodesFor(nextStar)))
}

function resetCultivation() {
  Object.assign(cultivation, snapshot)
  reference.value = props.review.reference
  referenceInput.value = snapshot
  referenceError.value = ''
}

async function recalculate() {
  if (working.value || !cultivationForm.value?.reportValidity()) return
  calculating.value = true
  referenceError.value = ''
  const input = { ...cultivation }
  try {
    reference.value = await recalculateContributionReference(receipt.value.id, input)
    referenceInput.value = input
  } catch (failure) {
    referenceError.value = failure?.message || '参考值没算出，请重试。'
  } finally {
    calculating.value = false
  }
}

async function openReshoot() {
  askingReason.value = true
  error.value = ''
  await nextTick()
  reasonInput.value?.focus()
}

async function cancelReshoot() {
  askingReason.value = false
  error.value = ''
  await nextTick()
  reshootButton.value?.focus({ preventScroll: true })
}

function finishReview() {
  if (disposed) return
  finishedReview.value = props.review
  discardContributionImages(receipt.value)
  emit('zoom', null)
}

async function decide(decision) {
  if (working.value) return
  if (decision === 'accepted' && (!targets.value.length || !cultivationForm.value?.reportValidity())) return
  if (decision === 'duplicate' && !targets.value.length && !allCandidatesConfirmed.value) return
  if (decision === 'reshoot' && !reason.value.trim()) return
  busy.value = true
  error.value = ''
  try {
    const saved = await reviewContribution(receipt.value.id, {
      decision,
      target_ids: decision === 'reshoot' ? [] : targets.value,
      reason: decision === 'reshoot' ? reason.value.trim() : null,
      problem: decision === 'reshoot' ? problem.value : null,
      ...(decision === 'accepted' && edited.value ? { cultivation: { ...cultivation } } : {})
    })
    finishReview()
    emit('reviewed', saved)
  } catch (failure) {
    if (Number(failure?.status) === 409) {
      finishReview()
      emit('conflict', receipt.value.id)
    } else error.value = failure?.message || '核对结果未保存，请重试。'
  } finally {
    busy.value = false
  }
}
</script>
