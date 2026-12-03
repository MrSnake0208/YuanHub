<template>
  <div class="theme-selector" :class="{ 'theme-selector-icons': variant === 'icons' }" role="group" aria-label="外观主题">
    <button v-for="option in options" :key="option.value" type="button"
      :title="variant === 'icons' ? option.label : undefined" :aria-label="variant === 'icons' ? option.label : undefined"
      :aria-pressed="theme.preference === option.value" @click="setThemePreference(option.value)">
      <component v-if="variant === 'icons'" :is="option.icon" :size="15" aria-hidden="true" />
      <template v-else>{{ option.label }}</template>
    </button>
  </div>
</template>

<script setup>
import { Monitor, Moon, Sun } from '@lucide/vue'
import { theme, setThemePreference } from '@/store/theme.js'

defineProps({ variant: { type: String, default: 'text' } })

const options = [
  { value: 'light', label: '浅色', icon: Sun },
  { value: 'dark', label: '深色', icon: Moon },
  { value: 'system', label: '跟随系统', icon: Monitor }
]
</script>

<style scoped>
.theme-selector{display:flex;gap:3px;min-width:0;padding:3px;margin:8px 0;border:1px solid var(--line);border-radius:9px;background:var(--surface)}
.theme-selector button{flex:1;white-space:nowrap;padding:7px 5px;border:0;border-radius:6px;background:transparent;color:var(--ink-60);font:600 12px/1.5 var(--font-b);cursor:pointer}
.theme-selector button[aria-pressed=true]{background:var(--tea);color:var(--on-strong)}
.theme-selector button:focus-visible{outline:2px solid var(--theme-focus, var(--accent));outline-offset:1px}
.theme-selector-icons{display:inline-flex;gap:2px;padding:2px;margin:0;background:transparent}
.theme-selector-icons button{display:inline-flex;flex:none;width:28px;height:24px;align-items:center;justify-content:center;padding:0}
.theme-selector-icons button:hover{color:var(--ink)}
.theme-selector-icons button[aria-pressed=true]{background:var(--yellow);color:var(--ink)}
</style>
