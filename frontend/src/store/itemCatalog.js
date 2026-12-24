import { computed, shallowRef } from 'vue'
import { getCatalog } from '../api/inventory.js'
import { avatarUrl } from '../api/images.js'
import { ITEM_CATALOG } from '../data/inventory/catalog.js'

const fallbackItems = new Map(ITEM_CATALOG.map(item => [item.id, { ...item, entity_type: 'item' }]))
const iconOrigin = 'https://patchwiki.biligame.com'
const fallbackIdsByName = new Map(ITEM_CATALOG.map(item => [item.name, item.id]))
const remoteItems = shallowRef(new Map())
const catalogSnapshot = shallowRef(null)
let needsRefresh = true
let inFlight
let revision = 0

const byId = computed(() => new Map([...fallbackItems, ...remoteItems.value]))
const entries = computed(() => [...byId.value.values()])
const idsByName = computed(() => {
  const index = new Map()
  for (const item of entries.value) {
    for (const name of [item.name, ...(item.aliases || [])]) {
      if (!index.has(name)) index.set(name, item.id)
      else if (index.get(name) !== item.id) index.set(name, undefined)
    }
  }
  return index
})

export function useItemCatalog() {
  requestOnFirstUse()
  return { items: entries, catalogSnapshot }
}

export function getItem(id) {
  requestOnFirstUse()
  return byId.value.get(id)
}

export function itemName(id, fallback = id) {
  return getItem(id)?.name || fallback
}

export function itemIdByName(name) {
  // 已存在的文字配置保持原来的 ID；新名称或历史别名只在匹配唯一时解析。
  requestOnFirstUse()
  return fallbackIdsByName.get(name) || idsByName.value.get(name)
}

export function itemMatchesQuery(item, query) {
  const metadata = getItem(item.id)
  return [item.id, item.name, metadata?.name, metadata?.category, ...(item.aliases || []), ...(metadata?.aliases || [])]
    .some(value => value?.toLowerCase().includes(query))
}

function staticItemIconUrl(id) {
  return `${import.meta.env?.BASE_URL || '/'}inventory-icons/items/${encodeURIComponent(id)}.webp`
}

export function itemIconUrl(id, iconUrl, iconLink) {
  const item = iconUrl === undefined || iconLink === undefined ? getItem(id) : null
  const link = iconLink === undefined ? item?.icon_link : iconLink
  const upload = iconUrl === undefined ? item?.icon_url : iconUrl
  // 图片地址可能被多个道具共用，片段只供本地回退识别，不发给图片服务器。
  if (link) return link.split('#')[0] + '#yh-item=' + id
  return upload ? avatarUrl(upload) : staticItemIconUrl(id)
}

export function fallbackItemIcon(event, upload) {
  return tryNextItemIcon(event.currentTarget, upload)
}

export function itemIconFallbackUrl(src, upload) {
  const linked = src.match(/#yh-item=([a-z0-9_]+)$/)
  return linked ? itemIconUrl(linked[1], upload, null) : ''
}

export function tryNextItemIcon(img, upload) {
  const src = img?.getAttribute('src') || ''
  const fallback = itemIconFallbackUrl(src, upload)
  const id = src.match(/\/v1\/inventory\/catalog\/icons\/([a-z0-9_]+)\/[^/]+\.png$/)?.[1]
  if (!fallback && !id) return false
  img.src = fallback || staticItemIconUrl(id)
  return true
}

export function hideFailedItemIcon(event, upload) {
  if (!fallbackItemIcon(event, upload)) event.currentTarget.style.visibility = 'hidden'
}

export function showItemIcon(event) {
  event.currentTarget.style.visibility = ''
}

function mergeItem(item) {
  return { ...item, category: item.category ?? fallbackItems.get(item.id)?.category ?? '未分类', entity_type: 'item' }
}

export function acceptSavedItem(item) {
  revision++
  remoteItems.value = new Map(remoteItems.value).set(item.id, mergeItem(item))
}

export function readItemCatalog() {
  needsRefresh = false
  if (inFlight) return inFlight
  // 仅在请求图鉴时预连接，普通图标与预连接都使用默认的非 CORS 模式。
  if (typeof document !== 'undefined' && !document.head.querySelector(`link[rel="preconnect"][href="${iconOrigin}"]`)) {
    const link = document.createElement('link')
    link.rel = 'preconnect'
    link.href = iconOrigin
    document.head.append(link)
  }
  const startedRevision = revision
  inFlight = getCatalog({ fresh: true }).then(data => {
    if (!Array.isArray(data?.entities)) throw new Error('对象目录响应无效')
    if (data.entities.some(entity => !entity || typeof entity.id !== 'string' || typeof entity.name !== 'string') ||
        data.entities.some(row => row.entity_type === 'item' &&
          (!/^[a-z0-9_]+$/.test(row.id) || !row.name || row.category != null && typeof row.category !== 'string' ||
            row.aliases != null && (!Array.isArray(row.aliases) || row.aliases.some(name => typeof name !== 'string'))))) {
      throw new Error('道具目录响应无效')
    }
    const entities = data.entities.map(entity => entity.entity_type === 'item' ? mergeItem(entity) : entity)
    if (revision === startedRevision && JSON.stringify(catalogSnapshot.value) !== JSON.stringify(data)) {
      remoteItems.value = new Map(entities.filter(entity => entity.entity_type === 'item').map(item => [item.id, item]))
      catalogSnapshot.value = data
    }
    return { ...data, entities }
  }).finally(() => { inFlight = undefined })
  return inFlight
}

function requestOnFirstUse() {
  if (needsRefresh && typeof window !== 'undefined') void readItemCatalog().catch(() => {})
}

export function markItemCatalogNavigation() {
  needsRefresh = true
}
