<template>
  <Teleport to="body">
    <div class="modal-mask" :style="viewportStyle" v-on="backdrop">
      <section ref="panel" class="modal sync-history" :class="{ short: shortViewport }" role="dialog"
        aria-modal="true" aria-labelledby="sync-title" tabindex="-1" @focusin="revealFocusedControl">
        <header class="modal-head">
          <h3 id="sync-title" ref="heading" tabindex="-1">{{ selected ? '预览撤销' : '同步记录' }} · {{ accountName || game }}</h3>
          <button type="button" aria-label="关闭同步记录" :disabled="committing" @click="close"><X :size="18" /></button>
        </header>
        <div ref="body" class="sync-body" tabindex="0">
          <p v-if="notice" role="status">{{ notice }}</p>
          <p v-if="error" role="alert">{{ error }}</p>
          <p v-if="loading" role="status">{{ selected ? '正在预览…' : '正在读取…' }}</p>
          <template v-else-if="selected">
            <p>{{ time(selected) }} · {{ selected.connection_name }}</p>
            <template v-if="plan">
              <strong>总抽 {{ plan.before }} → {{ plan.after }}</strong>
              <p>将整批撤销网页改动，手机记录不变。</p>
              <article v-for="group in plan.groups" :key="group.group_id">
                <h4>{{ group.pool_name || '卡池' }}</h4>
                <p v-for="row in group.rows" :key="row.type + row.key">{{ describe(row) }}</p>
              </article>
            </template>
          </template>
          <template v-else>
            <p v-if="!items.length && !error">暂无同步记录</p>
            <article v-for="item in items" :key="item.batch_id">
              <strong>{{ time(item) }}</strong> · {{ item.connection_name }}
              <p>{{ summary(item) }}</p>
              <div class="sync-result">
                <span>总抽 {{ item.before }} → {{ item.after }}</span>
                <button v-if="item.status === 'available'" type="button" class="btn ghost" @click="preview(item)">撤销</button>
                <span v-else>{{ statuses[item.status] || '无法撤销' }}</span>
              </div>
            </article>
          </template>
        </div>
        <footer class="modal-foot">
          <button v-if="selected" type="button" class="btn ghost" :disabled="committing" @click="list">返回记录</button>
          <button v-else type="button" class="btn ghost" :disabled="loading" @click="list">刷新记录</button>
          <button v-if="plan?.can_commit" type="button" class="btn primary" :disabled="committing" @click="commit">
            {{ committing ? '正在撤销…' : '确认撤销' }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { nextTick, onScopeDispose, ref, shallowRef, watch } from 'vue'
import { X } from '@lucide/vue'
import { listRecruitmentSyncBatches, previewRecruitmentUndo, commitRecruitmentUndo } from '../../api/recruitment.js'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
import { createRecruitmentId } from './createRecruitmentId.js'

const props = defineProps({ accountId: String, accountName: String, game: String, agents: Array, revision: Number })
const emit = defineEmits(['close', 'busy', 'refresh'])
const panel = ref(null), body = ref(null), heading = ref(null), open = ref(true)
const items = shallowRef([]), selected = shallowRef(null), plan = shallowRef(null)
const loading = ref(false), committing = ref(false), error = ref(''), notice = ref('')
const close = () => { if (!committing.value) emit('close') }
const backdrop = useBackdropClose(close, { busy: () => committing.value || !!selected.value })
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(open, body, panel)
useBodyScrollLock(open)
useModalFocus(open, panel, { initialFocus: () => heading.value, onEscape: close, preventRestoreScroll: true })
let generation = 0, committedRevision = null
onScopeDispose(() => { open.value = false; generation++ })

const statuses = { undone: '已撤销', expired: '7 天已过', changed: '之后网页有改动', unchanged: '仅确认对应关系' }
const labels = { append: '新增', edit: '修改', delete: '删除', restore: '恢复', progress: '校准', batch: '批次', order: '排序' }
const time = item => new Date(item.committed_at).toLocaleString('zh-CN', { hour12: false })
function summary(item) {
  return Object.entries(labels).filter(([key]) => item.actions[key])
    .map(([key, label]) => label + ' ' + item.actions[key] + (item.grouped_actions ? ' 组' : '')).join(' · ') || '无网页改动'
}
function describe({ type, hub, base, hub_agent_name: name, key }) {
  if (type === 'progress') return '已垫 ' + (hub?.count ?? '未知') + ' → ' + (base?.count ?? '未知')
  if (type === 'order') return '还原出货顺序（' + (base?.ids?.length ?? 0) + ' 条）'
  function value(row) {
    if (type === 'batch') return '批次 ' + key.slice(-4) + ' · ' + row.count + ' 抽'
    const agent = row.agent_id === hub?.agent_id && name || props.agents.find(a => a.id === row.agent_id)?.name || row.agent_id
    return [agent, row.pull_span == null ? null : row.pull_span + ' 抽', { up: 'UP', non_up: '非 UP', unknown: 'UP 未知' }[row.up_status],
      row.acquired_date, row.note, row.batch_id && '批次 ' + row.batch_id.slice(-4)].filter(Boolean).join(' · ')
  }
  if (!base || base.deleted) return '删除 ' + value(hub || base)
  if (!hub || hub.deleted) return '恢复 ' + value(base)
  return '将 ' + value(hub) + ' 改回 ' + value(base)
}
const messages = {
  sync_already_undone: '该批次已撤销。', sync_undo_expired: '已超过 7 天，无法撤销。',
  sync_undo_conflict: '网页档案已变化，请刷新记录后重试。', sync_preview_expired: '预览已过期，请重新预览。',
  sync_plan_mismatch: '撤销内容已变化，请重新预览。', sync_batch_not_found: '找不到该批次，请刷新记录。',
  recruitment_revision_conflict: '档案已变化，请刷新记录后重试。', sync_revision_conflict: '档案已变化，请刷新记录后重试。',
  sync_too_large: '本次同步内容过大，无法预览撤销。', sync_target_mismatch: '账号或游戏已变化，请刷新页面。',
  sync_quota: '预览次数已达上限，请稍后再试。', sync_busy: '同步处理中，请稍后重试。'
}
function reset(item) {
  selected.value = item
  plan.value = null
  loading.value = true
  error.value = ''
  notice.value = ''
  nextTick(() => {
    if (body.value) body.value.scrollTop = 0
    heading.value?.focus({ preventScroll: true })
  })
  return ++generation
}
async function list() {
  const id = reset(null)
  items.value = []
  try {
    const result = await listRecruitmentSyncBatches(props.accountId)
    if (generation === id) items.value = result.items
  } catch (e) {
    if (generation === id) error.value = e.message || '读取失败，请刷新记录。'
  } finally {
    if (generation === id) loading.value = false
  }
}
function request(item) {
  return { protocol: 'yuanhub.recruitment.sync.v1', account_id: props.accountId, game: props.game,
    request_id: createRecruitmentId(), sync_batch_id: item.batch_id, expected_hub_revision: item.hub_revision }
}
async function preview(item) {
  const id = reset(item)
  try {
    const result = await previewRecruitmentUndo(request(item))
    if (id !== generation) return
    if (!result.can_commit || !result.groups?.length) throw new Error('该批次没有可撤销的改动。')
    plan.value = result
  } catch (e) {
    if (id === generation) error.value = messages[e.code] || e.message || '预览失败，请返回重试。'
  } finally {
    if (id === generation) loading.value = false
  }
}
async function commit() {
  if (!plan.value?.can_commit || committing.value) return
  const id = generation
  committing.value = true
  emit('busy', true)
  try {
    const result = await commitRecruitmentUndo({ ...request(selected.value), preview_id: plan.value.preview_id, plan_hash: plan.value.plan_hash })
    if (id !== generation) return
    committedRevision = result.hub_revision
    emit('refresh', result.hub_revision)
    list()
    notice.value = '已撤销本次同步。'
  } catch (e) {
    if (id !== generation) return
    plan.value = null
    error.value = messages[e.code] || '未能确认撤销结果，请返回记录核对。'
    emit('refresh')
  } finally {
    committing.value = false
    if (open.value) emit('busy', false)
  }
}
watch(() => props.revision, () => {
  if (committing.value) return
  if (props.revision === committedRevision) return
  if (!selected.value) return list()
  generation++
  loading.value = false
  plan.value = null
  error.value = messages.sync_undo_conflict
})
list()
</script>

<style scoped>
.sync-history { display: flex; flex-direction: column; max-width: 560px; height: min(640px, 82dvh); max-height: var(--modal-viewport-height); overflow: hidden; }
.sync-history.short { display: block; overflow-y: auto; }
.sync-history button { min-height: 44px; min-width: 44px; }
.sync-history :focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.sync-body { flex: 1; overflow-y: auto; overscroll-behavior: contain; padding: 0 20px; line-height: 1.65; overflow-wrap: anywhere; }
.sync-body article, .sync-body > p { padding-block: 12px; }
.sync-body article + article { border-top: 1px solid var(--line); }
.sync-body p { margin: 0; }
.sync-result { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; margin-top: 4px; }
.sync-result .btn { flex: none; padding: 6px 16px; }
.sync-history [role="alert"] { color: var(--theme-danger-text, var(--rouge)); }
@media (max-width: 767px) {
  .sync-history { border-radius: 18px 18px 0 0; max-width: none; }
  .sync-body { padding-inline: 16px; }
  .modal-foot { padding: 12px 16px max(12px, env(safe-area-inset-bottom)); }
  .modal-foot .btn { padding-inline: 8px; }
}
</style>
