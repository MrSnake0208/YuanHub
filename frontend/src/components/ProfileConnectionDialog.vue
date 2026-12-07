<template>
  <Teleport to="body">
    <div v-if="open" class="profile-connect-mask cd-mask" :style="viewportStyle" v-on="backdropClose">
      <section ref="panel" class="cd-panel" :class="{ dialog: isMaa, 'cd-short': shortViewport }" role="dialog" aria-modal="true"
        :aria-labelledby="titleId" :aria-busy="submitting" tabindex="-1" @focusin="revealFocusedControl">
        <div class="cd-grab" aria-hidden="true"><span /></div>
        <header class="cd-head">
          <div class="cd-head-left">
            <div class="cd-app-icon" :class="{ 'is-maa': isMaa, 'is-ya': mode === 'yuanassist' }" aria-hidden="true">
              <img v-if="isMaa || isMatch" src="/icons/maa.webp" alt="" />
              <img v-else-if="mode === 'yuanassist'" src="/icons/yuanassist.webp" alt="" />
              <KeyRound v-else :size="18" />
            </div>
            <div class="cd-head-copy">
              <h2 :id="titleId" ref="heading" tabindex="-1">{{ title }}</h2>
              <p v-if="!result" class="cd-head-sub">{{ isApi ? '为自建脚本或第三方工具按需授予接口权限。' :
                isMatch ? '一个连接码覆盖本人全部游戏账号。' : '选择绑定账号并确认权限，即可生成连接码。' }}</p>
            </div>
          </div>
          <button type="button" class="cd-close touch-target" aria-label="关闭弹窗" :disabled="submitting" @click="requestClose">
            <X :size="18" aria-hidden="true" />
          </button>
        </header>

        <div v-if="result" ref="body" class="cd-body">
          <div v-if="isMaa && TUTORIALS_ENABLED" id="maayuan-tutorial-copy" />
          <div class="cd-result-banner">
            <span class="cd-result-check" aria-hidden="true"><Check :size="16" /></span>
            <div class="cd-result-copy">
              <strong>连接码已就绪</strong>
              <p>仅此次在弹层中完整显示，之后可在对应应用下方再次复制。</p>
            </div>
          </div>
          <div class="cd-code-box">
            <div v-if="!isMatch" class="cd-code-meta">
              <span>保存到：<b>{{ resultAccount }}</b></span>
              <span v-if="isApi && result.remark" class="cd-code-remark">{{ result.remark }}</span>
            </div>
            <div class="cd-code-row">
              <code class="cd-code-val">{{ result.token }}</code>
              <button type="button" class="cd-btn-copy" :class="{ 'is-copied': copied, 'tutorial-target': tutorialStep === 'maa_copy' }"
                @click="emit('copy', result.token)">
                <component :is="copied ? Check : Copy" :size="14" aria-hidden="true" />
                {{ copied ? '已复制' : '复制连接码' }}
              </button>
            </div>
          </div>

          <template v-if="isMaa">
            <p class="cd-next-hint">复制后填入 MaaYuan 主界面的 <strong>YuanHub 连接码</strong>。仅创建连接码不表示同步成功。</p>
            <details class="cd-guide-details">
              <summary class="cd-guide-summary">
                <span>去 MaaYuan 完成设置（百宝箱任务对照）</span>
                <ChevronDown class="cd-guide-chev" :size="16" aria-hidden="true" />
              </summary>
              <div class="cd-guide-body">
                <ul class="cd-task-list" role="list">
                  <li v-for="task in maayuanTasks" :key="task.title" class="cd-task-item">
                    <div class="cd-task-top">
                      <strong>{{ task.title }}</strong>
                      <span v-if="task.readOnly" class="cd-task-ro">仅读取</span>
                    </div>
                    <p class="cd-task-path">
                      <span>百宝箱 · {{ task.mode }}</span><span v-if="task.option" class="cd-task-opt">{{ task.option }}</span>
                    </p>
                  </li>
                </ul>
              </div>
            </details>
          </template>
          <p v-else class="cd-next-hint">{{ isApi ? '请将凭证填入你的脚本或第三方工具配置中，勿发给不信任的对象。' :
            isMatch ? '在作业站的「密探匹配设置」中粘贴连接码，再选择要匹配的游戏账号。' :
            '复制连接码后，在 YuanAssist 中绑定 YuanHub 时粘贴。' }}</p>
          <p v-if="error" class="cd-inline-state is-err" role="alert">{{ error }}</p>
        </div>

        <form v-else :id="formId" ref="body" class="cd-body" @submit.prevent="submit">
          <p v-if="isMaa && fromToday" class="cd-inline-state" role="note">以后可从「账号与连接码」管理连接。</p>
          <p v-if="isApi" class="cd-api-intro">这里会展示 API 权限名称，适合清楚第三方工具或自建脚本实际需要哪些权限的用户。</p>
          <section v-if="!isMatch" class="cd-step">
            <div v-if="isMaa && TUTORIALS_ENABLED" id="maayuan-tutorial-form" />
            <div v-if="!isApi" class="cd-step-head">
              <span class="cd-step-num" aria-hidden="true">1</span>
              <div>
                <h3>选择数据保存到哪个账号</h3>
                <p>连接码只会绑定一个游戏账号，不能访问其他账号。</p>
              </div>
            </div>
            <div v-if="accountsLoading" class="cd-inline-state" role="status">正在读取游戏账号…</div>
            <div v-else-if="accountError" class="cd-inline-state is-err" role="alert">
              <span>{{ accountError }}</span>
              <button type="button" class="cd-link-btn" @click="emit('retry-accounts')">重试</button>
            </div>
            <template v-else-if="accounts.length">
              <label class="cd-label" :for="accountInputId">{{ isApi ? '绑定游戏账号' : '游戏账号' }}</label>
              <select :id="accountInputId" ref="accountInput" v-model="accountId" class="cd-select" :disabled="submitting"
                :class="{ 'tutorial-target': tutorialStep === 'maa_account' }" @change="emit('choose-account')">
                <option v-if="!accountId || tutorialStep === 'maa_account'" disabled value="">请选择游戏账号</option>
                <option v-for="account in accounts" :key="account.id" :value="account.id">{{ accountLabel(account) }}</option>
              </select>
              <p v-if="!isApi && selectedAccount" class="cd-help">本次连接将绑定「{{ accountLabel(selectedAccount) }}」，采集数据仅保存到此账号。</p>
            </template>
            <div v-else class="cd-quick-create">
              <p class="cd-quick-title">还没有游戏账号，先创建一个即可继续绑定</p>
              <button type="button" class="cd-btn-ghost" aria-haspopup="dialog" @click="emit('create-account', $event)">创建游戏账号</button>
            </div>
          </section>

          <section v-if="isApi" class="cd-step">
            <div class="cd-label-row">
              <span class="cd-label">访问权限</span>
              <span class="cd-label-count">已选 {{ scopes.length }} 项</span>
            </div>
            <p v-if="permissionsLoading" class="cd-inline-state" role="status">正在加载可用权限…</p>
            <div v-else-if="permissionError" class="cd-inline-state is-err" role="alert">
              <span>{{ permissionError }}</span>
              <button type="button" class="cd-link-btn" @click="emit('retry-permissions')">重试</button>
            </div>
            <div v-else class="cd-scope-groups">
              <fieldset v-for="group in permissionGroups" :key="group.key" class="cd-scope-group" :disabled="submitting">
                <legend>{{ group.title }}</legend>
                <label v-for="permission in group.items" :key="permission.scope" class="cd-scope-item">
                  <input v-model="scopes" type="checkbox" :value="permission.scope" />
                  <span class="cd-scope-text"><b>{{ permission.title }}</b><small>{{ permission.description }}</small></span>
                </label>
              </fieldset>
            </div>
            <label class="cd-label" :for="remarkInputId">连接名称 <span class="cd-optional">可选</span></label>
            <input :id="remarkInputId" v-model.trim="remark" class="cd-input" placeholder="例如：自建库存脚本" autocomplete="off" :disabled="submitting" />
          </section>

          <section v-else class="cd-step">
            <div class="cd-step-head">
              <span v-if="!isMatch" class="cd-step-num" aria-hidden="true">2</span>
              <div>
                <h3>确认 {{ appName }} 可以做什么</h3>
                <p v-if="isMaa">读取密探状态用于按养成进度筛选采集。</p>
                <p v-else-if="mode === 'yuanassist'">YuanAssist 新功能所需的权限会自动加到这个连接。</p>
              </div>
            </div>
            <div class="cd-grant-grid">
              <div v-for="grant in grants[mode]" :key="grant.label" class="cd-grant-col" :class="grant.allow ? 'is-allow' : 'is-deny'">
                <h4>{{ grant.label }}</h4>
                <ul role="list">
                  <li v-for="item in grant.items" :key="item">
                    <component :is="grant.allow ? Check : X" :size="14" aria-hidden="true" /><span>{{ item }}</span>
                  </li>
                </ul>
              </div>
            </div>
            <template v-if="isMaa">
              <label v-if="canPreviewTrainingRun" class="cd-check-row">
                <input v-model="training" type="checkbox" :disabled="submitting" />
                <span>按储备方案自动刷历练</span><span class="cd-admin-pill">管理员</span>
              </label>
              <div class="cd-warn-note" role="note">
                <TriangleAlert :size="15" aria-hidden="true" />
                <p><strong>完整扫描的数据影响：</strong>星石同步将更新背包并清空旧佩戴；旧背包与未完成计划来源会保留。</p>
              </div>
              <p class="cd-footnote"><KeyRound :size="13" aria-hidden="true" />以后更新权限仍需你确认，连接码无需重新填写。</p>
            </template>
          </section>
          <p v-if="error" class="cd-inline-state is-err" role="alert">{{ error }}</p>
        </form>

        <footer class="cd-foot">
          <button v-if="result" type="button" class="cd-btn-primary" :disabled="submitting" @click="requestClose">完成</button>
          <template v-else>
            <button type="button" class="cd-btn-ghost" :disabled="submitting" @click="requestClose">取消</button>
            <button type="submit" class="cd-btn-primary" :form="formId" :disabled="submitDisabled"
              :class="{ 'tutorial-target': tutorialStep === 'maa_create' }">
              {{ submitting ? '正在创建…' : isApi ? '创建 API 访问凭证' : isMaa && tutorialStep ? '创建 MaaYuan 连接码' : '创建连接码' }}
            </button>
          </template>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, ref, useId, watch } from 'vue'
import { Check, ChevronDown, Copy, KeyRound, TriangleAlert, X } from '@lucide/vue'
import { TUTORIALS_ENABLED } from '../config/features.js'
import { normalizeAccountGame } from '../store/activeAccount.js'
import { useBackdropClose } from '../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../composables/useBodyScrollLock.js'
import { useModalFocus } from '../composables/useModalFocus.js'
import { useModalViewport } from '../composables/useModalViewport.js'
import { dialog } from '../utils/dialog.js'

const props = defineProps({
  open: Boolean,
  mode: { type: String, default: 'maayuan' },
  accounts: { type: Array, default: () => [] },
  accountsLoading: Boolean,
  accountError: String,
  permissionsLoading: Boolean,
  permissionError: String,
  permissionGroups: Array,
  canPreviewTrainingRun: Boolean,
  maayuanTasks: Array,
  fromToday: Boolean,
  tutorialStep: String,
  submitting: Boolean,
  result: Object,
  copied: Boolean,
  error: String,
})
const accountId = defineModel('accountId', { type: String, default: '' })
const training = defineModel('training', { type: Boolean, default: false })
const scopes = defineModel('scopes', { type: Array, default: () => [] })
const remark = defineModel('remark', { type: String, default: '' })
const emit = defineEmits(['close', 'submit', 'copy', 'choose-account', 'create-account', 'retry-accounts', 'retry-permissions'])

const instanceId = useId()
const titleId = instanceId + '-title'
const formId = instanceId + '-form'
const accountInputId = instanceId + '-account'
const remarkInputId = instanceId + '-remark'
const panel = ref(null), body = ref(null), heading = ref(null), accountInput = ref(null)
const isMaa = computed(() => props.mode === 'maayuan')
const isApi = computed(() => props.mode === 'advanced')
const isMatch = computed(() => props.mode === 'match')
const appName = computed(() => isMaa.value ? 'MaaYuan' : isMatch.value ? 'MaaYuan 作业匹配' : 'YuanAssist')
const title = computed(() => {
  if (isApi.value) return props.result ? 'API 访问凭证已创建' : '创建 API 访问凭证'
  if (props.result) return appName.value + ' 连接码已创建'
  return isMaa.value ? '连接 MaaYuan 同步' : '连接 ' + appName.value
})
const selectedAccount = computed(() => props.accounts.find(account => account.id === accountId.value))
const accountLabel = account => normalizeAccountGame(account.game) + ' · ' + account.name
const resultAccount = computed(() => {
  const account = props.accounts.find(item => item.id === props.result?.account_id)
  return account ? accountLabel(account) : props.result?.account_name || props.result?.account_id
})
const submitDisabled = computed(() => props.submitting ||
  (!isMatch.value && (props.accountsLoading || !!props.accountError || !selectedAccount.value)) ||
  (isApi.value && (props.permissionsLoading || !!props.permissionError || !scopes.value.length)))
const dirty = computed(() => !props.result && (training.value || scopes.value.length > 0 || !!remark.value))
const allow = (...items) => ({ label: '将会允许', allow: true, items })
const deny = (...items) => ({ label: '不会允许', allow: false, items })
const grants = {
  maayuan: [
    allow('上传并更新游戏库存', '上传自动采集到的密探数据', '读取当前密探数据与养成状态', '自动同步星石背包（保留旧背包及计划来源，清空旧佩戴）'),
    deny('读取 YuanHub 中已有的库存', '导出完整密探备份', '访问其他游戏账号'),
  ],
  yuanassist: [
    allow(
      '查看当前库存', '导入并更新库存', '上传自动采集到的密探数据',
      '查看招募档案并导出备份', '新增、修改、删除或导入招募记录',
      '查看星石背包', '逐颗新增、修改或删除星石'
    ),
    deny('读取或修改密探养成数据', '整包同步（重建）星石背包', '导出库存或密探备份', '访问其他游戏账号'),
  ],
  match: [
    allow('读取本人游戏账号的密探养成，用于匹配和编辑作业'),
    deny('上传或修改游戏档案', '访问其他人的游戏账号'),
  ],
}

async function requestClose() {
  if (props.submitting) return
  if (dirty.value && !await dialog.confirm({
    title: '放弃未保存修改？',
    message: isApi.value ? '关闭后，本次填写的权限和连接名称将丢失。' : '关闭后，本次权限选择将丢失。',
    confirmText: '放弃修改',
    cancelText: '继续编辑',
    type: 'danger',
  })) return
  if (props.open && !props.submitting) emit('close')
}
function submit() {
  if (!submitDisabled.value) emit('submit')
}

const visible = () => props.open
const backdropClose = useBackdropClose(requestClose, { busy: () => props.submitting })
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(visible, body, panel)
useModalFocus(visible, panel, {
  initialFocus: () => props.tutorialStep === 'maa_account' ? accountInput.value : heading.value,
  onEscape: requestClose,
  preventRestoreScroll: true,
})
useBodyScrollLock(visible)
watch(() => props.result, result => {
  if (result) heading.value?.focus({ preventScroll: true })
}, { flush: 'post' })
</script>

<style scoped>
.cd-mask {
  position: fixed;
  inset: 0;
  z-index: var(--z-overlay-panel);
  background: var(--theme-overlay, rgba(73, 59, 44, .5));
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.cd-panel {
  width: min(100%, 540px);
  max-height: min(88dvh, 760px, var(--modal-viewport-height, 100dvh) - 40px);
  display: flex;
  flex-direction: column;
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 18px;
  color: var(--ink);
  padding: 0;
  overflow: hidden;
}

.cd-grab {
  display: none;
}

.cd-head {
  flex: none;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 20px 14px;
  border-bottom: 1px solid var(--line);
}

.cd-head-left {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.cd-app-icon {
  width: 38px;
  height: 38px;
  flex: none;
  border-radius: 10px;
  display: grid;
  place-items: center;
  border: 1px solid var(--line);
  background: var(--cream);
  color: var(--ink-60);
}

.cd-app-icon.is-maa {
  background: var(--yellow);
  border-color: var(--line);
}

.cd-app-icon.is-ya {
  overflow: hidden;
  border: 0;
  background: transparent;
}

.cd-app-icon img {
  width: 30px;
  height: 30px;
  object-fit: contain;
  border-radius: 6px;
}

.cd-app-icon.is-ya img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  border-radius: 0;
}

.cd-head-copy {
  min-width: 0;
}

.cd-head-copy h2 {
  margin: 0;
  font-family: var(--font-s);
  font-size: 18px;
  font-weight: 800;
  line-height: 1.3;
  color: var(--ink);
}

.cd-head-copy h2:focus { outline: none; }

.cd-head-sub {
  margin: 3px 0 0;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--ink-60);
}

.cd-close {
  flex: none;
  width: 32px;
  height: 32px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}

.cd-close:hover:not(:disabled) {
  background: var(--cream);
  color: var(--ink);
}

.cd-close:focus-visible {
  outline: 2px solid var(--theme-focus, var(--tea));
  outline-offset: 2px;
}

.cd-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: 18px 20px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.cd-step {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 0;
}

.cd-step-head {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.cd-step-num {
  width: 22px;
  height: 22px;
  margin-top: 1px;
  flex: none;
  border-radius: 999px;
  background: var(--tea);
  color: var(--on-strong);
  font-family: var(--font-d);
  font-size: 12px;
  font-weight: 800;
  display: grid;
  place-items: center;
}

.cd-step-head h3 {
  margin: 0;
  font-size: 14.5px;
  font-weight: 700;
  line-height: 1.4;
  color: var(--ink);
}

.cd-step-head p {
  margin: 2px 0 0;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--ink-60);
}

.cd-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.cd-label {
  font-size: 13px;
  font-weight: 700;
  color: var(--ink);
}

.cd-label-count,
.cd-optional {
  font-size: 12px;
  font-weight: 500;
  color: var(--ink-35);
}

.cd-select,
.cd-input {
  width: 100%;
  min-height: 38px;
  padding: 8px 12px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--cream);
  color: var(--ink);
  font-family: var(--font-b);
  font-size: 13.5px;
}

.cd-select:focus-visible,
.cd-input:focus-visible {
  outline: 2px solid var(--theme-focus, var(--tea));
  outline-offset: 2px;
}

.cd-help {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--ink-60);
}

.cd-inline-state {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--line);
  background: var(--cream);
  font-size: 13px;
  color: var(--ink-60);
}

.cd-inline-state.is-err {
  border-color: var(--theme-danger-line, var(--rouge));
  color: var(--theme-danger-text, var(--rouge));
}

.cd-link-btn {
  border: none;
  background: transparent;
  color: var(--ink);
  font-size: 13px;
  font-weight: 700;
  text-decoration: underline;
  cursor: pointer;
}

.cd-quick-create {
  padding: 12px;
  border-radius: 12px;
  border: 1px dashed var(--line);
  background: var(--cream);
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.cd-quick-title {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  color: var(--ink);
}

.cd-grant-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.cd-grant-col {
  padding: 12px 13px;
  border-radius: 12px;
  border: 1px solid var(--line);
}

.cd-grant-col.is-allow {
  background: var(--theme-success-wash, rgba(191, 220, 192, .24));
  border-color: var(--theme-success-line, rgba(96, 133, 106, .35));
}

.cd-grant-col.is-deny {
  background: var(--cream);
}

.cd-grant-col h4 {
  margin: 0 0 8px;
  font-size: 12.5px;
  font-weight: 800;
  color: var(--ink);
}

.cd-grant-col ul {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.cd-grant-col li {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--ink-60);
}

.cd-grant-col.is-allow li svg {
  margin-top: 3px;
  color: var(--theme-success-text, var(--tea));
}

.cd-grant-col.is-deny li svg {
  margin-top: 3px;
  color: var(--ink-35);
}

.cd-check-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 12px;
  border-radius: 10px;
  border: 1px solid var(--line);
  background: var(--cream);
  font-size: 13px;
  font-weight: 600;
  color: var(--ink);
  cursor: pointer;
}

.cd-check-row input {
  width: 15px;
  height: 15px;
  accent-color: var(--tea);
}

.cd-admin-pill {
  margin-left: auto;
  padding: 1px 7px;
  border-radius: 999px;
  background: var(--paper);
  border: 1px solid var(--line);
  font-size: 11px;
  font-weight: 700;
  color: var(--ink-60);
}

.cd-warn-note {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--line);
  background: var(--cream);
  font-size: 12.5px;
  line-height: 1.55;
  color: var(--ink-60);
}

.cd-warn-note svg {
  margin-top: 2px;
  color: var(--accent-strong);
}

.cd-warn-note p {
  margin: 0;
}

.cd-warn-note strong {
  color: var(--ink);
}

.cd-footnote {
  margin: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--ink-35);
}

/* API 表单 */
.cd-api-intro {
  margin: 0;
  padding: 10px 12px;
  border-radius: 10px;
  background: var(--cream);
  border: 1px solid var(--line);
  font-size: 12.5px;
  line-height: 1.55;
  color: var(--ink-60);
}

.cd-scope-groups {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.cd-scope-group {
  border: 1px solid var(--line);
  border-radius: 12px;
  padding: 10px 12px;
  background: var(--cream);
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.cd-scope-group legend {
  padding: 0 6px;
  font-size: 12px;
  font-weight: 800;
  color: var(--ink-60);
}

.cd-scope-item {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  cursor: pointer;
}

.cd-scope-item input {
  margin-top: 3px;
  width: 15px;
  height: 15px;
  flex: none;
  accent-color: var(--tea);
}

.cd-scope-text {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.cd-scope-text b {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink);
}

.cd-scope-text small {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11.5px;
  color: var(--ink-35);
}

/* 创建结果阶段 */
.cd-result-banner {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 12px 14px;
  border-radius: 12px;
  background: var(--theme-success-wash, rgba(191, 220, 192, .28));
  border: 1px solid var(--theme-success-line, rgba(96, 133, 106, .35));
}

.cd-result-check {
  width: 24px;
  height: 24px;
  flex: none;
  border-radius: 999px;
  background: var(--tea);
  color: var(--on-strong);
  display: grid;
  place-items: center;
}

.cd-result-copy strong {
  display: block;
  font-size: 13.5px;
  color: var(--ink);
}

.cd-result-copy p {
  margin: 2px 0 0;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--ink-60);
}

.cd-code-box {
  padding: 12px 14px;
  border-radius: 12px;
  border: 1px solid var(--line);
  background: var(--cream);
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.cd-code-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12.5px;
  color: var(--ink-60);
}

.cd-code-meta b {
  color: var(--ink);
}

.cd-code-remark {
  padding: 1px 8px;
  border-radius: 999px;
  background: var(--surface);
  border: 1px solid var(--line);
  font-size: 11.5px;
  color: var(--ink-60);
}

.cd-code-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.cd-code-val {
  flex: 1;
  min-width: 0;
  padding: 9px 10px;
  border-radius: 8px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 12.5px;
  word-break: break-all;
  user-select: all;
}

.cd-btn-copy {
  flex: none;
  min-width: 112px;
  min-height: var(--control-h);
  padding: 0 14px;
  border-radius: 999px;
  border: 1px solid transparent;
  background: var(--tea);
  color: var(--on-strong);
  font-family: var(--font-b);
  font-size: 13px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  cursor: pointer;
  white-space: nowrap;
}

.cd-btn-copy:hover {
  background: var(--accent);
}

.cd-btn-copy.is-copied {
  background: var(--theme-success-control, var(--tea-deep));
}

.cd-next-hint {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--ink-60);
}

.cd-next-hint strong {
  color: var(--ink);
}

.cd-guide-details {
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--cream);
  overflow: hidden;
}

.cd-guide-summary {
  list-style: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 11px 14px;
  font-size: 13px;
  font-weight: 700;
  color: var(--ink);
  cursor: pointer;
}

.cd-guide-summary::-webkit-details-marker {
  display: none;
}

.cd-guide-chev {
  flex: none;
  color: var(--ink-60);
  transition: transform 0.2s ease;
}

.cd-guide-details[open] .cd-guide-chev {
  transform: rotate(180deg);
}

.cd-guide-body {
  padding: 0 14px 12px;
  border-top: 1px solid var(--line);
}

.cd-task-list {
  list-style: none;
  margin: 10px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.cd-task-item {
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--surface);
  border: 1px solid var(--line);
}

.cd-task-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 13px;
  color: var(--ink);
}

.cd-task-ro {
  padding: 1px 7px;
  border-radius: 999px;
  background: var(--theme-success-wash, rgba(191, 220, 192, .32));
  color: var(--theme-success-text, var(--tea));
  font-size: 11px;
  font-weight: 700;
}

.cd-task-path {
  margin: 4px 0 0;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--ink-60);
}

.cd-task-opt {
  padding: 1px 7px;
  border-radius: 6px;
  background: var(--cream);
  border: 1px solid var(--line);
  color: var(--ink);
  font-weight: 600;
}

/* 底部按钮栏 */
.cd-foot {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 10px;
  padding: 14px 20px;
  border-top: 1px solid var(--line);
  background: var(--surface);
}

.cd-btn-primary,
.cd-btn-ghost {
  min-height: var(--control-h);
  padding: 0 18px;
  border-radius: 999px;
  font: 700 13px/1.5 var(--font-b);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  white-space: nowrap;
}

.cd-btn-primary {
  border: 1px solid transparent;
  background: var(--tea);
  color: var(--on-strong);
}

.cd-btn-primary:hover:not(:disabled) {
  background: var(--accent);
}

.cd-btn-primary:disabled {
  opacity: 0.48;
  cursor: not-allowed;
}

.cd-btn-ghost {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
}

.cd-btn-ghost:hover:not(:disabled) {
  border-color: var(--tea);
}

.cd-btn-primary:focus-visible,
.cd-btn-ghost:focus-visible,
.cd-btn-copy:focus-visible {
  outline: 2px solid var(--theme-focus, var(--tea));
  outline-offset: 2px;
}

/* 手机端 ≤767px：底部抽屉 */
@media (max-width: 767px) {
  .cd-mask {
    align-items: flex-end;
    padding: 0;
  }

  .cd-panel {
    width: 100%;
    max-height: min(88dvh, var(--modal-viewport-height, 100dvh));
    border-radius: 20px 20px 0 0;
    border-bottom: none;
  }

  .cd-grab {
    display: flex;
    justify-content: center;
    padding: 10px 0 2px;
  }

  .cd-grab span {
    width: 36px;
    height: 4px;
    border-radius: 999px;
    background: var(--line);
  }

  .cd-head {
    padding: 10px 16px 12px;
  }

  .cd-body {
    padding: 14px 16px;
  }

  .cd-grant-grid {
    grid-template-columns: 1fr;
  }

  .cd-code-row {
    flex-direction: column;
    align-items: stretch;
  }

  .cd-btn-copy {
    width: 100%;
  }

  .cd-foot {
    padding: 12px 16px calc(12px + env(safe-area-inset-bottom, 0px));
  }

  .cd-foot .cd-btn-primary,
  .cd-foot .cd-btn-ghost {
    flex: 1;
  }
}
.cd-quick-create { align-items: flex-start; }
.cd-grant-col li svg, .cd-warn-note svg { flex: none; }
.cd-code-remark, .cd-scope-text { overflow-wrap: anywhere; }
.cd-body > * { flex-shrink: 0; }
.cd-panel.cd-short { overflow-y: auto; overscroll-behavior: contain; }
.cd-short .cd-body { flex: none; overflow: visible; }
.cd-close:disabled, .cd-btn-ghost:disabled, .cd-btn-copy:disabled { opacity: .48; cursor: not-allowed; }
.tutorial-target { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
:global(body:has(.profile-connect-mask) .account-panel-mask.is-manager-dialog) { z-index: var(--z-overlay-raised); }
</style>
