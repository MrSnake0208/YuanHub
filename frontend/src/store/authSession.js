// 请求在动态加载 auth 前就要记住发起人，避免静态导入整套登录接口。
let session

export function registerAuthSession(auth) {
  session = auth
}

export function currentAuthStore() {
  return session
}

// 普通请求、私有分享设置、协议和 SSE 都可能先收到冷静期通知。
export function accountClosing(status, code, token) {
  if (status !== 403 || code !== 'account_closing') return false
  if (token && token === session?.accessToken && !session.endingSession && !session.isClosing) {
    session.closurePending = true
  }
  return true
}

export function captureAuthSession(store = session) {
  if (!store) return
  return { userId: store.userInfo?.id, generation: store.sessionGeneration, authenticated: !!store.accessToken }
}
