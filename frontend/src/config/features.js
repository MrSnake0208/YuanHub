export const FEATURE_KEYS = Object.freeze({
  SERVICE_SLOW_NOTICE: 'serviceSlowNotice',
  BATTLE_IMAGES: 'battleImages',
  YEAR_REVIEW: 'yearReview',
  BATTLE_PANEL: 'battlePanel',
  STAR_COMPLETION: 'starCompletion',
  STAR_COMPLETION_DEMO: 'starCompletionDemo',
  OPERATOR_GROWTH_TRACKING: 'operatorGrowthTracking',
  RECRUITMENT_ARCHIVE: 'recruitmentArchive',
  RECRUITMENT_SHARE_IMAGE: 'recruitmentShareImage',
  ACTIVITY_CALENDAR: 'activityCalendar',
  REDEEM_CODES: 'redeemCodes',
  ACHIEVEMENT_ARCHIVE: 'achievementArchive',
  BOND_ARCHIVE: 'bondArchive',
  OPERATOR_RELATIONSHIPS: 'operatorRelationships',
  OPERATOR_RESERVE: 'operatorReserve',
})

const isViteDev = import.meta.env?.DEV === true

export const FEATURE_FLAGS = Object.freeze({
  // 仅在前端站点已接入状态发布服务时开启。
  [FEATURE_KEYS.SERVICE_SLOW_NOTICE]: import.meta.env?.VITE_SERVICE_SLOW_NOTICE === 'true',
  [FEATURE_KEYS.BATTLE_IMAGES]: true,
  // 开放日期和年份由年度回顾模块控制。
  [FEATURE_KEYS.YEAR_REVIEW]: true,
  [FEATURE_KEYS.BATTLE_PANEL]: isViteDev,
  // Public feature available in both development and production.
  [FEATURE_KEYS.STAR_COMPLETION]: true,
  // Explicit development-only opt-in URL; no demo module is imported in a production build.
  [FEATURE_KEYS.STAR_COMPLETION_DEMO]: isViteDev && typeof location !== 'undefined' && new URLSearchParams(location.search).get('star_completion_demo') === '1',
  [FEATURE_KEYS.OPERATOR_GROWTH_TRACKING]: true,
  [FEATURE_KEYS.RECRUITMENT_ARCHIVE]: true,
  [FEATURE_KEYS.RECRUITMENT_SHARE_IMAGE]: true,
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
