<template>
  <header class="compact-tool-header" :class="{ 'mobile-context-header': mobileContext, 'mobile-description': mobileDescription }">
    <div class="wrap">
      <div class="compact-tool-row">
        <div class="compact-tool-heading">
          <h1>{{ title }}</h1>
          <p v-if="description || $slots.description" class="compact-tool-description"><slot name="description">{{ description }}</slot></p>
        </div>
        <div v-if="$slots.account" class="compact-tool-account"><slot name="account" /></div>
        <div v-if="helpPageKey || $slots.help || $slots.actions || $slots['primary-actions']" class="compact-tool-actions">
          <div v-if="$slots['primary-actions']" class="compact-tool-primary"><slot name="primary-actions" /></div>
          <div class="compact-tool-utilities">
            <button v-if="!helpInActions && (helpPageKey || $slots.help)" type="button" class="compact-tool-help" :aria-expanded="helpOpen" :aria-controls="helpId" @click="toggleHelp">
              <CircleHelp :size="15" aria-hidden="true" />帮助
            </button>
            <slot name="actions" :help-open="helpOpen" :help-id="helpId" :toggle-help="toggleHelp" />
          </div>
        </div>
      </div>
      <div v-if="$slots.summary" class="compact-tool-summary"><slot name="summary" /></div>
      <div v-if="(helpPageKey || $slots.help) && helpOpen" :id="helpId" class="compact-tool-help-content">
        <ToolPageHelp v-if="helpPageKey" :page-key="helpPageKey"><slot name="help" /></ToolPageHelp>
        <slot v-else name="help" />
      </div>
    </div>
  </header>
</template>

<script setup>
import { ref, useId } from 'vue'
import { CircleHelp } from '@lucide/vue'
import { useRetryableComponent } from '@/composables/useLazyComponent.js'

defineProps({ title: { type: String, required: true }, description: { type: String, default: '' }, mobileContext: Boolean, mobileDescription: Boolean, helpPageKey: String, helpInActions: Boolean })
const helpOpen = ref(false)
const helpId = useId()
const ToolPageHelp = useRetryableComponent(() => import('@/components/help/ToolPageHelp.vue'), '帮助', {
  rows: 1,
  beforeRetry: () => document.querySelector(`[aria-controls="${helpId}"]`)?.focus({ preventScroll: true })
})

function toggleHelp() {
  helpOpen.value = !helpOpen.value
}
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.compact-tool-header { color: var(--ink); }
.compact-tool-primary, .compact-tool-utilities, .compact-tool-summary { display: contents; }
.compact-tool-heading h1 { color: var(--theme-strong-text, var(--tea)); }
.compact-tool-description { color: var(--ink-60); }
.compact-tool-description :slotted(a) { color: inherit; text-decoration: underline; text-underline-offset: 2px; }
.compact-tool-description :slotted(a:hover) { color: var(--theme-strong-text, var(--tea)); }
.compact-tool-description :slotted(a:focus-visible) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; border-radius: 2px; }
.compact-tool-help { border: 0; border-radius: 8px; background: transparent; color: var(--ink-60); cursor: pointer; }
.compact-tool-help[aria-expanded="true"] { color: var(--theme-strong-text, var(--tea)); background: color-mix(in srgb, var(--tea) 8%, transparent); }
.compact-tool-help:hover { color: var(--theme-strong-text, var(--tea)); background: color-mix(in srgb, var(--tea) 5%, transparent); }
.compact-tool-help:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.compact-tool-help-content { border: 1px solid var(--line); border-radius: 12px; background: var(--surface); }
</style>
<style scoped src="./compactToolHeaderDesktop.css"></style>
<style scoped src="./compactToolHeaderMobile.css"></style>

<style>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
/* Page-owned disclosures and summaries, shared only by compact tool pages. */
.compact-tool-header .tool-more > summary { border: 0; border-radius: 8px; background: transparent; color: var(--ink-60); cursor: pointer; }
.tool-more > summary::before { content: '⋯'; }
.tool-more > summary:hover, .tool-more[open] > summary { color: var(--theme-strong-text, var(--tea)); background: color-mix(in srgb, var(--tea) 5%, transparent); }
.tool-more > summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.tool-more-content { border: 1px solid var(--line); border-radius: 12px; background: var(--surface); box-shadow: 0 8px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.12); }
/* Shared action appearance; each device file owns the menu geometry. */
.tool-more-content > .act-btn { border: 1.5px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--ink-60); text-decoration: none; cursor: pointer; transition: border-color .18s,color .18s; }
.tool-more-content > .act-btn:hover:not(:disabled) { border-color: var(--ink); color: var(--ink); }
.tool-more-content > .act-btn:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.tool-more-content > .act-btn:disabled { opacity: .45; cursor: not-allowed; }
@media (prefers-reduced-motion: reduce) { .tool-more-content > .act-btn { transition: none; } }
.tool-summary { color: var(--ink-60); }
.tool-summary > span + span::before { content: '·'; color: var(--ink-35); }
.tool-summary b { color: inherit; }
</style>
<style src="./compactToolHeaderOverrides1Desktop.css"></style>
<style src="./compactToolHeaderOverrides1Mobile.css"></style>
