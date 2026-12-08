import { reactive } from 'vue'

const PWA_SESSION_CANCELLED_KEY = 'yuanhub:pwa-install-native-cancelled:v1'
const PWA_AUTO_SUPPRESSED_KEY = 'yuanhub:pwa-install-auto-suppressed:v1'

let deferredInstallPrompt = null
let initialized = false
let installRequest = null

export const pwaInstallState = reactive({
  installable: false,
  installed: false,
  standalone: false,
  phase: 'ready',
  requesting: false
})

export function detectIos(navigatorLike = typeof navigator !== 'undefined' ? navigator : null) {
  if (!navigatorLike) return false
  const ua = navigatorLike.userAgent || ''
  const platform = navigatorLike.platform || ''
  return /iPad|iPhone|iPod/i.test(ua) || (platform === 'MacIntel' && Number(navigatorLike.maxTouchPoints || 0) > 1)
}

export function detectAndroid(navigatorLike = typeof navigator !== 'undefined' ? navigator : null) {
  return !!navigatorLike && /Android/i.test(navigatorLike.userAgent || '')
}

export function detectSafari(navigatorLike = typeof navigator !== 'undefined' ? navigator : null) {
  if (!navigatorLike) return false
  const ua = navigatorLike.userAgent || ''
  return /Safari/i.test(ua) && !/CriOS|FxiOS|EdgiOS|OPiOS|Chrome|Chromium|Android/i.test(ua)
}

export function detectStandalone(windowLike = typeof window !== 'undefined' ? window : null) {
  if (!windowLike) return false
  if (import.meta.env?.MODE === 'android') return true
  const displayStandalone = typeof windowLike.matchMedia === 'function'
    ? windowLike.matchMedia('(display-mode: standalone)').matches
    : false
  return displayStandalone || windowLike.navigator?.standalone === true
}

export function refreshPwaInstallStatus() {
  onDisplayModeChanged()
}

export function getPwaInstallGuidance(navigatorLike = typeof navigator !== 'undefined' ? navigator : null) {
  if (detectIos(navigatorLike)) {
    return detectSafari(navigatorLike)
      ? '打开 Safari 的“分享”菜单，选择“添加到主屏幕”；如显示“作为 Web App 打开”，保持开启后点击“添加”。'
      : '请在 Safari 中打开当前 YuanHub 地址，再打开“分享”菜单，选择“添加到主屏幕”。'
  }
  const ua = navigatorLike?.userAgent || ''
  if (/SamsungBrowser|EdgA|OPR|UCBrowser|MiuiBrowser/i.test(ua)) return '当前浏览器没有可确认的一键安装入口或菜单路径。请在 Chrome 中打开当前 YuanHub 地址后继续；更换浏览器不会被记为安装完成。'
  if (/Firefox/i.test(ua) && detectAndroid(navigatorLike)) return '打开 Firefox 菜单 → 安装；如只提供快捷方式，需从桌面打开后再检查运行状态。'
  if (/Chrome/i.test(ua) && detectAndroid(navigatorLike)) return '打开 Chrome 的 ⋮ 菜单 → 安装并创建快捷方式（旧版本为“添加到主屏幕”）→ 安装；如只显示创建快捷方式，请从桌面打开后再检查。'
  return '尚未识别到可确认的安装菜单。请在支持安装的浏览器中打开当前地址；Android 可使用 Chrome，iPhone / iPad 可使用 Safari。'
}

function onBeforeInstallPrompt(event) {
  if (typeof event.preventDefault === 'function') event.preventDefault()
  if (typeof event.prompt !== 'function') return
  deferredInstallPrompt = event
  pwaInstallState.installable = true
  if (pwaInstallState.phase !== 'waiting-for-install' && !pwaInstallState.requesting) pwaInstallState.phase = 'ready'
}

function rememberInstallation() {
  // Keep the existing preference for other PWA entry points on this origin.
  try { localStorage.setItem(PWA_AUTO_SUPPRESSED_KEY, '1') } catch (_) { /* unavailable */ }
}

function onAppInstalled() {
  deferredInstallPrompt = null
  pwaInstallState.installable = false
  pwaInstallState.installed = true
  pwaInstallState.phase = 'installed'
  pwaInstallState.standalone = detectStandalone()
  rememberInstallation()
  try { sessionStorage.removeItem(PWA_SESSION_CANCELLED_KEY) } catch (_) { /* unavailable */ }
}

function onDisplayModeChanged() {
  const standalone = detectStandalone()
  pwaInstallState.standalone = standalone
  if (standalone) {
    pwaInstallState.installed = true
    pwaInstallState.phase = 'installed'
    rememberInstallation()
  }
}

export function initPwaInstall() {
  if (initialized || typeof window === 'undefined') return pwaInstallState
  initialized = true
  onDisplayModeChanged()
  window.addEventListener('beforeinstallprompt', onBeforeInstallPrompt)
  window.addEventListener('appinstalled', onAppInstalled)
  window.addEventListener('focus', refreshPwaInstallStatus)
  window.addEventListener('pageshow', refreshPwaInstallStatus)
  if (typeof document !== 'undefined') document.addEventListener('visibilitychange', refreshPwaInstallStatus)
  if (typeof window.matchMedia === 'function') {
    const displayModeMedia = window.matchMedia('(display-mode: standalone)')
    if (typeof displayModeMedia.addEventListener === 'function') {
      displayModeMedia.addEventListener('change', onDisplayModeChanged)
    }
  }
  return pwaInstallState
}

export function requestPwaInstall() {
  if (installRequest) return installRequest
  if (!deferredInstallPrompt || !pwaInstallState.installable) {
    pwaInstallState.phase = 'manual'
    return Promise.resolve({ outcome: 'unavailable' })
  }
  const promptEvent = deferredInstallPrompt
  deferredInstallPrompt = null
  pwaInstallState.installable = false
  pwaInstallState.requesting = true
  pwaInstallState.phase = 'prompting'
  installRequest = (async () => {
    try {
      await promptEvent.prompt()
      const choice = await promptEvent.userChoice
      const outcome = choice?.outcome || 'dismissed'
      if (!pwaInstallState.installed) pwaInstallState.phase = outcome === 'accepted' ? 'waiting-for-install' : 'dismissed'
      try {
        if (outcome !== 'accepted' && !pwaInstallState.installed) sessionStorage.setItem(PWA_SESSION_CANCELLED_KEY, '1')
        else sessionStorage.removeItem(PWA_SESSION_CANCELLED_KEY)
      } catch (_) { /* unavailable */ }
      return { outcome }
    } catch (error) {
      // 系统/OEM 权限不可由网页读取；只有真实调用失败才进入排障。
      if (!pwaInstallState.installed) pwaInstallState.phase = 'failed'
      try { sessionStorage.removeItem(PWA_SESSION_CANCELLED_KEY) } catch (_) { /* unavailable */ }
      return { outcome: 'failed', error }
    }
  })().finally(() => {
    pwaInstallState.requesting = false
    installRequest = null
  })
  return installRequest
}

export function getPwaInstallSteps(navigatorLike = typeof navigator !== 'undefined' ? navigator : null) {
  const ua = navigatorLike?.userAgent || ''
  if (detectIos(navigatorLike)) {
    return detectSafari(navigatorLike)
      ? {
          device: 'ios-safari', group: 'ios', label: 'iPhone / iPad Safari',
          title: '把 YuanHub 添加到主屏幕',
          caption: '在 Safari 底栏点「分享」，再选「添加到主屏幕」',
          steps: [
            { text: '点屏幕底部的「分享」按钮' },
            { text: '往下滑，选择「添加到主屏幕」' },
            { text: '如显示「作为 Web App 打开」，保持开启，再点右上角「添加」' }
          ]
        }
      : {
          device: 'ios-other', group: 'ios', label: 'iPhone / iPad（非 Safari）',
          title: '先用 Safari 打开，再添加到主屏幕',
          steps: [
            { text: '用 Safari 打开本页', copyLink: true },
            { text: '点底部「分享」，选择「添加到主屏幕」' },
            { text: '如显示「作为 Web App 打开」，保持开启，再点右上角「添加」' }
          ]
        }
  }

  if (detectAndroid(navigatorLike)) {
    return /Chrome/i.test(ua) && !/SamsungBrowser|EdgA|OPR|UCBrowser|MiuiBrowser|MicroMessenger|MQQBrowser|QQ\/|; wv/i.test(ua)
      ? {
          device: 'android-chrome', group: 'android', label: '安卓 Chrome',
          title: '通过 Chrome 菜单放到桌面',
          promptTitle: '把 YuanHub 放到桌面',
          caption: '确认安装后，YuanHub 会像普通 App 一样出现在桌面',
          steps: [
            { text: '点 Chrome 右上角的「⋮」菜单' },
            { text: '选择「添加到主屏幕」或「安装应用」' },
            { text: '在弹出框里点「安装」确认' }
          ]
        }
      : {
          device: 'android-other', group: 'android', label: '安卓浏览器',
          title: '从菜单添加，或换用 Chrome 打开',
          steps: [
            { text: '打开浏览器菜单。如果找不到安装入口，用 Chrome 打开本页', copyLink: true },
            { text: '选择「添加到桌面」或「安装应用」' },
            { text: '在系统提示里点「安装」确认' }
          ]
        }
  }

  return /(Chrome|Edg)\//i.test(ua) && !/OPR\/|Electron\/|MicroMessenger|QQBrowser/i.test(ua)
    ? {
        device: 'desktop-chromium', group: 'desktop', label: '电脑 Chrome / Edge',
        title: '从浏览器地址栏安装到桌面',
        promptTitle: '把 YuanHub 安装到电脑桌面',
        caption: '安装后会以独立窗口运行，打开更快、不占浏览器标签',
        steps: [
          { text: '点地址栏右侧的「安装」小图标（或在菜单里选「安装 YuanHub」）' },
          { text: '在确认框里点「安装」，之后可从桌面或启动台打开' }
        ]
      }
    : {
        device: 'desktop-other', group: 'desktop', label: '电脑浏览器',
        title: '换用 Chrome 或 Edge 安装到桌面',
        steps: [
          { text: '用 Chrome 或 Edge 打开本页', copyLink: true },
          { text: '点地址栏右侧的安装图标，确认后即可放到桌面' }
        ]
      }
}
