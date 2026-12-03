import { request } from './request.js'

const publicPath = '/v1/help/articles'
const adminPath = '/v1/admin/help/articles'
const byId = (path, id) => path + '/' + encodeURIComponent(id)

async function list(path, options) {
  const articles = await request(path, options)
  if (!Array.isArray(articles)) throw new Error('帮助文章列表的响应格式有误')
  return articles
}

export const listHelpArticles = () => list(publicPath, { cache: 'no-store' })
export const getHelpArticle = id => request(byId(publicPath, id), { cache: 'no-store' })

export function listAdminHelpArticles(expectedUserId) {
  return list(adminPath, { auth: true, expectedUserId, cache: 'no-store' })
}

export function getAdminHelpArticle(expectedUserId, id) {
  return request(byId(adminPath, id), { auth: true, expectedUserId, cache: 'no-store' })
}

export function createHelpDraft(expectedUserId, body) {
  return request(adminPath, { method: 'POST', auth: true, expectedUserId, body })
}

export function saveHelpDraft(expectedUserId, id, body) {
  return request(byId(adminPath, id) + '/draft', { method: 'PUT', auth: true, expectedUserId, body })
}

export function publishHelpArticle(expectedUserId, id, version) {
  return transition(expectedUserId, id, version, 'publish')
}

export function withdrawHelpArticle(expectedUserId, id, version) {
  return transition(expectedUserId, id, version, 'withdraw')
}

function transition(expectedUserId, id, version, action) {
  return request(byId(adminPath, id) + '/' + action, {
    method: 'POST', auth: true, expectedUserId, body: { expected_version: version }
  })
}

export const listPageHelpArticles = pageKey => list(byId('/v1/help/pages', pageKey), { cache: 'no-store' })

export const searchHelpArticles = q => list('/v1/help/search?' + new URLSearchParams({ q }), { cache: 'no-store' })

export const getHelpArticleOptions = expectedUserId =>
  request('/v1/admin/help/options', { auth: true, expectedUserId, cache: 'no-store' })

export const deleteHelpArticle = (actor, id, version) => transition(actor, id, version, 'delete')
export const restoreHelpArticle = (actor, id, version) => transition(actor, id, version, 'restore')
export const restoreHelpRevision = (actor, id, version, source) =>
  transition(actor, id, version, 'history/' + encodeURIComponent(source) + '/restore')

export const listHelpRevisions = (expectedUserId, id, page = 1) =>
  request(byId(adminPath, id) + '/history?' + new URLSearchParams({ page }), { auth: true, expectedUserId, cache: 'no-store' })

export const getHelpRevision = (expectedUserId, id, version) =>
  request(byId(adminPath, id) + '/history/' + encodeURIComponent(version), { auth: true, expectedUserId, cache: 'no-store' })

const categoriesPath = '/v1/admin/help/categories'
export const createHelpCategory = (expectedUserId, name) =>
  request(categoriesPath, { method: 'POST', auth: true, expectedUserId, body: { name } })
export const renameHelpCategory = (expectedUserId, id, name) =>
  request(byId(categoriesPath, id), { method: 'PUT', auth: true, expectedUserId, body: { name } })
export const moveHelpCategory = (expectedUserId, id, delta) =>
  request(byId(categoriesPath, id) + '/move', { method: 'POST', auth: true, expectedUserId, body: { delta } })
export const deleteHelpCategory = (expectedUserId, id) =>
  request(byId(categoriesPath, id), { method: 'DELETE', auth: true, expectedUserId })

export function uploadHelpImage(expectedUserId, file, { articleId, signal } = {}) {
  const params = new URLSearchParams({ purpose: 'help' })
  if (articleId) params.set('articleId', articleId)
  const body = new FormData()
  body.append('file', file)
  return request('/v1/media/upload?' + params, {
    method: 'POST', auth: true, expectedUserId, multipart: true, body, signal
  })
}
