import { onMounted, ref } from 'vue'
import { listPageHelpArticles } from '../api/helpArticles.js'

export function usePageHelpLink(pageKey) {
  const to = ref(null)

  onMounted(async () => {
    const [article] = await listPageHelpArticles(pageKey).catch(() => [])
    if (article?.id) to.value = { name: 'help-article', params: { id: article.id } }
  })

  return to
}
