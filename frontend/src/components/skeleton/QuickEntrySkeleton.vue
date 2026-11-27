<template>
  <div class="page-skeleton" aria-hidden="true">
    <div class="skeleton-panel">
      <div class="skeleton-controls"><div v-for="item in 5" :key="item" class="skeleton-fill"></div></div>
      <div class="skeleton-fill skeleton-title"></div>
      <div class="fields"><div v-for="field in 4" :key="field" class="skeleton-fill skeleton-control"></div></div>
    </div>
    <div class="skeleton-panel">
      <div class="skeleton-fill skeleton-control"></div>
      <div class="operators"><div v-for="operator in 12" :key="operator" class="skeleton-fill portrait"></div></div>
    </div>
  </div>
</template>

<style scoped>
.fields, .operators { display: grid; gap: 8px; }
.fields { grid-template-columns: repeat(4, minmax(0, 1fr)); }
.operators { grid-template-columns: repeat(auto-fill, minmax(76px, 1fr)); }
.portrait { aspect-ratio: 1; }
@media (max-width: 767px) { .fields { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>
