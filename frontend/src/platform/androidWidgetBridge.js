import { API_BASE } from '../api/request.js'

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
  const current = () => accessToken === auth.accessToken && userId === String(auth.userInfo?.id || '')

  updates = (updates || Promise.resolve()).then(async () => {
    if (accessToken && userId && !current()) return
    if (!accessToken || !userId || (syncedUserId && syncedUserId !== userId)) {
      await widget.clearSession()
      syncedUserId = ''
    }
    if (accessToken && userId && current()) {
      await widget.setSession({ accessToken, userId, apiBase: API_BASE || location.origin })
      syncedUserId = userId
    }
  }).catch(() => {
    // Widget failures must not interrupt the web session.
  })
  return updates
}

export function initAndroidWidgetBridge(auth) {
  const plugins = androidPlugins()
  if (!plugins?.YuanHubWidget) return
  void syncAndroidWidgetSession(auth)
  plugins.App?.addListener('appStateChange', ({ isActive }) => {
    if (isActive) void syncAndroidWidgetSession(auth)
  })
}
