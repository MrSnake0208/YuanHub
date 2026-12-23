// 首屏启动反馈。
//
// 问题：首次路由导航被异步逻辑（登录态恢复、内测状态、API 请求）阻塞时，
// App.vue 的「路由切换」进度条不会出现（它只在真实路径切换时展示），
// 用户只能看到 PWA background_color + body 背景，看起来就是「网站卡死」。
//
// 方案：
// - index.html 内置一个极轻量的启动反馈（Logo + 正在加载… + 细进度条），
//   它的 CSS 自带 400ms 延迟淡入，所以快速启动时不会闪现；
// - 首次导航挂载时，数据页可在首屏就绪后提前结束启动反馈。
import { shallowRef, watch } from 'vue'
import { isAssetDownloadError } from './assetLoadError.js'

export const STARTUP_SPLASH_ID = 'startup-splash'
export const startupReady = shallowRef(false)

let reportReady
export function useStartupReady(ready) {
  if (!reportReady) return
  const report = reportReady
  report(ready)
}

function resolveDocument(doc) {
  if (doc) return doc
  return typeof document !== 'undefined' ? document : null
}

/** 移除启动反馈。返回是否真的移除了节点（幂等，可重复调用）。 */
export function removeStartupSplash(doc) {
  const target = resolveDocument(doc)
  if (!target || typeof target.getElementById !== 'function') return false
  const node = target.getElementById(STARTUP_SPLASH_ID)
  if (!node || !node.parentNode) return false
  node.parentNode.removeChild(node)
  return true
}

/**
 * 监听首次导航结果并结束启动反馈。
 * - 首次导航成功后挂载页面，再撤下 HTML 启动反馈。
 * - 模块下载失败交给 HTML 的一次性恢复逻辑，其他启动错误允许用户手动重试。
 * - 返回 dispose 函数，便于测试与卸载时清理。
 */
export function watchStartupReadiness(router, doc, mount) {
  const target = resolveDocument(doc)
  let settled = false
  const recovery = target?.defaultView?.yuanhubStartup
  let reveal
  let stopReady
  function markReady() {
    stopReady?.()
    startupReady.value = true
    reveal?.()
  }
  function settle() {
    if (settled || recovery?.entryStyleFailed) return false
    settled = true
    try {
      recovery?.setStage?.('正在打开页面')
      let ready
      reportReady = check => { ready = check }
      mount?.()
      const root = target?.getElementById('app')
      if (ready && root && !ready()) {
        root.style.opacity = '0'
        root.inert = true
        const timer = setTimeout(() => reveal?.(), 800)
        // 启动画面超时只让骨架可见，后台下载仍等首屏数据就绪。
        stopReady = watch(ready, value => { if (value) markReady() }, { flush: 'post' })
        reveal = () => {
          reveal = null
          clearTimeout(timer)
          root.style.opacity = ''
          root.inert = false
          if (!recovery?.entryStyleFailed) {
            recovery?.finish()
            removeStartupSplash(target)
          }
        }
        return
      }
    } catch (error) {
      console.error('页面挂载失败', error)
      recovery?.fail(false)
      return false
    } finally {
      reportReady = null
    }
    markReady()
    recovery?.finish()
    return removeStartupSplash(target)
  }

  const stopAfterEach = router.afterEach(function (_to, _from, failure) {
    if (failure) return
    if (settled) return markReady()
    // 等路由守卫的应用上下文退出，首屏组件才能注入 RouterView 提供的路由记录。
    Promise.resolve().then(settle)
  })

  if (typeof router.isReady === 'function') {
    Promise.resolve(router.isReady()).then(settle, error => {
      if (settled) return
      recovery?.fail(isAssetDownloadError(error))
    })
  }

  return function dispose() {
    settled = true
    stopReady?.()
    reveal?.()
    if (typeof stopAfterEach === 'function') stopAfterEach()
  }
}
