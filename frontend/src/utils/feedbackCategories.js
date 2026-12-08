export function feedbackCategoryLabel(category) {
  return category.key === 'MAAYUAN' && category.label === '麻圆' ? 'MaaYuan（麻圆）' : category.label
}

export const FEEDBACK_PRODUCT_CATEGORIES = Object.freeze({ maayuan: 'MAAYUAN', yuanassist: 'YUANASSIST' })

export function feedbackProductForCategory(category) {
  return Object.keys(FEEDBACK_PRODUCT_CATEGORIES).find(product => FEEDBACK_PRODUCT_CATEGORIES[product] === category) || 'yuanhub'
}
