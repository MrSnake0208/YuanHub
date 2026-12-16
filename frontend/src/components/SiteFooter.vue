<template>
  <footer class="footer" :class="tone === 'slate' ? 'tone-slate' : 'tone-tea'">
    <div class="wrap">
      <div class="big"><slot name="big"></slot></div>
      <div class="fine"><slot name="fine"></slot></div>
      <DocumentLinks />
      <SiteFiling />
    </div>
  </footer>
</template>

<script setup>
import DocumentLinks from './account/DocumentLinks.vue'
import SiteFiling from './SiteFiling.vue'
defineProps({
  tone: { type: String, default: 'tea' }
})
</script>
