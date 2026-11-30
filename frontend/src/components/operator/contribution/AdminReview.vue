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
        <div><dt>记录</dt><dd>{{ cultivationLabel(review.cultivation) }}</dd></div>
        <div><dt>站务参考</dt><dd>{{ review.reference ? `生命 ${review.reference.hp} · 攻击 ${review.reference.attack}` : '暂无参考，请人工判断' }}</dd></div>
        <div><dt>玩家确认</dt><dd>符合采集条件</dd></div>
      </dl>
    </div>
    <details v-if="!askingReason" class="pcx-target-picker">
      <summary>截图对应项{{ targets.length ? ' · ' + targets.map(targetLabel).join('、') : ' · 请选择' }}</summary>
      <div class="pcx-target-options">
        <label v-for="id in review.target_ids" :key="id">
          <input v-model="targets" type="checkbox" :value="id" :disabled="busy" />
          {{ targetLabel(id) }} <small v-if="review.confirmed_ids.includes(id)">已确认</small>
        </label>
      </div>
    </details>
    <div v-if="!askingReason" class="pcx-review-actions">
      <button type="button" class="pcx-btn is-secondary" :disabled="busy || !targets.length" @click="decide('accepted')">采用</button>
      <button type="button" class="pcx-btn is-secondary" :disabled="busy" @click="askingReason = true">需补拍…</button>
      <button type="button" class="pcx-btn is-secondary" :disabled="busy || !targets.length" @click="decide('duplicate')">重复，用于复核</button>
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
import { computed, ref } from 'vue'
import { reviewContribution } from '@/api/operatorContribution.js'
import { contributionDateTime } from '@/store/operatorContribution.js'
import ContributionImages from './ContributionImages.vue'
import { cultivationLabel, targetLabel } from './model.js'

const props = defineProps({ review: { type: Object, required: true } })
const emit = defineEmits(['zoom', 'reviewed'])
const receipt = computed(() => props.review.receipt)
const targets = ref(receipt.value.target_id.startsWith('level-') ? [receipt.value.target_id] : [...receipt.value.suggested_ids])
const askingReason = ref(false)
const reason = ref('')
const problem = ref(null)
const busy = ref(false)
const error = ref('')
const presets = ['请拍到完整的生命和攻击数值', '请把等级和标题一起拍进来', '请确认已卸下全部星石']

async function decide(decision) {
  busy.value = true
  error.value = ''
  try {
    await reviewContribution(receipt.value.id, {
      decision,
      target_ids: decision === 'reshoot' ? [] : targets.value,
      reason: decision === 'reshoot' ? reason.value.trim() : null,
      problem: decision === 'reshoot' ? problem.value : null
    })
    emit('reviewed')
  } catch (failure) {
    error.value = failure?.message || '核对结果未保存，请重试。'
  } finally {
    busy.value = false
  }
}
</script>
