// 请求在动态加载 auth 前就要记住发起人，避免静态导入整套登录接口。
let session

export function registerAuthSession(auth) {
  session = auth
}

export function currentAuthStore() {
  return session
}

export function captureAuthSession(store = session) {
  if (!store) return
  return { userId: store.userInfo?.id, generation: store.sessionGeneration, authenticated: !!store.accessToken }
}
