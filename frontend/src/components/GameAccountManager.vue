<template>
  <section class="game-account-manager" :class="{ 'is-dialog-presentation': presentation === 'dialog' }" :aria-labelledby="presentation === 'page' ? 'game-account-manager-title' : undefined">
    <template v-if="presentation === 'page'">
    <header class="manager-head">
      <div class="manager-title">
        <h2 id="game-account-manager-title">游戏账号</h2>
        <span v-if="!loading && !loadError" class="account-count">{{ accounts.length }} 个</span>
      </div>
      <button ref="createTrigger" type="button" class="primary-action"
        :disabled="loading || !!loadError || busy" @click="openCreate">
        <Plus :size="16" aria-hidden="true" />新建账号
      </button>
    </header>

    <div v-if="loading" class="manager-state" role="status">正在读取游戏账号…</div>
    <div v-else-if="loadError" class="manager-state error" role="alert">
      <span>{{ loadError }}</span><button type="button" class="text-button" @click="emit('reload')">重新加载</button>
    </div>
    <template v-else>
      <ul v-if="accounts.length" class="account-list" aria-label="游戏账号列表">
        <li v-for="account in accounts" :key="account.id" class="account-row">
          <div class="account-identity">
            <b class="account-name" :title="account.name">{{ account.name }}</b>
            <p>{{ resolvedGame(account) }}<span v-if="account.id === activeAccount.id"> · 当前账号</span></p>
          </div>
          <button type="button" class="more-trigger" :aria-label="account.name + '，更多操作'"
            aria-haspopup="dialog" :aria-expanded="mode === 'more' && target?.id === account.id"
            :aria-controls="panelId" :disabled="busy" @click="openMore(account, $event)">
            <MoreHorizontal :size="20" aria-hidden="true" />
          </button>
        </li>
      </ul>
      <div v-else class="empty-state">
        <Users :size="22" aria-hidden="true" />
        <div><h3>还没有游戏账号</h3><p>创建后，密探、库存、星石、奖励流水和连接码都会归属到这个账号。</p></div>
      </div>
    </template>
    <p v-if="localError && !mode" class="manager-message error" role="alert">{{ localError }}</p>
    <p v-if="busy && !mode" class="manager-message" role="status">正在处理游戏账号…</p>
    <p v-if="localSuccess" class="manager-message" role="status">{{ localSuccess }}</p>

    </template>
    <Teleport to="body">
      <div v-if="mode" class="modal-mask account-panel-mask" :class="{ 'is-more': mode === 'more' && presentation === 'page', 'is-manager-dialog': presentation === 'dialog' }"
        :style="viewportStyle" v-on="backdropClose">
        <section :id="panelId" ref="panel" class="modal account-panel" :class="{ 'more-panel': mode === 'more' && presentation === 'page' }"
          :style="mode === 'more' && desktop && presentation === 'page' ? menuPosition : undefined" role="dialog" aria-modal="true"
          :aria-labelledby="panelId + '-title'" :aria-busy="busy" tabindex="-1">
          <header class="modal-head">
            <button v-if="presentation === 'dialog' && mode !== 'list'" type="button" class="panel-close" aria-label="返回账号列表" :disabled="busy" @click="backToList"><ArrowLeft :size="20" aria-hidden="true" /></button>
            <h3 :id="panelId + '-title'">{{ panelTitle }}</h3>
            <button type="button" class="panel-close" aria-label="关闭账号面板" :disabled="busy" @click="closePanel"><X :size="20" aria-hidden="true" /></button>
          </header>
          <div v-if="mode === 'list'" class="manager-dialog-list">
            <div class="dialog-list-head"><button ref="createTrigger" type="button" class="primary-action" :disabled="loading || !!loadError || busy || contextDisabled" @click="openCreate"><Plus :size="16" aria-hidden="true" />新建账号</button></div>
            <div v-if="loading" class="manager-state" role="status">正在读取游戏账号…</div>
            <div v-else-if="loadError" class="manager-state error" role="alert">{{ loadError }}</div>
            <ul v-else-if="accounts.length" class="account-list" aria-label="游戏账号列表">
              <li v-for="account in accounts" :key="account.id" class="account-row">
                <div class="account-identity"><b class="account-name" :title="account.name">{{ account.name }}</b><p>{{ resolvedGame(account) }}<span v-if="account.id === activeAccount.id"> · 当前账号</span></p></div>
                <button type="button" class="more-trigger" :aria-label="account.name + '，更多操作'" :disabled="busy" @click="openMore(account, $event)"><MoreHorizontal :size="20" aria-hidden="true" /></button>
              </li>
            </ul>
            <div v-else class="empty-state">还没有游戏账号。</div>
            <p v-if="localError" class="manager-message error" role="alert">{{ localError }}</p>
            <p v-if="localSuccess" class="manager-message" role="status">{{ localSuccess }}</p>
            <router-link class="manager-settings" :to="settingsTo" @click="closePanel">账号与连接码 <ArrowRight :size="16" aria-hidden="true" /></router-link>
          </div>
          <div v-else-if="mode === 'more'" class="more-actions" @keydown="moveFocus">
            <p class="panel-identity">{{ target.name }}<small>{{ resolvedGame(target) }}{{ target.id === activeAccount.id ? ' · 当前账号' : '' }}</small></p>
            <button type="button" :disabled="busy" @click="openEdit"><Pencil :size="16" aria-hidden="true" />编辑账号</button>
            <button type="button" :disabled="busy" @click="showId"><Hash :size="16" aria-hidden="true" />查看账号编号</button>
            <button type="button" class="danger" :disabled="busy" @click="remove"><Trash2 :size="16" aria-hidden="true" />{{ busy ? '正在处理…' : '删除账号' }}</button>
            <p v-if="localError" class="error" role="alert">{{ localError }}</p>
          </div>
          <div v-else-if="mode === 'id'" class="id-content">
            <p class="panel-identity">{{ target.name }}</p>
            <p>这是内部账号编号，也是库存、密探等数据的归属标识。</p>
            <code>{{ target.id }}</code>
            <button ref="copyButton" type="button" class="secondary-action" @click="copyId">{{ copyMessage || '复制编号' }}</button>
            <p class="action-feedback" v-if="copyMessage" :role="copyFailed ? 'alert' : 'status'">{{ copyMessage }}</p>
          </div>
          <form v-else class="account-form" @submit.prevent="mode === 'create' ? createNewAccount() : saveAccount()">
            <div class="form-body">
              <p v-if="mode === 'edit'" class="panel-identity">{{ target.name }}</p>
              <label class="name-field" :for="mode === 'create' ? 'new-game-account-name' : 'edit-game-account-name'">
                <span>账号名称</span>
                <input :id="mode === 'create' ? 'new-game-account-name' : 'edit-game-account-name'" ref="nameInput"
                  v-model.trim="newName" maxlength="64" required autocomplete="off" placeholder="例如：大鸟大号" :disabled="busy" />
              </label>
              <fieldset class="game-choice" :disabled="busy">
                <legend>所属游戏</legend>
                <div class="game-options">
                  <label v-for="game in ACCOUNT_GAMES" :key="game">
                    <input v-model="newGame" type="radio" name="game-account-game" :value="game" /><span>{{ game }}</span>
                  </label>
                </div>
              </fieldset>
              <p v-if="mode === 'edit'" class="form-hint">已有活动订阅、私人日历事项、招募或成就档案的账号不能修改所属游戏。</p>
              <p v-if="mode === 'edit' && gameNotice" class="sr-only skeleton-status" role="status">{{ gameNotice }}</p>
              <p v-if="loadError" class="error" role="alert">{{ loadError }}</p>
              <div v-if="mode === 'edit'" class="danger-zone"><span>危险操作</span><button type="button" class="text-button danger" :disabled="busy || contextDisabled" @click="remove">删除这个游戏账号</button></div>
              <p v-if="localError" class="error" role="alert">{{ localError }}</p>
              <p v-if="busy && !gameNotice" role="status">{{ mode === 'create' ? '正在创建账号…' : '正在保存账号…' }}</p>
            </div>
            <footer class="modal-foot">
              <button type="button" class="secondary-action" :disabled="busy" @click="backToList">取消</button>
              <button type="submit" class="primary-action" :class="{ 'is-busy': busy }" :aria-busy="busy"
                :disabled="busy || contextDisabled || loading || !!loadError || !newName || (mode === 'edit' && !editChanged)">
                <span class="btn-label">{{ mode === 'create' ? '创建' : '保存' }}</span>
                <Loader2 v-if="busy" class="btn-spinner" :size="16" aria-hidden="true" />
              </button>
            </footer>
          </form>
        </section>
      </div>
    </Teleport>
  </section>
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { copyText } from '../utils/copyText.js'
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { ArrowLeft, Hash, Loader2, MoreHorizontal, Pencil, Plus, Trash2, Users, X, ArrowRight } from '@lucide/vue'
import { checkAccountGame, createAccount, deleteAccount, updateAccount } from '../api/accounts.js'
import { revokeAccountShare } from '../api/accountShare.js'
import { ACCOUNT_GAMES, DEFAULT_ACCOUNT_GAME, activeAccount, isAccountGame, normalizeAccountGame } from '../store/activeAccount.js'
import { publishAccountList } from '../store/accountList.js'
import { useUnsavedChanges } from '../utils/useUnsavedChanges.js'
import { auth } from '../store/auth.js'
import { dialog } from '../utils/dialog.js'
import { useModalFocus } from '../composables/useModalFocus.js'
import { useViewportTier } from '../composables/useViewportTier.js'

const props = defineProps({
  presentation: { type: String, default: 'page' },
  initialView: { type: String, default: 'list' },
  settingsTo: { type: [String, Object], default: '/user/profile#game-accounts' },
  beforeSwitch: Function,
  contextDisabled: Boolean,
  accounts: { type: Array, default: () => [] },
  accountId: { type: String, default: '' },
  loading: Boolean,
  loadError: { type: String, default: '' },
})
const emit = defineEmits(['update:accounts', 'update:accountId', 'reload', 'changed', 'close'])
const mode = ref(props.presentation === 'dialog' ? props.initialView : ''), target = ref(null), newName = ref(''), newGame = ref(DEFAULT_ACCOUNT_GAME)
const busy = ref(false), localError = ref(''), localSuccess = ref(''), copyMessage = ref(''), copyFailed = ref(false)
const gameNotice = ref('')
watch([target, newName, newGame, mode], () => { gameNotice.value = '' }, { flush: 'sync' })
const panel = ref(null), nameInput = ref(null), copyButton = ref(null), createTrigger = ref(null)
const panelId = 'account-manager-' + useId()
const { isPhone } = useViewportTier()
const desktop = computed(() => !isPhone.value)
const viewportStyle = ref({}), menuPosition = ref({})
const panelTitle = computed(() => ({ list: '游戏账号', create: '新建游戏账号', edit: '编辑游戏账号', id: '账号编号', more: '账号操作' }[mode.value]))
const editChanged = computed(() => target.value && (newName.value !== target.value.name || newGame.value !== resolvedGame(target.value)))
const dirty = computed(() => mode.value === 'create' ? !!newName.value.trim() || newGame.value !== DEFAULT_ACCOUNT_GAME : mode.value === 'edit' && !!editChanged.value)
const confirmDiscard = useUnsavedChanges(dirty, '游戏账号编辑')
let contextVersion = 0
let alive = true, identityVersion = 0, cleanup = null, moreTrigger = null
const isOpen = computed(() => !!mode.value)
useModalFocus(isOpen, panel, { initialFocus, onEscape: closePanel })
function initialFocus() { return mode.value === 'create' || mode.value === 'edit' ? nameInput.value : mode.value === 'id' ? copyButton.value : mode.value === 'list' ? createTrigger.value : panel.value?.querySelector('.more-actions button') }
function resolvedGame(account) {
  return isAccountGame(account?.game) ? account.game : activeAccount.gameFor(account?.id) || normalizeAccountGame(account?.game)
}
function readableError(error, fallback) {
  return /Failed to fetch|NetworkError|fetch/i.test(error?.message || '') ? '网络异常，请稍后重试' : error?.message || fallback
}
async function closePanel() {
  if (busy.value || !(await confirmDiscard()) || !alive || busy.value) return
  mode.value = ''; emit('close')
}
async function backToList() {
  if (busy.value || !(await confirmDiscard()) || !alive || busy.value) return
  localError.value = ''; mode.value = props.presentation === 'dialog' ? 'list' : ''
  await nextTick(); createTrigger.value?.focus()
}
function finishPanel() {
  mode.value = props.presentation === 'dialog' ? 'list' : ''
  if (props.presentation === 'dialog') nextTick(() => createTrigger.value?.focus())
}
async function allowContextChange(version, context) {
  if (props.contextDisabled) return false
  if (props.beforeSwitch && !(await props.beforeSwitch())) return false
  return valid(version) && context === contextVersion && !props.contextDisabled
}
async function openCreate(event) {
  if (props.loading || props.loadError || busy.value || props.contextDisabled) return
  event?.currentTarget?.focus()
  newName.value = ''; newGame.value = DEFAULT_ACCOUNT_GAME; target.value = null
  localError.value = ''; localSuccess.value = ''; mode.value = 'create'
  await nextTick(); nameInput.value?.focus()
}
async function openMore(account, event) {
  if (props.loading || props.loadError || busy.value) return
  moreTrigger = event.currentTarget; moreTrigger.focus()
  target.value = account; localError.value = ''; localSuccess.value = ''; mode.value = 'more'
  await nextTick(); panel.value?.querySelector('.more-actions button')?.focus()
}
async function openEdit() {
  newName.value = target.value.name; newGame.value = resolvedGame(target.value)
  mode.value = 'edit'; localError.value = ''
  await nextTick(); nameInput.value?.focus()
}
async function showId() {
  copyMessage.value = ''; copyFailed.value = false; mode.value = 'id'
  await nextTick(); copyButton.value?.focus()
}
async function copyId() {
  const id = target.value.id, version = identityVersion
  try {
    await copyText(id)
    if (valid(version) && mode.value === 'id' && target.value.id === id) { copyFailed.value = false; copyMessage.value = '已复制' }
  } catch {
    if (valid(version) && mode.value === 'id' && target.value.id === id) { copyFailed.value = true; copyMessage.value = '复制失败，请手动选择编号' }
  }
}
function valid(version) { return alive && version === identityVersion }
function publish(next) { emit('update:accounts', next); publishAccountList(next); emit('changed', next) }
async function createNewAccount() {
  const name = newName.value.trim(), game = newGame.value, version = identityVersion, context = contextVersion
  if (!name || name.length > 64 || !isAccountGame(game) || busy.value || props.loading || props.loadError) return
  busy.value = true; localError.value = ''; localSuccess.value = ''
  try {
    if (!(await allowContextChange(version, context))) return
    const created = await createAccount(name, game)
    if (!valid(version)) return
    if (!created?.id) throw new Error('账号已创建，但没有返回账号编号，请重新加载')
    const normalized = { ...created, game: isAccountGame(created.game) ? created.game : game }
    publish([...props.accounts.filter(item => item.id !== normalized.id), normalized])
    activeAccount.setGame(normalized.game, normalized.id)
    if (context === contextVersion && !props.contextDisabled) { activeAccount.set(normalized.id); emit('update:accountId', normalized.id) }
    finishPanel(); localSuccess.value = '已创建游戏账号“' + normalized.name + '”。'
  } catch (error) { if (valid(version)) localError.value = readableError(error, '游戏账号创建失败，请稍后重试') }
  finally { busy.value = false }
}
async function saveAccount() {
  const account = props.accounts.find(item => item.id === target.value?.id), name = newName.value.trim(), game = newGame.value, version = identityVersion
  if (!account || !name || name.length > 64 || !isAccountGame(game) || busy.value || props.loading || props.loadError || !editChanged.value) return
  const patch = {}
  if (name !== account.name) patch.name = name
  if (game !== resolvedGame(account)) patch.game = game
  if (!Object.keys(patch).length) { mode.value = ''; return }
  busy.value = true; localError.value = ''; localSuccess.value = ''
  let shareRevoked = false
  try {
    const context = contextVersion
    if (patch.game && account.id === activeAccount.id && !(await allowContextChange(version, context))) return
    if (!valid(version) || props.contextDisabled) return
    let updated
    if (patch.game) {
      const generation = auth.sessionGeneration
      const current = () => valid(version) && context === contextVersion && generation === auth.sessionGeneration &&
        !auth.endingSession && !props.contextDisabled && !props.loading && !props.loadError && mode.value === 'edit' &&
        target.value?.id === account.id && newName.value.trim() === name && newGame.value === game &&
        props.accounts.some(row => row.id === account.id && row.name === account.name && resolvedGame(row) === resolvedGame(account))
      const checkGame = async () => {
        const result = await checkAccountGame(account.id, patch)
        if (!current()) return null
        if (!result?.version || typeof result.requires_revocation !== 'boolean' ||
          result.name !== account.name || result.game !== resolvedGame(account)) {
          throw new Error('档案或分享状态已变化，请刷新后重新检查。')
        }
        return result
      }
      gameNotice.value = '正在检查所属游戏和分享状态…'
      let check = await checkGame()
      if (!check) return
      if (check.requires_revocation) {
        if (!check.revocation_version) throw new Error('暂时无法核对分享状态，请稍后重试。')
        const ok = await dialog.confirm({
          title: '更改所属游戏并撤销分享？', type: 'danger', confirmText: '撤销并保存',
          target: { label: account.name, meta: '所属游戏：' + check.game + ' → ' + game },
          message: '将先撤销全部分享，再保存所属游戏。原有密探 BOX 与星石背包链接将永久失效，即使保存失败也无法恢复。'
        })
        if (!ok || !current()) return
        gameNotice.value = '正在撤销分享…'
        const revoked = await revokeAccountShare(account.id, check.revocation_version).catch(error => {
          if (error?.status === 409) throw new Error('分享状态已变化，请重新保存并核对。')
          if (error?.status === 401) throw new Error('登录已过期，请重新登录。')
          if (error?.status === 403) throw new Error('暂时无法管理分享，请稍后再试或联系站务。')
          throw new Error(readableError(error, '未能确认分享已撤销，请刷新后重新检查。'))
        })
        if (!current()) return
        if (revoked?.account_id !== account.id || revoked.requires_revocation !== false) throw new Error('未能确认分享已撤销，请刷新后重新检查。')
        shareRevoked = true
        gameNotice.value = '分享已撤销，正在保存所属游戏…'
        // 游戏版本绑定分享码与修订号。重新预检，不沿用旧凭证或自动撤销新分享。
        check = await checkGame()
        if (!check) return
        if (check.requires_revocation) throw new Error('分享状态已变化。')
      }
      updated = await updateAccount(account.id, patch, check.version)
      if (!current()) return
      if (updated?.id !== account.id || updated.game !== game) throw new Error('未能确认所属游戏，请刷新后检查结果。')
    } else {
      updated = await updateAccount(account.id, patch)
    }
    if (!valid(version) || !props.accounts.some(item => item.id === account.id)) return
    const confirmed = { ...account, ...(updated || {}), id: account.id, name: updated?.name || name, game: isAccountGame(updated?.game) ? updated.game : game }
    publish(props.accounts.map(item => item.id === account.id ? { ...item, ...confirmed } : item))
    activeAccount.setGame(confirmed.game, account.id)
    finishPanel()
    localSuccess.value = shareRevoked ? '已撤销全部分享，并将所属游戏修改为「' + game + '」。' : '已保存游戏账号“' + confirmed.name + '”。'
  } catch (error) {
    if (valid(version)) localError.value = shareRevoked
      ? '分享已撤销，所属游戏未修改，请重试。'
      : readableError(error, patch.game ? '请刷新后核对分享和所属游戏。' : '游戏账号保存失败，请稍后重试')
  }
  finally { gameNotice.value = ''; busy.value = false }
}
async function remove() {
  const account = target.value, version = identityVersion
  if (!account?.id || busy.value || props.loading || props.loadError) return
  let deleted = false
  busy.value = true; localError.value = ''; localSuccess.value = ''
  try {
    const context = contextVersion
    if (account.id === activeAccount.id && !(await allowContextChange(version, context))) return
    const ok = await dialog.confirm({
      title: '删除游戏账号',
      message: '删除“' + account.name + '”后，该账号的库存、密探、特别关注、星石数据、招募档案、成就档案、广陵账房方案、活动订阅、私人日历事项及个人关卡进度和所有 API Token 都会一并清除，且不可恢复。',
      type: 'danger', confirmText: '确认删除',
    })
    if (!ok || !valid(version) || context !== contextVersion || props.contextDisabled || props.loading || props.loadError || !props.accounts.some(item => item.id === account.id)) return
    await deleteAccount(account.id)
    if (!valid(version)) return
    const next = props.accounts.filter(item => item.id !== account.id)
    publish(next)
    activeAccount.forgetGame(account.id)
    // Read the current context after DELETE resolves: the switcher may have changed it meanwhile.
    const currentId = activeAccount.id
    const nextId = next.some(item => item.id === currentId) ? currentId : next[0]?.id || ''
    if (nextId !== currentId) activeAccount.set(nextId)
    if (nextId) activeAccount.setGame(resolvedGame(next.find(item => item.id === nextId)), nextId)
    emit('update:accountId', nextId)
    finishPanel(); localSuccess.value = '已删除游戏账号“' + account.name + '”。'
    deleted = true
  } catch (error) { if (valid(version)) localError.value = readableError(error, '删除游戏账号失败，请稍后重试') }
  finally {
    busy.value = false
    if (deleted && valid(version)) { await nextTick(); createTrigger.value?.focus() }
  }
}
function moveFocus(event) {
  const options = [...panel.value.querySelectorAll('.more-actions button:not(:disabled)')], index = options.indexOf(document.activeElement)
  if (index < 0 || !['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
  event.preventDefault()
  options[event.key === 'Home' ? 0 : event.key === 'End' ? options.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + options.length) % options.length]?.focus()
}
function place() {
  const viewport = window.visualViewport, height = viewport?.height || window.innerHeight, top = viewport?.offsetTop || 0
  viewportStyle.value = { top: top + 'px', height: height + 'px', bottom: 'auto' }
  if (props.presentation === 'dialog' || mode.value !== 'more' || !moreTrigger) return
  const rect = moreTrigger.getBoundingClientRect(), width = Math.min(280, window.innerWidth - 24), below = height + top - rect.bottom - 12
  menuPosition.value = { width: width + 'px', right: Math.max(12, window.innerWidth - rect.right) + 'px', maxHeight: Math.max(0, height - 24) + 'px',
    ...(below >= 260 ? { top: rect.bottom + 4 + 'px' } : { bottom: Math.max(12, window.innerHeight - height - top + 12) + 'px' }) }
}
watch(isOpen, open => {
  cleanup?.(); cleanup = null
  if (!open) return
  place()
  const overflow = document.body.style.overflow, rootOverflow = document.documentElement.style.overflow
  document.body.style.overflow = document.documentElement.style.overflow = 'hidden'
  window.addEventListener('resize', place)
  window.visualViewport?.addEventListener('resize', place); window.visualViewport?.addEventListener('scroll', place)
  cleanup = () => {
    document.body.style.overflow = overflow; document.documentElement.style.overflow = rootOverflow
    window.removeEventListener('resize', place)
    window.visualViewport?.removeEventListener('resize', place); window.visualViewport?.removeEventListener('scroll', place)
  }
}, { flush: 'sync', immediate: true })
watch(() => [activeAccount.id, activeAccount.gameFor()], () => { contextVersion++ }, { flush: 'sync' })
watch(() => auth.userInfo?.id, () => {
  identityVersion++; mode.value = ''; emit('close'); localError.value = ''; localSuccess.value = ''
}, { flush: 'sync' })
watch(() => [props.loading, props.loadError], () => { if (props.presentation === 'page' && (props.loading || props.loadError) && !busy.value) void closePanel() })
onBeforeUnmount(() => { alive = false; cleanup?.() })
const backdropClose = useBackdropClose(closePanel, { busy })
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.game-account-manager { border: 1px solid var(--line); border-radius: 16px; background: var(--surface); }
.manager-head { border-bottom: 1px solid var(--line); }
.manager-title h2 { color: var(--theme-strong-text, var(--tea)); }
.account-count { color: var(--ink-60); }
.account-row + .account-row { border-top: 1px solid var(--line); }
.account-name { color: var(--ink); }
.account-identity p { color: var(--ink-60); }
.account-identity p span { color: var(--theme-strong-text, var(--tea)); }
.more-trigger, .panel-close { border: 0; border-radius: 8px; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.more-trigger:hover, .panel-close:hover { background: var(--cream); }
.primary-action, .secondary-action { border: 1px solid var(--line); border-radius: 8px; cursor: pointer; }
.primary-action { border-color: var(--yellow-deep); background: var(--yellow); color: var(--ink); }
.secondary-action { background: var(--surface); color: var(--theme-strong-text, var(--tea)); }
button:disabled { opacity: .55; cursor: not-allowed; }
button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.manager-state, .empty-state { color: var(--ink-60); }
.empty-state h3 { color: var(--theme-strong-text, var(--tea)); }
.text-button { border: 0; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; text-decoration: underline; }
.manager-message { border-top: 1px solid var(--line); color: var(--theme-strong-text, var(--tea)); }
.error { color: var(--theme-danger-text, var(--rouge)); }
.account-panel { border-radius: 18px 18px 0 0; box-shadow: none; color: var(--ink); }
.panel-identity { color: var(--theme-strong-text, var(--tea)); }
.panel-identity small { color: var(--ink-60); }
.name-field > span, .game-choice legend { color: var(--theme-strong-text, var(--tea)); }
.game-choice { border: 0; }
.account-panel .game-options label { color: var(--ink); cursor: pointer; }
.form-hint, .id-content > p:not(.panel-identity) { color: var(--ink-60); }
.more-actions button { border: 0; border-radius: 6px; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.more-actions button:hover { background: var(--cream); }
.more-actions .danger { border-top: 1px solid var(--line); border-radius: 0; color: var(--theme-danger-text, var(--rouge)); }
.id-content code { border: 1px solid var(--line); border-radius: 8px; background: var(--cream); user-select: text; }
.manager-settings { border-top: 1px solid var(--line); color: var(--theme-strong-text, var(--tea)); text-decoration: none; }
a:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: -3px; }
.danger-zone { border-top: 1px solid var(--line); color: var(--ink-60); }
.danger-zone .danger { color: var(--theme-danger-text, var(--rouge)); }
/* The shared danger confirmation is opened above this manager's panel. */
@media (min-width: 768px) {
  .account-panel { border-radius: 16px; }
  .account-panel-mask.is-more { background: transparent; }
  .more-panel { box-shadow: 0 4px 16px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.08); border-radius: 10px; }
}
</style>
<style scoped src="./gameAccountManagerDesktop.css"></style>
<style scoped src="./gameAccountManagerMobile.css"></style>
