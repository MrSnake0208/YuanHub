<template>
  <div class="page-skeleton" aria-hidden="true">
    <div class="result-toolbar"><div class="skeleton-fill skeleton-title"></div><div class="skeleton-controls"><div v-for="item in 2" :key="item" class="skeleton-fill"></div></div></div>
    <div v-for="pair in 4" :key="pair" class="skeleton-panel">
      <div class="skeleton-fill skeleton-title"></div>
      <div class="skeleton-controls"><div v-for="item in 4" :key="item" class="skeleton-fill"></div></div>
      <div class="skeleton-fill skeleton-line skeleton-short"></div>
    </div>
  </div>
</template>

<style scoped>
.result-toolbar { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
@media (max-width: 767px) { .skeleton-panel { padding: 10px; } }
</style>
