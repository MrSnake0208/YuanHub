<template>
  <nav class="editor-section-nav" role="tablist" aria-label="密探编辑分区" @keydown="onWorkspaceTabKeydown" @focusin="onWorkspaceTabFocus" @focusout="onWorkspaceTabFocus">
    <button v-for="(section, id) in sections" :key="id" type="button"
      :id="'operator-editor-tab-' + id" role="tab"
      :aria-controls="'operator-editor-' + id"
      :aria-selected="modelValue === id"
      :tabindex="modelValue === id ? 0 : -1"
      @click="$emit('update:modelValue', id)">
      <component :is="section.icon" :size="17" aria-hidden="true" />{{ section.label }}
    </button>
  </nav>
</template>

<script setup>
import { onWorkspaceTabKeydown, onWorkspaceTabFocus } from '../../utils/workspaceTabs.js'

defineProps({
  modelValue: { type: String, default: 'growth' },
  sections: { type: Object, required: true },
})
defineEmits(['update:modelValue'])
</script>

<style scoped>
.editor-section-nav { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); flex: none; min-width: 0; margin: 0; padding: 0 20px; background: var(--surface); border-bottom: 1px solid var(--line); }
button { display: inline-flex; min-width: 0; align-items: center; justify-content: center; gap: 8px; min-height: 48px; padding: 8px 12px; border: 0; border-bottom: 2px solid transparent; background: transparent; color: var(--ink-60); font: 800 16px var(--font-b); cursor: pointer; white-space: nowrap; }
button:hover { color: var(--theme-strong-text, var(--tea)); background: var(--cream); }
button[aria-selected="true"] { color: var(--theme-strong-text, var(--tea)); border-bottom-color: var(--accent); background: var(--cream); }
button[aria-selected="true"] svg { color: var(--theme-accent-text, var(--accent-strong)); }
button:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: -3px; }
@media (max-width: 767px) {
  .editor-section-nav { padding-inline: 12px; }
  button { position: relative; gap: 6px; min-height: var(--control-h); padding: 0 4px; font-size: var(--fs-secondary); }
  button::after { position: absolute; inset: -2px 0 -8px; content: ''; }
}
</style>
