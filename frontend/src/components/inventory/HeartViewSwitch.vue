<template>
  <div class="sh-seg" role="group" aria-label="心纸图表">
    <button v-for="[id, label] in [['trend', '走势图'], ['calendar', '月历']]" :key="id" type="button" class="sh-seg-btn"
      :class="{ 'is-active': view === id }" :aria-pressed="view === id" @click="view = id">{{ label }}</button>
  </div>
</template>

<script setup>
const view = defineModel({ type: String, required: true })
</script>
