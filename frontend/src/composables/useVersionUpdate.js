// 全局版本检测：比较“当前构建注入的产品版本”与前端 deploy-meta.json 的 version。
// 非关键功能：任何失败都静默，下一次检查再试，绝不阻塞业务或改动登录态。
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { productVersion } from '../config/buildInfo.js'
import { getFrontendDeployMeta } from '../api/system.js'
import {
  MIN_VERSION_CHECK_GAP_MS,
  hasNewVersion,
  isVersionCheckEnabled,
  normalizeVersion
} from '../utils/versionCheck.js'

/** 刷新页面：只重新加载最新前端资源，不清除任何本地数据。 */
export function reloadForNewVersion() {
  if (typeof window === 'undefined') return
  if (window.yuanhubStartup) window.yuanhubStartup.reload('update')
  else window.location.reload()
}

export function useVersionUpdate({
  enabled = isVersionCheckEnabled(),
  minGapMs = MIN_VERSION_CHECK_GAP_MS,
  fetcher = getFrontendDeployMeta,
  reloader = reloadForNewVersion,
  now = () => Date.now()
} = {}) {
  const currentVersion = ref(normalizeVersion(productVersion))
  const latestVersion = ref('')
  const updateAvailable = ref(false)
  const checking = ref(false)

  const router = useRouter()
  let removeHook
  let inFlight
  let lastCheckAt = -Infinity
  let disposed = false

  /** Release deploy-meta.json 的 version 是当前线上前端产品版本。 */
  function readLatestVersion(payload) {
    if (!payload || typeof payload !== 'object') return ''
    return normalizeVersion(payload.version)
  }

  function checkForUpdate() {
    if (!enabled || disposed || updateAvailable.value) return
    if (inFlight) return inFlight
    const timestamp = now()
    if (timestamp - lastCheckAt < minGapMs) return
    lastCheckAt = timestamp
    checking.value = true
    inFlight = readVersion().finally(() => {
      inFlight = null
      checking.value = false
    })
    return inFlight
  }

  async function readVersion() {
    try {
      const latest = readLatestVersion(await fetcher())
      if (!latest || disposed) return
      latestVersion.value = latest
      if (hasNewVersion(currentVersion.value, latest)) {
        updateAvailable.value = true
        removeHook?.()
      }
    } catch (_) {
      // 版本检测失败不影响业务：静默忽略，等待下一次检查。
    }
  }

  onMounted(function () {
    if (!enabled) return
    void checkForUpdate()
    removeHook = router.afterEach((_to, _from, failure) => {
      if (!failure) void checkForUpdate()
    })
  })

  onBeforeUnmount(function () {
    disposed = true
    removeHook?.()
  })

  function reload() {
    reloader()
  }

  return { currentVersion, latestVersion, updateAvailable, checking, checkForUpdate, reload }
}
