<template>
  <section class="share-manager" :class="{ 'is-compact': compact }" :aria-labelledby="titleId">
    <div v-if="compact" class="share-overview">
      <p v-if="!loading && !error" class="share-summary" :class="{ 'is-active': visible.length }" role="status" aria-live="polite">
        <strong>{{ summary }}</strong>
        <span>拿到任一链接的人都能看已公开内容，无需登录。</span>
      </p>
      <button class="share-button subtle" type="button" :disabled="loading || busy" @click="refresh"><RefreshCw :size="14" aria-hidden="true" />刷新状态</button>
    </div>
    <div class="share-manager-heading">
      <slot name="heading" :title-id="titleId"><div><span class="section-kicker">分享链接</span><h2 :id="titleId">分享当前账号</h2></div></slot>
      <button v-if="!compact" class="share-button subtle" type="button" :disabled="loading || busy" @click="refresh">刷新状态</button>
      <p v-if="!compact" class="share-description">两个视图共用分享码。拿到链接的人都能看已公开内容，全部关闭后旧码失效。</p>
      <p v-else class="share-description share-immediate">开关表示已保存的选择，更改后立即生效，无需额外保存。</p>
    </div>
    <p v-if="loading" class="share-state" role="status">正在读取分享状态…</p>
    <p v-else-if="error" class="share-state is-error" role="alert">{{ error }}</p>
    <template v-else>
      <div class="share-scopes" aria-label="公开内容">
        <label v-for="option in options" :key="option.scope" class="share-scope">
          <span v-if="compact" class="share-scope-icon" aria-hidden="true"><component :is="option.scope === 'operator' ? Users : Gem" :size="22" /></span>
          <span class="share-scope-copy">{{ option.label }}<template v-if="!compact">分享</template><small class="share-scope-description">{{ option.detail }}</small><small class="share-scope-status" :class="{ 'is-enabled': visible.includes(option.scope) }">{{ shareStatus(option.scope) }}</small></span>
          <input type="checkbox" role="switch" :class="{ 'field-unstyled': compact }" :aria-label="option.label + '分享'" :checked="scopes.includes(option.scope)"
            :disabled="busy || !canToggle(option.scope)" @change="toggleScope(option.scope, $event)" />
        </label>
      </div>
      <p class="share-description share-scope-note">关闭星石背包分享，不会隐藏密探 BOX 中的佩戴星石。</p>
      <template v-for="option in options" :key="option.scope">
        <button v-if="viewState(option.scope) === 'confirmation_required'" type="button" class="share-button subtle"
          :disabled="busy" @click="review(option.scope)">重新公开{{ option.label }}</button>
      </template>
      <label v-if="scopes.includes('operator')" class="share-scope share-tag-sharing">
        <span v-if="compact" class="share-scope-icon" aria-hidden="true"><Tags :size="22" /></span>
        <span class="share-scope-copy">公开自定义标签
          <small class="share-scope-description">默认不公开。关闭密探 BOX 会同时关闭此项。</small>
          <small class="share-scope-status" :class="{ 'is-enabled': tagsVisible }">{{ tagStatus }}</small>
        </span>
        <input type="checkbox" role="switch" :class="{ 'field-unstyled': compact }" aria-label="公开自定义标签" :checked="savedTags"
          :disabled="busy || (!savedTags && !canPreview)" @change="toggleScope('operator_tags', $event)" />
      </label>
      <button v-if="savedTags && !tagsVisible && canPreview" type="button" class="share-button subtle"
        :disabled="busy" @click="review('operator_tags')">预览并重新确认标签</button>
      <section v-if="pending" class="share-review" aria-label="确认公开范围">
        <h3>{{ pending.title }}</h3>
        <p>已保存的范围：{{ scopeText(scopes) }}。{{ pending.detail }}</p>
        <ul v-if="pending.tags">
          <li v-for="tag in pending.tags" :key="tag.name"><strong>{{ tag.name }}</strong> · {{ tag.members.join('、') }}</li>
        </ul>
        <p v-if="pending.scope === 'operator'">每套命盘的完美、待洗标记也会公开，目标词条只对自己可见。游客能看到手填或识别的攻击和生命。自动计算的数值只有登录后才能看到。</p>
        <p>拿到链接的人都能看，内容会跟着你保存的数据更新。<strong v-if="scopes.length">旧链接的持有者也能看到{{ pending.label }}。</strong></p>
        <p v-if="tagsVisible">更改分享范围后，标签需要重新确认。</p>
        <div class="share-actions">
          <button ref="cancel" type="button" class="share-button subtle" @click="pending = null">取消</button>
          <button v-if="scopes.length" type="button" class="share-button subtle" @click="regenerate">先换码</button>
          <button type="button" class="share-button approve" @click="approve">{{ pending.title }}</button>
        </div>
      </section>
      <template v-if="visible.length && !busy">
        <h3 v-if="compact" class="share-links-title">分享链接</h3>
        <div v-for="option in options.filter(item => visible.includes(item.scope))" :key="option.scope" class="share-values">
          <label><span>{{ option.label }}分享链接</span><input :value="link(option.scope)" :title="link(option.scope)" readonly :aria-label="option.label + '分享链接'" @focus="compact && $event.target.select()" /></label>
          <div class="share-actions">
            <button class="share-button" type="button" :aria-label="'复制' + option.label + '链接'" :disabled="busy" @click="copy(link(option.scope), option.label + '分享链接')"><Copy v-if="compact" :size="15" aria-hidden="true" />复制<template v-if="!compact">{{ option.label }}链接</template></button>
            <a class="share-button visit" :href="link(option.scope)" :target="compact ? '_blank' : undefined" rel="noopener noreferrer" :aria-label="'访问我的' + option.label" @click="!link(option.scope) && $event.preventDefault()"><ExternalLink v-if="compact" :size="15" aria-hidden="true" />{{ compact ? '访问' : '访问我的' + option.label }}</a>
          </div>
        </div>
      </template>
      <p v-else-if="!busy" class="share-state">{{ noLink }}</p>
      <slot name="help">
        <details class="share-description share-private">
          <summary>公开范围与隐私说明</summary>
          <p>不公开备注、目标、计划或识别记录。本机未同步的星石修改不会出现在分享中。</p>
          <p>自定义标签需要预览并确认后才会公开。置顶与分组顺序不公开。</p>
        </details>
      </slot>
      <slot v-if="share?.requires_revocation" name="management" :busy="busy" :can-rotate="!!scopes.length" :regenerate="regenerate" :revoke="revoke">
        <component :is="compact ? 'details' : 'div'" class="share-actions share-code-actions">
          <summary v-if="compact"><Settings2 :size="18" aria-hidden="true" /><span>更多管理</span><ChevronDown class="share-management-chevron" :size="16" aria-hidden="true" /></summary>
          <p v-if="compact" class="share-management-label">重新生成或全部撤销后，两个分享范围的旧链接立即失效。</p>
          <button v-if="scopes.length" class="share-button subtle" type="button" :disabled="busy" @click="regenerate">{{ compact ? '重新生成分享链接' : '重新生成' }}</button>
          <button class="share-button danger" type="button" :disabled="busy" @click="revoke">全部撤销</button>
        </component>
      </slot>
    </template>
    <p v-if="busy" class="share-state" role="status" aria-live="polite">正在更新分享状态…</p>
    <p v-if="message" class="share-message" role="status" aria-live="polite">{{ message }}</p>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { ChevronDown, Copy, ExternalLink, Gem, RefreshCw, Settings2, Tags, Users } from '@lucide/vue'
import * as api from '../api/accountShare.js'
import { getOperatorCatalog } from '../api/operator.js'
import { auth } from '../store/auth.js'
import { instanceAllows, loadInstanceFeatures, shareMode } from '../config/instanceFeatures.js'
import { isShareVersion, sharePath } from '../utils/shareLink.js'
import { dialog } from '../utils/dialog.js'
import { modalFocusState } from '../composables/useModalFocus.js'

const props = defineProps({ accountId: { type: String, required: true }, compact: Boolean, game: String, shown: { type: Boolean, default: true } })
const emit = defineEmits(['status-change', 'share-change'])
const titleId = 'account-share-title-' + useId()
const options = [
  { scope: 'operator', label: '密探 BOX', detail: '公开此账号中已持有密探的档案与佩戴星石', key: 'shareOperatorBox' },
  { scope: 'star', label: '星石背包', detail: '公开云端已保存的全部星石、背包情况与经验星曜数量', key: 'shareStarBag' },
]
const option = scope => options.find(item => item.scope === scope)
const scopeText = saved => saved.map(scope => option(scope)?.label || '自定义标签').join('、') || '无'
const share = ref(null), loading = ref(false), busy = ref(false), error = ref(''), message = ref('')
const pending = ref(null), cancel = ref(null)
const scopes = computed(() => share.value?.scopes || [])
const savedTags = computed(() => scopes.value.includes('operator_tags'))
const visible = computed(() => options.filter(item => viewState(item.scope) === 'visible').map(item => item.scope))
const canPreview = computed(() => visible.value.includes('operator') && shareMode() === 'full')
const tagsVisible = computed(() => canPreview.value && savedTags.value && share.value?.custom_confirmed === true)
const summary = computed(() => {
  if (busy.value) return '分享更新中…'
  if (visible.value.length) return '分享已开启'
  if (options.some(item => viewState(item.scope) === 'unknown')) return '状态未知，请刷新'
  if (scopes.value.length) return '已保存，暂不可查看'
  return share.value?.requires_revocation ? '旧分享待撤销' : '分享未开启'
})
const tagStatus = computed(() => {
  if (busy.value) return '更新中…'
  if (tagsVisible.value) return '标签已公开'
  if (!canPreview.value) return shareMode() === 'structured' ? '现在只分享养成数据，不显示标签。' : '暂不可公开'
  return savedTags.value ? '待重新确认，确认前不会公开' : '未开启'
})
const noLink = computed(() => {
  if (!props.accountId) return '请选择账号。'
  if (scopes.value.length || share.value?.requires_revocation) return '暂无可用链接，仍可关闭已保存的选择或全部撤销。'
  return options.some(item => canToggle(item.scope)) ? '开启一种分享后，将生成分享链接。' : '暂时无法开启分享。'
})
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
  if (err?.status === 401) error.value = '请重新登录后再操作。'
  else if (err?.status === 403) error.value = '暂时无法管理分享。没有内测资格也能到「账号与连接码」验证身份并全部撤销。'
  else if (err?.code === 'feature_disabled') error.value = '站点已暂停此项，请刷新状态。'
  else error.value = write ? '还没确认是否生效，请先刷新。' : '暂时查不到公开范围，请刷新。'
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
function refresh() { return loadShare(true) }
async function updateShare(action, success) {
  if (!share.value || busy.value) return
  const id = props.accountId, seq = ++requestSeq
  pending.value = null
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
  if (!share.value || busy.value) return
  const id = props.accountId, seq = requestSeq, ticket = ++previewSeq
  pending.value = null
  message.value = ''
  if (scope === 'operator_tags') {
    if (!canPreview.value) return
    busy.value = true
    try {
      const [preview, catalog] = await Promise.all([
        api.previewAccountShareContent(id, share.value.version), getOperatorCatalog({ fresh: true }),
      ])
      if (!current(id, seq) || ticket !== previewSeq || !canPreview.value) return
      const names = new Map(catalog.operators.map(item => [item.id, item.name]))
      const tags = preview.tags.map(tag => ({ name: tag.name, members: tag.operator_ids.map(key => names.get(key)) }))
      if (!preview.preview || !tags.length || tags.some(tag => !tag.name || !tag.members.length || tag.members.some(name => !name))) throw new Error()
      pending.value = { scope, title: '确认公开标签', label: '这些标签名和分组', detail: '以下标签名和对应密探会公开。', tags, preview: preview.preview }
    } catch (err) {
      if (!current(id, seq) || ticket !== previewSeq) return
      if (err?.code === 'share_tags_empty') message.value = '请先为已持有的密探添加标签。'
      else if (err?.status === 409) return loadShare()
      else if ([401, 403].includes(err?.status)) fail(err)
      else message.value = '暂时无法预览标签，请刷新后重试。'
    } finally { if (current(id, seq)) busy.value = false }
  } else {
    const state = viewState(scope)
    if (!['off', 'confirmation_required'].includes(state)) return
    const { label, detail } = option(scope)
    pending.value = { scope, label, detail, state, title: (state === 'off' ? '确认公开' : '重新公开') + label }
  }
  await nextTick()
  cancel.value?.focus()
}
function approve() {
  const item = pending.value
  if (!item || busy.value) return
  if (item.scope === 'operator_tags') {
    if (canPreview.value) return updateShare((id, version) => api.confirmAccountShareContent(id, item.preview, version), '自定义标签已公开')
    return
  }
  if (viewState(item.scope) !== item.state) return
  if (item.state === 'confirmation_required') {
    const closed = share.value.closed_at[item.scope]
    return updateShare((id, version) => api.confirmAccountShareView(id, item.scope, closed, version), '已重新公开该视图')
  }
  return updateShare((id, version) => api.setAccountShareScope(id, item.scope, true, version, true), '分享已开启')
}
async function toggleScope(scope, event) {
  const enabled = event.target.checked
  event.target.checked = scopes.value.includes(scope)
  if (!share.value || busy.value) return
  if (enabled) return review(scope)
  pending.value = null
  const id = props.accountId, seq = requestSeq
  const last = scope !== 'operator_tags' && !scopes.value.some(key => key !== scope && key !== 'operator_tags')
  if (last || (scope === 'operator' && savedTags.value)) {
    const ok = await dialog.confirm({ title: '关闭' + option(scope).label + '分享',
      message: (scope === 'operator' ? '密探 BOX 和标签会一起关闭。' : '') + (last ? '旧链接会失效，再开启会生成新链接。' : ''),
      confirmText: '确认关闭', type: 'danger' })
    if (!ok || !current(id, seq)) return
  }
  return updateShare((account, version) => api.setAccountShareScope(account, scope, false, version, false), '该项分享已关闭')
}
async function regenerate() {
  const id = props.accountId, seq = requestSeq
  const ok = await dialog.confirm({ title: '重新生成分享链接', message: '两个旧链接都会立即失效，标签需要重新确认。换码不会增加公开范围。', confirmText: '重新生成', type: 'danger' })
  if (ok && current(id, seq)) await updateShare(api.regenerateAccountShare, '已换码，请重新发送链接。需要扩大范围时请重新确认。')
}
async function revoke() {
  const id = props.accountId, seq = requestSeq
  const ok = await dialog.confirm({ title: '撤销全部分享', message: '密探与星石分享都将关闭，两个旧链接都会立即失效。已保存的图片无法收回。', confirmText: '全部撤销', type: 'danger' })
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
    let copied = false
    const focused = document.activeElement
    try {
      textarea.value = value; textarea.readOnly = true
      Object.assign(textarea.style, { position: 'fixed', opacity: '0', fontSize: '16px' })
      ;(modalFocusState.panel || document.body).appendChild(textarea)
      textarea.focus({ preventScroll: true }); textarea.select()
      copied = document.execCommand('copy')
    }
    catch { copied = false }
    finally { textarea.remove(); focused?.focus({ preventScroll: true }) }
    if (!copied) { if (current(id, seq)) message.value = '复制失败，请手动选中复制'; return false }
  }
  if (!current(id, seq)) return false
  error.value = ''; message.value = label + '已复制'; return true
}
watch([() => props.accountId, () => props.game, () => auth.userInfo?.id, () => auth.accessToken,
  () => auth.sessionGeneration, () => auth.endingSession], () => loadShare(), { immediate: true, flush: 'sync' })
watch(() => props.shown, () => { pending.value = null; previewSeq++ }, { flush: 'sync' })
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
.share-review { margin: 12px 0; padding: 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); overflow-wrap: anywhere; }
.share-review h3 { margin: 0 0 8px; font-size: 15px; }
.share-review ul { list-style: none; padding: 0; font-size: 13px; }
.share-review li { padding: 6px 0; border-bottom: 1px solid var(--line); }
.share-review .share-actions { margin-top: 10px; flex-wrap: wrap; }
.share-review strong { color: var(--ink); }

.share-manager { border-top: 1px dashed var(--line); padding: 20px 24px 22px; background: var(--cream) }
.share-manager-heading { display: grid; grid-template-columns: minmax(0,1fr) auto; gap: 5px 12px; align-items: start }
.share-description { grid-column: 1 / -1 }
.share-manager h2 { font: 900 18px/1.3 var(--font-s); letter-spacing: .04em }
.share-manager p { color: var(--ink-60); font-size: 12.5px; line-height: 1.7 }
.section-kicker { display: block; margin-bottom: 6px; color: var(--theme-accent-text, var(--accent-strong)); font-size: 11px; font-weight: 800; letter-spacing: .14em }
.share-scopes { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 8px; margin-top: 14px }
.share-scope { display: flex; gap: 8px; align-items: center; justify-content: space-between; min-height: var(--control-h); padding: 6px 10px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); font-size: 12.5px; color: var(--ink); cursor: pointer }
.share-scope input { flex: none; width: 18px; height: 18px }
.share-scope-copy { min-width: 0; overflow-wrap: anywhere }
.share-scope-description { display: block; margin-top: 2px; color: var(--ink-60); font-size: 12px; font-weight: 400; line-height: 1.6 }
.share-scope-status { display: block; margin-top: 2px; color: var(--ink-60); font-size: 11px; font-weight: 400 }
.share-tag-sharing { margin-top: 8px }
.share-scope:focus-within { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px }
.share-private { margin-top: 8px }
.share-scope-note { margin-top: 4px }
.share-values { display: grid; gap: 8px; margin-top: 14px; min-width: 0 }
.share-values label { display: grid; gap: 6px; min-width: 0; color: var(--ink-60); font-size: 11.5px; font-weight: 800 }
.share-values input { width: 100%; min-width: 0; min-height: var(--control-h); box-sizing: border-box; padding: 5px 12px; color: var(--ink); font: 12px var(--font-d); font-weight: 400; }
.share-actions { display: flex; align-items: center; flex-wrap: wrap; gap: 8px }
.share-code-actions { margin-top: 14px; padding-top: 12px; border-top: 1px dashed var(--line) }
.share-button { min-height: var(--control-h); border: 1px solid var(--tea); border-radius: 999px; padding: 7px 12px; color: var(--on-strong); background: var(--tea); font: 700 12.5px var(--font-b); cursor: pointer }
.share-button.visit { display: inline-flex; align-items: center; justify-content: center; box-sizing: border-box; text-decoration: none; border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); background: transparent }
.share-button.subtle { border-color: var(--line); color: var(--ink-60); background: transparent }
.share-button.danger { border-color: var(--rouge); color: var(--theme-danger-text, var(--rouge)); background: transparent }
.share-button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px }
.share-button:disabled { opacity: .5; cursor: not-allowed }
.share-state,.share-message { margin-top: 14px }
.share-state.is-error { color: var(--theme-danger-text, var(--rouge)) }
.share-message { color: var(--theme-accent-text, var(--accent-strong)) }
@media(max-width:640px) {
  .share-manager { padding: 14px 16px }
  .share-actions { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)) }
  .share-button { padding: 7px 9px; font-size: 12px }
  .share-values input { font-size: 16px }
}
@media(max-width:360px) { .share-scopes { grid-template-columns: 1fr } }
/* Compact mode belongs to the operator modal; the star page keeps the base presentation. */
.share-manager.is-compact { container: account-share / inline-size; padding: 18px 24px calc(20px + env(safe-area-inset-bottom)); }
.is-compact .share-overview { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 18px; padding-bottom: 16px; border-bottom: 1px solid var(--line); }
.is-compact .share-summary { display: grid; gap: 4px; margin: 0; }
.is-compact .share-summary strong { display: inline-flex; align-items: center; gap: 8px; color: var(--ink); font-size: 14px; }
.is-compact .share-summary strong::before { content: ''; flex: none; width: 9px; height: 9px; border-radius: 50%; background: var(--ink-35); }
.is-compact .share-summary.is-active strong { color: var(--theme-success-text, #257348); }
.is-compact .share-summary.is-active strong::before { background: currentColor; }
.is-compact .share-summary > span { padding-left: 17px; font-size: 12px; }
.is-compact .share-overview > button { flex: none; margin-left: auto; }
.is-compact .share-manager-heading { align-items: center; }
.is-compact .share-immediate { grid-column: auto; margin: 0; text-align: right; font-size: 12px; }
.is-compact .share-scopes { margin-top: 10px; grid-template-columns: minmax(0, 1fr); gap: 10px; }
.is-compact .share-scope { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 12px; box-sizing: border-box; min-height: 80px; padding: 12px 14px; border-radius: 10px; background: linear-gradient(110deg, var(--surface), var(--cream)); font-size: 14px; line-height: 1.5; }
.is-compact .share-scope:hover { border-color: var(--accent); }
.is-compact .share-scope-icon { display: grid; place-items: center; width: 38px; height: 38px; border-radius: 50%; background: var(--paper); color: var(--theme-strong-text, var(--tea)); }
.is-compact .share-scope-copy { min-width: 0; font-weight: 700; }
.is-compact .share-scope-description { display: block; margin-top: 2px; color: var(--ink-60); font-size: 12px; font-weight: 400; }
.is-compact .share-scope-status { font-size: 11px; }
.is-compact .share-scope-status.is-enabled { color: var(--theme-success-text, #257348); }
.is-compact .share-scope input { appearance: none; position: relative; margin: 0; width: 40px; height: 24px; box-sizing: border-box; border: 1px solid var(--line); border-radius: 20px; background: var(--ink-35); cursor: pointer; }
.is-compact .share-scope input::after { content: ''; position: absolute; top: 2px; left: 2px; width: 18px; height: 18px; border-radius: 50%; background: var(--surface); }
.is-compact .share-scope input:checked { background: var(--tea); }
.is-compact .share-scope input:checked::after { left: 18px; }
.is-compact .share-scope input:disabled { opacity: .5; cursor: wait; }
.is-compact .share-links-title { margin: 18px 0 0; font: 800 16px/1.4 var(--font-s); }
.is-compact .share-values { grid-template-columns: minmax(0, 1fr); align-items: center; gap: 8px; box-sizing: border-box; min-height: 72px; margin-top: 10px; padding: 12px 14px; border: 1px solid var(--line); border-radius: 10px; background: var(--cream); }
.is-compact .share-values label { grid-template-columns: minmax(0, 1fr); gap: 4px; color: var(--ink); font-size: 13px; }
.is-compact .share-values input { display: block; min-height: 22px; height: 22px; padding: 0; text-overflow: ellipsis; border: 0; border-radius: 3px; background: transparent; color: var(--ink-60); font: 12px/1.6 var(--font-b); }
.is-compact .share-values input:focus { text-overflow: clip; outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.is-compact .share-values .share-actions { display: flex; justify-content: flex-end; flex-wrap: nowrap; }
.is-compact .share-button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; box-sizing: border-box; min-height: 36px; padding: 6px 10px; border-color: var(--line); border-radius: 8px; color: var(--ink); background: transparent; white-space: nowrap; }
.is-compact .share-button.danger { border-color: var(--rouge); color: var(--theme-danger-text, var(--rouge)); }
.is-compact .share-button:hover:not(:disabled) { background: var(--paper); }
.is-compact .share-code-actions { display: block; margin-top: 10px; padding: 0; border: 1px solid var(--line); border-radius: 10px; background: var(--cream); }
.is-compact .share-code-actions summary { display: flex; align-items: center; gap: 10px; box-sizing: border-box; min-height: 48px; padding: 12px 14px; border-radius: 10px; list-style: none; color: var(--theme-strong-text, var(--tea)); font-size: 13px; line-height: 1.8; cursor: pointer; }
.is-compact .share-code-actions summary::-webkit-details-marker { display: none; }
.is-compact .share-code-actions summary::marker { content: ''; }
.is-compact .share-code-actions summary > span { flex: 1; min-width: 0; font-weight: 700; }
.is-compact .share-code-actions summary > svg { flex: none; }
.is-compact .share-code-actions summary:hover,.is-compact .share-code-actions[open] summary { background: var(--paper); }
.is-compact .share-code-actions[open] .share-management-chevron { transform: rotate(180deg); }
.is-compact .share-code-actions summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.is-compact .share-management-label { margin: 0; padding: 10px 14px; border-top: 1px solid var(--line); font-size: 12px; }
.is-compact .share-code-actions > .share-button { margin: 0 0 12px 14px; }
.is-compact .share-code-actions > .share-button + .share-button { margin-left: 8px; }
@media(max-width:640px) {
  .share-manager.is-compact { padding-inline: 16px; }
  .is-compact .share-values input { height: 26px; font-size: 16px; }
  .is-compact .share-button { min-height: var(--control-h); }
}
@container account-share (min-width: 580px) {
  .is-compact .share-scopes { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .is-compact .share-values { grid-template-columns: minmax(0, 1fr) auto; }
}
@container account-share (max-width: 360px) {
  .is-compact .share-overview { align-items: flex-start; flex-wrap: wrap; }
  .is-compact .share-immediate { max-width: 130px; }
  .is-compact .share-code-actions > .share-button { display: flex; margin: 0 14px 12px; }
  .is-compact .share-code-actions > .share-button + .share-button { margin-left: 14px; }
}
</style>
