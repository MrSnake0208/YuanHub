<template>
  <AuthLayout class="register-page" title="创建账号" sub="创建本站账号 · 注册不占用内测名额">
    <p class="back-row">
      <router-link :to="authDestination('/login')"><ArrowLeft :size="15" aria-hidden="true" />返回登录</router-link>
    </p>
    <form ref="registerForm" class="reg-form" novalidate @submit.prevent="onSubmit" @input="clearValidationHint">
      <div class="field">
        <label for="register-email">邮箱 <em>*</em></label>
        <div class="input-slot" :class="{ 'is-invalid': errors.email, 'is-disabled': locked }">
          <input id="register-email" v-model.trim="form.email" class="field-unstyled" name="email" type="email"
            autocomplete="email" spellcheck="false" placeholder="you@example.com" :disabled="locked || sending"
            :aria-invalid="!!errors.email" aria-describedby="email-note" @input="errors.email = codeMsg = ''"
            @blur="form.email && !errors.email && validateField('email')" />
          <span class="slot-divider" aria-hidden="true" />
          <button type="button" class="slot-action code-btn" :class="{ 'is-busy': sending }" :aria-busy="sending"
            :disabled="locked || sending || countdown > 0 || !noticeReady" @click="sendCode">
            <span class="btn-label">{{ countdown > 0 ? countdown + 's 后重发' : '获取验证码' }}</span>
            <Loader2 v-if="sending" :size="16" class="btn-spinner" aria-hidden="true" />
          </button>
        </div>
        <p id="email-note" :class="errors.email ? 'field-error' : 'field-hint'" :role="errors.email ? 'alert' : 'status'">{{ errors.email || codeMsg }}</p>
      </div>
      <div class="field">
        <label for="register-code">验证码 <em>*</em></label>
        <input id="register-code" :value="form.registrationToken" class="code-input" name="code" type="text"
          autocomplete="one-time-code" autocapitalize="characters" spellcheck="false"
          placeholder="6 位字母或数字验证码" :disabled="locked" :aria-invalid="!!errors.registrationToken"
          aria-describedby="code-error" @input="onCodeInput"
          @blur="form.registrationToken && !errors.registrationToken && validateField('registrationToken')" />
        <p id="code-error" class="field-error" role="alert">{{ errors.registrationToken }}</p>
      </div>
      <div class="field">
        <label for="register-username">用户名 <em>*</em></label>
        <input id="register-username" v-model.trim="form.userName" name="username" type="text" autocomplete="username"
          spellcheck="false" placeholder="4~24 位字符" :disabled="locked" :aria-invalid="!!errors.userName"
          aria-describedby="username-error" @input="errors.userName = ''" @blur="form.userName && validateField('userName')" />
        <p id="username-error" class="field-error" role="alert">{{ errors.userName }}</p>
      </div>
      <div v-for="field in passwords" :key="field.key" class="field">
        <label :for="'register-' + field.key">{{ field.label }} <em>*</em></label>
        <div class="input-slot" :class="{ 'is-invalid': errors[field.key], 'is-disabled': locked }">
          <input :id="'register-' + field.key" v-model="form[field.key]" class="field-unstyled" :name="field.name"
            :type="field.visible ? 'text' : 'password'" autocomplete="new-password" :placeholder="field.placeholder"
            :disabled="locked" :aria-invalid="!!errors[field.key]" :aria-describedby="field.key + '-error'"
            @input="errors[field.key] = errors.confirm = ''" @blur="form[field.key] && validateField(field.key)" />
          <button type="button" class="slot-action is-quiet visibility-toggle" :disabled="locked"
            :aria-label="field.visible ? '隐藏密码' : '显示密码'" :aria-pressed="field.visible" @click="field.visible = !field.visible">
            {{ field.visible ? '隐藏' : '显示' }}
          </button>
        </div>
        <p :id="field.key + '-error'" class="field-error" role="alert">{{ errors[field.key] }}</p>
      </div>

      <div v-if="noticeError" class="uncertain-alert" role="alert">
        {{ noticeError }} <button type="button" class="slot-action" @click="notice.load">重试</button>
      </div>
      <div v-else-if="!noticeReady" class="skeleton-inline">
        <span class="sr-only skeleton-status" role="status">正在核对注册说明…</span>
        <span class="skeleton-fill skeleton-control" aria-hidden="true" />
      </div>
      <div v-else-if="docs.enabled" class="agree-wrap">
        <label class="agree-label">
          <input id="registration-terms" v-model="accepted" type="checkbox" :disabled="locked || sending"
            :aria-invalid="!!agreeError" aria-describedby="agree-error" @change="agreeError = ''; clearValidationHint()" />
          <span>我已满 18 周岁，并同意
            <a :href="documentLink('S', docs.terms.id)" target="_blank" rel="noopener noreferrer">《用户服务协议》</a>
            和 <a :href="documentLink('P', docs.privacy.id)" target="_blank" rel="noopener noreferrer">《隐私政策》</a>
          </span>
        </label>
        <p id="agree-error" class="agree-err" role="alert">{{ agreeError }}</p>
      </div>
      <div v-if="uncertain" class="uncertain-alert" role="alert">
        <AlertTriangle :size="16" aria-hidden="true" />
        <span>{{ serverMsg }}</span>
      </div>
      <button class="btn-submit" :type="uncertain ? 'button' : 'submit'" @click="uncertain && checkRegistration()" :disabled="loading || sending || (!uncertain && !noticeReady)"
        :class="{ 'is-busy': loading }" :aria-busy="loading">
        <span class="btn-label">{{ uncertain ? '核对本次注册结果' : '注 册' }}</span>
        <Loader2 v-if="loading" :size="16" class="btn-spinner" aria-hidden="true" />
      </button>
      <p v-if="serverMsg && !uncertain" class="field-error" role="alert">{{ serverMsg }}</p>
    </form>
    <p class="auth-switch">已有账号？<router-link :to="authDestination('/login')"><b>直接登录</b></router-link></p>
    <section class="reg-notes" aria-label="注册前请注意">
      <h2>注册前请注意</h2>
      <ul>
        <li>本站账号仅用于保存你的游戏养成记录，与游戏官方账号无关，请勿使用与其他重要账号相同的密码。</li>
        <li>邮箱和用户名仅用于登录与找回账号，不用于营销推广；注册不占用内测名额。</li>
        <li>提交后将按当前《用户服务协议》与《隐私政策》提供服务，可随时在个人中心查看或撤回。</li>
      </ul>
      <details class="beta-info">
        <summary>查看内测开放状态与参与方式</summary>
        <BetaNotice />
      </details>
    </section>
  </AuthLayout>
</template>

<script setup>
import { AlertTriangle, ArrowLeft, Loader2 } from '@lucide/vue'
import { computed, nextTick, onUnmounted, reactive, ref } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import BetaNotice from '../../components/beta/BetaNotice.vue'
import AuthLayout from '../../components/AuthLayout.vue'
import { safeBetaRedirect } from '../../utils/betaAccess.js'
import { documentLink } from '../../api/consent.js'
import { useRegistrationNotice } from '../../composables/useRegistrationNotice.js'
import { sendRegistrationToken, register } from '@/api/user.js'

const router = useRouter()
const route = useRoute()
function authDestination(path) { return { path, query: { redirect: safeBetaRedirect(route.query.redirect) } } }
const loading = ref(false)
const sending = ref(false)
const serverMsg = ref('')
const registerForm = ref(null)
const validationHint = '请先修正上方标红项'
const codeMsg = ref('')
const agreeError = ref('')
const passwords = reactive([
  { key: 'password', name: 'password', label: '密码', placeholder: '8~32 位', visible: false },
  { key: 'confirm', name: 'confirm-password', label: '确认密码', placeholder: '再次输入密码', visible: false }
])
const countdown = ref(0)
let timer = null

const form = reactive({ email: '', userName: '', registrationToken: '', password: '', confirm: '' })
const errors = reactive({ email: '', userName: '', registrationToken: '', password: '', confirm: '' })

const notice = useRegistrationNotice(() => form.email, () => {
  clearTimer()
  form.registrationToken = errors.registrationToken = codeMsg.value = agreeError.value = ''
  countdown.value = 0
})
const { docs, accepted, generation, error: noticeError, ready: noticeReady, uncertain } = notice

const emailRe = /^[^\s@]+@[^\s@]+\.[^\s@]+$/
const locked = computed(() => loading.value || uncertain.value)

function startCountdown() {
  countdown.value = 60
  timer = setInterval(() => {
    countdown.value--
    if (countdown.value <= 0) clearInterval(timer)
  }, 1000)
}
function clearTimer() { if (timer) { clearInterval(timer); timer = null } }
onUnmounted(clearTimer)

function clearValidationHint() {
  if (!uncertain.value && serverMsg.value === validationHint) serverMsg.value = ''
}

async function focusError(selector = 'input[aria-invalid="true"]') {
  await nextTick()
  const el = registerForm.value?.querySelector(selector)
  el?.scrollIntoView?.({ behavior: 'smooth', block: 'center' })
  el?.focus?.()
}

function onCodeInput({ target }) {
  form.registrationToken = target.value = target.value.replace(/\s+/g, '').toUpperCase().slice(0, 6)
  errors.registrationToken = ''
}

async function sendCode() {
  if (sending.value || loading.value || countdown.value || uncertain.value) return
  codeMsg.value = ''
  serverMsg.value = ''
  validateField('email')
  if (!form.email) errors.email = '请先输入邮箱'
  if (errors.email) return focusError('#register-email')
  // 发码前须先完成年龄与协议声明，未勾选时就近提示，不发请求。
  if (docs.value?.enabled && !accepted.value) {
    agreeError.value = '请先勾选确认已满 18 周岁并同意协议，再获取验证码'
    return focusError('#registration-terms')
  }
  sending.value = true
  let confirmation
  try {
    confirmation = await notice.command(false)
    await sendRegistrationToken({ email: form.email, ...(confirmation ? { confirmation } : {}) })
    if (!notice.delivered(confirmation)) return
    form.registrationToken = errors.registrationToken = ''
    codeMsg.value = '若邮箱可用于注册，请查收 6 位验证码（10 分钟内有效）。'
    startCountdown()
  } catch (e) {
    if (e?.code === 'registration_precondition_missing' && confirmation?.adult === false) {
      codeMsg.value = '请先勾选下方年龄与协议声明，再获取验证码。'
      return
    }
    notice.failed(e)
    errors.email = (e && e.message) || '发送失败，请稍后再试'
  } finally {
    sending.value = false
  }
}

function validateField(key) {
  const value = form[key]
  errors[key] = ''
  if (key === 'email') {
    if (!value) errors.email = '请输入邮箱'
    else if (!emailRe.test(value)) errors.email = '邮箱格式不正确'
  } else if (key === 'registrationToken') {
    if (!/^[A-Z0-9]{6}$/.test(value)) errors.registrationToken = '请输入 6 位字母或数字验证码'
  } else if (key === 'userName') {
    if (!value) errors.userName = '请输入用户名'
    else if (value.length < 4 || value.length > 24) errors.userName = '用户名长度需在 4~24 位之间'
  } else if (key === 'password') {
    if (!value) errors.password = '请输入密码'
    else if (value.length < 8 || value.length > 32) errors.password = '密码长度需在 8~32 位之间'
  } else if (key === 'confirm') {
    if (!value) errors.confirm = '请再次输入密码'
    else if (value !== form.password) errors.confirm = '两次输入的密码不一致'
  }
}

function validate() {
  Object.keys(errors).forEach(validateField)
  if (!errors.registrationToken && docs.value?.enabled && !generation.value) errors.registrationToken = '请先获取本次验证码'
  agreeError.value = docs.value?.enabled && !accepted.value ? '请先勾选确认已满 18 周岁并同意协议' : ''
  return !agreeError.value && !Object.values(errors).some(Boolean)
}

function registered() {
  clearTimer()
  router.push({ ...authDestination('/login'), query: { ...authDestination('/login').query, registered: '1' } })
}
async function checkRegistration() {
  if (loading.value) return
  loading.value = true
  try {
    if (await notice.checkResult()) registered()
    else serverMsg.value = '尚未确认注册完成，请稍后核对或通过页面底部联系方式咨询。'
  } catch { serverMsg.value = '暂时查不到结果，请稍后再试。' }
  finally { loading.value = false }
}
async function onSubmit() {
  if (uncertain.value) return
  if (loading.value || sending.value || !noticeReady.value) return
  serverMsg.value = ''
  if (!validate()) {
    serverMsg.value = validationHint
    return focusError()
  }
  loading.value = true
  let submitted = false
  try {
    const confirmation = await notice.command(true)
    submitted = true
    await register({
      ...(confirmation ? { confirmation } : {}),
      email: form.email,
      userName: form.userName,
      password: form.password,
      registrationToken: form.registrationToken
    })
    registered()
  } catch (e) {
    notice.failed(e, submitted)
    serverMsg.value = uncertain.value ? '网络中断，尚未确认本次注册是否成功。请先核对结果，无需重复提交。' : (e && e.message) || '注册失败，请稍后再试'
  } finally {
    loading.value = false
  }
}
</script>

<style scoped>
.back-row { margin: 0 0 18px; }
.back-row a { display: inline-flex; align-items: center; gap: 5px; min-height: var(--control-h-sm); font-size: 13px; font-weight: 600; color: var(--ink-60); text-decoration: none; }
@media (hover: hover) and (pointer: fine) {
  .back-row a:hover { color: var(--ink); }
}

.reg-form { display: flex; flex-direction: column; gap: 0; }

.field { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
.field > label { font-size: 13px; font-weight: 700; color: var(--ink-60); }
.field > label em { font-style: normal; color: var(--theme-danger-text, var(--rouge)); }
.field > input { width: 100%; background-color: var(--field-bg-form); }

.code-input { font-family: var(--font-d); letter-spacing: 0.1em; }
.code-input::placeholder { font-family: var(--font-b); letter-spacing: 0; }

/* 组合输入框（邮箱+发送验证码 / 密码+显示隐藏），与 form-controls 外壳完全同规 */
.input-slot { display: flex; align-items: center; min-height: var(--control-h); border: 1px solid var(--field-line); border-radius: var(--field-radius); background: var(--field-bg-form); transition: border-color .16s ease, box-shadow .16s ease, background-color .16s ease; }
@media (hover: hover) and (pointer: fine) {
  .input-slot:hover:not(.is-disabled) { border-color: var(--field-line-hover); }
}
.input-slot:focus-within:not(.is-disabled) { border-color: var(--field-focus); background: var(--field-bg-focus); box-shadow: 0 0 0 3px var(--field-ring); }
.input-slot.is-invalid { border-color: var(--field-danger-line); }
.input-slot.is-invalid:focus-within { box-shadow: 0 0 0 3px var(--theme-danger-wash, rgba(166, 81, 74, .14)); }
.input-slot.is-disabled { background: var(--field-bg-disabled); color: var(--ink-35); }

.input-slot input { flex: 1; min-width: 0; min-height: calc(var(--control-h) - 2px); padding: 0 12px; border: 0; outline: 0; background: transparent; color: var(--ink); font: inherit; font-size: 14px; }
.input-slot input::placeholder { color: var(--ink-35); }
.input-slot input:disabled { color: var(--ink-35); cursor: not-allowed; }

.slot-divider { width: 1px; height: 18px; background: var(--field-line); flex: none; }

.slot-action { flex: none; min-height: calc(var(--control-h) - 2px); padding: 0 12px; border: 0; background: transparent; color: var(--theme-strong-text, var(--tea)); font: 700 13px/1 var(--font-b); font-variant-numeric: tabular-nums; cursor: pointer; white-space: nowrap; transition: color .16s ease; }
.slot-action.is-quiet { color: var(--ink-60); font-weight: 600; }
@media (hover: hover) and (pointer: fine) {
  .slot-action:hover:not(:disabled) { color: var(--theme-accent-text, var(--accent)); }
}
.slot-action:disabled { color: var(--ink-35); cursor: default; }
.slot-action:focus-visible { outline: 2px solid var(--field-focus); outline-offset: -3px; border-radius: 6px; }

.field-hint { margin: 0; font-size: 12.5px; line-height: 1.5; color: var(--ink-60); }
.field-error { margin: 0; font-size: 12.5px; line-height: 1.5; color: var(--field-danger); }

/* 合并后的协议勾选框 */
.agree-wrap { margin-top: 2px; }
.agree-label { display: flex; align-items: flex-start; gap: 10px; font-size: 13.5px; line-height: 1.55; color: var(--ink); cursor: pointer; }
.agree-label input[type="checkbox"] { margin-top: 2px; }
.agree-label a { color: var(--theme-strong-text, var(--tea)); text-decoration: underline; text-underline-offset: 3px; }
.agree-err { margin: 5px 0 0 28px; font-size: 12.5px; line-height: 1.5; color: var(--field-danger); }

.uncertain-alert { display: flex; align-items: flex-start; gap: 8px; padding: 10px 12px; border: 1px solid var(--theme-danger-line, rgba(166, 81, 74, .35)); border-radius: 8px; background: var(--theme-danger-wash, rgba(166, 81, 74, .06)); color: var(--theme-danger-text, var(--rouge)); font-size: 13px; line-height: 1.55; }
.uncertain-alert svg { flex: none; margin-top: 2px; }

.btn-submit { display: inline-flex; align-items: center; justify-content: center; gap: 8px; width: 100%; min-height: 42px; margin-top: 2px; padding: 0 18px; border: 1px solid var(--tea); border-radius: 10px; background: var(--tea); color: var(--on-strong); font: 800 15px/1 var(--font-b); letter-spacing: 0.08em; cursor: pointer; transition: background-color .18s ease, border-color .18s ease, opacity .18s ease; }
@media (hover: hover) and (pointer: fine) {
  .btn-submit:hover:not(:disabled) { border-color: var(--accent); background: var(--accent); color: var(--on-strong); }
}
.btn-submit:disabled { opacity: .55; cursor: not-allowed; }

.auth-switch { margin: 18px 0 0; text-align: center; font-size: 13.5px; color: var(--ink-60); }
.register-page .auth-switch a { display: inline-flex; color: var(--ink); text-decoration: none; }
.auth-switch a b { border-bottom: 1.5px solid var(--yellow-deep); }
@media (hover: hover) and (pointer: fine) {
  .auth-switch a:hover b { color: var(--theme-accent-text, var(--accent)); border-bottom-color: var(--theme-accent-text, var(--accent)); }
}

/* 表单下方：注册前请注意 */
.reg-notes { margin-top: 20px; padding-top: 16px; border-top: 1px dashed var(--line); }
.reg-notes h2 { margin: 0 0 8px; font-size: 13px; font-weight: 700; color: var(--ink-60); }
.reg-notes ul { margin: 0; padding-left: 16px; display: grid; gap: 6px; font-size: 12.5px; line-height: 1.65; color: var(--ink-60); }


.register-page :deep(.auth-head .brand-mark) { width: 32px; height: 32px; }
.register-page :deep(.auth-head .auth-title) { margin-top: 16px; letter-spacing: .08em; }
.register-page :deep(.auth-head .auth-sub) { margin-top: 8px; }
.register-page :deep(.auth-sec) { max-width: 460px; margin-inline: auto; }
.register-page :deep(.auth-card) { box-shadow: none; }
.beta-info summary { cursor: pointer; margin-top: 8px; font-size: 12.5px; color: var(--theme-strong-text, var(--tea)); text-underline-offset: 3px; }
.code-btn { min-width: calc(5em + 24px); }
.field > p, .agree-err { min-height: 16px; line-height: 16px; overflow-wrap: anywhere; }
.field > p { margin-top: -5px; }
.agree-label input[aria-invalid="true"] { border-color: var(--field-danger-line); }
.agree-err { margin-block: 1px 0; }
.uncertain-alert, .skeleton-inline { margin-bottom: 14px; }
.reg-form > .field-error { margin-top: 6px; }
.field-hint:empty, .field-error:empty, .agree-err:empty { visibility: hidden; }
</style>
<style scoped src="./registerPageDesktop.css"></style>
<style scoped src="./registerPageMobile.css"></style>
