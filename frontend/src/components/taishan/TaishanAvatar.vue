<template>
  <img v-if="src" :src="src" alt="" :width="size" :height="size" :loading="lazy ? 'lazy' : undefined" @error="fail">
  <span v-else class="tsf-avatar-placeholder" aria-hidden="true">{{ agent.name.slice(0, 1) }}</span>
</template>

<script setup>
import { computed, ref } from 'vue'

const props = defineProps({
  agent: { type: Object, required: true },
  size: { type: Number, required: true },
  lazy: Boolean,
})
const failed = ref(new Set())
const src = computed(() => {
  const local = /^[a-zA-Z0-9_]+$/.test(props.agent.id)
    ? `${import.meta.env.BASE_URL}inventory-icons/agents/${props.agent.id}.webp` : ''
  if (local && !failed.value.has(local)) return local
  return failed.value.has(props.agent.avatar) ? '' : props.agent.avatar
})

function fail(event) {
  failed.value.add(event.currentTarget.getAttribute('src'))
}
</script>
