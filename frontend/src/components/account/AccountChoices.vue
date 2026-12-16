<template>
  <section v-if="info && info.docs?.enabled !== false" id="account-choices" class="choice-panel" aria-labelledby="choice-title">
    <h2 id="choice-title">说明与选择</h2>
    <p v-if="info.error" role="alert">暂时无法确认当前版本。<button type="button" @click="reload">重新查询</button></p>
    <template v-else-if="state">
      <p v-if="state.restricted">普通云端功能、原分享和工具调用已暂停。原码保留，仍可停止连接和撤销分享。</p>
      <p v-else-if="state.continuing">原账号和已授权的功能可以继续使用。</p>
      <p v-else-if="!state.accepted">用户协议已更新，可以在这里核对变更。</p>
      <p v-else>已接受用户协议 {{ state.accepted_version }}。<span v-if="state.notice_version">数据使用说明已展示至 {{ state.notice_version }}。</span></p>
      <p v-if="state.review.length">{{ review }}的用途说明已更新，查看后可按原权限继续使用。</p>
      <p v-else-if="state.accepted && state.notice_version && state.notice_version !== docs.privacy.id">隐私政策已更新，现有选择保持不变。</p>
      <p v-if="docs.upcoming">新版用户协议将在 {{ date(docs.upcoming.effective_at) }} 生效。{{ docs.upcoming.summary }}</p>
      <div class="choice-links">
        <a :href="documentLink('S', docs.terms.id)" rel="noopener noreferrer" target="_blank">用户服务协议 {{ docs.terms.id }}</a>
        <a :href="documentLink('P', docs.privacy.id)" rel="noopener noreferrer" target="_blank">隐私政策 {{ docs.privacy.id }}</a>
        <a :href="'mailto:' + docs.contact">联系站务</a>
      </div>
      <p v-if="noticeShown || (editing && noticeOnly)" role="status"><strong>数据使用说明 {{ docs.privacy.id }}</strong>　{{ docs.privacy.summary }}</p>
      <div v-if="!editing" class="choice-actions">
        <button v-if="needsConfirmation" class="choice-primary" type="button" :disabled="busy" @click="reviewNotice(false)">{{ noticeOnly ? '查看用途更新' : '核对使用条件' }}</button>
        <button v-if="docs.upcoming && (state.accepted || state.continuing) && !state.upcoming_accepted && !state.restricted" type="button" :disabled="busy" @click="reviewNotice(true)">查看预告版本</button>
        <button v-if="state.upcoming_accepted" type="button" :disabled="busy" @click="stop('cancel_upcoming')">撤销提前接受</button>
        <button v-if="state.accepted" type="button" :disabled="busy" @click="stop('withdraw')">撤回用户协议</button>
        <button v-if="state.adult" type="button" :disabled="busy" @click="stop('underage')">更正年龄声明</button>
        <button type="button" :disabled="busy" @click="reload">刷新记录</button>
      </div>
      <form v-else-if="!noticeOnly" class="choice-form" @submit.prevent="confirm">
        <p><strong>数据使用说明 {{ docs.privacy.id }}</strong>　{{ docs.privacy.summary }}</p>
        <p><a :href="documentLink('S', terms.id)" rel="noopener noreferrer" target="_blank">用户服务协议 {{ terms.id }}</a>　{{ terms.summary }}</p>
        <label v-if="needsAge"><input v-model="adult" type="checkbox"> 我已满 18 周岁</label>
        <label v-if="needsTerms"><input v-model="accept" type="checkbox"> 我接受此版用户协议</label>
        <div class="choice-actions">
          <button class="choice-primary" :disabled="busy || !ready" type="submit">{{ upcoming ? '提前接受此版本' : '确认本次选择' }}</button>
          <button type="button" :disabled="busy" @click="reset">稍后处理</button>
        </div>
      </form>
    </template>
    <p v-if="message" role="status">{{ message }}</p>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { auth } from '../../store/auth.js'
import { accountChoices, refreshChoices } from '../../store/accountChoices.js'
import { startNotice, displayNotice, verifyNotice, documentLink, decide } from '../../api/consent.js'
import { dialog } from '../../utils/dialog.js'

const info = computed(() => accountChoices.value?.owner === auth.userInfo?.id ? accountChoices.value : null)
const docs = computed(() => info.value?.docs)
const state = computed(() => info.value?.state)
const editing = ref(false), busy = ref(false), adult = ref(false), accept = ref(false), upcoming = ref(false)
const message = ref(''), receipt = ref(null), noticeShown = ref(false)
const terms = computed(() => upcoming.value ? docs.value.upcoming : docs.value.terms)
const needsTerms = computed(() => upcoming.value || (!state.value.accepted && !state.value.continuing))
const needsAge = computed(() => state.value.needs_age ?? (!state.value.adult && !state.value.continuing))
const needsConfirmation = computed(() => state.value.restricted || needsTerms.value || state.value.review.length)
const noticeOnly = computed(() => !state.value.restricted && !needsAge.value && !needsTerms.value && state.value.review.length > 0)
const ready = computed(() => !!receipt.value && (!needsAge.value || adult.value) && (!needsTerms.value || accept.value))
const purposes = { tools: '工具连接', sharing: '分享', feedbackDevice: '反馈附加信息' }
const review = computed(() => state.value.review.map(key => purposes[key] || '相关功能').join('、'))
const date = value => new Date(value).toLocaleString('zh-CN', { hour12: false })
let generation = 0
function reset() {
  generation++
  busy.value = editing.value = adult.value = accept.value = upcoming.value = false
  receipt.value = null
  noticeShown.value = false
  message.value = ''
}
watch([info, () => auth.accessToken, () => auth.endingSession], reset, { flush: 'sync' })
onBeforeUnmount(reset)
async function reload() {
  reset()
  busy.value = true
  await refreshChoices(auth)
  busy.value = false
}
async function reviewNotice(future) {
  reset()
  const call = generation
  busy.value = true
  try {
    const notice = await startNotice(auth.accessToken, future)
    if (call !== generation) return
    verifyNotice(docs.value, notice, future)
    upcoming.value = future
    editing.value = true
    await nextTick()
    if (call !== generation || document.hidden) throw new Error()
    const proof = await displayNotice(auth.accessToken, notice)
    if (call !== generation) return
    if (document.hidden || !proof?.receipt) throw new Error()
    if (noticeOnly.value) {
      busy.value = false
      await submit({ action: 'notice_displayed', notice: proof })
    } else {
      receipt.value = proof
    }
  } catch {
    if (call === generation) { reset(); message.value = '暂时无法核对当前版本，请刷新记录。' }
  } finally { if (call === generation) busy.value = false }
}
async function submit(command) {
  if (busy.value || !state.value?.version) return
  const call = generation
  busy.value = true
  try {
    const updated = await decide(auth.accessToken, state.value.version, command)
    if (call !== generation) return
    if (!updated?.version || !Array.isArray(updated.review)) throw new Error()
    accountChoices.value = { ...info.value, state: updated }
    if (command.action === 'notice_displayed') noticeShown.value = true
    else message.value = '选择已保存。'
  } catch (error) {
    if (call !== generation) return
    reset()
    message.value = error?.status === 409 ? '版本或选择已变化，请刷新记录后重新核对。' : '还没确认是否保存，请先刷新记录。'
  } finally { if (call === generation) busy.value = false }
}
function confirm() {
  if (!ready.value) return
  return submit({
    action: upcoming.value ? 'accept_upcoming' : 'confirm', notice: receipt.value,
    ...(needsAge.value ? { adult: adult.value } : {}),
    ...(needsTerms.value ? { accept_terms: accept.value } : {})
  })
}
async function stop(action) {
  const call = generation
  const title = { withdraw: '撤回用户协议', underage: '更正为未满 18 周岁', cancel_upcoming: '撤销提前接受' }[action]
  const message = action === 'cancel_upcoming' ? '新版生效前可继续使用现有服务。' : '将暂停普通云端功能、分享与第三方调用。仍可停止连接、撤销分享，或联系站务取回资料。'
  if (await dialog.confirm({ title, message, confirmText: title, type: 'danger' }) && call === generation) await submit({ action })
}
</script>

<style scoped>
.choice-panel { background: var(--surface); color: var(--ink); border: 1px solid var(--line); border-radius: 14px; padding: clamp(14px,3vw,22px); line-height: 1.65; overflow-wrap: anywhere; }
.choice-panel h2 { font-size: 18px; margin: 0; }
.choice-panel p { margin: 8px 0; font-size: 14px; }
.choice-links, .choice-actions { display: flex; align-items: center; gap: 6px 16px; flex-wrap: wrap; }
.choice-links a, .choice-panel a { color: var(--theme-strong-text,var(--tea)); text-decoration: underline; text-underline-offset: 3px; padding-block: 6px; }
.choice-form { margin-top: 10px; border-top: 1px solid var(--line); }
.choice-panel button, .choice-form label { display: inline-flex; align-items: center; gap: 8px; min-height: var(--control-h-lg); font-size: 14px; }
.choice-panel button { padding: 6px 12px; border: 1px solid var(--line); border-radius: 9px; background: var(--cream); color: var(--ink); }
.choice-panel button.choice-primary { background: var(--tea); color: var(--surface); }
.choice-panel button:disabled { opacity: .55; }
.choice-form label { display: flex; }
.choice-actions { margin-top: 10px; }
</style>
