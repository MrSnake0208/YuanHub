<template>
  <section v-if="primary" class="tool-empty" :class="{ 'is-error': error }" :role="error ? 'alert' : 'status'" :aria-label="title">
    <div v-if="icon" class="tool-empty-icon" aria-hidden="true"><component :is="icon" :size="20" /></div>
    <h2 class="tool-empty-title">{{ title }}</h2>
    <p v-if="description" class="tool-empty-desc">{{ description }}</p>

    <div class="tool-empty-actions">
      <component :is="primary.to ? RouterLink : 'button'" :to="primary.to" :type="primary.to ? undefined : 'button'"
        :disabled="primary.to ? undefined : primary.disabled" class="tool-empty-btn is-primary" @click="!primary.to && $emit('primary')">
        <RefreshCw v-if="error" :size="15" aria-hidden="true" />
        {{ primary.label }}
        <ArrowRight v-if="!error" class="tool-empty-arrow" :size="15" aria-hidden="true" />
      </component>
      <component v-if="secondary" :is="secondary.to ? RouterLink : 'button'" :to="secondary.to" :type="secondary.to ? undefined : 'button'"
        class="tool-empty-btn is-secondary" @click="!secondary.to && $emit('secondary')">{{ secondary.label }}</component>
    </div>

    <component v-if="help" :is="help.to ? RouterLink : 'button'" :to="help.to" :type="help.to ? undefined : 'button'"
      class="tool-empty-help" @click="!help.to && $emit('help')">
      <CircleHelp :size="14" aria-hidden="true" /><span>{{ help.label }}</span>
    </component>
  </section>
  <section v-else class="tool-task-prompt" :class="{ 'is-error': error }" :role="error ? 'alert' : 'status'" :aria-label="title">
    <h2>{{ title }}</h2>
    <p v-if="description">{{ description }}</p>
    <div v-if="$slots.default" class="tool-task-actions"><slot /></div>
  </section>
</template>

<script setup>
import { ArrowRight, CircleHelp, RefreshCw } from '@lucide/vue'
import { RouterLink } from 'vue-router'

defineProps({
  title: { type: String, required: true },
  description: { type: String, default: '' },
  error: Boolean,
  icon: { type: [Object, Function], default: null },
  primary: { type: Object, default: null },
  secondary: { type: Object, default: null },
  help: { type: Object, default: null }
})
defineEmits(['primary', 'secondary', 'help'])
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.tool-task-prompt { background: color-mix(in srgb, var(--surface) 88%, transparent); border: 1px solid var(--line); border-radius: 16px; }
.tool-task-prompt h2 { color: var(--theme-strong-text, var(--tea)); }
.tool-task-prompt p { color: var(--ink-60); }
.tool-task-actions :deep(a), .tool-task-actions :deep(button) { text-decoration: none; }
.tool-task-actions :deep(.btn) { border-radius: 8px; }
.tool-task-actions :deep(.link) { background: transparent; border: 0; color: var(--theme-strong-text, var(--tea)); text-decoration: underline; text-underline-offset: 4px; cursor: pointer; }
.tool-task-actions :deep(:focus-visible) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.tool-task-prompt.is-error { border-color: var(--rouge); }
@media (min-width: 768px) { .tool-task-prompt { border-radius: 20px; } }

.tool-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  margin-block: 16px 24px;
  border: 1px solid var(--line);
  background: color-mix(in srgb, var(--surface) 92%, transparent);
  color: var(--ink);
}

.tool-empty.is-error {
  border-color: var(--theme-danger-line, color-mix(in srgb, var(--rouge) 48%, var(--line)));
}

.tool-empty-icon {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  margin-bottom: 14px;
  border-radius: 50%;
  background: var(--theme-wash, color-mix(in srgb, var(--accent) 10%, transparent));
  color: var(--theme-accent-text, var(--accent-strong));
}

.tool-empty.is-error .tool-empty-icon {
  background: var(--theme-danger-wash, color-mix(in srgb, var(--rouge) 8%, transparent));
  color: var(--theme-danger-text, var(--rouge));
}

.tool-empty-title {
  margin: 0;
  color: var(--theme-strong-text, var(--tea));
  font-family: var(--font-s);
  font-weight: 800;
  line-height: 1.4;
}

.tool-empty-desc {
  max-width: 34em;
  margin: 6px 0 0;
  color: var(--ink-60);
  font-size: 13.5px;
  line-height: 1.65;
  overflow-wrap: anywhere;
}

.tool-empty-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 10px;
  margin-top: 20px;
}

.tool-empty-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  min-height: var(--control-h-lg);
  padding: 0 20px;
  border-radius: 10px;
  font-family: var(--font-b);
  font-size: 14px;
  font-weight: 700;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  border: 1px solid transparent;
  text-decoration: none;
}

.tool-empty-btn:only-child {
  min-width: 160px;
}

.tool-empty-btn:disabled {
  opacity: .55;
  cursor: not-allowed;
}

.tool-empty-btn.is-primary {
  background: var(--tea);
  border-color: var(--tea);
  color: var(--on-strong);
}

.tool-empty-btn.is-secondary {
  background: var(--surface);
  border-color: var(--line);
  color: var(--theme-strong-text, var(--tea));
}

@media (hover: hover) {
  .tool-empty-btn.is-primary:hover:not(:disabled) {
    background: var(--tea-deep);
    border-color: var(--tea-deep);
  }
  .tool-empty-btn.is-secondary:hover {
    background: var(--cream);
    border-color: var(--tea);
  }
}

.tool-empty-help {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: var(--control-h-sm);
  margin-top: 12px;
  padding: 0 8px;
  border: 0;
  background: transparent;
  cursor: pointer;
  font-family: inherit;
  border-radius: 6px;
  color: var(--ink-60);
  font-size: 13px;
  font-weight: 500;
  text-decoration: none;
}

.tool-empty-help span {
  text-decoration: underline;
  text-decoration-color: var(--line);
  text-underline-offset: 4px;
}

@media (hover: hover) {
  .tool-empty-help:hover {
    color: var(--theme-strong-text, var(--tea));
  }
  .tool-empty-help:hover span {
    text-decoration-color: currentColor;
  }
}

.tool-empty-btn:focus-visible,
.tool-empty-help:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 3px;
}
</style>
<style scoped src="./toolTaskPromptDesktop.css"></style>
<style scoped src="./toolTaskPromptMobile.css"></style>
