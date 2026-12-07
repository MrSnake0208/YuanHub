<template>
  <span class="rchip" :class="{ 'is-compact': compact, 'is-muted': muted }">
    <img
      v-if="iconSrc && !imgFailed"
      :src="iconSrc"
      alt=""
      width="15"
      height="15"
      class="rchip-icon"
      @error="fallbackItemIcon($event) || (imgFailed = true)"
    />
    <span class="rchip-text">{{ itemName(itemIdByName(reward.name), reward.name) }}×{{ formatRewardCount(reward.count) }}</span>
  </span>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { fallbackItemIcon, itemIdByName, itemName } from '../../store/itemCatalog.js'
import { getItemIconUrl, formatRewardCount } from './cartUtils.js'

const props = defineProps({
  reward: { type: Object, required: true },
  compact: { type: Boolean, default: false },
  muted: { type: Boolean, default: false },
})

const imgFailed = ref(false)
const iconSrc = computed(() => getItemIconUrl(props.reward?.name))

watch(iconSrc, () => {
  imgFailed.value = false
})
</script>

<style scoped>
.rchip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 1px 7px 1px 5px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  font-size: 11px;
  font-weight: 600;
  line-height: 1.45;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.rchip.is-compact {
  padding: 1px 6px 1px 4px;
  font-size: 11px;
}
.rchip.is-muted {
  opacity: 0.72;
}
.rchip-icon {
  width: 15px;
  height: 15px;
  object-fit: contain;
  flex: none;
  display: block;
}
.rchip-text {
  line-height: 1.3;
}
</style>
