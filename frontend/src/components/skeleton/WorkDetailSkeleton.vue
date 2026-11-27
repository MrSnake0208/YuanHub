<template>
  <div class="page-skeleton" aria-hidden="true">
    <div class="skeleton-panel">
      <div class="skeleton-fill skeleton-title"></div>
      <div class="skeleton-fill skeleton-line skeleton-short"></div>
      <div class="metadata"><div v-for="field in 4" :key="field" class="skeleton-fill skeleton-control"></div></div>
    </div>
    <div class="skeleton-panel">
      <div class="skeleton-fill skeleton-title"></div>
      <div class="lineup"><div v-for="slot in 5" :key="slot" class="skeleton-fill portrait"></div></div>
    </div>
    <div class="skeleton-panel">
      <div class="skeleton-fill skeleton-title"></div>
      <div v-for="round in 4" :key="round" class="skeleton-fill skeleton-control"></div>
    </div>
  </div>
</template>

<style scoped>
.metadata, .lineup { display: grid; gap: 8px; }
.metadata { grid-template-columns: repeat(4, minmax(0, 1fr)); }
.lineup { grid-template-columns: repeat(5, minmax(0, 1fr)); }
.portrait { height: clamp(40px, 8vw, 88px); }
@media (max-width: 767px) { .metadata { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>
