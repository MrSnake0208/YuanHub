import { shallowRef } from 'vue'
import { getChoices, getDocuments } from '../api/consent.js'

export const accountChoices = shallowRef(null)
let sequence = 0

export function clearChoices() {
  sequence++
  accountChoices.value = null
}

export async function refreshChoices(auth) {
  const token = auth.accessToken
  const owner = auth.userInfo?.id
  const call = ++sequence
  if (!owner || !token || auth.endingSession) {
    accountChoices.value = null
    return
  }
  const current = () => call === sequence && auth.userInfo?.id === owner && auth.accessToken === token && !auth.endingSession
  try {
    const docs = await getDocuments()
    if (!current()) return
    if (!docs.enabled) { accountChoices.value = { owner, docs }; return }
    const state = await getChoices(token)
    if (!state?.enabled || !state.version || !Array.isArray(state.review) || typeof state.restricted !== 'boolean') throw new Error()
    if (!current()) return
    // 从协议新标签页回来时保留同一会话中未提交的选择。任何版本或状态变化仍会重置表单。
    const next = { owner, docs, state }
    if (JSON.stringify(accountChoices.value) !== JSON.stringify(next)) accountChoices.value = next
  } catch {
    if (current()) accountChoices.value = { owner, error: true }
  }
}
