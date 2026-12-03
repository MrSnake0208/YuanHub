<template>
  <div class="bp-panel-result-details">
    <p v-if="result.health_estimate">此处显示的生命数值为估值。</p>
    <dl class="bp-panel-kv">
      <div><dt>当前生命</dt><dd class="bp-panel-number">{{ formatBattlePanelNumber(result.current_hp) }}</dd></div>
      <div><dt>生命上限</dt><dd class="bp-panel-number">{{ formatBattlePanelNumber(result.max_hp) }}</dd></div>
      <div><dt>个人护盾</dt><dd>{{ formatBattlePanelNumber(result.shield) }}</dd></div>
      <div><dt>能量</dt><dd>{{ energy }}</dd></div>
    </dl>
    <dl v-if="result.display_attributes?.length" class="bp-panel-kv">
      <div v-for="(attr, i) in result.display_attributes" :key="i"><dt>{{ attr.label }}</dt><dd>{{ attr.amount }}</dd></div>
    </dl>
    <p v-if="result.statuses?.length"><b>已结算状态</b>　{{ result.statuses.map(battlePanelStatusLabel).join('、') }}</p>
    <details><summary>数值来源</summary>
      <ul><li v-for="(line, i) in result.contributions" :key="i">
        {{ line.source }} · {{ line.display_attributes.map(attr => attr.label + ' ' + attr.amount).join('，') }}
      </li></ul>
    </details>
    <details><summary>队长技、天赋与命盘</summary>
      <ul><li v-for="(skill, i) in result.talents" :key="i">
        <b>{{ skill.name }}</b> · {{ skill.source }} · {{ skill.status }}<p>{{ skill.description }}</p>
      </li></ul>
    </details>
  </div>
</template>

<script>
export const formatBattlePanelNumber = value => value == null ? '待实测' : Number(value).toLocaleString('zh-CN')
export const battlePanelStatusLabel = status => status.name + (status.layers > 1 ? ' ×' + status.layers : '')
</script>

<script setup>
defineProps({
  result: { type: Object, required: true },
  energy: String,
})
</script>
