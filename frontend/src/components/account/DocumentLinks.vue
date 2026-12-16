<template>
  <nav v-if="drafts || published" aria-label="服务与隐私" class="document-links">
    <span v-if="drafts" class="draft-note">本机预览 · 审阅稿未生效</span>
    <a :href="drafts ? drafts.terms : documentLink('S')" target="_blank" rel="noopener noreferrer">用户服务协议</a>
    <a :href="drafts ? drafts.privacy : documentLink('P')" target="_blank" rel="noopener noreferrer">隐私政策</a>
  </nav>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import { documentLink, getDocuments } from '../../api/consent.js'
import { site } from '../../config/site.js'

const drafts = import.meta.env.DEV && site?.drafts
const published = ref(false)
onMounted(async () => {
  if (drafts) return
  try { published.value = (await getDocuments()).enabled }
  catch { published.value = true } // 仍可尝试访问独立阅读页。
})
</script>

<style scoped>
.document-links { display: flex; flex-wrap: wrap; justify-content: center; gap: 4px 18px; line-height: 1.55; }
.draft-note { flex-basis: 100%; text-align: center; font-size: 13px; }
.document-links a { color: inherit; text-decoration: underline; text-underline-offset: 3px; padding-block: 8px; }
</style>
