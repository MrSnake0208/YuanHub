<template>
  <section v-if="info && docs?.enabled !== false" id="account-choices" class="choice-card" aria-labelledby="choice-heading">
    <div v-if="info.error" class="choice-bar" role="alert">
      <h2 id="choice-heading" class="choice-title">说明与选择</h2>
      暂时无法确认当前版本
      <button class="btn-line" type="button" :disabled="busy" @click="reload">重试</button>
    </div>
    <template v-else-if="state">
      <div class="choice-bar">
        <div class="choice-main">
          <h2 id="choice-heading" class="choice-title">说明与选择</h2>
          <span class="choice-sep" aria-hidden="true" />
          <span class="choice-status" :class="'is-' + statusTone">
            <span class="status-dot" aria-hidden="true" />
            <span>{{ statusLabel }}</span>
          </span>
          <span class="choice-dot" aria-hidden="true">·</span>
          <nav class="choice-links" aria-label="协议与联系">
            <a :href="documentLink('S', docs.terms.id)" target="_blank" rel="noopener noreferrer">用户服务协议</a>
            <span class="link-slash" aria-hidden="true">/</span>
            <a :href="documentLink('P', docs.privacy.id)" target="_blank" rel="noopener noreferrer">隐私政策</a>
            <span v-if="group || email" class="link-slash" aria-hidden="true">/</span>
            <span v-if="group">联系站务　QQ 群 <strong>{{ group }}</strong>，入群后请私聊管理员</span>
            <a v-else-if="email" :href="'mailto:' + email">联系站务</a>
          </nav>
        </div>

        <div v-if="menuItems.length" ref="menu" class="choice-more">
          <button
            type="button"
            ref="trigger" class="more-btn" aria-label="更多协议操作" :disabled="busy"
            aria-haspopup="menu"
            :aria-expanded="expanded"
            @click="toggleMenu"
          >
            <MoreHorizontal :size="16" aria-hidden="true" />
            <span>更多</span>
          </button>

          <div v-if="expanded" class="more-menu" :class="{ above }" @keydown="move" role="menu" aria-label="更多协议操作">
            <template v-for="(item, idx) in menuItems" :key="item.key">
              <div v-if="item.dividerBefore && idx > 0" class="menu-divider" role="separator" />
              <button
                type="button"
                class="menu-item"
                :class="{ 'is-danger': item.danger }"
                role="menuitem"
                @click="stop(item.key)"
              >
                {{ item.label }}
              </button>
            </template>
          </div>
        </div>
      </div>

      <div v-if="needsConfirmation" class="choice-action-bar" :class="{ 'is-danger': state.restricted }">
        <p class="action-copy">{{ actionText }}</p>
        <button class="btn-solid" type="button" :disabled="busy" @click="reviewNotice(false)">
          {{ noticeOnly ? '查看用途更新' : state.restricted ? '重新确认协议' : '查看并确认' }}
        </button>
      </div>
      <div v-else-if="privacyChanged" class="choice-action-bar">
        <p class="action-copy">隐私政策已更新，现有选择保持不变。</p>
        <a :href="documentLink('P', docs.privacy.id)" class="inline-ext" target="_blank" rel="noopener noreferrer">查看隐私政策</a>
      </div>
      <div v-if="canPreview" class="choice-action-bar">
        <p class="action-copy">新版《用户服务协议》将于 {{ date(docs.upcoming.effective_at) }} 生效，可提前查看并接受。</p>
        <button class="btn-solid" type="button" :disabled="busy" @click="reviewNotice(true)">查看预告版本</button>
      </div>
      <div v-if="message" class="choice-action-bar" role="alert">
        <p class="action-copy">{{ message }}</p>
        <button class="btn-line" type="button" :disabled="busy" @click="reload">重试</button>
      </div>

      <Teleport to="body">
        <div v-if="editing" class="dlg-mask">
          <form ref="panel" class="dlg-box" role="dialog" aria-modal="true" aria-labelledby="choices-dlg-title"
            tabindex="-1" :aria-busy="busy" @submit.prevent="confirm">
            <header class="dlg-head">
              <span id="choices-dlg-title" class="dlg-title">
                <span class="dlg-ic ic-info" aria-hidden="true"><ShieldCheck :size="18" :stroke-width="2.2" /></span>
                {{ upcoming ? '查看预告版本' : noticeOnly ? '用途说明更新' : state.restricted ? '重新确认协议' : '核对并确认使用条件' }}
              </span>
              <button type="button" class="dlg-close" aria-label="关闭" :disabled="saving" @click="reset"><X :size="18" /></button>
            </header>
            <div class="dlg-body">
              <div class="summary-block">
                <template v-if="!noticeOnly">
                  <div class="summary-item">
                    <div class="summary-row">
                      <strong>{{ upcoming ? '预告版用户服务协议' : '用户服务协议' }}</strong>
                      <a :href="documentLink('S', terms.id)" class="inline-ext" target="_blank" rel="noopener noreferrer">
                        查看完整协议<ExternalLink :size="12" aria-hidden="true" />
                      </a>
                    </div>
                    <p v-if="upcoming" class="effective-note">将于 {{ date(terms.effective_at) }} 生效</p>
                    <p>{{ terms.summary }}</p>
                  </div>
                  <div class="summary-divider" />
                </template>
                <div class="summary-item">
                  <div class="summary-row">
                    <strong>{{ noticeOnly ? '用途说明更新' : '数据使用说明' }}</strong>
                    <a :href="documentLink('P', docs.privacy.id)" class="inline-ext" target="_blank" rel="noopener noreferrer">
                      查看完整隐私政策<ExternalLink :size="12" aria-hidden="true" />
                    </a>
                  </div>
                  <p>{{ docs.privacy.summary }}</p>
                </div>
              </div>
              <p v-if="noticeOnly" class="dlg-hint">本次仅更新说明内容，你的原有权限和设置保持不变。</p>
              <div v-else class="check-group">
                <label v-if="needsAge" class="yh-check">
                  <input v-model="adult" type="checkbox" :disabled="saving">我已满 18 周岁
                </label>
                <label v-if="needsTerms" class="yh-check">
                  <input v-model="accept" type="checkbox" :disabled="saving">
                  {{ upcoming ? '我提前接受此版《用户服务协议》' : '我接受此版《用户服务协议》' }}
                </label>
              </div>
            </div>
            <footer class="dlg-foot">
              <button ref="cancel" type="button" class="btn-line" :disabled="saving" @click="reset">{{ noticeOnly ? '关闭' : '稍后处理' }}</button>
              <button class="btn-solid" type="submit" :class="{ 'is-busy': saving }" :disabled="busy || !ready">
                <span class="btn-label">{{ upcoming ? '提前接受此版本' : noticeOnly ? '已知晓并继续' : '确认本次选择' }}</span>
                <Loader2 v-if="saving" class="btn-spinner" :size="16" aria-hidden="true" />
              </button>
            </footer>
          </form>
        </div>
      </Teleport>
    </template>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { ExternalLink, Loader2, MoreHorizontal, ShieldCheck, X } from '@lucide/vue'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useAccountActions } from '../../composables/useAccountActions.js'
import { auth } from '../../store/auth.js'
import { accountChoices, refreshChoices } from '../../store/accountChoices.js'
import { startNotice, displayNotice, verifyNotice, documentLink, decide } from '../../api/consent.js'
import { dialog } from '../../utils/dialog.js'

const info = computed(() => accountChoices.value?.owner === auth.userInfo?.id ? accountChoices.value : null)
const docs = computed(() => info.value?.docs)
const group = computed(() => /^qq-group:([1-9][0-9]{4,10})$/.exec(docs.value?.contact)?.[1])
const email = computed(() => /^[a-zA-Z0-9._+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$/.exec(docs.value?.contact)?.[0])
const state = computed(() => info.value?.state)
const editing = ref(false), busy = ref(false), adult = ref(false), accept = ref(false), upcoming = ref(false)
const message = ref(''), receipt = ref(null), saving = ref(false)
const terms = computed(() => upcoming.value ? docs.value.upcoming : docs.value.terms)
const needsTerms = computed(() => upcoming.value || (!state.value.accepted && !state.value.continuing))
const needsAge = computed(() => state.value.needs_age ?? (!state.value.adult && !state.value.continuing))
const needsConfirmation = computed(() => state.value.restricted || needsAge.value || needsTerms.value || state.value.review.length)
const noticeOnly = computed(() => !state.value.restricted && !needsAge.value && !needsTerms.value && state.value.review.length > 0)
const ready = computed(() => !!receipt.value && (!needsAge.value || adult.value) && (!needsTerms.value || accept.value))
const purposes = { tools: '工具连接', sharing: '分享', feedbackDevice: '反馈附加信息' }
const review = computed(() => state.value.review.map(key => purposes[key] || '相关功能').join('、'))
const date = value => new Date(value).toLocaleString('zh-CN', { hour12: false })
const privacyChanged = computed(() => state.value.accepted && state.value.notice_version && state.value.notice_version !== docs.value.privacy.id)
const canPreview = computed(() => docs.value.upcoming && (state.value.accepted || state.value.continuing) &&
  !state.value.upcoming_accepted && !state.value.restricted && !needsAge.value)
const statusTone = computed(() => {
  if (state.value.restricted) return 'danger'
  return needsConfirmation.value && !noticeOnly.value ? 'accent' : 'ok'
})
const statusLabel = computed(() => {
  if (state.value.restricted) return '云端功能已暂停'
  if (needsAge.value) return '年龄声明待确认'
  if (!state.value.accepted && !state.value.continuing) return '新版协议待确认'
  const label = state.value.continuing ? '原账号可继续使用' : '已同意用户协议'
  return state.value.upcoming_accepted ? label + '（已提前接受新版）' : label
})
const actionText = computed(() => {
  if (state.value.restricted) return '普通云端功能、分享与工具调用已暂停，仍可停止连接和撤销分享。'
  if (noticeOnly.value) return review.value + '的用途说明已更新，查看后可按原权限继续使用。'
  if (needsAge.value) return '请核对年龄声明和当前使用条件。'
  return '《用户服务协议》已更新，确认后可继续使用云端功能。'
})
const menuItems = computed(() => {
  const items = []
  if (state.value.upcoming_accepted) items.push({ key: 'cancel_upcoming', label: '撤销提前接受' })
  if (state.value.adult) items.push({ key: 'underage', label: '更正年龄声明' })
  if (state.value.accepted) items.push({ key: 'withdraw', label: '撤回用户协议', danger: true, dividerBefore: true })
  return items
})
const { menu, trigger, expanded, above, toggleMenu, closeMenu, dismiss, move } = useAccountActions()
const panel = ref(null), cancel = ref(null)
useModalFocus(editing, panel, { initialFocus: () => cancel.value, onEscape: () => { if (!saving.value) reset() }, preventRestoreScroll: true })
useBodyScrollLock(editing)
let generation = 0
function reset() {
  generation++
  busy.value = editing.value = adult.value = accept.value = upcoming.value = false
  receipt.value = null
  dismiss()
  saving.value = false
  message.value = ''
}
watch([info, () => auth.accessToken, () => auth.endingSession], reset, { flush: 'sync' })
onBeforeUnmount(reset)
async function reload() {
  const call = generation
  busy.value = true
  await refreshChoices(auth)
  if (call === generation) reset()
}
async function reviewNotice(future) {
  if (busy.value) return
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
    if (call !== generation || document.hidden || !panel.value) throw new Error()
    const proof = await displayNotice(auth.accessToken, notice)
    if (call !== generation) return
    if (document.hidden || !proof?.receipt) throw new Error()
    receipt.value = proof
  } catch {
    if (call === generation) { reset(); message.value = '暂时无法核对当前版本，请重试。' }
  } finally { if (call === generation) busy.value = false }
}
async function submit(command) {
  if (busy.value || !state.value?.version) return
  const call = generation
  busy.value = saving.value = true
  try {
    const updated = await decide(auth.accessToken, state.value.version, command)
    if (call !== generation) return
    if (!updated?.version || !Array.isArray(updated.review)) throw new Error()
    accountChoices.value = { ...info.value, state: updated }
  } catch (error) {
    if (call !== generation) return
    reset()
    message.value = error?.status === 409 ? '版本或选择已变化，请重新核对。' : '还没确认是否保存，请重新查询。'
  } finally { if (call === generation) busy.value = false }
}
function confirm() {
  if (!ready.value) return
  if (noticeOnly.value) return submit({ action: 'notice_displayed', notice: receipt.value })
  return submit({
    action: upcoming.value ? 'accept_upcoming' : 'confirm', notice: receipt.value,
    ...(needsAge.value ? { adult: adult.value } : {}),
    ...(needsTerms.value ? { accept_terms: accept.value } : {})
  })
}
async function stop(action) {
  closeMenu()
  const call = generation
  const title = { withdraw: '撤回用户协议', underage: '更正为未满 18 周岁', cancel_upcoming: '撤销提前接受' }[action]
  const message = action === 'cancel_upcoming' ? '新版生效前可继续使用现有服务。' : '将暂停普通云端功能、分享与第三方调用。仍可停止连接、撤销分享，或联系站务取回资料。'
  if (await dialog.confirm({ title, message, confirmText: title, type: 'danger' }) && call === generation) await submit({ action })
}
</script>

<style scoped>
.choice-card { margin-top: 14px; scroll-margin-top: 80px; border: 1px solid var(--line); border-radius: 18px; background: var(--surface); color: var(--ink); }

.choice-bar { display: flex; align-items: center; justify-content: space-between; gap: 12px 16px; min-height: 58px; padding: 11px 20px; }

.choice-main { display: flex; align-items: center; flex-wrap: wrap; gap: 4px 10px; min-width: 0; font-size: 14px; line-height: 1.5; }

.choice-title { margin: 0; font-family: var(--font-s); font-size: 16px; font-weight: 800; color: var(--ink); white-space: nowrap; }

.choice-sep { width: 1px; height: 14px; background: var(--line); flex: none; }

.choice-status { display: inline-flex; align-items: center; gap: 7px; font-weight: 600; color: var(--ink); }

.status-dot { width: 7px; height: 7px; border-radius: 50%; flex: none; background: var(--theme-success-text, #257348); }
.choice-status.is-accent .status-dot { background: var(--theme-accent-text, var(--accent)); }
.choice-status.is-danger { color: var(--theme-danger-text, var(--rouge)); }
.choice-status.is-danger .status-dot { background: var(--theme-danger-text, var(--rouge)); }

.choice-dot { color: var(--ink-35); }

.choice-links { display: inline-flex; align-items: center; flex-wrap: wrap; gap: 2px 6px; font-size: 13.5px; }
.choice-links a { display: inline-flex; align-items: center; min-height: 28px; color: var(--ink-60); text-decoration: none; transition: color .16s ease; }
@media (hover: hover) and (pointer: fine) {
  .choice-links a:hover { color: var(--ink); text-decoration: underline; text-underline-offset: 3px; }
}
.link-slash { color: var(--ink-35); user-select: none; }

/* 右侧「更多」菜单 */
.choice-more { position: relative; flex: none; }

.more-btn { display: inline-flex; align-items: center; gap: 5px; min-height: var(--control-h-sm); padding: 0 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink-60); font: 600 13px/1 var(--font-b); cursor: pointer; white-space: nowrap; transition: border-color .16s ease, color .16s ease, background-color .16s ease; }
@media (hover: hover) and (pointer: fine) {
  .more-btn:hover { border-color: var(--field-line-hover); color: var(--ink); background: var(--cream); }
}
.more-btn[aria-expanded="true"] { border-color: var(--field-line-hover); color: var(--ink); background: var(--cream); }

.more-menu { position: absolute; top: calc(100% + 6px); right: 0; z-index: var(--z-popover); min-width: 168px; padding: 4px; border: 1px solid var(--field-line); border-radius: 10px; background: var(--field-pop-bg); box-shadow: var(--field-shadow); }

.menu-divider { height: 1px; margin: 4px 6px; background: var(--line); }

.menu-item { display: flex; align-items: center; width: 100%; min-height: var(--control-h); padding: 0 10px; border: 0; border-radius: 6px; background: transparent; color: var(--ink); font: 600 13.5px/1 var(--font-b); text-align: left; cursor: pointer; white-space: nowrap; }
@media (hover: hover) and (pointer: fine) {
  .menu-item:hover { background: var(--field-option-hover); }
}
.menu-item.is-danger { color: var(--theme-danger-text, var(--rouge)); }
@media (hover: hover) and (pointer: fine) {
  .menu-item.is-danger:hover { background: var(--theme-danger-wash, rgba(166, 81, 74, .08)); }
}

/* 需要处理时的单行说明 + 主按钮 */
.choice-action-bar { display: flex; align-items: center; justify-content: space-between; gap: 12px 16px; padding: 12px 20px; border-top: 1px solid var(--line); border-radius: 0 0 18px 18px; }

.action-copy { margin: 0; min-width: 0; font-size: 14px; line-height: 1.55; color: var(--ink); }
.choice-action-bar.is-danger .action-copy { color: var(--theme-danger-text, var(--rouge)); }

/* 统一按钮（对齐 form-controls 与 AppDialog） */
.btn-solid,
.btn-line { display: inline-flex; align-items: center; justify-content: center; gap: 6px; flex: none; min-height: var(--control-h); padding: 0 16px; border-radius: 8px; font: 700 13.5px/1 var(--font-b); cursor: pointer; white-space: nowrap; transition: background-color .16s ease, border-color .16s ease, color .16s ease, opacity .16s ease; }
.btn-solid { border: 1px solid var(--tea); background: var(--tea); color: var(--on-strong); }
@media (hover: hover) and (pointer: fine) {
  .btn-solid:hover:not(:disabled) { border-color: var(--accent); background: var(--accent); color: var(--on-strong); }
}
.btn-solid:disabled { opacity: .45; cursor: not-allowed; }
.btn-line { border: 1px solid var(--line); background: var(--surface); color: var(--ink); }
@media (hover: hover) and (pointer: fine) {
  .btn-line:hover:not(:disabled) { border-color: var(--field-line-hover); background: var(--cream); }
}

/* 弹窗（严格参照 AppDialog 视觉规范） */
.dlg-mask { position: fixed; inset: 0; z-index: var(--z-overlay-raised); display: flex; align-items: center; justify-content: center; padding: 20px; background: var(--theme-overlay, rgba(73, 59, 44, .5)); backdrop-filter: blur(3px); }
.dlg-box { width: 100%; max-width: 440px; max-height: calc(100dvh - 40px); display: flex; flex-direction: column; overflow: hidden; border: 1px solid var(--line); border-radius: 20px; background: var(--surface); color: var(--ink); box-shadow: 0 40px 80px -30px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.45); }
.dlg-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 16px 20px 0; }
.dlg-title { display: inline-flex; align-items: center; gap: 10px; font-family: var(--font-s); font-weight: 900; font-size: 17px; letter-spacing: .03em; color: var(--ink); }
.dlg-ic { width: 34px; height: 34px; border-radius: 10px; display: grid; place-items: center; flex: none; }
.dlg-ic.ic-info { background: var(--theme-wash, rgba(73, 59, 44, .08)); color: var(--ink-60); }
.dlg-close { width: var(--control-h-lg); height: var(--control-h-lg); border: 0; border-radius: 8px; background: transparent; color: var(--ink-60); display: grid; place-items: center; cursor: pointer; }
@media (hover: hover) and (pointer: fine) {
  .dlg-close:hover { background: var(--paper); color: var(--ink); }
}
.dlg-body { min-height: 0; overflow-y: auto; overscroll-behavior: contain; overflow-wrap: anywhere; padding: 16px 20px 4px; }
.dlg-hint { margin: 12px 0 0; font-size: 13px; line-height: 1.6; color: var(--ink-60); }
.summary-block { border: 1px solid var(--line); border-radius: 10px; background: var(--field-bg-form); padding: 12px 14px; }
.summary-item p { margin: 6px 0 0; font-size: 13.5px; line-height: 1.65; color: var(--ink-60); }
.summary-item .effective-note { margin-top: 4px; font-size: 13px; font-weight: 700; color: var(--theme-accent-text, var(--accent-strong)); }
.summary-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.summary-row strong { font-size: 14px; color: var(--ink); }
.summary-divider { height: 1px; margin: 12px 0; background: var(--line); }
.inline-ext { display: inline-flex; align-items: center; gap: 3px; font-size: 13px; font-weight: 600; color: var(--theme-strong-text, var(--tea)); text-decoration: underline; text-underline-offset: 3px; white-space: nowrap; }
.check-group { display: grid; gap: 4px; margin-top: 14px; }
.yh-check { display: flex; align-items: center; gap: 10px; min-height: var(--control-h); font-size: 14px; color: var(--ink); cursor: pointer; }
.dlg-foot { display: flex; justify-content: flex-end; gap: 10px; padding: 16px 20px 18px; }
.dlg-foot .btn-solid,
.dlg-foot .btn-line { min-height: var(--control-h-lg); padding: 0 20px; }

@media (max-width: 767px) {
  .choice-card { border-radius: 16px; }
  .choice-bar { align-items: flex-start; padding: 14px 16px; }
  .choice-main { gap: 6px 8px; }
  .choice-sep,
  .choice-dot { display: none; }
  .choice-title { font-size: 15px; }
  .choice-links { flex-basis: 100%; margin-top: 2px; }
  .choice-links a { min-height: 32px; }
  .more-btn span { display: none; }
  .more-btn { padding: 0; width: var(--control-h-sm); justify-content: center; }
  .choice-action-bar { flex-direction: column; align-items: stretch; padding: 12px 16px 14px; }
  .choice-action-bar .btn-solid { width: 100%; min-height: var(--control-h-lg); }
  .menu-item { min-height: 42px; font-size: 15px; }
  .dlg-mask { padding: 16px; }
  .dlg-foot .btn-solid,
  .dlg-foot .btn-line { flex: 1; }
}
.more-menu.above { top: auto; bottom: calc(100% + 6px); }
.summary-row, .dlg-foot { flex-wrap: wrap; }
.more-btn::after { content: ''; position: absolute; inset: -6px; }
</style>
