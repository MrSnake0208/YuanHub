<template>
  <article
    class="ntf-card"
    :class="{
      'is-unread': !item.readAt,
      'is-read': Boolean(item.readAt),
      'is-beta': item.refType === 'BETA',
      'is-expanded': expanded
    }"
  >
    <!-- 左侧类型图标 -->
    <div class="ntf-icon" :class="iconTone" aria-hidden="true">
      <component :is="iconComponent" :size="17" />
    </div>

    <!-- 主内容区 -->
    <div class="ntf-content">
      <!-- 顶行眉标：产品归属 + 身份标记（仅双重身份全部视图） | 右侧状态与时间 -->
      <div class="ntf-eyebrow">
        <div class="ntf-eyebrow-left">
          <span v-if="!item.readAt" class="ntf-unread-dot" aria-label="未读"></span>

          <span v-if="productMeta" class="ntf-product">
            <img
              :src="productMeta.icon"
              alt=""
              aria-hidden="true"
              class="ntf-product-icon"
              :class="{ 'is-pixel': productMeta.pixelated, 'is-scale': productMeta.scaleUp }"
            />
            <span class="ntf-product-name">{{ productLabel }}</span>
          </span>
          <span v-else class="ntf-product" :class="{ 'is-beta-tag': item.refType === 'BETA' }">
            <span>{{ item.refType === 'BETA' ? '内测资格' : item.categoryLabel || '反馈' }}</span>
          </span>

          <span
            v-if="showSideTag && item.refType !== 'BETA'"
            class="ntf-side-text"
            :class="item.side === 'manage' ? 'is-manage' : 'is-personal'"
          >
            · {{ item.side === 'manage' ? '待我处理' : '我的反馈' }}
          </span>
        </div>

        <div class="ntf-head-meta">
          <span v-if="statusMeta" class="ntf-status-pill" :class="statusMeta.tone">
            {{ statusMeta.label }}
          </span>
          <time class="ntf-time" :datetime="item.createdAt" :title="fullTimeHint">{{ relativeTime(item.createdAt) }}</time>
        </div>
      </div>

      <!-- 标题：反馈摘要首行，一眼认出是哪张反馈（内测资格用事件标题） -->
      <div class="ntf-title-row">
        <a
          class="ntf-title-link"
          :href="targetUrl || undefined"
          :aria-label="(item.readAt ? '' : '未读，') + cardTitle"
          @auxclick.middle="handleCardClick"
          @click="handleCardClick"
        >
          {{ cardTitle }}
        </a>
      </div>

      <!-- 主体：最新一条有内容的消息（回复 / 追加），状态由眉标表达；去空行，最多两行 -->
      <p class="ntf-latest" :class="{ 'is-meta-only': !latestText }">
        <strong v-if="latestLabel" class="ntf-actor">{{ latestLabel }}</strong>{{ latestText }}
      </p>

      <!-- 合并动态展开时间线：列出正文以外的更早动态 -->
      <ol v-if="expanded && otherEvents.length" class="ntf-timeline">
        <li v-for="(ev, index) in otherEvents" :key="index" class="ntf-timeline-item">
          <span class="ntf-tl-dot" aria-hidden="true"></span>
          <div class="ntf-tl-body">
            <strong class="ntf-tl-kind" :class="{ 'is-meta-only': !eventText(ev) }">{{ eventLabel(ev) }}</strong><span v-if="eventText(ev)" class="ntf-tl-text">{{ eventText(ev) }}</span>
          </div>
          <time class="ntf-tl-time" :datetime="ev.createdAt">{{ relativeTime(ev.createdAt) }}</time>
        </li>
      </ol>

      <!-- 底行工具条：展开动态 / 管理侧编号复制 / 单条已读 -->
      <div class="ntf-foot">
        <div class="ntf-foot-left">
          <button
            v-if="otherEvents.length"
            type="button"
            class="ntf-inline-btn touch-target"
            :class="{ 'is-open': expanded }"
            :aria-expanded="expanded"
            @click.stop="expanded = !expanded"
          >
            <ChevronDown :size="14" class="ntf-chevron" :class="{ 'is-open': expanded }" aria-hidden="true" />
            <span>{{ expanded ? '收起' : (item.readAt ? `共 ${item.eventCount} 条动态` : `${item.eventCount} 条新动态`) }}</span>
          </button>

          <button
            v-if="item.side === 'manage' && item.refId"
            type="button"
            class="ntf-id-btn touch-target"
            :class="{ 'is-copied': copied }"
            :aria-label="`复制关联反馈编号 ${item.refId}`"
            :title="`复制关联反馈编号 ${item.refId}`"
            @click.stop="copyRefId"
          >
            <component :is="copied ? Check : Copy" :size="12" aria-hidden="true" />
            <code aria-live="polite">{{ copyLabel || item.refId }}</code>
          </button>

          <span v-if="item.refType === 'BETA'" class="ntf-beta-hint">
            前往内测专区查看权限
          </span>
        </div>

        <div class="ntf-foot-right">
          <button
            v-if="!item.readAt"
            type="button"
            class="ntf-read-btn touch-target"
            :disabled="busy"
            @click.stop="$emit('mark-read', item)"
          >
            <Check :size="13" aria-hidden="true" />
            <span>标为已读</span>
          </button>
          <span v-else class="ntf-read-done" aria-label="已读">
            <Check :size="13" aria-hidden="true" />
            <span>已读</span>
          </span>

        </div>
      </div>

      <p v-if="errorMessage" class="ntf-inline-error" role="alert">
        {{ errorMessage }}
        <button type="button" :disabled="busy" class="ntf-retry-inline" @click.stop="$emit('mark-read', item)">重试</button>
      </p>
    </div>
  </article>
</template>

<script setup>
import { computed, onBeforeUnmount, ref } from 'vue'
import { copyText } from '@/utils/copyText.js'
import {
  Archive,
  Check,
  CheckCircle2,
  ChevronDown,
  Copy,
  Inbox,
  MessagesSquare,
  MessageSquareText,
  Sparkles
} from '@lucide/vue'

const props = defineProps({
  item: { type: Object, required: true },
  canManage: Boolean,
  now: { type: Number, required: true },
  showSideTag: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  errorMessage: { type: String, default: '' }
})

const emit = defineEmits(['open', 'mark-read'])

const expanded = ref(false)
const copyLabel = ref('')
const copied = computed(() => copyLabel.value === '已复制编号')
let copyTimer = null

function normalizeText(raw) {
  if (!raw) return ''
  return String(raw).replace(/\s+/g, ' ').trim()
}

function relativeTime(time) {
  const mins = Math.floor((props.now - Date.parse(time)) / 60000)
  if (!Number.isFinite(mins)) return ''
  if (mins < 1) return '刚刚'
  if (mins < 60) return `${mins}分钟前`
  const hours = Math.floor(mins / 60)
  if (hours < 24) return `${hours}小时前`
  const days = Math.floor(hours / 24)
  return days < 30 ? `${days}天前` : `${Math.floor(days / 30)}个月前`
}

// 工单所属产品由反馈服务的 FeedbackProduct.of 判定。
const products = {
  maayuan: { label: 'MaaYuan', icon: '/icons/maa.webp', pixelated: true },
  yuanhub: { label: 'YuanHub', icon: '/brand/yuanhub-logo.webp' },
  yuanassist: { label: 'YuanAssist', icon: '/icons/yuanassist.webp', scaleUp: true }
}
const productMeta = computed(() => props.item.refType === 'FEEDBACK' && products[props.item.product])
const productLabel = computed(() => {
  const { product, categoryLabel } = props.item
  const label = productMeta.value?.label
  return product === 'yuanhub' && categoryLabel && categoryLabel !== label ? `${label} · ${categoryLabel}` : label
})

const targetUrl = computed(() => {
  if (props.item.refType === 'BETA') return '/beta'
  if (props.item.refType !== 'FEEDBACK' || !props.item.refId || props.item.canViewTicket === false) return ''
  if (props.item.side === 'manage' && !props.canManage) return ''
  const base = props.item.side === 'manage' ? '/feedback/manage' : '/feedback'
  return `${base}?id=${encodeURIComponent(props.item.refId)}`
})

const iconComponent = computed(() => {
  const { kind, feedbackStatus } = props.item
  if (kind === 'BETA_GRANTED') return Sparkles
  if (kind === 'FEEDBACK_ASSIGNED') return Inbox
  if (kind === 'FEEDBACK_MESSAGE_FROM_REPORTER') return MessagesSquare
  if (kind === 'FEEDBACK_REPLY') return MessageSquareText
  if (kind === 'FEEDBACK_STATUS_UPDATED') {
    return feedbackStatus === 'DISMISSED' ? Archive : CheckCircle2
  }
  return MessageSquareText
})

const iconTone = computed(() => {
  const { kind, feedbackStatus } = props.item
  if (kind === 'BETA_GRANTED') return 'tone-beta'
  if (kind === 'FEEDBACK_ASSIGNED' || kind === 'FEEDBACK_MESSAGE_FROM_REPORTER') return 'tone-message'
  if (kind === 'FEEDBACK_REPLY') return 'tone-reply'
  if (kind === 'FEEDBACK_STATUS_UPDATED') {
    return feedbackStatus === 'DISMISSED' ? 'tone-closed' : 'tone-resolved'
  }
  return 'tone-message'
})

// 内部工单状态只有 OPEN / RESOLVED / DISMISSED；文案与「我的反馈」「反馈管理」一致
const statusMeta = computed(() => {
  const st = props.item.feedbackStatus
  if (!st) return null
  if (st === 'OPEN') return props.item.side === 'manage'
    ? { label: '待处理', tone: 'is-open' }
    : { label: '处理中', tone: 'is-progress' }
  if (st === 'RESOLVED') return { label: '已完成', tone: 'is-resolved' }
  if (st === 'DISMISSED') return { label: '已关闭', tone: 'is-closed' }
  return null
})

function firstLine(raw) {
  const line = String(raw || '').split(/\n/).find(s => s.trim()) || ''
  return normalizeText(line)
}

const cardTitle = computed(() => {
  if (props.item.events?.length && props.item.feedbackSummary) return firstLine(props.item.feedbackSummary)
  return props.item.title || '站内通知'
})

const TEXT_KINDS = ['FEEDBACK_MESSAGE_FROM_REPORTER', 'FEEDBACK_REPLY', 'FEEDBACK_AREA_CHANGED', 'BETA_GRANTED']

function eventLabel(ev) {
  if (ev.kind === 'FEEDBACK_AREA_CHANGED') return `${ev.actor || '管理员'} 调整了板块：`
  const actor = ev.actor || props.item.reporterName || '玩家'
  if (ev.kind === 'FEEDBACK_ASSIGNED') return `${actor} 提交了新反馈`
  if (ev.kind === 'FEEDBACK_MESSAGE_FROM_REPORTER') return `${actor} 追加：`
  if (ev.kind === 'FEEDBACK_REPLY') return '管理员回复：'
  if (ev.kind === 'FEEDBACK_STATUS_UPDATED') {
    const labels = { OPEN: '重新开启', DISMISSED: '已关闭', RESOLVED: '已完成' }
    return `反馈${labels[ev.summary] || statusMeta.value?.label || '状态已更新'}`
  }
  return ''
}

// 新反馈的内容已在标题里，状态变更没有正文，均不重复显示
function eventText(ev) {
  return TEXT_KINDS.includes(ev.kind) ? normalizeText(ev.summary) : ''
}

const events = computed(() => props.item.events || [])
const primaryEvent = computed(() => events.value.find(ev => eventText(ev)) || events.value[0] || {})
const otherEvents = computed(() => events.value.filter(ev => ev !== primaryEvent.value))
const latestLabel = computed(() => eventLabel(primaryEvent.value))
const latestText = computed(() => events.value.length ? eventText(primaryEvent.value) : normalizeText(props.item.body))
const fullTimeHint = computed(() => props.item.createdAt ? new Date(props.item.createdAt).toLocaleString() : '')

function handleCardClick(event) {
  if (!targetUrl.value || event.altKey) return
  const native = event.ctrlKey || event.metaKey || event.shiftKey || event.button === 1
  if (!native) event.preventDefault()
  emit('open', { item: props.item, targetUrl: native ? '' : targetUrl.value })
}

async function copyRefId() {
  try {
    await copyText(props.item.refId)
    copyLabel.value = '已复制编号'
  } catch {
    copyLabel.value = '复制失败，请重试'
  }
  clearTimeout(copyTimer)
  copyTimer = setTimeout(() => { copyLabel.value = '' }, 1500)
}

onBeforeUnmount(() => clearTimeout(copyTimer))
</script>

<style scoped>
.ntf-card {
  position: relative;
  display: grid;
  grid-template-columns: 36px minmax(0, 1fr);
  gap: 14px;
  padding: 15px 18px 12px 18px;
  border-radius: 14px;
  border: 1px solid var(--line);
  background: var(--theme-surface, var(--surface));
  transition: background-color .22s var(--ease), border-color .22s var(--ease), opacity .22s var(--ease);
}

/* 左侧未读强调条（不占用内边距变化，原位淡出） */
.ntf-card::before {
  content: '';
  position: absolute;
  left: 0;
  top: 12px;
  bottom: 12px;
  width: 3px;
  border-radius: 0 3px 3px 0;
  background: var(--theme-accent-text, var(--accent));
  opacity: 0;
  transition: opacity .22s var(--ease);
  pointer-events: none;
}

.ntf-card.is-unread {
  background: var(--theme-surface, var(--surface));
  border-color: var(--theme-line, rgba(156, 122, 77, .42));
}

.ntf-card.is-unread::before {
  opacity: 1;
}

.ntf-card.is-unread.is-beta::before {
  background: var(--theme-accent-text, var(--yellow-deep));
}

/* 已读态：退回纸面，与未读形成一眼可辨的视觉层次 */
.ntf-card.is-read {
  background: var(--theme-wash, rgba(255, 253, 246, .52));
  border-color: var(--theme-wash-strong, var(--line));
}

.ntf-card:hover {
  border-color: var(--theme-accent-text, var(--tea));
}

.ntf-card.is-read:hover {
  border-color: var(--theme-line, var(--tea));
}

.ntf-card:hover .ntf-title-link {
  color: var(--theme-strong-text, var(--tea));
}

.ntf-card.is-read:hover .ntf-title-link {
  color: var(--ink);
}

.ntf-card:has(.ntf-title-link:focus-visible) {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 2px;
}

/* 图标徽章：按通知语义区分暖橙（待处理/追加）、海盐蓝（管理员回复）、松绿（已完成）、中性灰（已关闭） */
.ntf-icon {
  width: 36px;
  height: 36px;
  border-radius: 10px;
  display: grid;
  place-items: center;
  flex: none;
  margin-top: 1px;
}

.ntf-icon.tone-message {
  background: var(--theme-wash-strong, rgba(215, 137, 53, .14));
  color: var(--theme-accent-text, var(--accent-strong));
}

.ntf-icon.tone-reply {
  background: var(--theme-info-wash, rgba(91, 106, 140, .12));
  color: var(--theme-info-text, var(--slate));
}

.ntf-icon.tone-resolved {
  background: var(--theme-success-wash, rgba(96, 133, 106, .14));
  color: var(--theme-success-text, #35533d);
}

.ntf-icon.tone-closed {
  background: var(--theme-wash, rgba(73, 59, 44, .07));
  color: var(--ink-60);
}

.ntf-icon.tone-beta {
  background: var(--theme-accent-bg, rgba(239, 210, 142, .4));
  color: var(--theme-accent-text, var(--accent-strong));
}

.ntf-card.is-read .ntf-icon {
  opacity: .72;
}

/* 内容主体：通过有主次的竖向间距拉开「眉标+标题」「正文」「底行」节奏 */
.ntf-content {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

/* 顶行眉标 */
.ntf-eyebrow {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-width: 0;
  margin-bottom: 5px;
}

.ntf-eyebrow-left {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  overflow: hidden;
}

.ntf-unread-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--rouge);
  flex: none;
}

.ntf-product {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  font-size: 12px;
  font-weight: 700;
  color: var(--ink-60);
  white-space: nowrap;
}

.ntf-product-name {
  overflow: hidden;
  text-overflow: ellipsis;
}

.ntf-product-icon {
  width: 16px;
  height: 16px;
  border-radius: 4px;
  object-fit: contain;
  display: block;
  flex: none;
}

.ntf-product-icon.is-pixel {
  image-rendering: pixelated;
}

.ntf-product-icon.is-scale {
  transform: scale(1.1);
}

.ntf-product.is-beta-tag {
  padding: 1px 7px;
  border-radius: 6px;
  background: var(--theme-accent-bg, rgba(239, 210, 142, .38));
  color: var(--theme-accent-text, var(--accent-strong));
  font-size: 11px;
}

/* 身份标注退为中性次色，避免与红点、状态徽标互相抢色 */
.ntf-side-text {
  flex: none;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink-35);
  white-space: nowrap;
}

.ntf-title-row {
  display: flex;
  align-items: center;
  gap: 6px 8px;
  min-width: 0;
  margin-bottom: 5px;
}

/* 整卡点击链接（stretched link，原生支持 Ctrl/⌘ 新标签） */
.ntf-title-link {
  flex: 1;
  min-width: 0;
  color: var(--ink);
  font-size: 15px;
  font-weight: 800;
  line-height: 1.42;
  text-decoration: none;
  outline: none;
  display: -webkit-box;
  -webkit-line-clamp: 1;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
  transition: color .18s var(--ease);
}

.ntf-title-link[href]::after {
  content: '';
  position: absolute;
  inset: 0;
  z-index: 1;
  border-radius: inherit;
}

.ntf-card.is-read .ntf-title-link {
  font-weight: 600;
  color: var(--ink-60);
}

.ntf-head-meta {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex: none;
}

.ntf-status-pill {
  display: inline-flex;
  align-items: center;
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 700;
  line-height: 1.5;
  white-space: nowrap;
}

.ntf-card.is-read .ntf-status-pill {
  opacity: .84;
}

/* 语义克制：绛红专留未读红点与计数；待处理用暖橙，处理中用海盐蓝，已完成用松绿，已关闭用中性灰 */
.ntf-status-pill.is-open {
  background: var(--theme-wash-strong, rgba(215, 137, 53, .14));
  color: var(--theme-accent-text, var(--accent-strong));
}

.ntf-status-pill.is-progress {
  background: var(--theme-info-wash, rgba(91, 106, 140, .12));
  color: var(--theme-info-text, var(--slate));
}

.ntf-status-pill.is-resolved {
  background: var(--theme-success-wash, rgba(96, 133, 106, .14));
  color: var(--theme-success-text, #35533d);
}

.ntf-status-pill.is-closed {
  background: var(--theme-wash, rgba(73, 59, 44, .07));
  color: var(--ink-60);
}

.ntf-time {
  font-family: var(--font-d);
  font-size: 12px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--ink-35);
  white-space: nowrap;
}

/* 最新动态正文：降一档色阶，把第一视觉重心让给反馈摘要标题 */
.ntf-latest {
  font-size: 13px;
  line-height: 1.58;
  color: var(--ink-60);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
}

.ntf-actor {
  margin-right: 4px;
  font-weight: 700;
  color: var(--ink);
}

.ntf-latest.is-meta-only .ntf-actor {
  margin-right: 0;
  font-weight: 600;
  color: var(--ink-60);
}

.ntf-card.is-read .ntf-latest {
  color: var(--ink-35);
}

.ntf-card.is-read .ntf-actor {
  font-weight: 600;
  color: var(--ink-60);
}

.ntf-card.is-read .ntf-latest.is-meta-only .ntf-actor {
  color: var(--ink-35);
}

/* 合并动态时间线：去套娃外框，用虚线分隔 + 细竖轴融入卡片 */
.ntf-timeline {
  position: relative;
  list-style: none;
  margin-top: 10px;
  padding: 10px 0 2px;
  border-top: 1px dashed var(--theme-wash-strong, var(--line));
  display: grid;
  gap: 8px;
}

.ntf-timeline-item {
  position: relative;
  display: grid;
  grid-template-columns: 12px minmax(0, 1fr) auto;
  align-items: baseline;
  gap: 8px;
  font-size: 12px;
  line-height: 1.55;
}

.ntf-timeline-item:not(:last-child)::before {
  content: '';
  position: absolute;
  left: 5.5px;
  top: 13px;
  bottom: -11px;
  width: 1px;
  background: var(--line);
  opacity: .55;
}

.ntf-tl-dot {
  position: relative;
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--ink-35);
  justify-self: center;
  align-self: start;
  margin-top: 6px;
}

.ntf-tl-body {
  min-width: 0;
  color: var(--ink-60);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
}

.ntf-tl-kind {
  margin-right: 4px;
  font-weight: 700;
  color: var(--ink);
}

.ntf-tl-kind.is-meta-only {
  margin-right: 0;
  font-weight: 600;
  color: var(--ink-60);
}

.ntf-card.is-read .ntf-tl-kind {
  font-weight: 600;
  color: var(--ink-60);
}

.ntf-card.is-read .ntf-tl-kind.is-meta-only {
  color: var(--ink-35);
}

.ntf-tl-text {
  color: var(--ink-60);
}

.ntf-card.is-read .ntf-tl-text {
  color: var(--ink-35);
}

.ntf-tl-time {
  font-family: var(--font-d);
  font-size: 11px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--ink-35);
  white-space: nowrap;
}

/* 底部工具行：左右无框文字按钮负边距对齐内容左右轴 */
.ntf-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  min-height: 26px;
  margin-top: 8px;
}

.ntf-foot-left,
.ntf-foot-right {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 10px;
  min-width: 0;
}

.ntf-inline-btn,
.ntf-id-btn,
.ntf-read-btn,
.ntf-retry-inline {
  position: relative;
  z-index: 2;
  cursor: pointer;
  font-family: var(--font-b);
}

.ntf-inline-btn {
  flex: none;
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 26px;
  padding: 0 6px;
  margin-left: -6px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--ink-60);
  font-size: 12px;
  font-weight: 700;
  transition: color .2s var(--ease), background-color .2s var(--ease);
}

.ntf-inline-btn:hover {
  color: var(--ink);
  background: var(--theme-wash-strong, rgba(73, 59, 44, .06));
}

.ntf-inline-btn.is-open {
  color: var(--theme-accent-text, var(--accent-strong));
}

.ntf-chevron {
  transition: transform .2s var(--ease);
}

.ntf-chevron.is-open {
  transform: rotate(180deg);
}

.ntf-id-btn {
  min-width: 0;
  max-width: 100%;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 24px;
  padding: 0 6px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-35);
  font-size: 11px;
  transition: color .2s var(--ease), background-color .2s var(--ease);
}

.ntf-id-btn:first-child {
  margin-left: -6px;
}

.ntf-id-btn svg {
  flex: none;
}

.ntf-id-btn code {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-d);
  font-size: 11px;
  font-weight: 600;
}

.ntf-id-btn:hover {
  color: var(--ink);
  background: var(--theme-wash-strong, rgba(73, 59, 44, .08));
}

.ntf-id-btn.is-copied {
  color: var(--theme-success-text, #35533d);
}

.ntf-beta-hint {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink-35);
}

.ntf-read-btn,
.ntf-read-done {
  box-sizing: border-box;
  width: 84px;
  white-space: nowrap;
  justify-content: flex-end;
}

.ntf-read-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-width: 74px;
  height: 26px;
  padding: 0 8px;
  margin-right: -8px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  font-size: 12px;
  font-weight: 700;
  transition: background-color .2s var(--ease), color .2s var(--ease);
}

.ntf-read-btn:hover:not(:disabled) {
  background: var(--theme-wash-strong, rgba(239, 210, 142, .3));
}

.ntf-read-btn:disabled {
  opacity: .5;
  cursor: not-allowed;
}

/* 与标为已读保持同尺寸与同右轴对齐，点击已读原地切换无跳动 */
.ntf-read-done {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  min-width: 74px;
  height: 26px;
  padding: 0 8px;
  margin-right: -8px;
  font-size: 12px;
  font-weight: 600;
  color: var(--ink-35);
}

.ntf-inline-error {
  position: relative;
  z-index: 2;
  margin-top: 4px;
  font-size: 12px;
  font-weight: 700;
  color: var(--ink);
}

.ntf-retry-inline {
  margin-left: 6px;
  border: 0;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  font-size: 12px;
  font-weight: 800;
  text-decoration: underline;
  text-underline-offset: 2px;
}

@media (max-width: 767px) {
  /* 手机去掉类型图标，把宽度让给两行标题 */
  .ntf-card {
    grid-template-columns: minmax(0, 1fr);
    gap: 0;
    padding: 12px 14px 10px 15px;
    border-radius: 13px;
  }

  .ntf-icon {
    display: none;
  }

  .ntf-eyebrow {
    gap: 6px;
    margin-bottom: 4px;
  }

  .ntf-eyebrow-left {
    gap: 5px;
  }

  .ntf-product {
    font-size: 11.5px;
  }

  .ntf-side-text {
    font-size: 11px;
  }

  .ntf-head-meta {
    gap: 6px;
  }

  .ntf-time {
    font-size: 11px;
  }

  .ntf-title-row {
    margin-bottom: 4px;
  }

  .ntf-title-link {
    font-size: 14px;
    line-height: 1.44;
    -webkit-line-clamp: 2;
  }

  .ntf-latest {
    font-size: 13px;
    line-height: 1.54;
  }

  .ntf-timeline {
    margin-top: 8px;
    padding-top: 8px;
    gap: 7px;
  }

  .ntf-timeline-item {
    grid-template-columns: 10px minmax(0, 1fr) auto;
    gap: 6px;
    font-size: 12px;
  }

  .ntf-timeline-item:not(:last-child)::before {
    left: 4.5px;
  }

  .ntf-foot {
    flex-wrap: nowrap;
    gap: 6px;
    margin-top: 7px;
  }

  .ntf-foot-left {
    flex-wrap: nowrap;
    gap: 6px;
  }

  .ntf-foot-right {
    flex: none;
  }

  .ntf-read-btn,
  .ntf-read-done {
    width: 78px;
    min-width: 68px;
    padding: 0 7px;
    margin-right: -7px;
    font-size: 11.5px;
  }

  .ntf-inline-btn {
    font-size: 11.5px;
  }

  /* 清掉手机点按后的 hover/active 残留底色 */
  .ntf-card:hover {
    border-color: var(--line);
  }

  .ntf-card.is-unread:hover {
    border-color: var(--theme-line, rgba(156, 122, 77, .42));
  }

  .ntf-card.is-read:hover {
    border-color: var(--theme-wash-strong, var(--line));
  }

  .ntf-card:hover .ntf-title-link {
    color: var(--ink);
  }

  .ntf-card.is-read:hover .ntf-title-link {
    color: var(--ink-60);
  }

  .ntf-inline-btn:hover:not(.is-open) { color: var(--ink-60); }
  .ntf-id-btn:hover:not(.is-copied) { color: var(--ink-35); }

  .ntf-inline-btn:hover,
  .ntf-inline-btn:active,
  .ntf-id-btn:hover,
  .ntf-id-btn:active,
  .ntf-read-btn:hover:not(:disabled),
  .ntf-read-btn:active:not(:disabled) {
    background: transparent;
  }
}
@media (prefers-reduced-motion: reduce) {
  .ntf-card, .ntf-card::before, .ntf-chevron { transition: none; }
}
</style>

<style>
/* 深色模式下已读卡退回纸底，与亮底未读卡拉开层次 */
:root[data-theme="dark"] .ntf-card.is-read {
  background: var(--paper);
}
</style>
