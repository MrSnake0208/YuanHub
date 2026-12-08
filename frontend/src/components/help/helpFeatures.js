// 帮助中心的「关联功能」定义与分组逻辑（对应原型 features.js）。
// 玩家端接口不返回功能名称，这里维护 page_key → 名称 / 图标 / 路径 的映射；
// key 与 CompactToolHeader 的 help-page-key 及侧栏导航入口一致，
// 名称与图标沿用 IslandSidebar 里已有的定义。
import { BookUser, Gem, Images, PackageOpen, ScrollText } from '@lucide/vue'

export const GENERAL_GROUP = '通用问题'

export const HELP_FEATURES = Object.freeze([
  { key: 'star', name: '星石背包', path: '/star', icon: Gem },
  { key: 'operator', name: '密探名册', path: '/operator', icon: BookUser },
  { key: 'inventory', name: '库存追踪', path: '/inventory', icon: PackageOpen },
  { key: 'battle-images', name: '配队与操作图', path: '/tools/battle-images', icon: Images },
  { key: 'recruitment', name: '招募档案', path: '/recruitment', icon: ScrollText }
])

const featureByKey = new Map(HELP_FEATURES.map(feature => [feature.key, feature]))

export const helpFeature = key => featureByKey.get(key)

// 文章的已知关联功能（过滤掉未知 key）。
// 管理端保存时 page_keys 会按字母排序，需要功能顺序时用 primaryFeature，不要依赖数组顺序。
export function knownFeatureKeys(article) {
  const keys = article?.page_keys
  if (!Array.isArray(keys)) return []
  return keys.filter(key => featureByKey.has(key))
}

// 第一个已知功能按固定顺序取，无已知功能时归「通用问题」
export function primaryFeature(article) {
  const keys = new Set(knownFeatureKeys(article))
  return HELP_FEATURES.find(feature => keys.has(feature.key)) || null
}

export function featureName(article) {
  return primaryFeature(article)?.name || GENERAL_GROUP
}

// 「全部问题」按关联功能分组：组顺序 = 功能固定顺序；
// 没有关联功能（或 page_keys 全是未知 key）的文章归「通用问题」放最后；
// 关联多个功能的文章在每个功能组下都列出。
export function featureGroups(articles) {
  const groups = HELP_FEATURES.map(feature => ({ key: feature.key, name: feature.name, articles: [] }))
  const byKey = new Map(groups.map(group => [group.key, group]))
  const general = { key: 'general', name: GENERAL_GROUP, articles: [] }
  for (const article of articles || []) {
    const keys = knownFeatureKeys(article)
    if (!keys.length) {
      general.articles.push(article)
      continue
    }
    for (const key of keys) byKey.get(key).articles.push(article)
  }
  const visible = groups.filter(group => group.articles.length)
  if (general.articles.length) visible.push(general)
  return visible
}

// 同一功能下的其他文章（按列表接口顺序）；无关联功能时归入「通用问题」
export function sameFeatureArticles(articles, article) {
  const feature = primaryFeature(article)
  return (articles || []).filter(item => {
    const itemFeature = primaryFeature(item)
    return feature ? itemFeature?.key === feature.key : !itemFeature
  })
}
