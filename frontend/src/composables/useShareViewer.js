import { onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { auth } from '../store/auth.js'
import { instanceAllows, refreshInstanceFeatures, shareMode } from '../config/instanceFeatures.js'
import { isShareCode } from '../utils/shareLink.js'

// 仅用于及时清屏和切回游客，登录资格由服务端核验。
function expiresAt(token) {
  try {
    const payload = token.split('.')[1].replace(/-/g, '+').replace(/_/g, '/')
    const { exp } = JSON.parse(atob(payload))
    // 本站 JwtToken.exp 直接写入 Instant.toEpochMilli()。
    return Number.isSafeInteger(exp) ? exp : 0
  } catch { return 0 }
}

function shareErrorMessage(error) {
  if (error?.code === 'feature_disabled') return '当前站点暂未开放这项分享。'
  if (error?.code === 'catalog_unavailable') return '密探图鉴暂时无法加载，请稍后重试。'
  if (error?.code === 'REQUEST_TIMEOUT') return '读取分享数据超时，请检查网络后重试。'
  if (error?.status === 429) return '查看次数过多，请稍后重试。'
  if (error?.status >= 500) return '分享服务暂时不可用，请稍后重试。'
  return '暂时无法读取分享数据，请检查网络后重试。'
}

export function useShareViewer(view, code, read, clear = () => {}) {
  const box = view === 'operator'
  const enabled = () => instanceAllows(box ? 'shareOperatorBox' : 'shareStarBag')
  const share = shallowRef(null), status = ref('input'), loadError = ref(''), refreshing = ref(false)
  let active = false, request, expiry, staleCredential = '', pendingRestart = false
  function discard() {
    request?.abort()
    request = null
    clearTimeout(expiry)
    share.value = null
    refreshing.value = false
    clear()
  }
  function unavailable(text) {
    discard()
    loadError.value = text
    status.value = 'error'
  }

  async function load(manual = false) {
    if (!active) return
    const token = code()
    const retain = manual && !box && share.value
    if (retain) request?.abort()
    else discard()
    loadError.value = ''
    if (!token) { status.value = 'input'; return }
    if (!isShareCode(token)) { status.value = 'not-found'; return }
    if (document.hidden || document.prerendering || (box && auth.endingSession)) { status.value = 'loading'; return }
    if (navigator.onLine === false) { unavailable('联网后再试。'); return }
    const controller = new AbortController()
    request = controller
    const { signal } = controller
    refreshing.value = Boolean(retain)
    if (!retain) status.value = 'loading'
    try {
      if (!enabled()) {
        await refreshInstanceFeatures()
        if (signal.aborted) return
        if (!enabled()) { unavailable('当前站点暂未开放这项分享。'); return }
      }
      const credential = box && auth.userInfo?.id && !auth.refreshRejected && auth.accessToken !== staleCredential ? auth.accessToken : ''
      const deadline = expiresAt(credential)
      const accessToken = deadline > Date.now() ? credential : ''
      if (accessToken) expiry = setTimeout(restart, Math.min(deadline - Date.now(), 2147483647))
      const data = await read(token, signal, accessToken)
      if (signal.aborted) return
      if (accessToken && deadline <= Date.now()) { restart(); return }
      if (!enabled()) { unavailable('当前站点暂未开放这项分享。'); return }
      share.value = data
      status.value = 'ready'
    } catch (error) {
      if (signal.aborted) return
      discard()
      const denied = error?.code !== 'feature_disabled' && (error?.status === 404 || ['share_not_found', 'share_not_authorized'].includes(error?.code))
      status.value = denied ? 'not-found' : 'error'
      loadError.value = shareErrorMessage(error)
    } finally {
      if (!signal.aborted) refreshing.value = false
    }
  }
  // 同一次登录会同步更新 token 和用户。先清屏，等这批状态写完只取一个投影。
  function restart() {
    hide()
    if (pendingRestart) return
    pendingRestart = true
    queueMicrotask(() => {
      pendingRestart = false
      if (active && !document.hidden && !document.prerendering) void load()
    })
  }
  function hide() {
    discard()
    status.value = code() ? 'loading' : 'input'
  }
  function visibility() {
    if (document.hidden || document.prerendering) hide()
    else if (!request) restart()
  }
  function storage(event) {
    if (box && (!event.key || event.key === 'yh_auth')) {
      staleCredential = auth.accessToken
      restart()
    }
  }
  function restore(event) { if (event.persisted) visibility() }
  // 开关恢复本身不重放已拒绝的正文请求。继续等待正在进行的配置获取或手动重试。
  watch([enabled, shareMode], ([allowed], [, previousMode]) => {
    if (!active || !code()) return
    if (!allowed) unavailable('当前站点暂未开放这项分享。')
    else if (previousMode !== 'disabled' && request) restart()
  }, { flush: 'sync' })
  watch([
    code, () => box && auth.userInfo?.id, () => box && auth.accessToken, () => box && auth.refreshRejected,
    () => box && auth.sessionGeneration, () => box && auth.endingSession
  ], () => {
    if (!active) return
    restart()
  }, { flush: 'sync' })

  const events = [
    [document, 'visibilitychange', visibility], [document, 'prerenderingchange', visibility],
    [window, 'pagehide', hide], [window, 'pageshow', restore], [window, 'storage', storage],
    [window, 'online', restart], [window, 'offline', restart]
  ]
  onMounted(() => {
    active = true
    for (const [target, event, listener] of events) target.addEventListener(event, listener)
    void load()
  })
  onBeforeUnmount(() => {
    active = false
    discard()
    for (const [target, event, listener] of events) target.removeEventListener(event, listener)
  })
  return { status, share, refreshing, loadError, load: () => load(true) }
}
