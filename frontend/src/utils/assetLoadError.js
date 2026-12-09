// 页面资源加载失败的识别规则。
//
// 部署更新后，旧页面继续请求已替换的懒加载 chunk 会失败，各浏览器报错文案不同。
// 首屏启动反馈（startupFeedback.js）与路由切换恢复（router/index.js）
// 共用这里的判断，决定是否走整页重载恢复。
const ASSET_LOAD_ERROR_PATTERN =
  /failed to fetch dynamically imported module|error loading dynamically imported module|importing a module script failed|unable to preload css|loading chunk .+ failed/i

/** 判断错误是否属于页面资源（动态模块 / 样式块）加载失败。 */
export function isAssetLoadError(error) {
  return ASSET_LOAD_ERROR_PATTERN.test(error?.message || '')
}
