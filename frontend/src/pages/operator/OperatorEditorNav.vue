<template>
  <nav class="editor-jump-bar" aria-label="跳到模块">
    <button v-for="section in sections" :key="section.id" type="button"
      :aria-controls="'operator-editor-' + section.id" @click="$emit('jump', section.id)">{{ section.label }}</button>
  </nav>
</template>

<script setup>
defineProps({ sections: { type: Array, required: true } })
defineEmits(['jump'])
</script>

<style scoped>
.editor-jump-bar {
  position: sticky;
  top: 0;
  z-index: 3;
  display: flex;
  gap: 4px;
  padding: 8px 18px;
  border-bottom: 1px solid var(--line);
  background: var(--cream);
}
button {
  position: relative;
  height: var(--control-h-sm);
  padding: 0 14px;
  border: 0;
  border-radius: 999px;
  background: none;
  color: var(--ink-60);
  font: 700 var(--fs-secondary) var(--font-b);
  cursor: pointer;
}
button::after { position: absolute; inset: -5px -2px; content: ""; }
button:hover { background: var(--paper); color: var(--ink); }
@media (min-width: 1200px) {
  .editor-jump-bar { display: none; }
}
@media (max-width: 767px) {
  .editor-jump-bar { justify-content: space-between; padding: 6px max(12px, env(safe-area-inset-right)) 6px max(12px, env(safe-area-inset-left)); }
  button { padding: 0 8px; }
}
</style>
