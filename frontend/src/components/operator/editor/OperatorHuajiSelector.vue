<template>
  <section id="operator-editor-huaji" class="mod" aria-labelledby="editor-heading-huaji" tabindex="-1">
    <header class="mod-head">
      <h3 id="editor-heading-huaji">化极<span class="mod-value">{{ label }}</span></h3>
      <slot name="actions" />
    </header>
    <div class="seg seg-star" role="group" aria-label="化极星级" :aria-describedby="describedBy">
      <button v-for="s in maxStars" :key="s" type="button" :class="{ on: group === s }"
        :aria-pressed="group === s" @click="emit('star', s)">{{ s }}星</button>
      <button v-if="canAwaken" type="button" class="seg-awaken" :class="{ on: group === 'awaken' }"
        :aria-pressed="group === 'awaken'" @click="emit('star', 'awaken')">觉醒</button>
    </div>
    <div v-if="showNodes" class="seg seg-node" role="group" :aria-label="group + '星节点'">
      <button v-for="n in [0, 1, 2, 3, 4, 5]" :key="n" type="button" :class="{ on: node === n }"
        :aria-pressed="node === n" @click="emit('node', n)">{{ group }}-{{ n }}</button>
    </div>
    <slot />
  </section>
</template>

<script setup>
defineProps({
  label: String,
  describedBy: String,
  group: [Number, String],
  node: Number,
  maxStars: { type: Number, required: true },
  canAwaken: Boolean,
  showNodes: Boolean,
})
const emit = defineEmits(['star', 'node'])
</script>
