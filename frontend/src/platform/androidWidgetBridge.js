import { watch } from 'vue'
import { API_BASE } from '../api/request.js'
import { activeAccount } from '../store/activeAccount.js'

function androidPlugins() {
  if (import.meta.env?.MODE !== 'android') return
  const capacitor = globalThis.Capacitor
  if (capacitor?.getPlatform?.() === 'android') return capacitor.Plugins
}

function sessionArgs(auth) {
  return {
    accessToken: auth.accessToken, refreshToken: auth.refreshToken,
    userId: String(auth.userInfo?.id || ''), accountId: activeAccount.id,
    apiBase: API_BASE || location.origin
  }
}

function sameCredentials(auth, args) {
  return auth.accessToken === args.accessToken && auth.refreshToken === args.refreshToken &&
    String(auth.userInfo?.id || '') === args.userId
}

async function withTimeout(call, ms) {
  let timer
  try {
    return await Promise.race([call(), new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error('原生会话响应超时')), ms)
    })])
  } finally {
    clearTimeout(timer)
  }
}

export function syncAndroidWidgetSession(auth) {
  const widget = androidPlugins()?.YuanHubWidget
  if (!widget) return
  // Capacitor dispatches these calls in order. Native setSession clears the old owner atomically.
  const send = () => auth.accessToken && auth.refreshToken && auth.userInfo?.id
    ? widget.setSession(sessionArgs(auth))
    : widget.clearSession()
  return withTimeout(send, 1500).catch(() => {
    // A signed-out startup repeats clearSession if the previous call never completed.
  })
}

export function refreshAndroidWidgetSession(auth) {
  if (import.meta.env?.MODE !== 'android') return
  return refreshNative(auth)
}

async function refreshNative(auth) {
  const widget = androidPlugins()?.YuanHubWidget
  if (!widget) throw new Error('原生会话暂不可用')
  const args = sessionArgs(auth)
  const refresh = () => withTimeout(() => widget.refreshSession(args), 22000)
  let result = await refresh()
  // 204: no matching session. 409: native has a different, non-newer refresh token.
  if ((result?.status === 204 || result?.status === 409) && sameCredentials(auth, args)) {
    await withTimeout(() => widget.setSession(sessionArgs(auth)), 1500)
    if (sameCredentials(auth, args)) result = await refresh()
  }
  if (result?.status !== 200 || !result.token || !result.refresh_token) {
    const error = new Error('原生会话续期失败')
    error.status = result?.status
    throw error
  }
  return result
}

export function refreshAndroidTodoWidget() {
  void androidPlugins()?.YuanHubWidget?.refreshTodo?.()?.catch(() => {
    // Widget failures must not interrupt the web session.
  })
}

export function refreshAndroidActivityTodoWidget() {
  void androidPlugins()?.YuanHubWidget?.refreshActivityTodo?.()?.catch(() => {
    // Widget failures must not interrupt the web session.
  })
}

export function initAndroidWidgetBridge(auth, adopt) {
  const plugins = androidPlugins()
  if (!plugins?.YuanHubWidget) return

  async function restore() {
    if (!auth.refreshToken) return syncAndroidWidgetSession(auth)
    const args = sessionArgs(auth)
    try {
      const result = await withTimeout(() => plugins.YuanHubWidget.getSession(args), 1500)
      if (!sameCredentials(auth, args)) return
      if (result.status === 401 || result.status === 403) return auth.logout('/login', false)
      if (result.status === 200) adopt(result)
      await syncAndroidWidgetSession(auth)
    } catch {
      // Retry on foreground. A bridge timeout is not a rejected login.
    }
  }

  watch(() => activeAccount.id, () => { void syncAndroidWidgetSession(auth) })
  plugins.App?.addListener('appStateChange', ({ isActive }) => {
    if (isActive) void restore()
  })
  return restore()
}
