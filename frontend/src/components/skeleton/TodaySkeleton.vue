<template>
  <div class="page-skeleton today-skeleton" aria-hidden="true">
    <div v-for="module in 5" :key="module" class="skeleton-panel">
      <div class="skeleton-fill skeleton-title"></div>
      <div class="skeleton-fill skeleton-line"></div>
      <div class="skeleton-fill skeleton-line skeleton-short"></div>
    </div>
  </div>
</template>

<style scoped>
.today-skeleton > .skeleton-panel { min-height: 100px; }
@media (min-width: 768px) {
  .today-skeleton { grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr); gap: 16px; }
  .skeleton-panel:first-child { grid-column: 1 / -1; }
}
</style>
