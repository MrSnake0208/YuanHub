<template>
  <div class="page-skeleton calendar-skeleton" aria-hidden="true">
    <div v-if="view === 'month'" class="skeleton-panel">
      <div class="skeleton-fill skeleton-title"></div>
      <div class="month">
        <div v-for="day in 7" :key="'weekday-' + day" class="skeleton-fill skeleton-line"></div>
        <div v-for="day in 35" :key="day" class="skeleton-fill day"></div>
      </div>
    </div>
    <template v-else>
      <div class="skeleton-fill skeleton-title"></div>
      <div v-for="event in 5" :key="event" class="skeleton-panel event">
        <div class="skeleton-fill date"></div>
        <div class="event-copy"><div class="skeleton-fill skeleton-title"></div><div class="skeleton-fill skeleton-line skeleton-short"></div></div>
      </div>
    </template>
  </div>
</template>

<script setup>
defineProps({ view: String })
</script>

<style scoped>
.calendar-skeleton { min-block-size: 0; }
.month { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 4px; }
.day { height: clamp(54px, 8vw, 100px); }
.event { grid-template-columns: 56px minmax(0, 1fr); align-items: center; }
.date { height: 40px; }
.event-copy { display: grid; gap: 8px; }
@media (max-width: 767px) {
  .event { grid-template-columns: 40px minmax(0, 1fr); }
  .skeleton-panel { padding: 8px; }
}
</style>
