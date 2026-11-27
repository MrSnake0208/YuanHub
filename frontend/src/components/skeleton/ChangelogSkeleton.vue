<template>
  <div class="page-skeleton" aria-hidden="true">
    <div v-for="version in 3" :key="version" class="skeleton-panel">
      <div class="skeleton-controls"><div v-for="item in 2" :key="item" class="skeleton-fill"></div></div>
      <div class="skeleton-fill skeleton-title"></div>
      <div class="skeleton-fill skeleton-line"></div>
      <div class="skeleton-fill skeleton-line skeleton-short"></div>
    </div>
  </div>
</template>

<style scoped>
.skeleton-panel { min-height: 148px; padding: 18px; }
@media (max-width: 767px) { .skeleton-panel { padding: 12px; } }
</style>
