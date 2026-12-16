<template>
  <nav v-if="published" aria-label="服务与隐私" class="document-links">
    <a :href="documentLink('S')" target="_blank" rel="noopener noreferrer">用户服务协议</a>
    <a :href="documentLink('P')" target="_blank" rel="noopener noreferrer">隐私政策</a>
  </nav>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import { documentLink, getDocuments } from '../../api/consent.js'

const published = ref(false)
onMounted(async () => {
  try { published.value = (await getDocuments()).enabled }
  catch { published.value = true } // 仍可尝试访问独立阅读页。
})
</script>

<style scoped>
.document-links { display: flex; flex-wrap: wrap; justify-content: center; gap: 4px 18px; line-height: 1.55; }
.document-links a { color: inherit; text-decoration: underline; text-underline-offset: 3px; padding-block: 8px; }
</style>
