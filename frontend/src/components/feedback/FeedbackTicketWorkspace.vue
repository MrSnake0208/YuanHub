<template>
  <section v-if="workflow" class="ticket-workspace fw-split" :class="{ 'show-detail': phoneDetail, 'is-player-workspace': player }" :aria-label="player ? '我的反馈' : '反馈工作台'">
    <section ref="listPanel" class="fw-list" aria-label="反馈工单列表" tabindex="-1" :inert="player && phoneDetail ? true : undefined">
      <slot name="search" />
      <div v-if="loading && (!player || !items.length)" class="fw-rows" role="status">
        <span class="sr-only skeleton-status">正在加载工单…</span>
        <div v-for="i in 7" :key="i" class="fw-row fw-skel" aria-hidden="true"><i class="skeleton-fill" /><i class="skeleton-fill" /></div>
      </div>
      <div v-else-if="error" class="fw-empty" role="alert">
        <span>{{ error }}</span>
        <button class="feedback-button fw-btn" type="button" @click="$emit('retry')"><RefreshCw :size="15" aria-hidden="true" />重新加载</button>
      </div>
      <div v-else-if="!items.length" class="fw-empty">
        <Inbox :size="26" aria-hidden="true" /><strong>{{ emptyMessage }}</strong>
        <slot name="empty" />
      </div>
      <ul v-else class="fw-rows" aria-label="反馈工单列表" :inert="player && loading ? true : undefined" :aria-busy="player && loading ? true : undefined">
        <li v-for="item in items" :key="item.id">
          <button
            class="fw-row"
            type="button"
            :class="{ selected: item.id === selectedId, 'needs-reply': !player && needsReply(item), 'is-unread': player && isUnread(item) }"
            :data-ticket-id="item.id"
            :aria-current="item.id === selectedId ? 'true' : undefined"
            @click="$emit('select', item.id)"
          >
            <span class="fw-row-title" :title="ticketTitle(item)">
              <span v-if="isUnread(item)" class="fw-row-unread"><span class="sr-only skeleton-status">新消息未读</span></span>
              {{ ticketTitle(item) }}
            </span>
            <time :datetime="item.updatedAt || item.createdAt" :title="absoluteTime(item.updatedAt || item.createdAt)">{{ relativeTime(item.updatedAt || item.createdAt) }}</time>
            <span class="fw-row-meta">
              <span v-if="player" class="feedback-player-status" :class="'status-' + item.status">{{ statusLabel(item.status, item.hasAdminReply, item) }}</span>
              <span v-else class="fw-row-name" :title="reporterName(item)">{{ reporterName(item) }}</span>
              <span v-if="showCategory" class="fw-tag" :title="categoryLabel(item.workArea)">{{ categoryLabel(item.workArea) }}</span>
              <span v-if="imageCount(item) > 0" class="fw-row-icon" :aria-label="imageCount(item) + ' 张截图'" :title="imageCount(item) + ' 张截图'"><ImageIcon :size="13" aria-hidden="true" />{{ imageCount(item) }}</span>
              <span v-if="player && item.fileCount > 0" class="fw-row-icon" :aria-label="item.fileCount + ' 个附件'" :title="item.fileCount + ' 个附件'"><Paperclip :size="13" aria-hidden="true" />{{ item.fileCount }}</span>
              <span v-if="messageCount(item) > 1" class="fw-row-icon" :aria-label="messageCount(item) + ' 条消息'" :title="messageCount(item) + ' 条消息'"><MessagesSquare :size="13" aria-hidden="true" />{{ messageCount(item) }}</span>
            </span>
            <span v-if="player && isUnread(item)" class="fw-row-state">{{ unreadReplyIds.includes(item.id) ? '有新回复' : '有新更新' }}</span>
            <span v-else-if="!player && item.parking && showParking" class="fw-row-state is-parked">搁置</span>
            <span v-else-if="!player && needsReply(item)" class="fw-row-state">{{ item.hasAdminReply ? '待回复' : '新反馈' }}</span>
          </button>
        </li>
      </ul>
      <footer v-if="(player || !loading) && !error && items.length" class="fw-pager" aria-label="工单分页">
        <span>{{ resultStart }}–{{ resultEnd }} / 共 {{ total }} 条</span>
        <div>
          <button class="fw-icon-btn" type="button" :disabled="loading || page <= 1" aria-label="首页" title="首页" @click="$emit('page', 1)"><ChevronsLeft :size="16" /></button>
          <button class="fw-icon-btn" type="button" :disabled="loading || page <= 1" aria-label="上一页" title="上一页" @click="$emit('page', page - 1)"><ChevronLeft :size="16" /></button>
          <strong v-if="player" class="fw-page-num">{{ page }} / {{ totalPages }}</strong>
          <button class="fw-icon-btn" type="button" :disabled="loading || page >= totalPages" aria-label="下一页" title="下一页" @click="$emit('page', page + 1)"><ChevronRight :size="16" /></button>
          <button class="fw-icon-btn" type="button" :disabled="loading || page >= totalPages" aria-label="末页" title="末页" @click="$emit('page', totalPages)"><ChevronsRight :size="16" /></button>
        </div>
      </footer>
      <div v-if="!phoneDetail && $slots.notice" class="fw-list-notice"><slot name="notice" /></div>
    </section>

    <section
      v-if="selectedItem && (!isPhone || !previewSelection)"
      ref="detailPanel"
      class="fw-detail"
      :class="{ 'is-short-viewport': shortViewport }"
      :style="viewportStyle"
      :role="phoneDetail ? 'dialog' : undefined"
      :aria-modal="phoneDetail || undefined"
      aria-labelledby="ticket-detail-title"
      tabindex="-1"
      @focusin="phoneDetail && revealFocusedControl()"
    >
      <slot name="detail-header" :item="selectedItem" />
      <div ref="scrollBody" class="fw-d-body"><slot name="detail" :item="selectedItem" /></div>
      <div v-if="phoneDetail && $slots.notice" class="fw-detail-notice"><slot name="notice" /></div>
      <slot name="detail-actions" :item="selectedItem" />
    </section>
    <section v-else class="fw-detail fw-detail-placeholder" aria-label="工单详情">
      <div v-if="loading" class="fw-detail-skel" aria-hidden="true"><i v-for="i in 3" :key="i" class="skeleton-fill" /></div>
      <p v-else class="fw-detail-empty">{{ !error && items.length ? '选择左侧工单查看详情' : '暂无工单详情' }}</p>
    </section>
  </section>
  <section v-else class="ticket-workspace" aria-label="反馈工单列表">
    <div class="ticket-list-panel">
      <div v-if="loading" class="ticket-state" role="status">正在加载工单...</div>
      <div v-else-if="error" class="ticket-state error" role="alert">
        <span>{{ error }}</span>
        <button type="button" @click="$emit('retry')"><RefreshCw :size="15" />重新加载</button>
      </div>
      <div v-else-if="!items.length" class="ticket-state empty">
        <Inbox :size="24" aria-hidden="true" />
        <strong>{{ emptyMessage }}</strong>
        <slot name="empty" />
      </div>
      <div v-else class="ticket-table-wrap">
        <table class="ticket-table">
          <thead>
            <tr>
              <th class="ticket-content-heading">反馈内容</th>
              <th class="ticket-category-heading">反馈板块</th>
              <th v-if="showReporter">提交人</th>
              <th>状态</th>
              <th>更新时间</th>
              <th class="ticket-operation">操作</th>
            </tr>
          </thead>
          <tbody class="ticket-rows">
            <tr
              v-for="item in items"
              :key="item.id"
              :class="{ selected: item.id === selectedId }"
              tabindex="0"
              @click="$emit('select', item.id)"
              @keydown.enter.self="$emit('select', item.id)"
            >
              <td class="ticket-summary-cell" data-label="反馈内容">
                <strong>{{ item.title || truncate(item.content, 72) }}</strong>
                <details @click.stop @keydown.stop><summary>工单编号</summary><code>{{ item.id }}</code><button class="ticket-copy" type="button" @click="copyId(item.id)">复制编号</button></details>
                <span v-if="isUnread(item)" class="ticket-unread-marker">有新更新</span>
              </td>
              <td class="ticket-area-cell" data-label="反馈板块"><span class="ticket-category">{{ categoryLabel(item.category) }}</span></td>
              <td v-if="showReporter" data-label="提交人">{{ reporterName(item) }}</td>
              <td class="ticket-status-cell" data-label="状态">
                <span class="ticket-status" :class="'status-' + item.status">{{ statusLabel(item.status, item.hasAdminReply, item) }}</span>
              </td>
              <td class="ticket-time" data-label="更新时间"><time :datetime="item.updatedAt || item.createdAt">{{ formatDate(item.updatedAt || item.createdAt) }}</time></td>
              <td class="ticket-operation" data-label="操作"><button type="button" @click.stop="$emit('select', item.id)"><MessageSquareText :size="16" aria-hidden="true" />查看反馈</button></td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-if="copyMessage" class="ticket-copy-message" role="status">{{ copyMessage }}</p>

      <footer v-if="items.length" class="ticket-pagination" aria-label="工单分页">
        <span>{{ resultStart }}-{{ resultEnd }} / 共 {{ total }} 条</span>
        <div>
          <button type="button" :disabled="page <= 1 || loading" aria-label="首页" title="首页" @click="$emit('page', 1)">
            <ChevronsLeft :size="18" />
          </button>
          <button type="button" :disabled="page <= 1 || loading" aria-label="上一页" title="上一页" @click="$emit('page', page - 1)">
            <ChevronLeft :size="18" />
          </button>
          <strong>{{ page }} / {{ totalPages }}</strong>
          <button type="button" :disabled="page >= totalPages || loading" aria-label="下一页" title="下一页" @click="$emit('page', page + 1)">
            <ChevronRight :size="18" />
          </button>
          <button type="button" :disabled="page >= totalPages || loading" aria-label="末页" title="末页" @click="$emit('page', totalPages)">
            <ChevronsRight :size="18" />
          </button>
        </div>
      </footer>
    </div>

    <Teleport to="body">
      <div v-if="selectedItem" :class="['ticket-detail-mask', { 'is-short-viewport': shortViewport }]" :style="viewportStyle" role="presentation" v-on="backdropClose">
        <section ref="detailPanel" class="ticket-detail-dialog" role="dialog" aria-modal="true" aria-labelledby="ticket-detail-title" tabindex="-1" @focusin="revealFocusedControl">
          <header class="ticket-detail-head">
            <div><h2 id="ticket-detail-title">反馈工单详情</h2></div>
            <button ref="detailCloseButton" type="button" aria-label="关闭工单详情" title="关闭" @click="$emit('close')"><X :size="22" /></button>
          </header>
          <div ref="scrollBody" class="ticket-detail-scroll">
            <div class="ticket-detail-meta">
              <div class="ticket-detail-overview">
                <span class="ticket-status ticket-detail-status" :class="'status-' + selectedItem.status">
                  {{ statusLabel(selectedItem.status, selectedItem.hasAdminReply, selectedItem) }}
                </span>
                <span v-if="showReporter" class="ticket-detail-fact">
                  <span>提交人</span>
                  <strong>{{ reporterName(selectedItem) }}</strong>
                </span>
                <span class="ticket-detail-fact">
                  <span>提交于</span>
                  <time :datetime="selectedItem.createdAt">{{ formatDate(selectedItem.createdAt) }}</time>
                </span>
              </div>
              <div class="ticket-detail-context">
                <div class="ticket-badges ticket-badges-secondary">
                  <span class="ticket-category">板块 · {{ categoryLabel(selectedItem.category) }}</span>
                </div>
                <code><span>工单</span>{{ selectedItem.id }}</code>
              </div>
            </div>
            <slot name="detail" :item="selectedItem" />
          </div>
        </section>
      </div>
    </Teleport>
  </section>
</template>

<script setup>
import { computed, nextTick, ref, watch } from 'vue'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import {
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  Image as ImageIcon,
  Inbox,
  MessageSquareText,
  MessagesSquare,
  Paperclip,
  RefreshCw,
  X
} from '@lucide/vue'

const props = defineProps({
  items: { type: Array, default: () => [] },
  selectedId: { type: String, default: '' },
  selectedItem: { type: Object, default: null },
  previewSelection: Boolean,
  loading: { type: Boolean, default: false },
  error: { type: String, default: '' },
  emptyMessage: { type: String, default: '暂无反馈工单' },
  total: { type: Number, default: 0 },
  page: { type: Number, default: 1 },
  pageSize: { type: Number, default: 20 },
  totalPages: { type: Number, default: 1 },
  showReporter: { type: Boolean, default: false },
  showParking: Boolean,
  workflow: { type: Boolean, default: false },
  player: Boolean,
  showCategory: { type: Boolean, default: true },
  backdropBusy: Boolean,
  backdropDirty: Boolean,
  confirmBackdropDiscard: Function,
  unreadFeedbackIds: { type: Array, default: () => [] },
  unreadReplyIds: { type: Array, default: () => [] },
  categoryLabel: { type: Function, required: true },
  statusLabel: { type: Function, required: true },
  formatDate: { type: Function, required: true }
})

const emit = defineEmits(['select', 'close', 'escape', 'retry', 'page'])
const listPanel = ref(null)
const detailPanel = ref(null)
const detailCloseButton = ref(null)
const copyMessage = ref('')
const { isPhone } = useViewportTier()
const selectedItem = computed(() => props.selectedItem || props.items.find(item => item.id === props.selectedId) || (props.selectedId ? { id: props.selectedId } : null))
const phoneDetail = computed(() => props.workflow && isPhone.value && Boolean(selectedItem.value) && !props.previewSelection)
const scrollBody = ref(null)
const modalOpen = () => !props.workflow && Boolean(selectedItem.value)
const backdropClose = useBackdropClose(() => emit('close'), {
  busy: () => !modalOpen() || props.backdropBusy,
  dirty: () => props.backdropDirty,
  confirmDiscard: props.confirmBackdropDiscard,
})
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(() => modalOpen() || phoneDetail.value, scrollBody, detailPanel)
useBodyScrollLock(phoneDetail)
useModalFocus(modalOpen, detailPanel, {
  preventScroll: true,
  initialFocus: () => detailCloseButton.value,
  onEscape: () => { if (!hasOpenOverlayAbove()) emit('close') }
})
useModalFocus(phoneDetail, detailPanel, {
  preventScroll: true,
  preventRestoreScroll: true,
  shouldRestoreFocus: () => isPhone.value || !detailPanel.value?.contains(document.activeElement),
  initialFocus: () => detailPanel.value?.querySelector('.fw-back'),
  onEscape: () => { if (!hasOpenOverlayAbove()) emit('escape') }
})
const resultStart = computed(() => props.total ? (props.page - 1) * props.pageSize + 1 : 0)
const resultEnd = computed(() => Math.min(props.total, resultStart.value + props.items.length - 1))

let listAnchor = null
let returnTarget = null

watch([() => props.selectedId, () => props.loading], async ([id, loading], [previousId]) => {
  if (!props.workflow) return
  if (id && id !== previousId) {
    returnTarget = null
    const index = props.items.findIndex(item => String(item.id) === id)
    if (index >= 0 || !previousId) listAnchor = { id, index }
    await nextTick()
    if (id !== props.selectedId) return
    if (scrollBody.value) scrollBody.value.scrollTop = 0
    if (!props.previewSelection) detailPanel.value?.querySelector('h2')?.focus({ preventScroll: true })
    return
  }
  if (!id && previousId && (!props.player || isPhone.value || detailPanel.value?.contains(document.activeElement))) returnTarget = listAnchor
  if (id || loading || !returnTarget) return
  await nextTick()
  if (props.selectedId || props.loading || !listPanel.value || !returnTarget) return
  const rows = [...listPanel.value.querySelectorAll('[data-ticket-id]')]
  const row = rows.find(element => element.dataset.ticketId === returnTarget.id)
    || (returnTarget.index >= 0 ? rows[Math.min(returnTarget.index, rows.length - 1)] : null)
  returnTarget = null
  row?.scrollIntoView?.({ block: 'nearest' })
  const target = row || listPanel.value
  target.focus({ preventScroll: true })
})

function absoluteTime(value) {
  return value ? new Date(value).toLocaleString('zh-CN', { hourCycle: 'h23' }) : undefined
}

function relativeTime(value) {
  if (!value) return ''
  const date = new Date(value)
  const now = new Date()
  const minutes = Math.max(0, Math.floor((now - date) / 60000))
  if (minutes < 1) return '刚刚'
  if (minutes < 60) return `${minutes} 分钟前`
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1)
  if (date.toDateString() === yesterday.toDateString()) {
    return `昨天 ${date.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })}`
  }
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours} 小时前`
  const days = Math.floor(hours / 24)
  return days < 7 ? `${days} 天前` : props.formatDate(value)
}

function ticketTitle(item) {
  return item.title || truncate(item.content, 100) || '工单 #' + item.id
}

function needsReply(item) {
  return item.status === 'OPEN' && !item.mergedIntoId && !item.parking && (!item.hasAdminReply || item.needsReply)
}

function imageCount(item) {
  return item.imageCount ?? item.messages?.reduce((total, msg) => total + (msg.images?.length || 0), 0)
}

function messageCount(item) {
  return item.messageCount ?? item.messages?.length
}

function truncate(value, length) {
  const text = String(value || '')
  return text.length > length ? text.slice(0, length) + '...' : text
}

function reporterName(item) {
  return item.reporterName || item.reporter?.userName || '未知用户'
}

function isUnread(item) {
  return item && (props.workflow && !props.player
    ? item.status === 'OPEN' && !item.mergedIntoId && !item.parking && item.teamUnread
    : props.unreadFeedbackIds.includes(String(item.id)))
}

// 详情层之上可能还压着二级弹窗（如管理端的“合并反馈”，见 main.css 的浮层刻度）：
// Escape 属于最上层弹窗，详情层必须让位，不能连带一起关闭。
function hasOpenOverlayAbove() {
  return typeof document !== 'undefined' && Boolean(document.querySelector('.modal-mask, .dialog-mask'))
}

async function copyId(id) {
  let message
  try {
    await navigator.clipboard.writeText(String(id))
    message = '工单编号已复制。'
  } catch {
    message = '复制失败，请选中编号手动复制。'
  }
  copyMessage.value = message
}
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.ticket-detail-dialog .ticket-detail-scroll :deep(textarea) { min-height: min(120px, max(48px, calc(var(--modal-viewport-height, 100vh) - 180px))); max-height: max(48px, calc(var(--modal-viewport-height, 100vh) - 180px)); }
@supports (height: 100dvh) {
  .ticket-detail-dialog .ticket-detail-scroll :deep(textarea) { min-height: min(120px, max(48px, calc(var(--modal-viewport-height, 100dvh) - 180px))); max-height: max(48px, calc(var(--modal-viewport-height, 100dvh) - 180px)); }
}
.ticket-table-wrap { border: 1px solid var(--feedback-line); border-radius: 8px; background: var(--feedback-panel); box-shadow: 0 16px 36px -32px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.42); }
.ticket-table { border-collapse: collapse; }
.ticket-table th,
.ticket-table td { border-bottom: 1px solid var(--feedback-line); color: var(--feedback-text-muted); }
.ticket-table th { background: var(--tea); color: var(--on-strong); }
.ticket-table tbody tr { outline: 0; transition: background-color .16s ease, box-shadow .16s ease; cursor: pointer; }
.ticket-table tbody tr:last-child td { border-bottom: 0; }
.ticket-table tbody tr:hover,
.ticket-table tbody tr:focus-visible,
.ticket-table tbody tr.selected { background: var(--feedback-panel-hover); box-shadow: inset 3px 0 var(--yellow-deep); }
.ticket-summary-cell strong { color: var(--feedback-text); }
.ticket-copy { border: 0; background: transparent; color: var(--feedback-text); cursor: pointer; }
.ticket-copy-message { color: var(--feedback-text); }
.ticket-summary-cell code { color: var(--feedback-text-dim); }
.ticket-summary-cell summary { color: var(--feedback-text-muted); cursor: pointer; }
.ticket-unread-marker { border: 1px solid var(--rouge); border-radius: 5px; color: var(--theme-danger-text, var(--rouge)); }
.ticket-operator { border: 1px solid var(--feedback-line-strong); border-radius: 5px; color: var(--feedback-text-muted); }
.ticket-reply-marker { color: var(--feedback-warn); }
.ticket-table time { color: var(--feedback-text-dim); }
.ticket-operation button { border: 0; background: transparent; color: var(--feedback-text); cursor: pointer; }
.ticket-operation button:hover { color: var(--theme-accent-text, var(--accent-strong)); }
.ticket-type,
.ticket-category,
.ticket-status { border: 1px solid var(--feedback-line-strong); border-radius: 5px; color: var(--feedback-text-muted); }
.ticket-type { border-color: var(--yellow-deep); background: var(--yellow); color: var(--ink); }
.ticket-category { border-color: var(--brand-blue); background: transparent; color: var(--theme-info-text, var(--brand-blue)); }
.ticket-status { border-color: transparent; }
.ticket-status.status-OPEN { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
.ticket-status.status-RESOLVED { border-color: var(--feedback-success); color: var(--feedback-success); }
.ticket-status.status-DISMISSED { border-color: var(--feedback-line-strong); color: var(--feedback-text-dim); }
.ticket-state { border: 1px solid var(--feedback-line); border-radius: 8px; background: var(--feedback-panel); color: var(--feedback-text-muted); }
.ticket-state.error { color: var(--feedback-danger); }
.ticket-state button { border: 0; background: transparent; color: var(--theme-accent-text, var(--accent-strong)); cursor: pointer; }
.ticket-state.empty strong { color: var(--feedback-text); }
.ticket-pagination { color: var(--feedback-text-dim); }
.ticket-pagination > div { border: 1px solid var(--feedback-line); border-radius: 7px; background: var(--feedback-panel); }
.ticket-pagination button { border: 0; border-left: 1px solid var(--feedback-line); background: transparent; color: var(--feedback-text-muted); cursor: pointer; }
.ticket-pagination button:first-child { border-left: 0; }
.ticket-pagination button:disabled { opacity: .3; cursor: default; }
.ticket-pagination strong { color: var(--feedback-text); }
.ticket-detail-mask {
  background: var(--theme-overlay, rgba(73, 59, 44, .52));
  backdrop-filter: blur(10px);
}
.ticket-detail-dialog { border: 1px solid var(--line); border-radius: 8px; background: var(--feedback-panel-deep); box-shadow: 0 30px 90px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.32); }
.ticket-detail-head { border-bottom: 1px solid var(--feedback-line); }
.ticket-detail-head h2 { color: var(--feedback-text); }
.ticket-detail-head > button { border: 1px solid var(--feedback-line-strong); border-radius: 7px; background: transparent; color: var(--feedback-text); cursor: pointer; }
.ticket-detail-head > button:hover { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
.ticket-list-panel { min-width: 0; }
.ticket-detail-overview { border-bottom: 1px solid var(--feedback-line); }
.ticket-detail-fact { color: var(--feedback-text-muted); }
.ticket-detail-fact > span { color: var(--feedback-text-dim); }
.ticket-detail-fact strong { color: var(--feedback-text); }
.ticket-detail-fact time { color: var(--feedback-text-muted); }
.ticket-badges-secondary .ticket-type,
.ticket-badges-secondary .ticket-category { border-color: var(--feedback-line); background: var(--feedback-panel); color: var(--feedback-text-muted); }
.ticket-detail-meta code { color: var(--feedback-text-dim); }
.ticket-detail-meta code span { color: var(--feedback-text-dim); }

@media (max-width: 767px) {
  .ticket-table-wrap { border: 0; background: transparent; }
  .ticket-table tbody tr { border: 1px solid var(--feedback-line); border-radius: 8px; background: var(--feedback-panel); }
  .ticket-table td { border-bottom: 1px solid var(--feedback-line); }
  .ticket-table td::before { content: attr(data-label); color: var(--feedback-text-dim); }
  .ticket-table .ticket-operation { border-bottom: 0; }
  .ticket-table .ticket-operation button { border: 1px solid var(--feedback-line-strong); }
  .ticket-detail-dialog { border: 0; border-radius: 0; }
}
</style>
<style scoped src="./feedbackTicketWorkspaceDesktop.css"></style>
<style scoped src="./feedbackTicketWorkspaceMobile.css"></style>

<style scoped src="./feedbackTicketWorkspaceWorkflow.css"></style>
