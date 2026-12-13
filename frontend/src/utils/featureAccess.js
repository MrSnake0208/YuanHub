import { FEATURE_KEYS, isFeatureEnabled } from '../config/features.js'

export function isFeatureAccessible(key, session) {
  if (isFeatureEnabled(key)) return true
  if (key !== FEATURE_KEYS.BATTLE_IMAGES && key !== FEATURE_KEYS.YEAR_REVIEW) return false
  if (!session?.accessToken || !session.userInfo?.id || !session.adminAccessLoaded ||
      session.adminAccessLoading || session.adminAccessError) return false
  return !!session.adminAccess?.roles?.some(role =>
    role === 'SUPER_ADMIN' || (key === FEATURE_KEYS.BATTLE_IMAGES && role === 'PLATFORM_ADMIN'))
}
