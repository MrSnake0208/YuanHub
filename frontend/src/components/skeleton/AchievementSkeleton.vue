<template>
  <div class="page-skeleton" aria-hidden="true">
    <div class="skeleton-panel">
      <div class="skeleton-fill skeleton-control"></div>
      <div class="skeleton-controls"><div v-for="item in 4" :key="item" class="skeleton-fill"></div></div>
    </div>
    <div v-for="entry in 5" :key="entry" class="skeleton-panel entry">
      <div class="skeleton-fill icon"></div>
      <div class="entry-copy"><div class="skeleton-fill skeleton-title"></div><div class="skeleton-fill skeleton-line"></div></div>
      <div class="skeleton-fill action"></div>
    </div>
  </div>
</template>

<style scoped>
.entry { grid-template-columns: 36px minmax(0, 1fr) 70px; align-items: center; }
.entry-copy { display: grid; gap: 8px; }
.icon, .action { height: 32px; }
@media (max-width: 767px) {
  .entry { grid-template-columns: 24px minmax(0, 1fr) 42px; padding: 10px; }
  .icon { height: 24px; }
}
</style>
