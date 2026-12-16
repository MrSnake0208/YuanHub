<template>
  <section class="share-manager" aria-label="链接分享" :aria-busy="busy || loading">
    <div v-if="loading" class="skeleton-list">
      <span class="sr-only skeleton-status" role="status">正在读取分享状态…</span>
      <div v-for="item in options" :key="item.scope" class="skeleton-fill" aria-hidden="true" />
    </div>
    <template v-else-if="accountId">
      <div v-if="error || unknown" class="share-banner" role="alert">
        <span>{{ error || '暂时读不到分享状态' }}</span>
        <button class="btn-line btn-sm" type="button" :disabled="busy" @click="refresh">重试</button>
      </div>
      <p v-else-if="paused" class="share-banner" role="status">站点已暂停部分或全部分享，相关链接暂时无法访问。</p>
      <p v-else-if="share?.requires_revocation && !scopes.length" class="share-banner" role="status">请先在「更多」中撤销旧分享，再重新公开。</p>

      <div class="scope-list" role="list" aria-label="可公开内容">
        <div v-for="item in rows" :key="item.scope" class="scope-row" :class="{ 'is-sub': item.tags }" role="listitem">
          <span class="scope-icon" :class="{ 'is-sub': item.tags }" aria-hidden="true">
            <component :is="item.icon" :size="item.tags ? 16 : 18" />
          </span>
          <div class="scope-copy">
            <div class="scope-title-line">
              <strong>{{ item.label }}</strong>
              <span class="state-tag" :class="{ 'is-active': item.visible, 'is-muted': item.unavailable }">
                <span class="state-dot" aria-hidden="true" />
                {{ item.visible ? '公开中' : item.unavailable ? '暂不可用' : '未公开' }}
              </span>
            </div>
            <p class="scope-desc">{{ item.detail }}</p>
          </div>
          <div class="scope-control">
            <button v-if="item.state === 'confirmation_required'" type="button" class="btn-solid btn-sm"
              :aria-label="item.label + '，确认后公开'" :disabled="busy" @click="review(item.scope)">确认后公开</button>
            <label v-else class="switch-wrap">
              <input type="checkbox" role="switch" class="field-unstyled switch-input"
                :aria-label="item.tags ? item.label : item.label + '分享'" :checked="item.visible"
                :disabled="busy || item.unavailable || (!item.tags && !canToggle(item.scope))"
                @change="toggleScope(item.scope, $event)" />
              <span class="switch-track" aria-hidden="true" />
            </label>
          </div>
        </div>
      </div>

      <section v-if="activeLinks.length" class="links-sec" aria-label="已公开的分享链接">
        <h3>分享链接</h3>
        <div class="links-list">
          <div v-for="item in activeLinks" :key="item.scope" class="link-row">
            <label class="link-info">
              <span class="link-label">{{ item.label }}</span>
              <input class="field-unstyled link-url" readonly :value="item.url" :title="item.url"
                :aria-label="item.label + '分享链接'" @focus="$event.target.select()" />
            </label>
            <div class="link-actions">
              <button type="button" class="btn-line btn-sm" :class="{ 'is-copied': copied === item.scope }"
                :aria-label="'复制' + item.label + '链接'" :disabled="busy" @click="copy(item.url, item.label + '分享链接')">
                <component :is="copied === item.scope ? Check : Copy" :size="14" aria-hidden="true" />
                <span>{{ copied === item.scope ? '已复制' : '复制链接' }}</span>
              </button>
              <a class="btn-icon visit" :href="item.url" target="_blank" rel="noopener noreferrer"
                :aria-label="'访问我的' + item.label" :aria-disabled="busy" @click="busy && $event.preventDefault()">
                <ExternalLink :size="15" aria-hidden="true" />
              </a>
            </div>
          </div>
        </div>
      </section>
      <span v-if="busy" class="sr-only skeleton-status" role="status">正在更新分享状态…</span>
      <span v-if="showProgress" class="refresh-bar" aria-hidden="true" />
      <p v-if="message && shown" class="share-feedback" role="status">{{ message }}</p>
    </template>

    <Teleport :to="managementTarget || 'body'" :disabled="!managementTarget" defer>
      <div ref="menu" class="share-more">
        <button ref="trigger" type="button" class="more-btn" aria-haspopup="menu" :aria-expanded="expanded"
          :disabled="busy || loading || !share?.requires_revocation" @click="toggleMenu">
          <MoreHorizontal :size="16" aria-hidden="true" /><span>更多</span>
        </button>
        <div v-if="expanded" class="more-menu" :class="{ above: managementTarget || above }" role="menu"
          aria-label="更多分享管理" @keydown="move">
          <button class="menu-item" type="button" role="menuitem" :disabled="!scopes.length" @click="regenerate">
            <RefreshCw :size="14" aria-hidden="true" />更换链接
          </button>
          <button v-for="item in savedInactive" :key="item.scope" class="menu-item" type="button" role="menuitem"
            @click="closeScope(item.scope)">关闭{{ item.tags ? '自定义标签' : item.label }}分享</button>
          <div class="menu-divider" role="separator" />
          <button class="menu-item is-danger" type="button" role="menuitem" @click="revoke">
            <Trash2 :size="14" aria-hidden="true" />全部撤销
          </button>
        </div>
      </div>
    </Teleport>

    <Teleport to="body">
      <div v-if="pending" class="dlg-mask">
        <div ref="panel" class="dlg-box share-review" role="dialog" aria-modal="true" :aria-labelledby="titleId" tabindex="-1">
          <header class="dlg-head">
            <span :id="titleId" class="dlg-title">
              <span class="dlg-ic ic-info" aria-hidden="true"><ShieldCheck :size="18" :stroke-width="2.2" /></span>
              {{ pending.title }}
            </span>
            <button type="button" class="dlg-close" aria-label="关闭" @click="pending = null"><X :size="18" /></button>
          </header>
          <div class="dlg-body">
            <div class="visibility-grid">
              <h4 class="vis-head is-can"><Check :size="14" aria-hidden="true" />别人能看到</h4>
              <ul v-if="pending.tags" class="tag-preview-list">
                <li v-for="tag in pending.tags" :key="tag.name">
                  <strong>{{ tag.name }}</strong><span>{{ tag.members.join('、') }}</span>
                </li>
              </ul>
              <ul v-else class="vis-list">
                <li v-for="line in pending.visible" :key="line">{{ line }}</li>
              </ul>
              <div class="vis-divider" />
              <h4 class="vis-head is-cannot"><X :size="14" aria-hidden="true" />别人看不到</h4>
              <ul class="vis-list">
                <li v-for="line in pending.hidden" :key="line">{{ line }}</li>
              </ul>
            </div>
            <p class="dlg-note">
              两个视图共用分享码，拿到任一链接的人无需登录即可查看所有公开内容。内容随云端保存自动更新，可随时在此关闭。
              <strong v-if="scopes.length">旧链接的持有者也能看到{{ pending.label }}。</strong>
              <span v-if="tagsVisible">更改分享范围后，标签需要重新确认。</span>
              <span v-if="pending.scope === 'star'">关闭星石背包分享，不会隐藏密探 BOX 中的佩戴星石。</span>
              <span v-if="pending.tags">关闭密探 BOX 会同时撤销标签公开。</span>
            </p>
          </div>
          <footer class="dlg-foot">
            <button ref="cancel" type="button" class="btn-line" @click="pending = null">取消</button>
            <button type="button" class="btn-solid approve" @click="approve">确认公开</button>
          </footer>
        </div>
      </div>
    </Teleport>
  </section>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { Check, Copy, ExternalLink, Gem, MoreHorizontal, RefreshCw, ShieldCheck, Tags, Trash2, Users, X } from '@lucide/vue'
import * as api from '../api/accountShare.js'
import { getOperatorCatalog } from '../api/operator.js'
import { auth } from '../store/auth.js'
import { instanceAllows, loadInstanceFeatures, shareMode } from '../config/instanceFeatures.js'
import { isShareVersion, sharePath } from '../utils/shareLink.js'
import { dialog } from '../utils/dialog.js'
import { useAccountActions } from '../composables/useAccountActions.js'
import { useDelayedLoading } from '../composables/useDelayedLoading.js'
import { modalFocusState, useModalFocus } from '../composables/useModalFocus.js'

const props = defineProps({ accountId: { type: String, required: true }, managementTarget: String, game: String, shown: { type: Boolean, default: true } })
const emit = defineEmits(['status-change', 'share-change'])
const titleId = 'account-share-title-' + useId()
const options = [
  {
    scope: 'operator', label: '密探 BOX', icon: Users, key: 'shareOperatorBox',
    detail: '已持有密探的档案、命盘状态与佩戴星石',
    visible: ['已持有密探的等级、星级、修为与佩戴星石', '每套命盘的「完美」「待洗」标记', '手填或截图识别的攻击与生命数值'],
    hidden: ['备注、培养目标、刷图计划与识别记录', '命盘目标词条，游客也看不到自动计算的面板数值', '自定义标签（默认私密，需单独预览后开启）'],
  },
  {
    scope: 'star', label: '星石背包', icon: Gem, key: 'shareStarBag',
    detail: '云端已保存的全部星石、背包容量与经验星曜',
    visible: ['云端已保存的全部星石词条与强化等级', '当前背包星石数量、容量与各品质经验星曜'],
    hidden: ['本机尚未同步到云端的星石改动', '账号备注与个人养成计划'],
  },
]
const tagOption = {
  scope: 'operator_tags', tags: true, label: '公开自定义标签', icon: Tags,
  detail: '允许访问者按你的标签筛选已公开的密探',
  hidden: ['标签置顶与自定义分组排序', '未持有密探以及关闭密探 BOX 后的全部标签'],
}
const option = scope => options.find(item => item.scope === scope)
const share = ref(null), loading = ref(false), busy = ref(false), error = ref(''), message = ref('')
const pending = ref(null), cancel = ref(null), panel = ref(null)
const { menu, trigger, expanded, above, toggleMenu, closeMenu, dismiss, move } = useAccountActions()
const showProgress = useDelayedLoading(busy)
const copied = ref('')
useModalFocus(computed(() => !!pending.value), panel, {
  initialFocus: () => cancel.value, onEscape: () => { pending.value = null }, preventRestoreScroll: true,
})
watch(message, (value, _, onCleanup) => {
  if (!value) return
  const timer = setTimeout(() => { message.value = ''; copied.value = '' }, 3600)
  onCleanup(() => clearTimeout(timer))
})
const scopes = computed(() => share.value?.scopes || [])
const savedTags = computed(() => scopes.value.includes('operator_tags'))
const visible = computed(() => options.filter(item => viewState(item.scope) === 'visible').map(item => item.scope))
const canPreview = computed(() => visible.value.includes('operator') && shareMode() === 'full')
const tagsVisible = computed(() => canPreview.value && savedTags.value && share.value?.custom_confirmed === true)
const rows = computed(() => {
  const items = [...options]
  if (visible.value.includes('operator')) items.splice(1, 0, tagOption)
  return items.map(item => {
    const state = item.tags ? tagState.value : viewState(item.scope)
    const detail = item.tags && !canPreview.value ? '当前仅分享养成数据，不显示自定义标签。' : item.detail
    return { ...item, detail, state, visible: state === 'visible', unavailable: state === 'unknown' || state === 'paused' }
  })
})
const tagState = computed(() => {
  if (!canPreview.value) return 'paused'
  if (tagsVisible.value) return 'visible'
  return savedTags.value ? 'confirmation_required' : 'off'
})
const unknown = computed(() => options.some(item => viewState(item.scope) === 'unknown'))
const paused = computed(() => options.some(item => viewState(item.scope) === 'paused'))
// 已保存但未公开的权限仍能单独撤回，不必先将它们重新公开。
const savedInactive = computed(() => [...options, tagOption].filter(item =>
  scopes.value.includes(item.scope) && !(item.tags ? tagsVisible.value : visible.value.includes(item.scope))))
const activeLinks = computed(() => options.filter(item => visible.value.includes(item.scope))
  .map(item => ({ scope: item.scope, label: item.label, url: link(item.scope) })))
function viewState(scope) {
  const data = share.value
  if (!data) return 'unknown'
  const state = data.states?.[scope]
  if (!instanceAllows(option(scope).key)) return state === 'paused' ? 'paused' : 'unknown'
  const saved = scopes.value.includes(scope)
  if (state === 'visible' && saved && data.available_views.includes(scope) && data.active === true && sharePath(data.share_code, scope)) return state
  if (state === 'confirmation_required' && saved && Number.isSafeInteger(data.closed_at?.[scope]) && data.closed_at[scope] >= 0) return state
  return state === 'paused' || (state === 'off' && !saved) ? state : 'unknown'
}
function canToggle(scope) {
  return !!share.value && (scopes.value.includes(scope) || (viewState(scope) === 'off' && (!share.value.requires_revocation || scopes.value.length > 0)))
}
// 外部入口的徽标仍消费原事件文案，弹窗内按可见性展示三态。
const labels = { visible: '已开启', confirmation_required: '待本人确认', paused: '站点暂停', off: '未开启', unknown: '状态未知' }
const shareStatus = scope => loading.value ? '读取中…' : busy.value ? '更新中…' : error.value ? '状态异常，请查看分享管理' : labels[viewState(scope)]
const status = computed(() => shareStatus('operator'))
const starStatus = computed(() => shareStatus('star'))
let requestSeq = 0, previewSeq = 0, staleToken
const current = (id, seq) => props.accountId === id && seq === requestSeq
function link(scope) {
  return viewState(scope) === 'visible' ? window.location.origin + sharePath(share.value.share_code, scope) : ''
}
watch(status, value => emit('status-change', value), { immediate: true, flush: 'sync' })
watch([status, starStatus, share, () => props.accountId], () => {
  emit('share-change', { accountId: props.accountId, status: status.value, starStatus: starStatus.value, link: status.value === '已开启' ? link('operator') : '', scopes: scopes.value })
}, { immediate: true })
defineExpose({ busy, copyCurrentShare: () => status.value === '已开启' ? copy(link('operator'), '分享链接') : false })

function clear() {
  requestSeq++
  previewSeq++
  dismiss()
  copied.value = ''
  pending.value = share.value = null
  loading.value = busy.value = false
  error.value = message.value = ''
}
function accept(data) {
  if (data?.account_id !== props.accountId || (props.game && data.game !== props.game) ||
      !isShareVersion(data.version) || !Number.isSafeInteger(data.revision) || data.revision < 0 ||
      typeof data.custom_confirmed !== 'boolean' || typeof data.active !== 'boolean' ||
      !Array.isArray(data.scopes) || !Array.isArray(data.available_views) ||
      options.some(({ scope }) => !Object.hasOwn(labels, data.states?.[scope])) ||
      data.available_views.some(scope => !option(scope) || !data.scopes.includes(scope) || data.states[scope] !== 'visible') ||
      data.active !== (data.available_views.length > 0) ||
      data.scopes.some(scope => !option(scope) && scope !== 'operator_tags') || typeof data.requires_revocation !== 'boolean' ||
      (data.scopes.length && !data.requires_revocation)) throw new Error()
  share.value = data
}
function fail(err, write = false) {
  share.value = null
  dismiss()
  if (err?.status === 401) error.value = '请重新登录后再操作。'
  else if (err?.status === 403) error.value = '暂时无法管理分享，请稍后再试或联系站务。'
  else if (err?.code === 'feature_disabled') error.value = '站点已暂停此项，请刷新状态。'
  else error.value = write ? '还没确认是否生效，请重试查询。' : '暂时读不到分享状态'
}
async function loadShare(refreshConfig = false) {
  clear()
  const id = props.accountId, seq = requestSeq
  if (!id) return
  if (auth.endingSession || (staleToken && auth.accessToken === staleToken)) return fail({ status: 401 })
  loading.value = true
  try {
    if (refreshConfig) await loadInstanceFeatures()
    if (!current(id, seq)) return
    const data = await api.getAccountShare(id)
    if (current(id, seq)) accept(data)
  } catch (err) { if (current(id, seq)) fail(err) }
  finally { if (current(id, seq)) loading.value = false }
}
function refresh() { if (!busy.value && !loading.value) return loadShare(true) }
async function updateShare(action, success) {
  if (!share.value || busy.value) return
  const id = props.accountId, seq = ++requestSeq
  pending.value = null
  copied.value = ''
  busy.value = true
  message.value = ''
  try {
    const data = await action(id, share.value.version)
    if (!current(id, seq)) return
    accept(data)
    message.value = success
  } catch (err) {
    if (!current(id, seq)) return
    if (err?.status === 409) {
      const read = loadShare(), revision = requestSeq
      await read
      if (current(id, revision) && !error.value) message.value = '分享设置已变化，请核对后再操作。'
    } else fail(err, true)
  } finally { if (current(id, seq)) busy.value = false }
}
async function review(scope) {
  if (!share.value || busy.value || !props.shown) return
  const id = props.accountId, seq = requestSeq, ticket = ++previewSeq
  pending.value = null
  message.value = copied.value = ''
  if (scope === 'operator_tags') {
    if (!canPreview.value || tagsVisible.value) return
    busy.value = true
    try {
      const [preview, catalog] = await Promise.all([
        api.previewAccountShareContent(id, share.value.version), getOperatorCatalog({ fresh: true }),
      ])
      if (!current(id, seq) || ticket !== previewSeq || !canPreview.value) return
      const names = new Map(catalog.operators.map(item => [item.id, item.name]))
      const tags = preview.tags.map(tag => ({ name: tag.name, members: tag.operator_ids.map(key => names.get(key)) }))
      if (!preview.preview || !tags.length || tags.some(tag => !tag.name || !tag.members.length || tag.members.some(name => !name))) throw new Error()
      pending.value = { scope, title: '确认公开自定义标签', label: '这些标签名和分组', hidden: tagOption.hidden, tags, preview: preview.preview }
    } catch (err) {
      if (!current(id, seq) || ticket !== previewSeq) return
      if (err?.code === 'share_tags_empty') message.value = '请先为已持有的密探添加标签。'
      else if (err?.status === 409) return loadShare()
      else if ([401, 403].includes(err?.status)) fail(err)
      else message.value = '暂时无法预览标签，请重试。'
    } finally { if (current(id, seq)) busy.value = false }
  } else {
    const state = viewState(scope)
    if (!canToggle(scope) || !['off', 'confirmation_required'].includes(state)) return
    const { label, visible: contents, hidden } = option(scope)
    pending.value = { scope, label, visible: contents, hidden, state, title: '确认公开' + label }
  }
}
function approve() {
  const item = pending.value
  if (!item || busy.value || !props.shown) return
  if (item.scope === 'operator_tags') {
    if (canPreview.value) return updateShare((id, version) => api.confirmAccountShareContent(id, item.preview, version), '自定义标签已公开')
    return
  }
  if (viewState(item.scope) !== item.state) return
  if (item.state === 'confirmation_required') {
    const closed = share.value.closed_at[item.scope]
    return updateShare((id, version) => api.confirmAccountShareView(id, item.scope, closed, version), '已重新公开该视图')
  }
  return updateShare((id, version) => api.setAccountShareScope(id, item.scope, true, version, true), item.label + '已公开，可复制下方链接分享。')
}
function toggleScope(scope, event) {
  const enabled = event.target.checked
  event.target.checked = scope === 'operator_tags' ? tagsVisible.value : viewState(scope) === 'visible'
  if (!share.value || busy.value || !props.shown) return
  return enabled ? review(scope) : closeScope(scope)
}
async function closeScope(scope) {
  if (expanded.value) closeMenu()
  if (!scopes.value.includes(scope) || busy.value) return
  pending.value = null
  const id = props.accountId, seq = requestSeq
  const last = scope !== 'operator_tags' && !scopes.value.some(key => key !== scope && key !== 'operator_tags')
  const affectsTags = scope === 'operator' && savedTags.value
  const lastVisible = visible.value.length === 1 && visible.value.includes(scope)
  if (last || lastVisible || affectsTags) {
    const effect = last ? '旧链接会立即失效，再次开启会生成新链接。' : lastVisible ? '关闭后将没有公开内容。' : ''
    const ok = await dialog.confirm({ title: '关闭' + option(scope).label + '分享？',
      message: (affectsTags ? '自定义标签也会一并关闭。' : '') + effect,
      confirmText: '确认关闭', type: 'danger' })
    if (!ok || !current(id, seq)) return
  }
  return updateShare((account, version) => api.setAccountShareScope(account, scope, false, version, false), '该项分享已关闭')
}
async function regenerate() {
  closeMenu()
  const id = props.accountId, seq = requestSeq
  const ok = await dialog.confirm({ title: '更换分享链接？', message: '原有密探 BOX 与星石背包链接将立即失效，标签需要重新确认。更换链接不会增加公开范围。', confirmText: '更换链接', type: 'danger' })
  if (ok && current(id, seq)) await updateShare(api.regenerateAccountShare, '已更换分享链接，旧链接已失效。')
}
async function revoke() {
  closeMenu()
  const id = props.accountId, seq = requestSeq
  const ok = await dialog.confirm({ title: '撤销全部分享？', message: '密探 BOX、自定义标签与星石背包都将关闭，两个旧链接都会立即失效。已保存的图片无法收回。', confirmText: '全部撤销', type: 'danger' })
  if (ok && current(id, seq)) await updateShare(api.revokeAccountShare, '全部分享已撤销')
}
async function copy(value, label) {
  if (!value || busy.value) return false
  const id = props.accountId, seq = requestSeq
  try {
    if (!navigator.clipboard?.writeText) throw new Error('clipboard unavailable')
    await navigator.clipboard.writeText(value)
  } catch {
    if (!current(id, seq) || !visible.value.some(scope => link(scope) === value)) return false
    const textarea = document.createElement('textarea')
    let succeeded = false
    const focused = document.activeElement
    try {
      textarea.value = value; textarea.readOnly = true
      Object.assign(textarea.style, { position: 'fixed', opacity: '0', fontSize: '16px' })
      ;(modalFocusState.panel || document.body).appendChild(textarea)
      textarea.focus({ preventScroll: true }); textarea.select()
      succeeded = document.execCommand('copy')
    }
    catch { succeeded = false }
    finally { textarea.remove(); focused?.focus({ preventScroll: true }) }
    if (!succeeded) {
      if (current(id, seq)) {
        copied.value = ''
        message.value = '复制失败，请手动选中复制'
      }
      return false
    }
  }
  const scope = visible.value.find(key => link(key) === value)
  if (!current(id, seq) || !scope) return false
  copied.value = scope
  message.value = label + '已复制'
  return true
}
watch([() => props.accountId, () => props.game, () => auth.userInfo?.id, () => auth.accessToken,
  () => auth.sessionGeneration, () => auth.endingSession], () => loadShare(), { immediate: true, flush: 'sync' })
watch(() => props.shown, () => { dismiss(); pending.value = null; previewSeq++ }, { flush: 'sync' })
watch([shareMode, ...options.map(item => () => instanceAllows(item.key))], () => {
  pending.value = null
  previewSeq++
  if (!busy.value && !loading.value && share.value && shareMode() !== 'disabled') loadShare()
}, { flush: 'post' })
function storage(event) {
  if (!event.key || event.key === 'yh_auth') {
    staleToken = auth.accessToken
    clear()
    fail({ status: 401 })
  }
}
onMounted(() => window.addEventListener('storage', storage))
onBeforeUnmount(() => { requestSeq++; window.removeEventListener('storage', storage) })
</script>

<style scoped>
.share-manager { position: relative; min-width: 0; color: var(--ink); }
.skeleton-list { padding: 16px 22px; --skeleton-row-height: 64px; }
.share-banner { display: flex; align-items: center; justify-content: space-between; gap: 8px; }

.more-btn::after { content: ''; position: absolute; inset: -6px; }
.state-tag { white-space: nowrap; }
.link-actions .btn-line { min-width: 98px; }
.link-url:focus-visible, .btn-icon:focus-visible { outline: 2px solid var(--field-focus); outline-offset: 2px; }
.link-actions :disabled, .link-actions [aria-disabled="true"], .btn-solid:disabled { opacity: .5; cursor: not-allowed; }
.dlg-body { overflow-wrap: anywhere; overscroll-behavior: contain; }
.tag-preview-list strong { max-width: 45%; }
.share-feedback { position: fixed; z-index: var(--z-toast); inset: auto 0 calc(86px + env(safe-area-inset-bottom)); width: fit-content; max-width: 85vw; margin: auto; padding: 8px 14px; border-radius: 10px; color: var(--on-strong); background: var(--tea); font-size: 13px; pointer-events: none; }
.share-more { display: flex; width: fit-content; position: relative; flex: none; }
.more-btn { display: inline-flex; align-items: center; gap: 5px; min-height: var(--control-h-sm); padding: 0 11px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink-60); font: 600 13px/1 var(--font-b); cursor: pointer; white-space: nowrap; transition: border-color .16s ease, color .16s ease, background-color .16s ease; }
.more-btn:disabled { opacity: .42; cursor: not-allowed; }
@media (hover: hover) and (pointer: fine) {
  .more-btn:hover:not(:disabled) { border-color: var(--field-line-hover); color: var(--ink); background: var(--cream); }
}
.more-btn[aria-expanded="true"] { border-color: var(--field-line-hover); color: var(--ink); background: var(--cream); }

.more-menu { position: absolute; top: calc(100% + 6px); right: 0; z-index: var(--z-popover); min-width: 156px; padding: 4px; border: 1px solid var(--field-line); border-radius: 10px; background: var(--field-pop-bg); box-shadow: var(--field-shadow); }
.more-menu.above { top: auto; bottom: calc(100% + 6px); left: 0; right: auto; max-height: min(240px, 55dvh); overflow: auto; }
.menu-divider { height: 1px; margin: 4px 6px; background: var(--line); }
.menu-item { display: flex; align-items: center; gap: 8px; width: 100%; min-height: var(--control-h); padding: 0 10px; border: 0; border-radius: 6px; background: transparent; color: var(--ink); font: 600 13.5px/1 var(--font-b); text-align: left; cursor: pointer; white-space: nowrap; }
.menu-item:disabled { opacity: .42; cursor: not-allowed; }
@media (hover: hover) and (pointer: fine) {
  .menu-item:hover:not(:disabled) { background: var(--field-option-hover); }
}
.menu-item.is-danger { color: var(--theme-danger-text, var(--rouge)); }
@media (hover: hover) and (pointer: fine) {
  .menu-item.is-danger:hover:not(:disabled) { background: var(--theme-danger-wash, rgba(166, 81, 74, .08)); }
}

.share-banner { margin: 0; padding: 11px 22px; border-bottom: 1px solid var(--line); font-size: 13.5px; color: var(--ink-60); }

/* 公开内容行 */
.scope-list { display: flex; flex-direction: column; }
.scope-row { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 14px; padding: 16px 22px; }
.scope-row + .scope-row { border-top: 1px solid var(--line); }
.scope-row.is-sub { padding-top: 13px; padding-bottom: 13px; padding-left: 52px; background: var(--theme-wash, rgba(73, 59, 44, .03)); }
.scope-icon { width: 38px; height: 38px; border-radius: 10px; background: var(--field-bg-form); border: 1px solid var(--line); color: var(--theme-strong-text, var(--tea)); display: grid; place-items: center; flex: none; }
.scope-icon.is-sub { width: 32px; height: 32px; border-radius: 8px; }
.scope-copy { min-width: 0; }
.scope-title-line { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 10px; }
.scope-title-line strong { font-size: 15px; font-weight: 700; color: var(--ink); }
.scope-row.is-sub .scope-title-line strong { font-size: 14px; }
.scope-desc { margin: 3px 0 0; font-size: 13px; line-height: 1.5; color: var(--ink-60); }

/* 三态标签：公开中 / 未公开 / 暂不可用 */
.state-tag { display: inline-flex; align-items: center; gap: 5px; font-size: 12.5px; font-weight: 600; color: var(--ink-60); }
.state-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--ink-35); }
.state-tag.is-active { color: var(--theme-success-text, #257348); }
.state-tag.is-active .state-dot { background: currentColor; }
.state-tag.is-muted { color: var(--ink-35); }

.scope-control { display: flex; align-items: center; }

/* 简洁开关（仅引用项目 token，扩展触控热区） */
.switch-wrap { position: relative; display: inline-flex; align-items: center; cursor: pointer; }
.switch-input { position: absolute; opacity: 0; width: 44px; height: 44px; margin: 0; left: -2px; cursor: pointer; }
.switch-input:disabled { cursor: not-allowed; }
.switch-track { pointer-events: none; position: relative; width: 42px; height: 24px; border-radius: 999px; border: 1px solid var(--field-line-hover); background: var(--field-bg-disabled); transition: background-color .18s ease, border-color .18s ease; }
.switch-track::after { content: ''; position: absolute; top: 2px; left: 2px; width: 18px; height: 18px; border-radius: 50%; background: var(--surface); border: 1px solid var(--line); transition: transform .18s var(--ease); }
.switch-input:checked + .switch-track { border-color: var(--field-on); background: var(--field-on); }
.switch-input:checked + .switch-track::after { border-color: transparent; background: var(--field-check-ink); transform: translateX(18px); }
.switch-input:focus-visible + .switch-track { box-shadow: 0 0 0 3px var(--field-ring); }
.switch-input:disabled + .switch-track { opacity: .45; }

/* 分享链接区 */
.links-sec { padding: 16px 22px 18px; border-top: 1px solid var(--line); }
.links-sec h3 { margin: 0 0 10px; font-size: 13.5px; font-weight: 700; color: var(--ink-60); }
.links-list { display: grid; grid-template-columns: minmax(0, 1fr); gap: 8px; }
.link-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 8px 10px 8px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--field-bg-form); }
.link-info { display: flex; align-items: center; gap: 10px; min-width: 0; flex: 1; }
.link-label { flex: none; font-size: 13px; font-weight: 700; color: var(--ink); }
.link-url { flex: 1; width: 0; border: 0; background: transparent; padding: 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--font-d); font-size: 12.5px; color: var(--ink-60); }
.link-actions { display: inline-flex; align-items: center; gap: 6px; flex: none; }

.btn-icon { display: inline-grid; place-items: center; width: var(--control-h-sm); height: var(--control-h-sm); border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink-60); text-decoration: none; transition: border-color .16s ease, color .16s ease, background-color .16s ease; }
@media (hover: hover) and (pointer: fine) {
  .btn-icon:hover { border-color: var(--field-line-hover); color: var(--ink); background: var(--cream); }
}

/* 统一按钮 */
.btn-solid,
.btn-line { display: inline-flex; align-items: center; justify-content: center; gap: 6px; flex: none; min-height: var(--control-h); padding: 0 16px; border-radius: 8px; font: 700 13.5px/1 var(--font-b); cursor: pointer; white-space: nowrap; transition: background-color .16s ease, border-color .16s ease, color .16s ease; }
.btn-sm { min-height: var(--control-h-sm); padding: 0 12px; font-size: 13px; }
.btn-solid { border: 1px solid var(--tea); background: var(--tea); color: var(--on-strong); }
@media (hover: hover) and (pointer: fine) {
  .btn-solid:hover:not(:disabled) { border-color: var(--accent); background: var(--accent); color: var(--on-strong); }
}
.btn-line { border: 1px solid var(--line); background: var(--surface); color: var(--ink); }
@media (hover: hover) and (pointer: fine) {
  .btn-line:hover:not(:disabled) { border-color: var(--field-line-hover); background: var(--cream); }
}
.btn-line.is-copied { border-color: var(--theme-success-line, #257348); color: var(--theme-success-text, #257348); }

/* 弹窗（参照 AppDialog 样式） */
.dlg-mask { position: fixed; inset: 0; z-index: var(--z-overlay-raised); display: flex; align-items: center; justify-content: center; padding: 20px; background: var(--theme-overlay, rgba(73, 59, 44, .5)); backdrop-filter: blur(3px); }
.dlg-box { width: 100%; max-width: 480px; max-height: calc(100dvh - 40px); display: flex; flex-direction: column; overflow: hidden; border: 1px solid var(--line); border-radius: 20px; background: var(--surface); color: var(--ink); box-shadow: 0 40px 80px -30px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.45); }
.dlg-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 16px 20px 0; }
.dlg-title { display: inline-flex; align-items: center; gap: 10px; font-family: var(--font-s); font-weight: 900; font-size: 17px; letter-spacing: .03em; color: var(--ink); }
.dlg-ic { width: 34px; height: 34px; border-radius: 10px; display: grid; place-items: center; flex: none; }
.dlg-ic.ic-info { background: var(--theme-wash, rgba(73, 59, 44, .08)); color: var(--ink-60); }
.dlg-close { width: var(--control-h-lg); height: var(--control-h-lg); border: 0; border-radius: 8px; background: transparent; color: var(--ink-60); display: grid; place-items: center; cursor: pointer; }
@media (hover: hover) and (pointer: fine) {
  .dlg-close:hover { background: var(--paper); color: var(--ink); }
}

.dlg-body { min-height: 0; overflow-y: auto; padding: 16px 20px 4px; }
.dlg-note { margin: 12px 0 0; font-size: 13px; line-height: 1.6; color: var(--ink-60); }

/* 能看到 / 看不到 清晰分区 */
.visibility-grid { border: 1px solid var(--line); border-radius: 10px; background: var(--field-bg-form); padding: 12px 14px; }
.vis-head { display: flex; align-items: center; gap: 6px; margin: 0 0 8px; font-size: 13.5px; font-weight: 700; }
.vis-head.is-can { color: var(--theme-success-text, #257348); }
.vis-head.is-cannot { color: var(--ink-60); }
.vis-list { margin: 0; padding-left: 18px; display: grid; gap: 5px; font-size: 13.5px; line-height: 1.55; color: var(--ink); }
.vis-divider { height: 1px; margin: 12px 0; background: var(--line); }
.tag-preview-list { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
.tag-preview-list li { display: flex; align-items: baseline; gap: 8px; padding: 7px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); font-size: 13.5px; line-height: 1.5; }
.tag-preview-list strong { flex: none; color: var(--ink); }
.tag-preview-list span { color: var(--ink-60); min-width: 0; }

.dlg-foot { display: flex; justify-content: flex-end; gap: 10px; padding: 16px 20px 18px; }
.dlg-foot .btn-solid,
.dlg-foot .btn-line { min-height: var(--control-h-lg); padding: 0 20px; }

@media (max-width: 767px) {
  .share-banner { padding: 10px 16px; }
  .scope-desc { text-wrap: balance; }
  .scope-row { padding: 14px 16px; gap: 12px; }
  .scope-row.is-sub { padding-left: 34px; }
  .links-sec { padding: 14px 16px 16px; }
  .link-row { flex-direction: column; align-items: stretch; gap: 8px; padding: 10px 12px; }
  .link-info { flex: none; flex-direction: column; align-items: flex-start; gap: 2px; }
  .link-url { flex: none; width: 100%; }
  .link-actions { width: 100%; }
  .link-actions .btn-line { flex: 1; min-height: var(--control-h); }
  .link-actions .btn-icon { width: var(--control-h); height: var(--control-h); }
  .menu-item { min-height: 42px; font-size: 15px; }
  .dlg-mask { padding: 16px; }
  .dlg-foot .btn-solid,
  .dlg-foot .btn-line { flex: 1; }
}
</style>
