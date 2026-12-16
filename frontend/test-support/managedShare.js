export const codeA = 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa'
export const codeB = 'bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb'
export const version = '"' + 'a'.repeat(43) + '.' + 'b'.repeat(43) + '"'
export function managedShare(id, scopes = ['operator'], code = id === 'a' ? codeA : codeB) {
  const visible = scopes.filter(key => key !== 'operator_tags')
  return {
    version, revision: 1, account_id: id, game: '如鸢', active: !!visible.length, share_code: visible.length ? code : null,
    scopes, available_views: visible, requires_revocation: !!scopes.length, custom_confirmed: scopes.includes('operator_tags'),
    closed_at: { operator: 1, star: 0 }, content_epoch: 1,
    states: Object.fromEntries(['operator', 'star'].map(key => [key, visible.includes(key) ? 'visible' : 'off'])),
  }
}
