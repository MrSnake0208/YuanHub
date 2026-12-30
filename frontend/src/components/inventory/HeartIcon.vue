<template>
  <span class="sh-ava" :data-rarity="rarity">
    <img v-if="!failed.has(id)" class="xinzhi-icon" :src="xinzhiIcon({ id })" :data-rarity="rarity" alt="" @load="onXinzhiLoad" @error="onXinzhiError($event, id)" />
    <span v-else class="sh-ava-letter">{{ AGENT_MAP[id]?.name.slice(0, 1) }}</span>
  </span>
</template>

<script setup>
import { computed } from 'vue'
import { AGENT_MAP, useXinzhiIcon, xinzhiIcon } from './inventoryLedger.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'
const props = defineProps({ id: { type: String, required: true } })
const { failed, onXinzhiLoad, onXinzhiError } = useXinzhiIcon()
const rarity = computed(() => xinzhiRarity(props.id, AGENT_MAP[props.id]?.q))
</script>
