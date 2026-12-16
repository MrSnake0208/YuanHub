<template>
  <div v-if="site" class="site-filing">
    <span>{{ site.name }}</span>
    <a :href="site.icpUrl" target="_blank" rel="noopener noreferrer">{{ site.icp }}</a>
    <a v-if="site.police" :href="site.police.url" target="_blank" rel="noopener noreferrer">
      <img :src="site.police.icon" width="18" height="18" alt="">
      {{ site.police.number }}
    </a>
  </div>
</template>

<script setup>
import { site } from '../config/site.js'
</script>

<style scoped>
.site-filing {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 0 16px;
  width: 100%;
  min-width: 0;
  text-align: center;
  font-size: 13px;
  line-height: 1.6;
  overflow-wrap: anywhere;
}
.site-filing a {
  display: inline-flex;
  gap: 5px;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  color: inherit;
  text-decoration: underline;
  text-underline-offset: 3px;
}
.site-filing a:focus-visible { outline: 2px solid currentColor; outline-offset: 2px; }
.site-filing img { flex: none; }
</style>
