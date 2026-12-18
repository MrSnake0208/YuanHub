<template>
  <img v-if="src && failedSrc !== src" class="achievement-reward-icon xinzhi-icon" :src="src" :data-rarity="xinzhiRarity(agentId)" alt="" aria-hidden="true" width="32" height="32" loading="lazy" decoding="async" @load="onXinzhiLoad" @error="fallbackItemIcon($event) || fallbackXinzhiIcon($event) || (failedSrc = src)">
  <slot v-else />
</template>

<script setup>
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'
import { computed, ref } from 'vue'
import { fallbackItemIcon, itemIconUrl } from '../../store/itemCatalog.js'
import { achievementRewardItem, rewardImagePath } from './rewardImages.js'
import { onXinzhiLoad, fallbackXinzhiIcon } from '../../api/request.js'
import { xinzhiIconUrl } from '../../store/operatorCatalog.js'

const props = defineProps({ reward: { type: Object, required: true } })
const failedSrc = ref(null)
const agentId = computed(() => rewardImagePath(props.reward)?.match(/^inventory-icons\/agents\/(char_[A-Za-z0-9_]+)\.webp$/)?.[1])
const src = computed(() => {
  const path = rewardImagePath(props.reward)
  if (agentId.value) return xinzhiIconUrl(agentId.value)
  const item = achievementRewardItem(props.reward)
  if (item && (item.icon_link || item.icon_url || !path || path.startsWith('inventory-icons/items/'))) return itemIconUrl(item.id, item.icon_url)
  return path ? `${import.meta.env.BASE_URL}${path}` : null
})
</script>

<style scoped>
.achievement-reward-icon { width: 32px; height: 32px; flex-shrink: 0; object-fit: contain; }
</style>
