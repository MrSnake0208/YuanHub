<template>
  <div aria-hidden="true" :class="{ 'daily-preview': heading }">
    <header v-if="heading" class="daily-heading"><h3 class="skeleton-fill">今日刷取</h3><time>…</time></header>
    <ul class="daily-source-list">
      <li class="daily-source-row skeleton-fill"><span class="daily-stage">…</span></li>
    </ul>
    <p class="daily-total skeleton-fill">…</p>
    <div class="daily-adopt skeleton-fill">…</div>
    <div class="daily-requirement"><p class="daily-hint skeleton-fill">…</p></div>
    <div class="daily-details">…</div>
    <p class="daily-cloud skeleton-fill">…</p>
  </div>
</template>

<script setup>
defineProps({ heading: Boolean })
</script>

<style scoped>
div { color: transparent; }
.daily-preview, .daily-total, .daily-cloud { border-top: 1px solid transparent; }
.daily-heading { display: flex; align-items: center; line-height: 1.4; }
h3, p { margin: 0; }
h3 { font-family: var(--font-s); }
ul { list-style: none; padding: 0; }
.daily-source-row, .daily-adopt { display: flex; align-items: center; border: 1px solid transparent; }
.daily-stage { padding: 3px 7px; border: 1px solid transparent; }
.daily-requirement { margin-top: 10px; }
.daily-hint, .daily-heading h3 { width: 40%; }
.daily-details { display: flex; }
</style>
<style scoped src="../today/todayTrainingDailyMobile.css"></style>
<style scoped src="../today/todayTrainingDailyDesktop.css"></style>
