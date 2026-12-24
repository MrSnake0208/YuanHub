<template>
  <span class="sh-ava is-sm" data-rarity="5">
    <img v-if="!failed.has(row.id)" class="xinzhi-icon" :src="xinzhiIcon(row.agent)" data-rarity="5" alt="" @load="onXinzhiLoad" @error="onXinzhiError($event, row.id)" />
    <span v-else class="sh-ava-letter">{{ row.name.slice(0, 1) }}</span>
  </span>
</template>

<script setup>
import { useXinzhiIcon, xinzhiIcon } from './inventoryLedger.js'
defineProps({ row: Object })
const { failed, onXinzhiLoad, onXinzhiError } = useXinzhiIcon()
</script>
