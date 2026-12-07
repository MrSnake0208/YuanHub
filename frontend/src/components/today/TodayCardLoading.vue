<template>
  <span class="sr-only skeleton-status" role="status">{{ loading ? label : '' }}</span>
  <span v-if="hasSnapshot && showRefresh" class="refresh-bar" aria-hidden="true"></span>
  <div v-if="rows && loading && !hasSnapshot" :class="rows === 1 ? 'skeleton-inline' : 'skeleton-list'" class="today-card-skeleton" aria-hidden="true">
    <div v-for="row in rows" :key="row" class="skeleton-fill"></div>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { useDelayedLoading } from '../../composables/useDelayedLoading.js'

const props = defineProps({ loading: Boolean, hasSnapshot: Boolean, label: String, rows: { type: Number, default: 1 } })
const showRefresh = useDelayedLoading(computed(() => props.loading && props.hasSnapshot))
</script>

<style scoped>
.today-card-skeleton { margin-block: 10px 4px; }
.skeleton-inline > .skeleton-fill { width: min(72%, 220px); min-block-size: 16px; }
</style>

<style>
.today-card-feedback {
  position: absolute;
  z-index: var(--z-card-active);
  inset: auto 8px 8px;
  margin: 0;
  padding: 6px 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  font-size: 13px;
  overflow-wrap: anywhere;
}
.today-card-feedback[role="status"] { pointer-events: none; }
.today-card-feedback[role="alert"] { inset-block: calc(100% - 2px) auto; border-color: var(--rouge); color: var(--theme-danger-text, var(--rouge)); }
</style>
