<template>
  <section class="conn-card" aria-label="账号安全">
    <header class="conn-card-head security-row">
      <h2>账号安全</h2>
      <button class="btn-text-danger touch-target" type="button" aria-haspopup="dialog" @click="open">撤销全部分享</button>
    </header>
    <p v-if="notice" class="security-notice" role="status">{{ notice }}</p>
    <Teleport to="body">
      <div v-if="visible" class="security-mask" :style="viewportStyle">
        <section ref="panel" role="dialog" tabindex="-1" aria-modal="true" :aria-labelledby="title" :aria-busy="busy"
          class="security-panel" @focusin="revealFocusedControl">
          <h2 :id="title">撤销全部分享</h2>
          <form v-if="phase === 'verify'" :id="form" @submit.prevent="verify">
            <label>请重新输入本站密码，确认是你本人。
              <input ref="password" type="password" required autocomplete="current-password" :disabled="busy" />
            </label>
          </form>
          <template v-if="phase === 'choose'">
            <p>{{ choices.length ? '请选择要撤销分享的档案。' : '没有可选择的档案。' }}</p>
            <button v-for="choice in choices" :key="choice.selection" class="choice" type="button"
              :disabled="busy" @click="prepare(choice)">{{ choice.game }} · {{ choice.name }}</button>
          </template>
          <template v-if="prompt">
            <strong>{{ prompt.game }} · {{ prompt.name }}</strong>
            <p v-if="phase !== 'receipt'">这个档案的 BOX、背包和标签分享都会撤销。旧链接永久失效，恢复内测资格也不会恢复。</p>
          </template>
          <p v-if="message" role="status">{{ message }}</p>
          <div class="actions">
            <button ref="cancel" type="button" :disabled="busy" @click="reset()">{{ phase === 'receipt' ? '关闭' : '取消' }}</button>
            <button v-if="phase === 'verify'" type="submit" :form="form" class="primary" :disabled="busy">验证身份</button>
            <button v-if="phase === 'confirm' || phase === 'retry'" type="button" class="danger" :disabled="busy" @click="confirm">
              {{ phase === 'retry' ? '重试撤销' : '撤销全部分享' }}
            </button>
            <button v-if="phase === 'receipt'" type="button" class="primary" :disabled="busy" @click="receipt">核对本次结果</button>
          </div>
        </section>
      </div>
    </Teleport>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { API_BASE } from '../../api/base.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
import { auth } from '../../store/auth.js'
import { createTimeoutSignal, DEFAULT_REQUEST_TIMEOUT_MS } from '../../utils/requestTimeout.js'

const title = useId(), form = useId()
const phase = ref(''), visible = computed(() => Boolean(phase.value))
const panel = ref(), password = ref(), cancel = ref()
const choices = ref([]), prompt = ref(null), busy = ref(false), message = ref(''), notice = ref('')
const expired = '状态已变化，请重新验证后再确认。'
const login = '请重新登录并验证身份。'
const unknown = '暂时查不到结果，请稍后再核对。'
let generation = 0, timer, deadline = 0, staleToken = ''
const { viewportStyle, revealFocusedControl } = useModalViewport(visible, panel, panel)
useBodyScrollLock(visible)
useModalFocus(visible, panel, {
  initialFocus: () => password.value || cancel.value,
  onEscape: () => { if (!busy.value) reset() },
  preventRestoreScroll: true,
})

function reset(result = '') {
  generation++
  clearTimeout(timer)
  if (password.value) password.value.value = ''
  notice.value = result
  phase.value = message.value = ''
  choices.value = []
  prompt.value = null
  busy.value = false
  deadline = 0
}
function clearSession() { reset(visible.value ? login : '') }
function storage(event) {
  if (!event.key || event.key === 'yh_auth') {
    staleToken = auth.accessToken
    clearSession()
  }
}
watch(() => [auth.userInfo?.id, auth.accessToken, auth.refreshToken, auth.sessionGeneration, auth.endingSession], clearSession, { flush: 'sync' })
onMounted(() => {
  window.addEventListener('pagehide', clearSession)
  window.addEventListener('storage', storage)
})
onBeforeUnmount(() => {
  window.removeEventListener('pagehide', clearSession)
  window.removeEventListener('storage', storage)
  reset()
})

function open() {
  reset()
  phase.value = 'verify'
}

// 不进入通用请求的刷新重放、队列或缓存。发出确认后网络异常只读回执。
async function perform(action, data, done) {
  if (busy.value) return
  if (!auth.accessToken || auth.accessToken === staleToken || auth.endingSession) return reset(login)
  const current = generation
  busy.value = true
  message.value = ''
  const timeout = createTimeoutSignal(DEFAULT_REQUEST_TIMEOUT_MS)
  try {
    const headers = { 'Content-Type': 'application/json', Authorization: 'Bearer ' + auth.accessToken }
    if (action === 'confirm') headers['If-Match'] = '"' + prompt.value.confirmation + '"'
    const response = await fetch(API_BASE + '/user/share-revocation/' + action, {
      method: 'POST', body: JSON.stringify(data), headers, signal: timeout.signal,
      cache: 'no-store', credentials: 'omit', redirect: 'error', referrerPolicy: 'no-referrer',
    })
    const result = await response.json().catch(() => null)
    if (current !== generation) return
    if (!response.ok || result?.status_code !== 200 || !result.data) {
      if (response.status === 401) return reset(login)
      if (action === 'verify' && response.status === 403) {
        message.value = '身份验证未通过，请重新输入本站密码。'
        return
      }
      if (result?.error?.code === 'ambiguous_profile') return reset('暂时无法确认档案，请刷新后再试。')
      if (response.status === 429) {
        message.value = '操作频繁，请稍后再试。'
        if (action === 'confirm') phase.value = 'receipt'
        return
      }
      if (action !== 'receipt' && [403, 404, 409].includes(response.status)) return reset(expired)
      throw new Error()
    }
    done(result.data)
  } catch {
    if (current !== generation) return
    if (action === 'confirm' || action === 'receipt') {
      phase.value = 'receipt'
      message.value = action === 'confirm' ? '还没确认是否完成。' : unknown
    } else {
      message.value = '暂时无法验证，请稍后再试。'
    }
  } finally {
    timeout.cancel()
    if (current === generation) {
      busy.value = false
      await nextTick()
      if (current === generation) (password.value || cancel.value)?.focus()
    }
  }
}

function verify() {
  if (busy.value || !password.value?.value) return
  const value = password.value.value
  password.value.value = ''
  const started = Date.now()
  perform('verify', { password: value }, data => {
    if (!Array.isArray(data)) throw new Error()
    choices.value = data
    phase.value = 'choose'
    timer = setTimeout(() => reset(expired), 300000 - (Date.now() - started))
  })
}

function prepare(choice) {
  const started = Date.now()
  perform('prepare', { selection: choice.selection }, data => {
    if (data.game !== choice.game || data.name !== choice.name || !data.request || !data.confirmation ||
        !Number.isInteger(data.valid_seconds) || data.valid_seconds <= 0) return reset(expired)
    clearTimeout(timer)
    deadline = started + data.valid_seconds * 1000
    timer = setTimeout(() => { if (!busy.value && phase.value !== 'receipt') reset(expired) }, deadline - Date.now())
    prompt.value = data
    choices.value = []
    phase.value = 'confirm'
  })
}

function confirm() {
  if (Date.now() >= deadline) return reset(expired)
  perform('confirm', { intent: 'revoke_all' }, data => {
    if (data.status !== 'completed') throw new Error()
    reset('本次撤销已完成。')
  })
}

function receipt() {
  perform('receipt', { request: prompt.value.request }, data => {
    if (data.status === 'completed') return reset('本次撤销已完成。')
    if (data.status === 'not_submitted' && Date.now() < deadline) {
      phase.value = 'retry'
      message.value = '上次没有提交，要重试撤销吗？'
    } else {
      message.value = data.status === 'processing' ? '正在处理，请稍后再查。' : unknown
    }
  })
}
</script>

<style scoped>
.security-row, .actions { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 12px; }
.conn-card-head.security-row { border-bottom: 0; }
.security-notice { margin: 0 16px 16px; }
.security-mask { position: fixed; inset: 0; z-index: var(--z-overlay-panel); display: grid; place-items: center; padding: 20px; background: var(--theme-overlay, rgba(73, 59, 44, .5)); }
.security-panel { width: min(100%, 440px); min-width: 0; max-height: calc(var(--modal-viewport-height, 100dvh) - 40px); overflow: auto; overscroll-behavior: contain; padding: 22px; border-radius: 18px; background: var(--surface); color: var(--ink); overflow-wrap: anywhere; line-height: 1.6; }
.security-panel h2 { margin: 0 0 14px; font-size: 20px; }
.security-panel button, .security-panel input { border: 1px solid var(--line); background: var(--surface); color: inherit; padding: 9px 14px; border-radius: 10px; font: inherit; }
.security-panel button { cursor: pointer; }
.security-panel button:disabled { opacity: .55; cursor: wait; }
.security-panel input, .choice { display: block; width: 100%; margin-top: 8px; font-size: 16px; text-align: left; }
.security-panel :is(button,input):focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.actions { margin-top: 20px; justify-content: flex-end; }
.actions .primary { background: var(--yellow); }
.actions .danger { border-color: var(--theme-danger-line, var(--rouge)); color: var(--theme-danger-text, var(--rouge)); font-weight: 700; }
@media (max-width: 767px) {
  .security-mask { align-items: end; padding: 0; }
  .security-panel { width: 100%; padding: 18px 16px max(18px, env(safe-area-inset-bottom)); border-radius: 18px 18px 0 0; }
}
</style>
