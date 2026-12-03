export const FEATURE_KEYS = Object.freeze({
  BATTLE_IMAGES: 'battleImages',
  BATTLE_PANEL: 'battlePanel',
  STAR_COMPLETION: 'starCompletion',
  STAR_COMPLETION_DEMO: 'starCompletionDemo',
  TUTORIALS: 'tutorials',
  OPERATOR_GROWTH_TRACKING: 'operatorGrowthTracking',
  WORK_SYSTEM: 'workSystem',
  RECRUITMENT_ARCHIVE: 'recruitmentArchive',
  ACTIVITY_CALENDAR: 'activityCalendar',
  REDEEM_CODES: 'redeemCodes',
  ACHIEVEMENT_ARCHIVE: 'achievementArchive',
  BOND_ARCHIVE: 'bondArchive',
  OPERATOR_RELATIONSHIPS: 'operatorRelationships',
  OPERATOR_RESERVE: 'operatorReserve',
})

const isViteDev = import.meta.env?.DEV === true

export const FEATURE_FLAGS = Object.freeze({
  [FEATURE_KEYS.BATTLE_IMAGES]: true,
  [FEATURE_KEYS.BATTLE_PANEL]: isViteDev,
  // Public feature available in both development and production.
  [FEATURE_KEYS.STAR_COMPLETION]: true,
  // Explicit development-only opt-in URL; no demo module is imported in a production build.
  [FEATURE_KEYS.STAR_COMPLETION_DEMO]: isViteDev && typeof location !== 'undefined' && new URLSearchParams(location.search).get('star_completion_demo') === '1',
  [FEATURE_KEYS.TUTORIALS]: import.meta.env?.VITE_TUTORIALS_ENABLED === 'true',
  [FEATURE_KEYS.OPERATOR_GROWTH_TRACKING]: true,
  [FEATURE_KEYS.WORK_SYSTEM]: false,
  [FEATURE_KEYS.RECRUITMENT_ARCHIVE]: true,
  [FEATURE_KEYS.ACTIVITY_CALENDAR]: true,
  [FEATURE_KEYS.REDEEM_CODES]: true,
  // 成就与羁绊开放给具备站点使用资格的登录用户；羁绊沿用内测准入。
  [FEATURE_KEYS.ACHIEVEMENT_ARCHIVE]: true,
  [FEATURE_KEYS.BOND_ARCHIVE]: true,
  // 普通用户暂不开放；管理员凭服务端权限预览。
  [FEATURE_KEYS.OPERATOR_RELATIONSHIPS]: false,
  // 培养储备开放给具备站点使用资格的登录用户。
  [FEATURE_KEYS.OPERATOR_RESERVE]: true,
})

export function isFeatureEnabled(key) {
  return FEATURE_FLAGS[key] === true
}

export const TUTORIALS_ENABLED = isFeatureEnabled(FEATURE_KEYS.TUTORIALS)
