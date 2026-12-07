// 路由meta按导航复制；取消只影响携带此 signal 的导航。
export const NAVIGATION_SIGNAL = Symbol('navigation-cancellation')

export function isNavigationCancelled(to) {
  return to.meta?.[NAVIGATION_SIGNAL]?.aborted === true
}
