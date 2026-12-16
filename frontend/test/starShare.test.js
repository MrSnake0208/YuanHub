import { test } from 'node:test'
import { readLosslessWebp } from '../test-support/losslessWebp.js'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { parseShareLink, shareRoute, sharePath } from '../src/utils/shareLink.js'
import { sharedStarRows, filterSharedStars, STAR_SHARE_SORTS } from '../src/domain/starShare.js'
import { STAR_QUALITIES, starDiscPath } from '../src/data/starDiscs.js'
import { requiresBetaApi, safeBetaRedirect } from '../src/utils/betaAccess.js'

test('纯码按入口分流，完整链接及显式 view 参数优先', () => {
  const code = '550e8400-e29b-41d4-a716-446655440000'
  assert.deepEqual(shareRoute(parseShareLink(code, 'star')), { name: 'star-share' })
  assert.equal(parseShareLink(code, 'operator').view, 'operator')
  assert.equal(sharePath(code, 'star'), '/star/share#code=' + code)
  assert.equal(parseShareLink('/operator/share/' + code, 'star').view, 'operator')
  assert.equal(parseShareLink('/operator/share/' + code + '?view=star').view, 'star')
  assert.equal(parseShareLink(sharePath(code, 'star')).view, 'star')
  for (const input of [
    'bad code', code.replace('-41d4', '-11d4'), code.replace('-a716', '-f716'), code.toUpperCase(),
    'https://example.test/star/share/' + code, '/star/share/bad%2Fcode', 'javascript:/star/share/code',
    '/star/share/%', '//evil/star/share/' + code, '/operator/share/' + code + '#code=' + code,
    '/operator/share/' + code + '?view=star&view=star', '/star/share#code=' + code + '&token=bad'
  ]) assert.equal(parseShareLink(input), null)
  assert.equal(safeBetaRedirect('/operator/share/' + code + '?view=star'), '/star/share')
  assert.equal(safeBetaRedirect('/beta?redirect=' + encodeURIComponent(sharePath(code, 'star'))), '/')
  assert.equal(safeBetaRedirect('/x?from=' + encodeURIComponent(encodeURIComponent(sharePath(code)))), '/')
})
const stone = (name, quality, level, kind = 'main') => ({ kind, name, quality, level })
test('默认综合迁移背包的等级、图鉴、品质顺序，重复实例保留', () => {
  const rows = sharedStarRows([stone('天府', 'white', 60), stone('天府', 'orange', 10), stone('天府', 'purple', 20), stone('天府', 'orange', 30), stone('天府', 'orange', 30)])
  const sorted = filterSharedStars(rows)
  assert.deepEqual(sorted.map(row => row.level), [60, 30, 30, 20, 10])
  assert.equal(new Set(rows.map(row => row.key)).size, 5)
  assert.deepEqual(sorted.slice(1, 3).map(row => row.key), rows.slice(3).map(row => row.key))
  assert.deepEqual(STAR_SHARE_SORTS.map(option => option.value), ['catalog', 'name', 'level'])
  const tied = sharedStarRows([stone('武曲', 'orange', 30), stone('天府', 'white', 30), stone('天府', 'orange', 10), stone('天府', 'purple', 30)])
  assert.deepEqual(filterSharedStars(tied).map(row => [row.name, row.quality, row.level]), [['天府', 'purple', 30], ['天府', 'white', 30], ['武曲', 'orange', 30], ['天府', 'orange', 10]])
  assert.deepEqual(filterSharedStars(tied, { sort: 'level' }).map(row => [row.name, row.quality, row.level]), [['武曲', 'orange', 30], ['天府', 'purple', 30], ['天府', 'white', 30], ['天府', 'orange', 10]])
  assert.deepEqual(filterSharedStars(tied, { sort: 'name' }).map(row => [row.name, row.quality, row.level]), [['天府', 'purple', 30], ['天府', 'white', 30], ['天府', 'orange', 10], ['武曲', 'orange', 30]])
})
test('名称排序采用现有字典顺序，但未知名称不丢失；名称部分匹配与品质组合过滤', () => {
  const rows = sharedStarRows([stone('新星甲', 'purple', 10, 'support'), stone('武曲', 'orange', 20), stone('天府', 'white', 1), stone('新星乙', 'purple', 30)])
  assert.deepEqual(filterSharedStars(rows, { sort: 'name' }).map(row => row.name), ['天府', '武曲', '新星乙', '新星甲'])
  assert.deepEqual(filterSharedStars(rows, { quality: 'purple', search: ' 新星 ' }).map(row => row.name), ['新星乙', '新星甲'])
  assert.equal(filterSharedStars(rows, { search: '未找到' }).length, 0)
})
test('完全同值或未知名称平局保留响应原顺序，等级刷新保持本地渲染身份', () => {
  const rows = sharedStarRows([stone('新星乙', 'orange', 10), stone('新星甲', 'orange', 10), stone('解神', 'white', 10, 'support')])
  assert.deepEqual(filterSharedStars(rows).map(row => row.key), rows.map(row => row.key))
  assert.deepEqual(filterSharedStars(rows, { sort: 'level' }).map(row => row.key), rows.map(row => row.key))
  assert.deepEqual(sharedStarRows(rows.map(row => ({ ...row, level: 20 }))).map(row => row.key), rows.map(row => row.key))
})
test('映射恰好十张透明无损 WebP，资源来自宿主 public，未知枚举不给任意路径', () => {
  const files = []
  for (const kind of ['main', 'support']) for (const quality of STAR_QUALITIES) {
    const path = starDiscPath(kind, quality)
    files.push(path.split('/').at(-1))
    const image = readLosslessWebp(new URL('../public' + path, import.meta.url))
    assert.deepEqual(image, { width: 512, height: 512, alpha: true })
    const original = readFileSync(new URL(`../design-assets/star-discs/originals/${kind}-${quality}.png`, import.meta.url))
    assert.equal(original.readUInt32BE(16), 1254)
    assert.equal(original.readUInt32BE(20), 1254)
  }
  assert.deepEqual(readdirSync(new URL('../public/assets/star-discs', import.meta.url)).sort(), files.sort())
  assert.equal(starDiscPath('main', 'gold'), '')
  assert.equal(starDiscPath('../private', 'orange'), '')
})
test('公开读取只豁免精确 POST 和旧 GET 分享视图', () => {
  for (const view of ['operator', 'star']) {
    assert.equal(requiresBetaApi('POST', '/v1/' + view + '/share/view'), false)
    assert.equal(requiresBetaApi('POST', '/v1/' + view + '/share/view/anything'), true)
    assert.equal(requiresBetaApi('PATCH', '/v1/' + view + '/share/view'), true)
  }
  assert.equal(requiresBetaApi('GET', '/v1/star/share/view/code'), false)
  assert.equal(requiresBetaApi('PATCH', '/v1/accounts/share?account_id=a'), true)
  assert.equal(requiresBetaApi('GET', '/v1/star-state/current?account_id=a'), true)
})
