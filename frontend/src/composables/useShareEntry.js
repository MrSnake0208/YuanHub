import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { parseShareLink, sharePath } from '../utils/shareLink.js'

export function useShareEntry(view, router) {
  const route = useRoute()
  const path = '/' + view + '/share'
  const current = computed(() => parseShareLink(route.fullPath))
  return {
    token: computed(() => current.value?.view === view ? current.value.token : ''),
    invalid: computed(() => route.fullPath !== path && !current.value),
    submit: target => router.replace(sharePath(target.token, target.view)),
    reset: () => router.replace(path)
  }
}
