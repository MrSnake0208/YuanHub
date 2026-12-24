<template>
  <span class="pb" :class="{ 'is-compact': compact }" aria-hidden="true">
    <span class="pb-track">
      <span class="pb-fill" :class="'is-' + judge.tone" :style="{ width: judge.pct + '%' }" />
      <span class="pb-tick" :style="{ left: PACE_TICK + '%' }" />
    </span>
  </span>
</template>

<script setup>
import { PACE_TICK } from '../../data/inventory/duplicateEstimate.js'

defineProps({
  judge: { type: Object, required: true },
  compact: Boolean
})
</script>

<style scoped>
.pb { display: block; width: 100%; padding-block: 3px; }
.pb-track { position: relative; display: block; width: 100%; height: 5px; border-radius: 999px; background: color-mix(in srgb, var(--ink) 11%, transparent); }
.pb.is-compact .pb-track { height: 4px; }
.pb-fill { display: block; height: 100%; border-radius: 999px; }
.pb-fill.is-danger { background: var(--theme-danger-text, var(--rouge)); }
.pb-fill.is-warn { background: var(--accent); }
.pb-fill.is-good { background: var(--theme-accent-text, var(--tea)); }
.pb-fill.is-muted { background: var(--ink-35); }
.pb-tick { position: absolute; top: -3px; bottom: -3px; width: 2px; margin-left: -1px; border-radius: 1px; background: var(--ink); box-shadow: 0 0 0 1px var(--surface); }
.pb.is-compact .pb-tick { top: -2px; bottom: -2px; }
</style>
