<template>
  <div class="site-footer-notes" :class="{ 'site-filing': site }">
    <div v-if="site" class="filing-details">
      <span>{{ site.name }}</span>
      <a :href="site.icpUrl" target="_blank" rel="noopener noreferrer">{{ site.icp }}</a>
      <a v-if="site.police" :href="site.police.url" target="_blank" rel="noopener noreferrer">
        <img :src="site.police.icon" width="18" height="18" alt="">
        {{ site.police.number }}
      </a>
    </div>
    <p class="site-credits">
      <span>密探图片、心纸、道具图标等游戏美术素材</span><span>属于《代号鸢》《如鸢》，</span><span>由<a href="https://wiki.biligame.com/yuan/" target="_blank" rel="noopener noreferrer">鸢BWiki</a>编辑部整理分享。</span><span>鸢BWiki 页面遵循 <a href="https://creativecommons.org/licenses/by-nc-sa/4.0/deed.zh-hans" target="_blank" rel="noopener noreferrer">CC BY-NC-SA 4.0</a> 协议。</span>
    </p>
  </div>
</template>

<script setup>
import { site } from '../config/site.js'
</script>

<style scoped>
.site-footer-notes {
  width: 100%;
  min-width: 0;
  text-align: center;
  font-size: 13px;
  line-height: 1.6;
  overflow-wrap: anywhere;
}
.filing-details {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 0 16px;
}
.filing-details a {
  display: inline-flex;
  gap: 5px;
  align-items: center;
  justify-content: center;
  min-height: 44px;
}
.site-footer-notes a {
  color: inherit;
  text-decoration: underline;
  text-underline-offset: 3px;
}
.site-footer-notes a:focus-visible { outline: 2px solid currentColor; outline-offset: 2px; }
.filing-details img { flex: none; }
.site-credits { margin: 0; font-size: 12px; }
/* 只在分段处换行，避免拆开游戏名 */
.site-credits > span { display: inline-block; }
</style>
