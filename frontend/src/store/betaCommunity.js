import { reactive } from 'vue'

export const BETA_COMMUNITY = Object.freeze({
  groupNumber: '978744071'
})

const AUTO_SHOWN_PREFIX = 'yuanhub:beta-community-auto-shown:v1'
const autoShownInMemory = new Set()
let pendingEnrollment = null

export const betaCommunity = reactive({
  visible: false,
  source: 'manual',

  open(source = 'manual') {
    this.source = source
    this.visible = true
  },

  close() {
    this.visible = false
  },

  tryAutoOpen({ userId, campaign, mine, isAdmin = false } = {}) {
    const campaignId = mine?.campaignId || campaign?.campaignId
    if (!userId || isAdmin || !campaignId || campaign?.accessMode !== 'BETA' || !mine) {
      pendingEnrollment = null
      return false
    }

    // 换域或换设备会丢失已展示标记。仅在本次登录内亲历同一账号、本轮资格开通时弹出。
    const previous = pendingEnrollment
    pendingEnrollment = ['NOT_JOINED', 'WAITING', 'WITHDRAWN'].includes(mine.enrollmentStatus)
      ? { userId, campaignId } : null
    if (previous?.userId !== userId || previous.campaignId !== campaignId ||
        mine.enrollmentStatus !== 'ACTIVE' || mine.canUseBetaFeatures !== true || !mine.grantedAt) return false

    const key = `${AUTO_SHOWN_PREFIX}:${userId}:${campaignId}:${mine.grantedAt}`
    if (autoShownInMemory.has(key)) return false
    try {
      if (localStorage.getItem(key) === '1') {
        autoShownInMemory.add(key)
        return false
      }
      localStorage.setItem(key, '1')
    } catch (_) {
      // Storage may be unavailable in privacy-restricted browsers.
    }
    autoShownInMemory.add(key)

    this.open('auto')
    return true
  }
})
