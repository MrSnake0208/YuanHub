<template>
  <div class="page-skeleton" aria-hidden="true">
    <div v-for="notification in 4" :key="notification" class="skeleton-panel notification">
      <div class="skeleton-fill icon"></div>
      <div class="message"><div class="skeleton-fill skeleton-title"></div><div class="skeleton-fill skeleton-line"></div><div class="skeleton-fill skeleton-line skeleton-short"></div></div>
      <div class="skeleton-fill time"></div>
    </div>
  </div>
</template>

<style scoped>
.notification { grid-template-columns: 36px minmax(0, 1fr) 56px; }
.message { display: grid; gap: 8px; }
.icon { height: 36px; border-radius: 50%; }
.time { height: 10px; }
@media (max-width: 767px) { .notification { grid-template-columns: 28px minmax(0, 1fr) 36px; } .icon { height: 28px; } }
</style>
