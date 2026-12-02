<template>
  <article class="bp-row" :class="{ 'is-active': active }">
    <button type="button" class="bp-row-main" :data-bp-slot="pos - 1" :aria-pressed="active"
      :aria-describedby="calculating ? undefined : 'bp-row-stats-' + pos"
      :aria-label="pos + ' 号位' + (pos === 1 ? '队长 ' : ' ') + operator.name + '，编辑养成'" @click="$emit('select')">
      <span class="bp-row-face">
        <img v-if="portrait" :src="portrait" alt="" width="52" height="52" />
        <span v-else class="bp-row-portrait-fallback" aria-hidden="true">{{ operator.name.slice(0, 1) }}</span>
        <span class="bp-row-pos" :class="{ 'is-captain': pos === 1 }">{{ pos === 1 ? '队长' : pos }}</span>
      </span>
      <span class="bp-row-who">
        <span class="bp-row-name">
          <strong>{{ operator.name }}</strong>
          <small>Lv{{ member.level || '—' }} · {{ Number.isInteger(member.potential) ? '+' + member.potential : '修为待填' }} · {{ Number.isInteger(member.star) ? starCardNumber(member.star) + ' 星' : '化极待填' }}{{ member.awakened ? ' · 觉' : '' }}</small>
        </span>
        <span class="bp-row-tags">
          <template v-if="result">
            <span>能 {{ energy }}</span>
            <span v-if="result.shield">盾 {{ fmt(result.shield) }}</span>
            <span v-for="(status, i) in result.statuses" :key="i" class="is-status">{{ battlePanelStatusLabel(status) }}</span>
          </template>
          <span v-if="missing && missing !== 'potential'" class="is-warn">养成待补全</span>
        </span>
      </span>
      <span :id="'bp-row-stats-' + pos" class="bp-row-stats">
        <template v-if="result">
          <span class="bp-row-stat"><small>生命</small><strong :class="{ 'is-hurt': isHurt }">{{ fmt(result.current_hp) }}</strong><small>{{ hpNote }}</small></span>
          <span class="bp-row-stat"><small>攻击</small><strong>{{ fmt(result.attack) }}</strong><small>{{ operator.element_label }} · {{ operator.profession_label }}</small></span>
        </template>
        <template v-else-if="calculating">
          <span class="bp-row-stat"><small>生命</small><span class="skeleton-fill bp-row-skel" aria-hidden="true"></span></span>
          <span class="bp-row-stat"><small>攻击</small><span class="skeleton-fill bp-row-skel is-short" aria-hidden="true"></span></span>
        </template>
        <span v-else class="bp-row-pending">{{ missing ? '补全后试算' : '—' }}</span>
      </span>
    </button>
    <details v-if="result" class="bp-row-detail">
      <summary><ChevronDown :size="14" aria-hidden="true" />数值明细与来源<span class="sr-only"> · {{ operator.name }}</span></summary>
      <BattlePanelResultDetails :result="result" :energy="energy" />
    </details>
  </article>
</template>

<script setup>
import { computed } from 'vue'
import { ChevronDown } from '@lucide/vue'
import { starCardNumber } from '../../utils/operatorStarDisplay.js'
import BattlePanelResultDetails, { battlePanelStatusLabel, formatBattlePanelNumber as fmt } from './BattlePanelResultDetails.vue'

const props = defineProps({
  operator: { type: Object, required: true },
  member: { type: Object, required: true },
  result: Object,
  pos: Number,
  portrait: String,
  active: Boolean,
  calculating: Boolean,
  missing: String,
  energy: String,
})
defineEmits(['select'])
const isHurt = computed(() => props.result?.current_hp != null && props.result.max_hp != null && props.result.current_hp < props.result.max_hp)
const hpNote = computed(() => {
  const row = props.result
  return row.current_hp != null && row.current_hp === row.max_hp ? '满血' : '上限 ' + fmt(row.max_hp)
})
</script>
