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
