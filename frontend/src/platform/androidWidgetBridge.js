import { watch } from 'vue'
import { API_BASE } from '../api/request.js'
import { activeAccount } from '../store/activeAccount.js'

let updates
let syncedUserId = ''

function androidPlugins() {
  if (import.meta.env?.MODE !== 'android') return
  const capacitor = globalThis.Capacitor
  if (capacitor?.getPlatform?.() === 'android') return capacitor.Plugins
}

export function syncAndroidWidgetSession(auth) {
  const widget = androidPlugins()?.YuanHubWidget
  if (!widget) return
  const accessToken = auth.accessToken
  const userId = String(auth.userInfo?.id || '')
  const accountId = activeAccount.id
  const current = () => accessToken === auth.accessToken && userId === String(auth.userInfo?.id || '') &&
    accountId === activeAccount.id

  updates = (updates || Promise.resolve()).then(async () => {
    if (accessToken && userId && !current()) return
    if (!accessToken || !userId || (syncedUserId && syncedUserId !== userId)) {
      await widget.clearSession()
      syncedUserId = ''
    }
    if (accessToken && userId && current()) {
      await widget.setSession({ accessToken, userId, accountId, apiBase: API_BASE || location.origin })
      syncedUserId = userId
    }
  }).catch(() => {
    // Widget failures must not interrupt the web session.
  })
  return updates
}

export function refreshAndroidTodoWidget() {
  void androidPlugins()?.YuanHubWidget?.refreshTodo?.()?.catch(() => {
    // Widget failures must not interrupt the web session.
  })
}

export function initAndroidWidgetBridge(auth) {
  const plugins = androidPlugins()
  if (!plugins?.YuanHubWidget) return
  void syncAndroidWidgetSession(auth)
  watch(() => activeAccount.id, () => { void syncAndroidWidgetSession(auth) })
  plugins.App?.addListener('appStateChange', ({ isActive }) => {
    if (isActive) void syncAndroidWidgetSession(auth)
  })
}
