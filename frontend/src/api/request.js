import { shallowRef } from 'vue'
import { cachedRead, cloneResult, invalidateWrite, readScope, readSession } from './readCache.js'
import { isBetaAccessError, requiresBetaApi } from '../utils/betaAccess.js'
import {
  createTimeoutSignal,
  requestTimeoutError,
  resolveRequestTimeoutMs
} from '../utils/requestTimeout.js'
import { FALLBACK_PRODUCT_VERSION, productVersion } from '../config/buildInfo.js'
import { markDisabled } from '../config/instanceFeatures.js'
import { API_BASE } from './base.js'
import { rememberedAccess } from './readSnapshots.js'
import { accountClosing, captureAuthSession, currentAuthStore } from '../store/authSession.js'

// 统一的 fetch 请求封装
// - 统一 baseURL（VITE_API_BASE，未配置时使用当前站点）
// - 自动 JSON 序列化 / 反序列化
// - 登录写入绑定当前会话；expectedUserId 可指定操作开始时的用户。
// - betaPrompt: true 只用于用户主动发起的写入；读取、自动保存和同步默认不弹窗。
// - auth=true 时自动附带 'Authorization: Bearer <accessToken>' 头
// - 解析后端统一响应 { status_code, message, data }
//   - statusCode===200 → 返回 data
//   - 否则 throw new Error(message || '请求失败')
// - 统一请求超时（默认 12s；上传 120s / 下载 60s；可用 timeoutMs 覆盖或传 0 关闭），可传 signal 取消
// - 兼容库存接口的两种差异：
//   - raw=true：成功时返回「完整 JSON」（如 /v1/inventory/export 直接返回交换文档，无 ApiResult 包装）
//   - 库存错误结构 { error: { code, message, record_id?, entry_id? } }（非 ApiResult），自动提取 error.message
// - 401 且 auth=true：刷新一次 token 并重放原请求（仅一次）；
//   后端明确拒绝 refresh token 才清登录态并跳转 /login，
//   超时 / 断网等临时失败只抛出错误，不能把用户直接踢下线。
//
// 超时为什么在 request 层：移动端 / PWA 冷启动会遇到网络切换与半连接，
// fetch 可能长时间 pending；没有超时则首次路由永远不结束（只剩背景色）。
// SSE 不经过本函数（见 api/accountEvents.js），因此不会被这里的超时截断。
//
// 为避免与 store/auth.js 产生模块循环依赖，这里通过「动态 import」在真正
// 需要时才加载 store（仅读取 token / 调用 refresh() / logout()）。

// 客户端版本上报头：后端按版本统计仍在使用旧接口字段的页面占比。
// 只附着在本来就会触发跨域预检的请求上（已带 Authorization 或
// Content-Type: application/json）；匿名的简单 GET 不加，避免为统计
// 多出一次 OPTIONS 往返（后端在海外，额外往返很明显）。
// 占位版本（本地未注入版本的构建）或空版本不上报。
const clientVersionHeaderValue =
  productVersion && productVersion !== FALLBACK_PRODUCT_VERSION ? productVersion : "";

const inFlightGets = new Map();
export const activeRequests = shallowRef(0)
let betaAccessBlockedListener

export function subscribeBetaAccessBlocked(listener) {
  betaAccessBlockedListener = listener
  return () => {
    if (betaAccessBlockedListener === listener) betaAccessBlockedListener = undefined
  }
}

function hasNoCacheHeader(headers) {
  if (!headers || typeof headers !== 'object') return false;
  return Object.entries(headers).some(([key, value]) =>
    String(key).toLowerCase() === 'cache-control' &&
    String(value).toLowerCase().split(',').some(part => part.trim() === 'no-cache')
  );
}

function buildGetDedupeKey({ path, auth, token, expectedUserId, raw, cache, timeoutMs, headers }) {
  const sortedHeaders = headers && typeof headers === 'object'
    ? Object.keys(headers)
      .sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase()) || a.localeCompare(b))
      .map(key => [key.toLowerCase(), String(headers[key])])
    : [];
  return JSON.stringify([path, Boolean(auth), token, expectedUserId ?? '', Boolean(raw), cache || '', timeoutMs || 0, sortedHeaders]);
}

export async function request(
  path,
  { method = "GET", body, auth = false, expectedUserId, betaPrompt = false, raw = false, multipart = false, responseType = "json", headers: extraHeaders, timeoutMs, signal, cache, dedupe, fresh = false, joinPending = false, onRevalidated, select, refreshOn401 = true } = {},
) {
  const gameChange = /^\/v1\/accounts\/[^/]+\/game(?:-check)?$/.test(path)
  const closure = path === '/user/closure' || path === '/user/closure/code'
  const sensitive = closure || gameChange || path.startsWith('/v1/inventory/reward-screenshots/diagnostics?') || /^\/(?:user\/(?:open-api\/tokens?|operator-match\/connections|integration-tokens)|v1\/operator\/training-run)(?:\/|\?|$)/.test(path)
  // 连接管理里只有绑定本人、没有明文密钥的只读列表允许在同一会话内续期一次。
  const connectionList = auth && expectedUserId && method === 'GET' && body === undefined &&
    ['/user/open-api/tokens', '/user/operator-match/connections', '/user/integration-tokens'].includes(path)
  // 注销提交不重放，验证码错误也会返回业务码 401。结果核对只查一次旧会话。
  const allowRefresh = refreshOn401 && (!sensitive || connectionList || (closure && method !== 'POST'))
  const bindSession = connectionList || closure
  let boundGeneration = bindSession ? currentAuthStore()?.sessionGeneration : undefined
  let refreshed = false
  const session = readSession
  const read = !sensitive && !signal && auth && method === 'GET' && !raw && !multipart && body === undefined && responseType === 'json' && readScope(path)
  let cacheOwner
  let writeStarted = false
  let writeOwner
  const isWrite = ['POST', 'PUT', 'PATCH', 'DELETE'].includes(method.toUpperCase())
  // 登录、注册、刷新和登出均不使用 auth，开放接口自行携带令牌。
  const bindWrite = auth && isWrite
  let writeSession = bindWrite ? captureAuthSession() : undefined
  let serializedBody

  const effectiveTimeoutMs = resolveRequestTimeoutMs({ timeoutMs, multipart, responseType, raw });

  function assertIdentity(store) {
    if (bindWrite) writeSession ??= captureAuthSession(store)
    if (bindSession) boundGeneration ??= store.sessionGeneration
    // 续期可暂缺用户资料，代次和登录状态仍须一致。
    const changedWriter = writeSession && (store.endingSession ||
      writeSession.generation !== store.sessionGeneration || writeSession.authenticated !== !!store.accessToken ||
      (writeSession.userId && store.userInfo?.id && String(writeSession.userId) !== String(store.userInfo.id)))
    const changedSession = (read && session !== readSession) ||
      changedWriter ||
      (bindSession && (store.endingSession || boundGeneration !== store.sessionGeneration))
    const boundUser = expectedUserId === undefined ? cacheOwner : expectedUserId
    if (changedSession || (boundUser !== undefined && (!store?.accessToken || !boundUser || String(store.userInfo?.id || '') !== String(boundUser)))) {
      throw requestError('登录身份已变化，请刷新后重试。', 401, { error: { code: 'request_identity_changed' } })
    }
  }

  function requestError(message, status, payload) {
    const detail = payload && payload.error
      ? payload.error
      : payload && payload.data && payload.data.error
        ? payload.data.error
        : payload && payload.data && typeof payload.data === 'object'
          ? payload.data
          : payload
    const error = new Error(message || "请求失败")
    error.status = status
    error.code = detail && (detail.code || detail.error_code || detail.errorCode)
    error.payload = payload
    return error
  }

  function notifyBetaAccessBlocked(error, ownerId) {
    if (betaPrompt === true && auth && isWrite && ownerId && !signal?.aborted) {
      betaAccessBlockedListener?.(error, String(ownerId))
    }
  }

  async function checkBetaAccess() {
    // Covers cloud calls from profile, local calculator and iframe bridges, not just route navigation.
    if (requiresBetaApi(method, path)) {
      const { beta } = await import('../store/beta.js')
      const { auth: currentAuth } = await import('../store/auth.js')
      if (bindWrite) assertIdentity(currentAuth)
      const ownerId = currentAuth.userInfo?.id || writeSession?.userId || ''
      beta.setIdentity(ownerId)
      try {
        await beta.requireAccess()
      } catch (error) {
        if (bindWrite) assertIdentity(currentAuth)
        if (isBetaAccessError(error)) notifyBetaAccessBlocked(error, ownerId)
        throw error
      }
    }
  }

  async function doRequest(prefetchedStore = null, betaChecked = false) {
    // multipart 上传时不能手动设 Content-Type（浏览器会带 boundary），仅保留认证头。
    const headers = multipart || body === undefined
      ? Object.assign({}, extraHeaders)
      : Object.assign({ "Content-Type": "application/json" }, extraHeaders);

    let store = prefetchedStore;
    // 记录本次请求实际使用的 token：用于识别「token 已被并发请求换新」，
    // 避免用已经被轮换掉的 refresh token 再刷一次。
    let usedToken = "";
    if (auth) {
      if (!store) {
        const mod = await import("../store/auth.js");
        store = mod.auth;
      }
      assertIdentity(store);
      if (store && store.accessToken) {
        headers["Authorization"] = "Bearer " + store.accessToken;
        usedToken = store.accessToken;
      }
    }

    // 这类请求本来就会触发跨域预检，多带一个版本头不再增加往返次数。
    if (clientVersionHeaderValue && (headers["Authorization"] || headers["Content-Type"] === "application/json")) {
      headers["X-YuanHub-Client"] = clientVersionHeaderValue;
    }

    if (!betaChecked) await checkBetaAccess()
    if (auth) assertIdentity(store)
    const opts = { method, headers };
    if (path === '/user/register' || path === '/user/sendRegistrationToken') {
      Object.assign(opts, { redirect: 'error', credentials: 'omit', referrerPolicy: 'no-referrer', cache: 'no-store' })
    }
    if (sensitive) {
      if (store?.endingSession || store?.accessToken !== usedToken) throw requestError('登录身份已变化，请重新检查。', 401)
      Object.assign(opts, { redirect: 'error', credentials: 'omit', referrerPolicy: 'no-referrer', cache: 'no-store' })
    }
    if (!sensitive && (cache || fresh || betaChecked)) opts.cache = cache || 'no-cache'
    if (multipart) {
      // body 是调用方构造的 FormData，原样透传
      opts.body = body;
    } else if (body !== undefined) {
      serializedBody ??= JSON.stringify(body);
      opts.body = serializedBody;
    }

    if (path.startsWith('/v1/beta') || path.startsWith('/v1/admin/beta')) opts.cache = 'no-store'

    // 超时只包住「网络读写」这一段：响应读完即取消计时器，
    // 这样 401 重放与状态处理不会互相延长对方的超时窗口。
    const timeout = createTimeoutSignal(effectiveTimeoutMs)
    const combined = signal && timeout.signal ? new AbortController() : null
    const abortFromCaller = () => combined.abort(signal.reason)
    const abortFromTimeout = () => combined.abort(timeout.signal.reason)
    if (combined) {
      signal.addEventListener('abort', abortFromCaller, { once: true })
      timeout.signal.addEventListener('abort', abortFromTimeout, { once: true })
      if (signal.aborted) abortFromCaller()
    }
    opts.signal = combined?.signal || signal || timeout.signal

    let res = null
    let payload = null
    let blobResult = null
    activeRequests.value++
    try {
      if (isWrite) {
        writeStarted = true
        writeOwner = writeSession?.userId ?? store?.userInfo?.id
      }
      res = await fetch(API_BASE + path, opts);
      if (bindWrite) assertIdentity(store)

      const disposition = res.headers && typeof res.headers.get === 'function'
        ? res.headers.get('content-disposition')
        : ''
      const contentType = res.headers && typeof res.headers.get === 'function'
        ? res.headers.get('content-type') || ''
        : ''
      if (responseType === 'blob' && res.ok && (disposition || !/application\/json/i.test(contentType))) {
        blobResult = { blob: await res.blob(), headers: res.headers }
      } else if (res.status !== 204) {
        try {
          payload = await res.json();
        } catch (error) {
          if (error?.name === 'AbortError' || error?.name === 'TimeoutError') throw error
          // 错误响应可能没有 JSON，仍按 HTTP 状态处理鉴权与重试。
        }
        if (res.ok && payload == null) throw requestError('未能读取完整的服务器响应，请重新核对结果。', res.status)
      }
    } catch (error) {
      if (bindWrite) assertIdentity(store)
      if (signal?.aborted) throw error
      if (error && (error.name === 'AbortError' || error.name === 'TimeoutError')) {
        throw requestTimeoutError(timeout.timeoutMs || effectiveTimeoutMs)
      }
      throw error
    } finally {
      activeRequests.value--
      if (combined) {
        signal.removeEventListener('abort', abortFromCaller)
        timeout.signal.removeEventListener('abort', abortFromTimeout)
      }
      timeout.cancel()
    }

    if (bindWrite || bindSession) assertIdentity(store)
    if (sensitive && !bindSession && (store?.endingSession || store?.accessToken !== usedToken)) throw requestError('登录身份已变化，请重新检查。', 401)
    if (blobResult) return blobResult

    // 统一提取业务状态码与错误信息：
    // 兼容 ApiResult{ status_code, message, data } 与 库存 { error: { code, message } }。
    const statusCode =
      payload && payload.status_code != null
        ? payload.status_code
        : payload && payload.statusCode != null
          ? payload.statusCode
          : res.status;
    const message =
      payload && payload.error != null
        ? payload.error.message || payload.error.code
        : payload && payload.message != null
          ? payload.message
          : res.statusText || "请求失败";

    const betaFailure = requestError(message, statusCode, payload)
    if (auth && accountClosing(statusCode, betaFailure.code, usedToken)) throw betaFailure
    if (res.status === 404 && payload?.error?.code === 'feature_disabled') {
      void markDisabled(payload.error.feature)
      throw betaFailure
    }
    if (auth && res.status === 409 && ['account_confirmation_required', 'purpose_review_required'].includes(payload?.error?.code)) {
      if (usedToken === store?.accessToken && typeof window !== 'undefined') {
        window.dispatchEvent(new CustomEvent('yuanhub:choices-required', { detail: payload.error.code }))
      }
      throw betaFailure
    }
    if (isBetaAccessError(betaFailure) && !path.startsWith('/v1/beta/')) {
      const { beta } = await import('../store/beta.js')
      if (bindWrite) assertIdentity(store)
      beta.invalidate(betaFailure.status === 503 ? betaFailure.message : '')
      notifyBetaAccessBlocked(betaFailure, writeOwner)
      throw betaFailure
    }

    async function refreshAccessAfterForbidden() {
      if (!auth || sensitive || path === '/v1/admin/access/me') return
      const mod = await import('../store/auth.js')
      assertIdentity(mod.auth)
      if (mod.auth && mod.auth.refreshAdminAccess) {
        await mod.auth.refreshAdminAccess({ suppressErrors: true })
        if (bindWrite) assertIdentity(store)
      }
    }

    /**
     * 401 恢复。返回：
     * - 'replay'   可以立刻用新 token 重放原请求
     * - 'expired'  登录态确实失效（已登出并跳转登录页）
     * - 'transient' 临时失败（超时/断网），保留登录态，由调用方抛错重试
     */
    async function recoverFromUnauthorized() {
      const mod = await import("../store/auth.js");
      store = mod.auth;
      assertIdentity(store);
      // 已退出的旧页面请求不能再把注销结果页带去登录。
      if (usedToken && !store.accessToken) return 'expired'
      // token 已被其他并发请求换新：直接重放，不再消耗 refresh token。
      if (store && store.accessToken && usedToken && store.accessToken !== usedToken) {
        return 'replay';
      }
      if (store && store.refreshToken) {
        const ok = await store.refresh();
        assertIdentity(store);
        if (ok) return 'replay';
        if (!store.refreshRejected) return 'transient';
      }
      // 注销页自行区分到期、登录失效和提交结果未知，保留对应提示。
      if (closure) return 'expired'
      // 刷新失败或明确无 refreshToken：清登录态并跳转登录页
      await store.logout('/login', false);
      if (!store.accessToken && typeof location !== "undefined") {
        location.href = "/login";
      }
      return 'expired';
    }

    async function handleUnauthorized() {
      const outcome = await recoverFromUnauthorized();
      if (outcome === 'replay') return doRequest(); // 用新 token 重放原请求（仅此一次）
      if (outcome === 'transient') {
        if (closure) throw requestError('暂时无法确认登录状态，请稍后重试。', 503)
        throw requestError(message || "登录态刷新失败，请检查网络后重试", statusCode, payload);
      }
      throw requestError(message || "未认证，请重新登录", statusCode, payload);
    }

    // raw：返回完整 JSON（库存导出等无包装端点）
    if (raw) {
      if (res.ok && statusCode !== 401 && statusCode !== 403) return payload;
      // 401 且需认证：静默刷新并重放一次
      if (statusCode === 401 && auth && !refreshed && allowRefresh) {
        refreshed = true;
        return handleUnauthorized();
      }
      if (statusCode === 403) await refreshAccessAfterForbidden()
      throw requestError(message || "请求失败", statusCode, payload);
    }

    if (responseType === 'blob' && res.ok && statusCode === 200) {
      throw requestError("附件响应无效", statusCode, payload)
    }

    // 成功
    if (statusCode === 200) {
      return payload && Object.prototype.hasOwnProperty.call(payload, 'data') ? payload.data : undefined;
    }

    // 401 且需要认证：静默刷新一次并重放
    if (statusCode === 401 && auth && !refreshed && allowRefresh) {
      refreshed = true;
      return handleUnauthorized();
    }

    if (statusCode === 403) await refreshAccessAfterForbidden()

    throw requestError(message || "请求失败", statusCode, payload);
  }

  const canDedupe = !sensitive && !signal &&
    String(method).toUpperCase() === 'GET' &&
    body === undefined &&
    !multipart &&
    responseType === 'json' &&
    !fresh && dedupe !== false &&
    cache !== 'no-cache' && cache !== 'reload' &&
    cache !== 'no-store' &&
    !path.startsWith('/v1/beta') &&
    !path.startsWith('/v1/admin/beta') &&
    !hasNoCacheHeader(extraHeaders);

  if (read && (!read.displayOnly || onRevalidated || fresh) && timeoutMs === undefined && dedupe !== false && (!cache || ['default', 'reload', 'no-cache'].includes(cache)) &&
      (!extraHeaders || Object.entries(extraHeaders).every(([key, value]) =>
        key.toLowerCase() === 'cache-control' && String(value).trim().toLowerCase() === 'no-cache'))) {
    const store = currentAuthStore() || (await import('../store/auth.js')).auth
    assertIdentity(store)
    if (store.accessToken && store.userInfo?.id && !store.refreshRejected) {
      cacheOwner = store.userInfo.id
      const force = fresh || cache === 'reload' || cache === 'no-cache' || hasNoCacheHeader(extraHeaders)
      if (force || !onRevalidated || !rememberedAccess(cacheOwner)) await checkBetaAccess()
      const assertCacheIdentity = () => {
        assertIdentity(store)
        if (store.refreshRejected) throw requestError('登录状态已失效，请重新登录。', 401)
      }
      const result = await cachedRead(read, cacheOwner, () => doRequest(store, true), assertCacheIdentity, { onRevalidated, force, joinPending, select })
      assertCacheIdentity()
      return result
    }
  }

  if (canDedupe) {
    let store = null;
    let token = '';
    if (auth) {
      const mod = await import("../store/auth.js");
      store = mod.auth;
      assertIdentity(store);
      token = store?.accessToken || '';
    }
    const dedupeKey = buildGetDedupeKey({
      path,
      auth,
      token,
      expectedUserId,
      raw,
      cache,
      timeoutMs: effectiveTimeoutMs,
      headers: extraHeaders
    });
    let flight = inFlightGets.get(dedupeKey);
    if (!flight) {
      flight = doRequest(store).finally(() => {
        if (inFlightGets.get(dedupeKey) === flight) {
          inFlightGets.delete(dedupeKey);
        }
      });
      inFlightGets.set(dedupeKey, flight);
    }
    const result = await flight;
    if (auth) assertIdentity(store);
    const copy = cloneResult(result)
    return select ? select(copy) : copy;
  }

  try {
    const store = bindWrite ? (await import('../store/auth.js')).auth : null
    const result = await doRequest(store)
    if (bindWrite) assertIdentity(store)
    return select ? select(result) : result
  } finally {
    // A lost reply may also follow a committed write.
    if (writeStarted) invalidateWrite(path, body, writeOwner)
  }
}
