<template>
  <fieldset v-if="mode !== 'edit'" class="adm-fieldset" :disabled="busy">
    <legend>兑换码</legend>
    <div class="adm-grid-2">
      <label class="adm-field"><span>游戏</span>
        <select v-model="form.game" required @change="form.event_id = ''; eventSearch = ''">
          <option v-for="game in ACCOUNT_GAMES" :key="game">{{ game }}</option>
        </select>
      </label>
      <label v-if="mode === 'create'" class="adm-field"><span>兑换码</span>
        <input v-model.trim="form.code" required maxlength="120" spellcheck="false" autocapitalize="off">
      </label>
    </div>
    <label v-if="mode === 'batch'" class="adm-field"><span>粘贴兑换码</span>
      <textarea v-model="form.batchText" required rows="5" maxlength="225000" spellcheck="false" aria-describedby="redeem-batch-format"></textarea>
      <small id="redeem-batch-format" class="field-help">每行填写「兑换码 奖励说明」，也可以只填兑换码。每批最多 200 行。</small>
    </label>
    <label class="redeem-admin-check"><input v-model="form.enabled" type="checkbox">启用</label>
  </fieldset>
  <fieldset class="adm-fieldset" :disabled="busy">
    <legend>奖励与有效期</legend>
    <label v-if="mode !== 'batch'" class="adm-field"><span>奖励说明</span>
      <textarea v-model="form.rewards" rows="2" maxlength="1000"></textarea>
    </label>
    <div class="adm-grid-2">
      <label class="adm-field"><span>开始时间（北京时间）</span>
        <input v-model="form.start_at" type="datetime-local" max="9999-12-31T23:59:59" step="1">
      </label>
      <label class="adm-field"><span>过期时间（北京时间）</span>
        <input v-model="form.expire_at" type="datetime-local" max="9999-12-31T23:59:59" step="1">
      </label>
    </div>
  </fieldset>
  <fieldset class="adm-fieldset" :disabled="busy">
    <legend>来源与关联活动</legend>
    <div class="adm-grid-2">
      <label class="adm-field"><span>来源备注</span><input v-model="form.source_note" maxlength="1000"></label>
      <label class="adm-field"><span>来源链接</span><input v-model.trim="form.source_url" type="url" maxlength="2048"></label>
      <label class="adm-field"><span>搜索活动标题</span><input v-model.trim="eventSearch" type="search" maxlength="120"></label>
      <label class="adm-field"><span>关联活动</span>
        <select v-model="form.event_id">
          <option value="">不关联活动</option>
          <option v-if="form.event_id && !activityOptions.some(entry => entry.item.id === form.event_id)" :value="form.event_id">
            {{ activityCatalog?.loading ? '正在读取已关联活动…' : '已关联活动暂不可用' }}
          </option>
          <option v-for="entry in activityOptions" :key="entry.item.id" :value="entry.item.id">
            {{ entry.item.title }} · {{ entry.item.start_date }}{{ entry.enabled ? '' : '（已停用）' }}
          </option>
        </select>
      </label>
    </div>
    <p v-if="activityCatalog?.loading" class="adm-pane-sub" role="status">正在读取活动…</p>
    <div v-else-if="activityCatalog?.error" class="adm-alert">
      <span role="alert">活动读取失败</span><button type="button" class="adm-btn adm-btn-sm" @click="$emit('retryActivities')">重试</button>
    </div>
    <p v-else-if="eventSearch && !matchingActivities.length" class="adm-pane-sub" role="status">没有匹配的活动</p>
  </fieldset>
</template>

<script setup>
import { computed } from 'vue'
import { ACCOUNT_GAMES } from '@/store/activeAccount.js'

const props = defineProps({
  form: { type: Object, required: true },
  mode: { type: String, required: true },
  busy: Boolean,
  activityCatalog: Object
})
const eventSearch = defineModel('eventSearch', { type: String, required: true })
defineEmits(['retryActivities'])

const matchingActivities = computed(() => (props.activityCatalog?.items || []).filter(entry =>
  entry.item.title.toLowerCase().includes(eventSearch.value.toLowerCase())))
const activityOptions = computed(() => {
  const selected = props.activityCatalog?.items.find(entry => entry.item.id === props.form.event_id)
  return selected && !matchingActivities.value.includes(selected) ? [selected, ...matchingActivities.value] : matchingActivities.value
})
</script>

<style scoped>
.redeem-admin-check { display: flex; align-items: center; gap: 8px; min-height: var(--control-h-sm); font-size: 14px; }
.adm-field input[type="datetime-local"] { max-width: 100%; }
@media (max-width: 767px) {
  .adm-field :is(input, select, textarea) { font-size: 16px; }
}
</style>
