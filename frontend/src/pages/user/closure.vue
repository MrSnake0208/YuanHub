<template>
  <AuthLayout :title="title" :sub="overview ? 'YuanHub 账号 ' + overview.email_masked : ''">
    <p v-if="['impact', 'blocked', 'verify'].includes(state)" class="back">
      <button v-if="state === 'verify'" type="button" class="touch-target" :disabled="busy" @click="back">
        <ArrowLeft :size="16" aria-hidden="true" /> 上一步
      </button>
      <router-link v-else class="touch-target" to="/user/profile"><ArrowLeft :size="16" aria-hidden="true" /> 返回</router-link>
    </p>

    <div v-if="state === 'loading'" class="skeleton-list">
      <span class="sr-only skeleton-status" role="status">正在读取注销状态…</span>
      <div v-for="n in 3" :key="n" class="skeleton-fill" aria-hidden="true" />
    </div>
    <div v-else-if="state === 'error'" class="closure-body">
      <p class="action-feedback" role="alert">{{ message }}</p>
      <button type="button" class="btn-main is-solid" :disabled="busy" @click="load(checkingResult)">重试</button>
      <button v-if="auth.isClosing" type="button" class="btn-main is-quiet" :disabled="busy" @click="logout">退出登录</button>
      <button v-else type="button" class="btn-main is-quiet" @click="router.replace('/user/profile')">返回</button>
    </div>

    <div v-else-if="state === 'impact'" class="closure-body has-back">
      <section class="closure-lead">
        <strong>3 天后永久删除</strong>
        <p>3 天内重新登录可以撤销，到期后无法找回。</p>
      </section>
      <dl class="closure-facts">
        <div>
          <dt>会删除</dt>
          <dd v-if="overview.accounts.length">
            <ul class="account-chips">
              <li v-for="(account, index) in overview.accounts" :key="index"><span>{{ account.game }}</span>{{ account.name }}</li>
            </ul>
            <p>以及密探、库存、招募等全部记录</p>
          </dd>
          <dd v-else>账号和全部设置</dd>
        </div>
        <div v-if="overview.share_count || overview.connection_count">
          <dt>立即失效</dt>
          <dd>
            <template v-if="overview.share_count">{{ overview.share_count }} 个分享码</template>
            <template v-if="overview.share_count && overview.connection_count">、</template>
            <template v-if="overview.connection_count">{{ overview.connection_count }} 个连接码</template>
            <p v-if="overview.connection_count">MaaYuan、YuanAssist 会停止同步</p>
          </dd>
        </div>
        <div>
          <dt>不受影响</dt>
          <dd>你的游戏账号和游戏内数据</dd>
        </div>
      </dl>
      <p v-if="message" class="action-feedback" role="alert">{{ message }}</p>
      <div class="closure-actions">
        <button type="button" class="btn-main is-quiet" @click="router.push(BACKUP_PROFILE_LINK)">先去备份</button>
        <button type="button" class="btn-main is-danger-line" @click="verify">继续注销</button>
      </div>
    </div>

    <form v-else-if="state === 'verify'" class="closure-body has-back auth-form" novalidate @submit.prevent="submit">
      <div class="field">
        <label for="closure-password">登录密码</label>
        <PasswordInput id="closure-password" v-model="password" placeholder="请输入密码" autocomplete="current-password"
          :disabled="submitting" :aria-invalid="!!passwordError" :aria-describedby="passwordError ? 'password-error' : undefined"
          @input="passwordError = ''" />
        <p v-if="passwordError" id="password-error" class="field-err" role="alert">{{ passwordError }}</p>
      </div>
      <div class="field">
        <label for="closure-code">邮箱验证码</label>
        <div class="split-row">
          <div class="input-wrap">
            <input id="closure-code" v-model.trim="code" type="text" autocomplete="one-time-code" autocapitalize="characters"
              spellcheck="false" placeholder="请输入验证码" :disabled="submitting" :aria-invalid="!!codeError"
              :aria-describedby="codeError ? 'code-error code-note' : 'code-note'" @input="codeError = ''" />
          </div>
          <button type="button" class="code-btn" :disabled="busy || countdown > 0" @click="sendCode">
            {{ countdown ? countdown + 's' : sending ? '发送中…' : '发送验证码' }}
          </button>
        </div>
        <p v-if="codeError" id="code-error" class="field-err" role="alert">{{ codeError }}</p>
        <p id="code-note" class="field-note" role="status">{{ sentAt ? '已发送到 ' : '会发送到 ' }}{{ overview.email_masked }}</p>
      </div>
      <p v-if="message" class="action-feedback" role="alert">{{ message }}</p>
      <button type="submit" class="btn-main is-danger" :disabled="busy" :aria-busy="submitting">{{ submitting ? '提交中…' : '确认注销' }}</button>
    </form>

    <div v-else-if="state === 'submitted' || state === 'cooling'" class="closure-body">
      <section class="closure-clock">
        <p class="clock-label">{{ state === 'cooling' ? '距离永久删除还有' : '将在以下时间永久删除' }}</p>
        <p v-if="state === 'cooling'" class="clock-value">
          <template v-if="minutes >= 1440"><b>{{ Math.floor(minutes / 1440) }}</b> 天 <b>{{ Math.floor(minutes / 60) % 24 }}</b> 小时</template>
          <template v-else><b>{{ Math.floor(minutes / 60) }}</b> 小时 <b>{{ minutes % 60 }}</b> 分钟</template>
        </p>
        <p v-else class="clock-value is-date">{{ deadlineLabel }}</p>
        <p v-if="state === 'cooling'" class="clock-date">{{ deadlineLabel }} 删除</p>
      </section>
      <template v-if="state === 'cooling'">
        <p class="closure-note">撤销后所有记录都还在。<br>分享码和连接码需要重新创建。</p>
        <p v-if="message" class="action-feedback" role="alert">{{ message }}</p>
        <div class="closure-actions is-stack">
          <button type="button" class="btn-main is-solid" :disabled="busy" :aria-busy="submitting" @click="cancel">{{ submitting ? '撤销中…' : '撤销注销' }}</button>
          <button type="button" class="btn-main is-quiet" :disabled="busy" @click="logout">退出登录</button>
        </div>
      </template>
      <template v-else>
        <p class="closure-note">所有设备都已退出登录。<br>到期前重新登录，可以撤销。</p>
        <div class="closure-actions is-stack">
          <button type="button" class="btn-main is-solid" @click="router.replace('/login')">知道了</button>
        </div>
      </template>
    </div>

    <div v-else-if="state === 'blocked'" class="closure-body has-back">
      <section class="closure-lead is-plain">
        <strong>暂时不能注销</strong>
        <p>这个账号有站务权限，需要先由超级管理员移除。</p>
      </section>
      <div class="closure-actions is-stack"><button type="button" class="btn-main is-quiet" @click="router.replace('/user/profile')">返回</button></div>
    </div>
    <div v-else class="closure-body">
      <p v-if="message" class="closure-note" role="status">{{ message }}</p>
      <button type="button" class="btn-main is-solid" @click="router.replace('/login')">返回登录</button>
    </div>
  </AuthLayout>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRouter } from 'vue-router'
import { ArrowLeft } from '@lucide/vue'
import AuthLayout from '@/components/AuthLayout.vue'
import PasswordInput from '@/components/PasswordInput.vue'
import { cancelClosure, getClosure, sendClosureCode, submitClosure } from '@/api/user.js'
import { auth } from '@/store/auth.js'
import { BACKUP_PROFILE_LINK } from '@/utils/backupFile.js'

const router = useRouter()
const state = ref('loading')
const overview = ref(null)
const title = computed(() => ({
  verify: '确认身份', submitted: '注销已提交', cooling: '账号正在注销', expired: '账号已注销', login: '请重新登录'
}[state.value] || '注销账号'))
const password = ref(''), code = ref(''), passwordError = ref(''), codeError = ref(''), message = ref('')
const sending = ref(false), submitting = ref(false)
const busy = computed(() => sending.value || submitting.value || auth.endingSession)
const sentAt = ref(0), countdown = ref(0), minutes = ref(0), deadline = ref(0)
const checkingResult = ref(false)
const deadlineLabel = computed(() => {
  const parts = new Intl.DateTimeFormat('zh-CN', {
    timeZone: 'Asia/Shanghai', month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23'
  }).formatToParts(deadline.value)
  const { month, day, hour, minute } = Object.fromEntries(parts.map(part => [part.type, part.value]))
  return `${month} 月 ${day} 日 ${hour}:${minute}`
})
let timer
let alive = true
let viewGeneration
const current = generation => alive && auth.sessionGeneration === generation && !auth.endingSession

function clearForm() {
  password.value = code.value = passwordError.value = codeError.value = message.value = ''
}

function finish(result, note = '') {
  clearTimeout(timer)
  clearForm()
  overview.value = null
  state.value = result
  message.value = note
  submitting.value = sending.value = false
  void auth.logout(null, false)
}

function tick() {
  clearTimeout(timer)
  if (document.hidden) return
  if (state.value === 'cooling') {
    const left = deadline.value - Date.now()
    if (left <= 0) {
      if (!busy.value) finish('expired')
      return
    }
    minutes.value = Math.max(1, Math.floor(left / 60000))
    timer = setTimeout(tick, Math.min(left, 60000))
  } else if (sentAt.value) {
    countdown.value = Math.max(0, Math.ceil((sentAt.value + 60000 - Date.now()) / 1000))
    if (countdown.value) timer = setTimeout(tick, 1000)
  }
}

function invalidSession(unknown = false) {
  if (!unknown && (deadline.value || Date.parse(auth.closureDeadline)) <= Date.now()) finish('expired')
  else finish('login', unknown ? '请重新登录查看结果' : '登录已过期，请重新登录。')
}

function validOverview(data) {
  if (!data?.email_masked) return false
  if (data.state === 'cooling') return Number.isFinite(Date.parse(data.deadline))
  return data.state === 'open' && Array.isArray(data.accounts) && data.accounts.every(item => item?.name && item.game) &&
    [data.share_count, data.connection_count].every(count => Number.isInteger(count) && count >= 0)
}

async function load(recheck = false) {
  const generation = auth.sessionGeneration
  viewGeneration = generation
  checkingResult.value = recheck
  clearTimeout(timer)
  deadline.value = 0
  clearForm()
  state.value = 'loading'
  try {
    const data = await getClosure(recheck)
    if (!current(generation)) return
    if (!validOverview(data)) throw new Error()
    const cooling = data.state === 'cooling'
    if (cooling && recheck) {
      deadline.value = Date.parse(data.deadline)
      return finish('submitted')
    }
    overview.value = data
    auth.setClosure(cooling ? data.deadline : '')
    deadline.value = cooling ? Date.parse(data.deadline) : 0
    state.value = cooling ? 'cooling' : data.blocked_reason === 'admin_role' ? 'blocked' : 'impact'
    if (recheck && !cooling) message.value = '暂未查到注销申请，请核对后再试。'
    tick()
  } catch (error) {
    if (!current(generation)) return
    if (error.status === 401) return invalidSession(recheck)
    state.value = 'error'
    message.value = recheck ? '暂时无法确认注销结果，请联网后重试。' : '暂时无法读取注销状态，请联网后重试。'
  }
}

function back() {
  clearForm()
  state.value = 'impact'
}

async function verify() {
  state.value = 'verify'
  message.value = ''
  await nextTick()
  document.getElementById('closure-password')?.focus()
}

function blocked(error) {
  if (error.payload?.data?.blocked_reason !== 'admin_role') return false
  clearForm()
  state.value = 'blocked'
  return true
}

async function sendCode() {
  if (busy.value || countdown.value) return
  const generation = auth.sessionGeneration
  sending.value = true
  codeError.value = message.value = ''
  try {
    await sendClosureCode()
    if (!current(generation)) return
    sentAt.value = Date.now()
    tick()
  } catch (error) {
    if (!current(generation) || blocked(error)) return
    if (error.code === 'account_closing') {
      await load()
      return
    }
    if (error.status === 401) return invalidSession()
    if (error.code === 'closure_mail_unavailable') codeError.value = '注销邮件暂未开通，请联系站务。'
    else codeError.value = error.status === 429 ? '发送太频繁，请稍后再试。' : '验证码未能发送，请稍后重试。'
  } finally {
    if (current(generation)) sending.value = false
  }
}

async function submit() {
  if (busy.value || state.value !== 'verify') return
  passwordError.value = password.value ? '' : '请输入登录密码'
  codeError.value = code.value.length === 6 ? '' : '请输入六位验证码'
  if (passwordError.value || codeError.value) return
  const generation = auth.sessionGeneration
  submitting.value = true
  message.value = ''
  try {
    const result = await submitClosure(password.value, code.value)
    if (!current(generation)) return
    if (result?.state !== 'cooling' || !Number.isFinite(Date.parse(result.deadline))) throw new Error()
    deadline.value = Date.parse(result.deadline)
    finish('submitted')
  } catch (error) {
    if (!current(generation) || blocked(error)) return
    if (!error.status || error.status === 200 || error.status >= 500 || error.code === 'account_closing') await load(true)
    else if (error.status === 429) message.value = '尝试次数较多，请稍后再试。'
    else if (error.message?.includes('密码')) passwordError.value = '密码不正确，请重新输入'
    else if (error.message?.includes('验证码')) codeError.value = '验证码错误或已过期，请核对或重新获取'
    else if (error.status === 401) invalidSession(true)
    else message.value = '暂时无法提交，请稍后再试。'
  } finally {
    if (current(generation)) submitting.value = false
  }
}

async function cancel() {
  if (busy.value || state.value !== 'cooling') return
  const generation = auth.sessionGeneration
  submitting.value = true
  message.value = ''
  try {
    const result = await cancelClosure()
    if (!current(generation)) return
    if (result?.state !== 'open') throw new Error()
    clearTimeout(timer)
    auth.setClosure('')
    submitting.value = false
    state.value = 'loading'
    const failure = await router.replace({ path: '/user/profile', state: { closureCancelled: true } })
    if (failure && current(generation)) await load()
  } catch (error) {
    if (!current(generation)) return
    submitting.value = false
    if (state.value === 'loading') return load()
    if (error.status === 401) return invalidSession()
    message.value = '暂时无法确认撤销结果，请稍后重试。'
    tick()
  }
}

async function logout() {
  if (busy.value) return
  const token = auth.accessToken
  try {
    await auth.logout('/login?loggedOut=1')
  } catch {
    if (alive && auth.accessToken === token) {
      message.value = '退出登录失败，请联网后重试。'
      tick()
    }
  }
}

onBeforeRouteLeave(() => !submitting.value)
watch(() => auth.isClosing, closing => {
  if (!current(viewGeneration) || !auth.accessToken || busy.value || state.value === 'loading') return
  if ((!closing && state.value === 'cooling') || (closing && auth.closurePending)) void load()
}, { flush: 'sync' })
watch(() => auth.sessionGeneration, () => {
  if (auth.endingSession || (!auth.accessToken && ['expired', 'submitted', 'login'].includes(state.value))) return
  clearTimeout(timer)
  submitting.value = sending.value = false
  sentAt.value = countdown.value = 0
  overview.value = null
  if (!auth.accessToken) {
    clearForm()
    state.value = 'login'
    return
  }
  void load()
})
onMounted(() => {
  document.addEventListener('visibilitychange', tick)
  void load()
})
onBeforeUnmount(() => {
  alive = false
  clearTimeout(timer)
  document.removeEventListener('visibilitychange', tick)
})
</script>

<style scoped>
.btn-main:focus-visible, .code-btn:focus-visible, .back button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; border-radius: 8px; }
.back button { padding: 0; background: transparent; border: 0; font: inherit; cursor: pointer; }
.btn-main:disabled, .back button:disabled { opacity: .6; cursor: default; }
.back { position: absolute; top: 14px; left: 38px; margin: 0; font-size: 13px; }
.back a, .back button { display: inline-flex; align-items: center; gap: 4px; min-height: var(--control-h-sm); color: var(--ink-60); font-weight: 600; text-decoration: none; }
.closure-body { display: flex; flex-direction: column; gap: 20px; }
.closure-body.has-back { margin-top: 20px; }

.closure-lead strong { display: block; font: 900 24px/1.35 var(--font-s); letter-spacing: .02em; color: var(--theme-danger-text, var(--rouge)); }
.closure-lead.is-plain strong { color: var(--ink); }
.closure-lead p { margin: 6px 0 0; font-size: 14px; line-height: 1.6; color: var(--ink); }

.closure-facts { margin: 0; border-top: 1px solid var(--line); }
.closure-facts > div { display: grid; grid-template-columns: 64px minmax(0, 1fr); gap: 12px; padding: 14px 0; border-bottom: 1px solid var(--line); font-size: 14px; line-height: 1.6; }
.closure-facts dt { color: var(--ink-60); }
.closure-facts dd { margin: 0; color: var(--ink); font-weight: 600; }
.closure-facts dd p { margin: 4px 0 0; font-size: 13px; font-weight: 400; color: var(--ink-60); }
.account-chips { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
.account-chips li { display: inline-flex; align-items: center; gap: 6px; max-width: 100%; padding: 2px 10px; border-radius: 6px; background: var(--cream); border: 1px solid var(--line); font-size: 13px; overflow-wrap: anywhere; }
.account-chips span { flex: none; font-size: 12px; font-weight: 400; color: var(--ink-60); }

.closure-actions { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
.closure-actions.is-stack { grid-template-columns: minmax(0, 1fr); }
.btn-main { min-height: 46px; padding: 0 16px; border-radius: 999px; border: 1px solid transparent; font: 800 15px/1 var(--font-b); cursor: pointer; }
.btn-main.is-solid { background: var(--tea); color: var(--on-strong); }
.btn-main.is-quiet { background: transparent; border-color: var(--line); color: var(--ink); }
.btn-main.is-danger-line { background: transparent; border-color: var(--theme-danger-line, rgba(166,81,74,.4)); color: var(--theme-danger-text, var(--rouge)); }
.btn-main.is-danger { margin-top: 4px; background: var(--rouge); color: var(--on-strong); }

/* 表单字段沿用登录页 */
.field label { display: block; margin-bottom: 6px; font-size: 13px; font-weight: 700; color: var(--ink-60); }
.input-wrap { display: flex; align-items: center; flex: 1; min-width: 0; background: var(--cream); border: 1.5px solid var(--line); border-radius: 12px; }
.input-wrap:focus-within { border-color: var(--yellow-deep); box-shadow: 0 0 0 3px rgba(var(--theme-shadow-rgb, 239, 210, 142), .35); }
.field :deep(.input-wrap input) { min-height: 0; height: 41px; padding-block: 0; }
.field :deep(.input-wrap) { box-sizing: border-box; min-height: 44px; }
.input-wrap input { width: 100%; border: 0; outline: 0; background: transparent; padding: 0 14px; font: 400 14px var(--font-b); color: var(--ink); }
.input-wrap input::placeholder { color: var(--ink-35); }
.split-row { display: flex; align-items: center; gap: 10px; }
.code-btn { flex: none; min-width: 104px; height: 44px; padding: 0 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); color: var(--ink); font: 700 13px/1 var(--font-b); cursor: pointer; }
.code-btn:disabled { opacity: .6; cursor: default; }
.field-err { margin: 6px 0 0; font-size: 13px; font-weight: 600; color: var(--theme-danger-text, var(--rouge)); }
.field-note { margin: 6px 0 0; font-size: 13px; color: var(--ink-60); }

/* 截止时间是这一页唯一的视觉重点 */
.closure-clock { text-align: center; }
.closure-clock p { margin: 0; }
.clock-label { font-size: 14px; color: var(--ink-60); }
.clock-value { margin-top: 8px !important; font: 900 22px/1.3 var(--font-s); color: var(--ink); }
.clock-value b { font: 800 46px/1 var(--font-d); }
.clock-value.is-date { font-size: 30px; letter-spacing: .02em; }
.clock-date { margin-top: 8px !important; font-size: 14px; color: var(--ink); }
.closure-note { margin: 0; font-size: 14px; line-height: 1.7; color: var(--ink); text-align: center; text-wrap: pretty; }

@media (max-width: 767px) {
  .back { left: 22px; }
  .closure-body { gap: 16px; }
  .closure-facts > div { padding: 12px 0; }
  .split-row .input-wrap input { font-size: 16px; }
  .auth-form.has-back { margin-top: 28px; }
}

</style>
