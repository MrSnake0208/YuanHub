import { request } from '@/api/request.js'
import { auth } from '@/store/auth.js'

export function growthRequest(action, body, signal) {
  return request('/v1/admin/operator-growth/' + action, {
    method: 'POST', auth: true, expectedUserId: auth.userInfo?.id,
    body, signal, cache: 'no-store',
  })
}

export function stageFor(level, after) {
  return after && level % 10 === 0 && level < 100 ? level / 10 : Math.floor((level - 1) / 10)
}

export function starLabel(stage) {
  const node = (stage - 1) % 6
  return Math.ceil(stage / 6) + ' 星' + (node ? ' · ' + node + ' 节点' : '')
}
