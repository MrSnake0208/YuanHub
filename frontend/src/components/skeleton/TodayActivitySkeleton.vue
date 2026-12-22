<template>
  <div aria-hidden="true" inert class="activity-counts"><button v-for="i in 3" :key="i" class="skeleton-fill" type="button"></button></div>
  <ul aria-hidden="true" class="activity-preview">
    <li v-for="i in 3" :key="i">
      <span class="activity-emblem skeleton-fill"></span>
      <div class="activity-entry">
        <span class="activity-title skeleton-fill">&nbsp;</span>
        <span class="activity-detail skeleton-fill">&nbsp;</span>
      </div>
    </li>
  </ul>
</template>

<style scoped>
.activity-counts { border: 1px solid var(--line); background: var(--surface); }
.activity-counts button { margin: 0; border: 0; }
.activity-preview li:not(:last-child) { border-bottom: 1px solid transparent; }
.activity-detail { width: 50%; line-height: 1.6; }
</style>
<style scoped src="../today/todayActivityDesktop.css"></style>
<style scoped src="../today/todayActivityMobile.css"></style>
