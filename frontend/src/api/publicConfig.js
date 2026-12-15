import { API_BASE } from './base.js'
import { createTimeoutSignal, DEFAULT_REQUEST_TIMEOUT_MS } from '../utils/requestTimeout.js'

// 独立于登录态、权限刷新与业务读缓存。拒绝跨实例跳转和代理返回的非成功信封。
export async function fetchPublicConfig() {
  const timeout = createTimeoutSignal(DEFAULT_REQUEST_TIMEOUT_MS)
  try {
    const response = await fetch(API_BASE + '/v1/public/config', {
      credentials: 'omit', cache: 'no-store', redirect: 'error', signal: timeout.signal
    })
    if (!response.ok) throw new Error('站点配置请求失败')
    const result = await response.json()
    if (result?.status_code !== 200) throw new Error('站点配置响应无效')
    return result.data
  } finally {
    timeout.cancel()
  }
}
