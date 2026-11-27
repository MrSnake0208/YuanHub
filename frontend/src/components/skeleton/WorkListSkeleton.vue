<template>
  <div class="page-skeleton work-list-skeleton" aria-hidden="true">
    <div v-for="work in 4" :key="work" class="skeleton-panel">
      <div class="skeleton-fill skeleton-title"></div>
      <div class="skeleton-fill skeleton-line"></div>
      <div class="lineup"><div v-for="slot in 5" :key="slot" class="skeleton-fill portrait"></div></div>
      <div class="skeleton-fill skeleton-line skeleton-short"></div>
    </div>
  </div>
</template>

<style scoped>
.work-list-skeleton { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 18px; }
.lineup { display: flex; gap: 6px; }
.portrait { width: min(16%, 48px); aspect-ratio: 1; }
@media (max-width: 767px) { .work-list-skeleton { grid-template-columns: 1fr; gap: 12px; } }
</style>
