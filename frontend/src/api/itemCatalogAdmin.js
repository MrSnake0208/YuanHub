import { request } from './request.js'
import { invalidateCatalogs } from './catalogCache.js'
import { acceptSavedItem } from '../store/itemCatalog.js'
import { auth } from '../store/auth.js'

const PATH = '/v1/admin/item-catalog'

export function getCatalogImageHosts() {
  return request(PATH + '/image-hosts', { auth: true })
}

export function listAdminItems() {
  return request(PATH, { auth: true, cache: 'no-store' })
}

export async function saveAdminItem(item, file, creating) {
  const body = new FormData()
  body.append('item', new Blob([JSON.stringify(item)], { type: 'application/json' }))
  if (file) body.append('file', file)
  const saved = await request(creating ? PATH : PATH + '/' + encodeURIComponent(item.id), {
    method: creating ? 'POST' : 'PUT', auth: true, multipart: true, body,
    expectedUserId: String(auth.userInfo?.id || ''),
  })
  invalidateCatalogs('inventory')
  acceptSavedItem(saved)
  return saved
}
