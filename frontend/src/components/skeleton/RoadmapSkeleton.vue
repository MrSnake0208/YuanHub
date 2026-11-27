<template>
  <div class="page-skeleton" aria-hidden="true">
    <div v-for="goal in 4" :key="goal" class="skeleton-panel">
      <div class="skeleton-controls"><div class="skeleton-fill"></div></div>
      <div class="skeleton-fill skeleton-title"></div>
      <div class="skeleton-fill skeleton-line"></div>
      <div class="skeleton-fill skeleton-line skeleton-short"></div>
      <div class="skeleton-fill skeleton-control"></div>
    </div>
  </div>
</template>

