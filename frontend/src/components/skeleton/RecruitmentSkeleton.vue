<template>
  <div class="page-skeleton" aria-hidden="true">
    <div class="skeleton-panel overview">
      <div class="skeleton-fill skeleton-title"></div>
      <div class="metrics">
        <div v-for="item in 4" :key="item" class="skeleton-fill metric"></div>
      </div>
    </div>
    <div class="timeline-heading">
      <div class="skeleton-fill skeleton-title"></div>
      <div class="skeleton-fill skeleton-control"></div>
    </div>
    <div class="skeleton-controls"><div v-for="item in 3" :key="item" class="skeleton-fill"></div></div>
    <div v-for="pool in 3" :key="pool" class="pool">
      <div class="date"><div class="skeleton-fill skeleton-line skeleton-short"></div><div class="skeleton-fill skeleton-line"></div></div>
      <div class="skeleton-panel pool-card">
        <div class="skeleton-fill skeleton-title"></div>
        <div class="skeleton-fill skeleton-line"></div>
        <div class="skeleton-fill skeleton-line skeleton-short"></div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.metrics { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
.metric { height: 56px; }
.timeline-heading { display: grid; grid-template-columns: 1fr minmax(0, 260px); align-items: center; gap: 8px; margin-top: 12px; }
.pool { display: grid; grid-template-columns: 72px minmax(0, 1fr); gap: 16px; }
.date { display: grid; align-content: start; gap: 8px; padding-top: 10px; }
.pool-card { min-height: 90px; }
@media (max-width: 767px) {
  .overview { padding: 10px 12px; }
  .overview .skeleton-title { display: none; }
  .metric { height: 41px; }
  .timeline-heading { grid-template-columns: 1fr 1fr; margin-top: 2px; }
  .pool { grid-template-columns: 40px minmax(0, 1fr); gap: 8px; }
}
</style>
