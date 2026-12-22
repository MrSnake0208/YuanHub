// 页面资源加载失败的识别规则。
//
// 部署更新后，旧页面继续请求已替换的懒加载 chunk 会失败，各浏览器报错文案不同。
// 首屏启动反馈（startupFeedback.js）与路由切换恢复（router/index.js）
// 共用这里的判断，决定是否走整页重载恢复。
const ASSET_LOAD_ERROR_PATTERN =
  /failed to fetch dynamically imported module|error loading dynamically imported module|importing a module script failed|unable to preload css|loading chunk .+ failed/i

const preloadErrors = new WeakSet()

// 只记录真实导航的导入错误。后台导入也会发出 vite:preloadError，不能据此恢复页面。
export async function loadRouteModule(load) {
  try {
    return await load()
  } catch (error) {
    if (error && typeof error === 'object') preloadErrors.add(error)
    throw error
  }
}

// 预加载事件也可能来自模块执行异常，只有明确的下载错误才允许自动恢复。
export function isAssetDownloadError(error) {
  return ASSET_LOAD_ERROR_PATTERN.test(error?.message || '')
}

export function isAssetLoadError(error) {
  return preloadErrors.has(error) || isAssetDownloadError(error)
}
