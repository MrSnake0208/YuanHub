import { FEATURE_KEYS, isFeatureEnabled } from '../config/features.js'

export function isFeatureAccessible(key, session) {
  return isFeatureEnabled(key) || canPreviewFeature(key, session)
}

export function canPreviewFeature(key, session) {
  if (key !== FEATURE_KEYS.BATTLE_IMAGES && key !== FEATURE_KEYS.YEAR_REVIEW) return false
  if (!session?.accessToken || !session.userInfo?.id || !session.adminAccessLoaded ||
      session.adminAccessLoading || session.adminAccessError) return false
  return !!session.adminAccess?.roles?.some(role =>
    role === 'SUPER_ADMIN' || role === 'PLATFORM_ADMIN')
}

export function canAccessBattleImages(session, beta) {
  if (!isFeatureAccessible(FEATURE_KEYS.BATTLE_IMAGES, session)) return false
  return session.accessToken && session.userInfo?.id
    ? beta.userId === String(session.userInfo.id) && beta.canUseBetaFeatures
    : beta.campaign?.accessMode === 'OPEN' && !beta.publicError
}
