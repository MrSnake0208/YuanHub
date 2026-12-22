<template>
  <div
    class="inventory-tabs tool-workspace-tabs"
    :class="{ 'is-ledger': activeTab !== 'manifest' }"
    role="tablist"
    @keydown="onWorkspaceTabKeydown"
    @focusin="onWorkspaceTabFocus" @focusout="onWorkspaceTabFocus"
    aria-label="库存工作区"
  >
    <button
      type="button"
      role="tab"
      id="inventory-tab-manifest"
      aria-controls="inventory-panel-manifest"
      :tabindex="activeTab === 'manifest' ? 0 : -1"
      :aria-selected="activeTab === 'manifest'"
      :class="{ on: activeTab === 'manifest' }"
      @click="$emit('select', 'manifest')"
    >
      <Layers3 :size="17" aria-hidden="true" /><span>库存清单</span>
    </button>
    <button
      type="button"
      role="tab"
      id="inventory-tab-acquired"
      aria-controls="inventory-panel-acquired"
      :tabindex="activeTab === 'acquired' ? 0 : -1"
      :aria-selected="activeTab === 'acquired'"
      :class="{ on: activeTab === 'acquired' }"
      @click="$emit('select', 'acquired')"
    >
      <component :is="isPhone ? ChartColumn : Sparkles" :size="17" aria-hidden="true" /><span>统计</span>
    </button>
    <button
      type="button"
      role="tab"
      id="inventory-tab-records"
      aria-controls="inventory-panel-records"
      :tabindex="activeTab === 'records' ? 0 : -1"
      :aria-selected="activeTab === 'records'"
      :class="{ on: activeTab === 'records' }"
      @click="$emit('select', 'records')"
    >
      <History :size="17" aria-hidden="true" /><span>历史</span>
    </button>
  </div>
</template>

<script setup>
import { ChartColumn, History, Layers3, Sparkles } from '@lucide/vue'
import { onWorkspaceTabKeydown, onWorkspaceTabFocus } from '../../utils/workspaceTabs.js'
defineProps({ activeTab: { type: String, required: true }, isPhone: Boolean })
defineEmits(['select'])
</script>

<style scoped>
/* 当前 Tab 字段外观为刻意共享契约，设备几何规则另行维护。 */

.inventory-tabs {
  border: 0;
  background: transparent;
  box-shadow: none;
  backdrop-filter: none;
}
.inventory-tabs button {
  border: 0;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--ink-60);
  font: 600 14px/1.5 var(--font-b);
  white-space: nowrap;
  cursor: pointer;
  transition: none;
}
.inventory-tabs button[aria-selected="true"] {
  border-bottom-color: var(--tea);
  background: color-mix(in srgb, var(--yellow) 45%, var(--surface));
  color: var(--theme-strong-text, var(--tea));
}
@media (hover: hover) {
  .inventory-tabs button:hover:not([aria-selected="true"]):not(:disabled) {
    background: var(--cream);
    color: var(--ink);
  }
}
.inventory-tabs button:focus-visible {
  outline: 2px solid var(--theme-focus, var(--tea));
  outline-offset: -3px;
}
.inventory-tabs button:disabled {
  color: var(--ink-35);
  cursor: not-allowed;
}
.inventory-tabs button[aria-haspopup="dialog"] {
  border: 1px dashed var(--line);
}
</style>
<style scoped src="./inventoryWorkspaceTabsDesktop.css"></style>
<style scoped src="./inventoryWorkspaceTabsMobile.css"></style>
<style scoped>
.inventory-tabs.is-ledger { display: flex; width: 100%; border-bottom: 1px solid var(--line); }
.inventory-tabs.is-ledger button { min-height: 44px; padding-inline: 14px; border-width: 0 0 2px; background: transparent; }
.inventory-tabs.is-ledger button[aria-selected="true"] { background: var(--yellow); color: var(--ink); }
</style>
