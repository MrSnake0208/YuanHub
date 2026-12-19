import { auth } from '../src/store/auth.js'

export const trainingReady = {
  template: '<section class="today-training" />',
  props: ['accountId', 'game'],
  computed: {
    context() { return JSON.stringify([auth.userInfo?.id || '', this.accountId, this.game]) },
    firstReadPending() { return false },
  },
}

export const emptyHighlights = {
  template: '<div />',
  props: ['accountId', 'game', 'userId'],
  emits: ['highlight-state'],
  computed: {
    snapshot() {
      const { accountId, game, userId } = this
      const context = JSON.stringify([auth.userInfo?.id || '', accountId, game])
      return { accountId, game, userId, context, items: [], ready: true, loading: false, checklistLoading: false, error: '' }
    },
  },
  watch: {
    snapshot: { immediate: true, handler(state) { this.$emit('highlight-state', state) } },
  },
}
