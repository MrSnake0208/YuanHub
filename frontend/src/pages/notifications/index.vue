<template>
  <div class="page-notifications">
    <IslandSidebar />

    <main id="main-content" class="ntf-main">
      <!-- 页头：沿用全站 page-header 规范，手机端折叠重复 H1、保留描述里的「我的反馈」链接 -->
      <header class="page-header page-header--mobile-context page-header--keep-description">
        <div class="wrap">
          <div class="page-header-identity">
            <h1 class="page-header-title">通知中心</h1>
            <p class="page-header-description">
              查看反馈回复与进展。需要跟进？前往
              <RouterLink to="/feedback">我的反馈</RouterLink>。
            </p>
          </div>
        </div>
      </header>

      <section class="ntf-workspace">
        <div class="wrap">
          <div class="ntf-grid">
            <!-- 左侧主区：身份/已读筛选 + 按时间分组的合并通知流 -->
            <div class="ntf-stream-col">
              <!-- 控制栏：一级身份底线页签（双重身份显示）+ 二级全部/未读分段 + 移动端快捷操作 -->
              <div class="ntf-stream-bar" :class="{ 'has-scope-tabs': canManageFeedback }">
                <div v-if="canManageFeedback" class="ntf-scope-tabs" role="group" aria-label="通知归属">
                  <button
                    v-for="tab in scopeTabs"
                    :key="tab.key"
                    type="button"
                    class="ntf-scope-tab touch-target"
                    :disabled="mutating"
                    :class="{ on: scope === tab.key }"
                    :aria-pressed="scope === tab.key"
                    @click="changeFilter(tab.key, readFilter)"
                  >
                    <span>{{ tab.label }}</span>
                    <span
                      v-if="tab.unread > 0"
                      class="ntf-tab-count"
                      :class="{ 'is-active': scope === tab.key }"
                    >{{ tab.unread }}</span>
                  </button>
                </div>

                <div class="ntf-subbar">
                  <div class="ntf-read-seg" role="group" aria-label="已读筛选">
                    <button
                      type="button"
                      class="ntf-seg-btn touch-target"
                      :disabled="mutating"
                      :class="{ on: readFilter === 'all' }"
                      :aria-pressed="readFilter === 'all'"
                      @click="changeFilter(scope, 'all')"
                    >全部</button>
                    <button
                      type="button"
                      class="ntf-seg-btn touch-target"
                      :disabled="mutating"
                      :class="{ on: readFilter === 'unread' }"
                      :aria-pressed="readFilter === 'unread'"
                      @click="changeFilter(scope, 'unread')"
                    >
                      <span>未读</span>
                      <span v-if="scopeUnreadCount > 0" class="ntf-seg-badge">{{ scopeUnreadCount }}</span>
                    </button>
                  </div>

                  <!-- 桌面端单身份时展示总数，双重身份时总数在右侧概览卡 -->
                  <span v-if="!canManageFeedback && hasResult && !error" class="ntf-desktop-total">共 {{ filteredTotal }} 条</span>

                  <!-- 平板与手机端（≤1199px，无右侧栏）：紧凑承接全部已读与提示音开关 -->
                  <div class="ntf-compact-actions">
                    <button
                      type="button"
                      class="ntf-compact-btn touch-target"
                      :disabled="isActionDisabled || globalUnreadCount === 0"
                      @click="markAllRead"
                    >
                      <CheckCheck :size="14" aria-hidden="true" />
                      <span>全部已读</span>
                    </button>
                    <button
                      type="button"
                      class="ntf-compact-btn is-sound touch-target"
                      :class="{ 'is-on': soundEnabled }"
                      :aria-pressed="soundEnabled"
                      :aria-label="soundEnabled ? '关闭回复提示音' : '开启回复提示音'"
                      @click="toggleSound"
                    >
                      <component :is="soundEnabled ? Volume2 : VolumeX" :size="14" aria-hidden="true" />
                      <span class="ntf-sound-label">{{ soundEnabled ? '提示音开' : '静音' }}</span>
                    </button>
                  </div>
                </div>
              </div>

              <p v-if="markAllError" class="ntf-error ntf-compact-error" role="alert">{{ markAllError }}</p>
              <!-- 列表内容区（保持最小高度，减少切换空态/少数据时的剧烈收缩） -->
              <div class="ntf-stream-body" :class="{ 'is-switching': switching }" :inert="switching" :aria-busy="loading || loadingMore">
                <template v-if="initialLoading">
                  <p class="sr-only skeleton-status" role="status">正在加载通知…</p>
                  <div class="ntf-skeleton-list" aria-hidden="true">
                    <div class="skeleton-fill ntf-sk-group"></div>
                    <div v-for="n in 4" :key="n" class="skeleton-panel ntf-sk-card">
                      <div class="skeleton-fill ntf-sk-icon"></div>
                      <div class="ntf-sk-lines">
                        <div class="skeleton-fill skeleton-title"></div>
                        <div class="skeleton-fill skeleton-line"></div>
                        <div class="skeleton-fill skeleton-line skeleton-short"></div>
                      </div>
                    </div>
                  </div>
                </template>
                <div v-else-if="error && !visibleItems.length" class="ntf-state-box is-error" role="alert">
                  <AlertCircle :size="28" class="ntf-state-icon" aria-hidden="true" />
                  <strong>通知加载失败</strong>
                  <p>未能获取最新通知列表，请检查网络后重试。</p>
                  <div class="ntf-state-actions">
                    <button type="button" class="ntf-state-primary" @click="loadNotifications()">重试加载</button>
                  </div>
                </div>
                <div v-else-if="!visibleItems.length" class="ntf-state-box">
                  <component
                    :is="isEmptyUnread ? CheckCircle2 : Bell"
                    :size="28"
                    class="ntf-state-icon"
                    :class="{ 'is-done': isEmptyUnread }"
                    aria-hidden="true"
                  />
                  <strong>{{ isEmptyUnread ? '未读通知已看完' : '还没有收到通知' }}</strong>
                  <p v-if="isEmptyUnread">
                    当前分类下的新回复与反馈动态都已处理完。
                  </p>
                  <p v-else>
                    {{ scope === 'manage' ? '收到新反馈或用户追加消息时，会在这里汇总提醒。' : '提交反馈后，管理员回复和处理进展会在这里通知你。' }}
                  </p>
                  <div class="ntf-state-actions">
                    <button
                      v-if="isEmptyUnread"
                      type="button"
                      class="ntf-state-primary"
                      @click="changeFilter(scope, 'all')"
                    >
                      查看全部通知
                    </button>
                    <RouterLink
                      to="/feedback"
                      class="ntf-state-secondary"
                    >
                      前往我的反馈
                    </RouterLink>
                    <RouterLink
                      v-if="canManageFeedback"
                      to="/feedback/manage"
                      class="ntf-state-secondary"
                    >
                      打开反馈管理
                    </RouterLink>
                  </div>
                </div>
                <template v-else>
                  <div v-for="group in groupedNotifications" :key="group.key" class="ntf-date-group">
                    <div class="ntf-date-head">
                      <span class="ntf-date-label">{{ group.label }}</span>
                      <span class="ntf-date-line" aria-hidden="true"></span>
                      <span class="ntf-date-meta">
                        <template v-if="group.unreadCount > 0">{{ group.unreadCount }} 条未读</template>
                        <template v-else>{{ group.items.length }} 条</template>
                      </span>
                    </div>

                    <div class="ntf-card-stack">
                      <NotificationCard
                        v-for="item in group.items"
                        :key="item.id"
                        :item="item"
                        :now="now"
                        :can-manage="canManageFeedback"
                        :show-side-tag="canManageFeedback && scope === 'all'"
                        :busy="markingAll || markingIds.has(item.id) || switching"
                        :error-message="markReadErrors.has(item.id) ? '标记失败，请重试。' : ''"
                        @open="handleOpenNotification"
                        @mark-read="markSingleRead"
                      />
                    </div>
                  </div>

                  <p v-if="error" class="ntf-error" role="alert">
                    {{ error }} <button type="button" @click="loadNotifications({ preservePages: true })">重试刷新</button>
                  </p>
                  <!-- 加载更多与总数 -->
                  <div class="ntf-list-foot">
                    <span class="ntf-foot-count">
                      已显示 {{ visibleItems.length }} / 共 {{ filteredTotal }} 条
                    </span>
                    <button
                      v-if="hasMore"
                      type="button"
                      class="ntf-more-btn"
                      :disabled="loadingMore || loading || mutating || Boolean(error)"
                      :aria-busy="loadingMore"
                      @click="loadMore"
                    >
                      <span>{{ loadMoreError ? '重试加载更多' : `加载更多（还有 ${filteredTotal - visibleItems.length} 条）` }}</span>
                      <LoaderCircle v-if="loadingMore" :size="16" class="ntf-spinner" aria-label="正在加载" />
                    </button>
                  </div>
                  <p v-if="loadMoreError" class="ntf-error" role="alert">{{ loadMoreError }}</p>
                </template>
              </div>

              <!-- 平板与手机端底部的 90 天保留说明（桌面端在右侧概览栏展示） -->
              <p class="ntf-mobile-retention">
                站内通知保留最近 90 天，完整沟通记录可在
                <RouterLink to="/feedback">我的反馈</RouterLink> 查看。
              </p>
            </div>

            <!-- 右侧常驻概览与偏好栏（仅桌面 ≥1200px，消除宽屏单列拉伸与右侧留白） -->
            <aside class="ntf-rail" aria-label="通知概览与操作">
              <template v-if="initialLoading">
                <div class="ntf-rail-card ntf-rail-skeleton" aria-hidden="true">
                  <div class="skeleton-fill skeleton-title"></div>
                  <div class="skeleton-fill ntf-sk-num"></div>
                  <div class="skeleton-fill skeleton-control"></div>
                </div>
                <div class="ntf-rail-card ntf-rail-skeleton" aria-hidden="true">
                  <div class="skeleton-fill skeleton-line"></div>
                  <div class="skeleton-fill skeleton-line skeleton-short"></div>
                </div>
              </template>

              <template v-else>
                <!-- 卡片 1：未读聚焦 + 分项速跳 + 全部已读 -->
                <div class="ntf-rail-card ntf-rail-summary">
                  <div class="ntf-rail-kicker">
                    <span>未读待看</span>
                    <span v-if="hasResult" class="ntf-rail-total">共 {{ roleTotalCount }} 条</span>
                  </div>
                  <div class="ntf-rail-hero">
                    <strong class="ntf-rail-num" :class="{ 'is-zero': globalUnreadCount === 0 }">
                      {{ hasResult ? globalUnreadCount : '—' }}
                    </strong>
                    <span class="ntf-rail-unit">
                      {{ !hasResult || globalUnreadCount > 0 ? '条未读通知' : '全部已看清' }}
                    </span>
                  </div>

                  <div v-if="canManageFeedback && hasResult" class="ntf-rail-split">
                    <button
                      type="button"
                      class="ntf-split-pill"
                      :disabled="mutating"
                      :class="{ on: scope === 'manage' }"
                      @click="changeFilter('manage', 'unread')"
                    >
                      <span>待我处理</span>
                      <b>{{ manageUnreadCount }}</b>
                    </button>
                    <button
                      type="button"
                      class="ntf-split-pill"
                      :disabled="mutating"
                      :class="{ on: scope === 'personal' }"
                      @click="changeFilter('personal', 'unread')"
                    >
                      <span>我的反馈</span>
                      <b>{{ personalUnreadCount }}</b>
                    </button>
                  </div>

                  <button
                    type="button"
                    class="ntf-rail-primary"
                    :disabled="isActionDisabled || globalUnreadCount === 0"
                    @click="markAllRead"
                  >
                    <CheckCheck :size="15" aria-hidden="true" />
                    <span>{{ markingAll ? '正在标记…' : '全部标为已读' }}</span>
                  </button>
                  <p v-if="markAllError" class="ntf-error" role="alert">{{ markAllError }}</p>
                </div>

                <!-- 卡片 2：提示音偏好 + 快捷入口 -->
                <div class="ntf-rail-card ntf-rail-util">
                  <div class="ntf-rail-sec">
                    <div class="ntf-pref-row">
                      <component
                        :is="soundEnabled ? Volume2 : VolumeX"
                        :size="16"
                        class="ntf-pref-icon"
                        aria-hidden="true"
                      />
                      <div class="ntf-pref-copy">
                        <strong>回复提示音</strong>
                        <span>收到新回复或新反馈时播放提示音</span>
                      </div>
                      <button
                        type="button"
                        role="switch"
                        class="ntf-switch touch-target"
                        :class="{ 'is-on': soundEnabled }"
                        :aria-checked="soundEnabled"
                        aria-label="回复提示音"
                        @click="toggleSound"
                      >
                        <span class="ntf-switch-thumb" aria-hidden="true"></span>
                      </button>
                    </div>
                  </div>

                  <div class="ntf-rail-sec is-links">
                    <div class="ntf-quick-links">
                      <RouterLink to="/feedback">
                        <span class="ntf-quick-label">
                          <MessageSquareText :size="15" aria-hidden="true" />
                          <span>我的反馈</span>
                        </span>
                        <ChevronRight :size="14" class="ntf-quick-arrow" aria-hidden="true" />
                      </RouterLink>
                      <RouterLink
                        v-if="canManageFeedback"
                        to="/feedback/manage"
                      >
                        <span class="ntf-quick-label">
                          <Inbox :size="15" aria-hidden="true" />
                          <span>反馈管理队列</span>
                        </span>
                        <ChevronRight :size="14" class="ntf-quick-arrow" aria-hidden="true" />
                      </RouterLink>
                    </div>
                  </div>
                </div>

                <p class="ntf-retention-note">
                  站内通知保留最近 90 天，完整沟通记录可在「我的反馈」查看。
                </p>
              </template>
            </aside>
          </div>
        </div>
      </section>
      <SiteFooter>
        <template #big>通知中心<br><span>反馈 · 回复 · 状态更新</span></template>
        <template #fine><b>YuanHub</b> · 通知中心<br>站内通知仅保留最近 90 天</template>
      </SiteFooter>
    </main>

    <!-- 非占位操作反馈浮条（pointer-events: none，不引起重排） -->
    <Transition name="toast-fade">
      <div v-if="toastText" class="ntf-toast" role="status" aria-live="polite">
        {{ toastText }}
      </div>
    </Transition>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import {
  AlertCircle, Bell, CheckCheck, CheckCircle2, ChevronRight, Inbox,
  LoaderCircle, MessageSquareText, Volume2, VolumeX
} from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import SiteFooter from '@/components/SiteFooter.vue'
import { auth } from '@/store/auth.js'
import { canManageAnyFeedback } from '@/utils/authPermissions.js'
import { notificationSound, setNotificationSoundEnabled } from '@/utils/notificationSound.js'
import { NOTIFICATION_RECEIVED_EVENT } from '@/store/notificationRealtime.js'
import { notificationUnreadState, setNotificationUnreadCount, refreshNotificationState } from '@/store/notificationUnread.js'
import { listNotifications, markNotificationRead, markAllNotificationsRead } from '@/api/notifications.js'
import NotificationCard from './NotificationCard.vue'
import '@/styles/page-header.css'

const router = useRouter()
const PAGE_SIZE = 20
const identity = computed(() => auth.accessToken ? String(auth.userInfo?.id || auth.userInfo?.userId || auth.userInfo?.user_id || '') : '')
const canManageFeedback = computed(() => Boolean(
  auth.adminAccess && (auth.adminAccess.superAdmin || canManageAnyFeedback(auth.adminAccess))
))
const now = ref(Date.now())
const scope = ref('all')
const readFilter = ref('all')
const visibleItems = ref([])
const total = ref(0)
const roleTotalCount = ref(0)
const unreadBySide = ref({ manage: 0, personal: 0 })
const hasResult = ref(false)
const loading = ref(false)
const switching = ref(false)
const loadingMore = ref(false)
const error = ref('')
const loadMoreError = ref('')
const markingIds = ref(new Set())
const markingAll = ref(false)
const markReadErrors = ref(new Set())
const markAllError = ref('')
const toastText = ref('')
let toastTimer
let clockTimer
let requestId = 0
let mounted = false
let pendingLiveRefresh = false

const initialLoading = computed(() => !visibleItems.value.length && !error.value && (!hasResult.value || loading.value))
const mutating = computed(() => markingAll.value || markingIds.value.size > 0)
const isActionDisabled = computed(() => loading.value || mutating.value || !hasResult.value)
const soundEnabled = computed(() => notificationSound.enabled)
const globalUnreadCount = computed(() => notificationUnreadState.count)
const manageUnreadCount = computed(() => unreadBySide.value.manage)
const personalUnreadCount = computed(() => unreadBySide.value.personal)
const scopeTabs = computed(() => [
  { key: 'all', label: '全部', unread: globalUnreadCount.value },
  { key: 'manage', label: '待我处理', unread: manageUnreadCount.value },
  { key: 'personal', label: '我的反馈', unread: personalUnreadCount.value }
])
const scopeUnreadCount = computed(() => scope.value === 'all' ? globalUnreadCount.value : unreadBySide.value[scope.value])
const isEmptyUnread = computed(() => readFilter.value === 'unread' && !visibleItems.value.length)
// 未读筛选下，已读卡保留至切换筛选。服务端分页偏移只计算仍未读的卡片。
const retained = computed(() => readFilter.value === 'unread' ? visibleItems.value.filter(item => item.readAt) : [])
const filteredTotal = computed(() => total.value + retained.value.length)
const hasMore = computed(() => visibleItems.value.length < filteredTotal.value)
const groupedNotifications = computed(() => {
  const today = new Date(now.value).setHours(0, 0, 0, 0)
  const week = now.value - 7 * 86400000
  const groups = [
    { key: 'today', label: '今天', items: [], unreadCount: 0 },
    { key: 'week', label: '近 7 天', items: [], unreadCount: 0 },
    { key: 'earlier', label: '更早', items: [], unreadCount: 0 }
  ]
  for (const item of visibleItems.value) {
    const time = Date.parse(item.createdAt)
    const group = groups[time >= today ? 0 : time >= week ? 1 : 2]
    group.items.push(item)
    if (!item.readAt) group.unreadCount++
  }
  return groups.filter(group => group.items.length)
})

function showToast(message) {
  toastText.value = message
  clearTimeout(toastTimer)
  toastTimer = setTimeout(() => { toastText.value = '' }, 2600)
}

function toggleSound() {
  setNotificationSoundEnabled(!soundEnabled.value)
  showToast(soundEnabled.value ? '已开启回复提示音' : '已关闭回复提示音')
}

function changeFilter(nextScope, nextRead) {
  if (mutating.value || (nextScope === scope.value && nextRead === readFilter.value)) return
  scope.value = nextScope
  readFilter.value = nextRead
  markReadErrors.value.clear()
  switching.value = hasResult.value
  void loadNotifications()
}

function current(id) {
  return mounted && id === requestId
}

async function loadNotifications({ preservePages = false, more = false } = {}) {
  if (!identity.value || mutating.value) return
  const id = ++requestId
  loadingMore.value = more
  loading.value = !more
  error.value = ''
  loadMoreError.value = ''
  const keep = preservePages || more ? retained.value : []
  const loaded = visibleItems.value.length - keep.length
  // 读过的卡不再占用服务端页位，必要时连同前一页尾部一起补齐。
  const firstPage = more ? Math.floor(loaded / PAGE_SIZE) + 1 : 1
  const lastPage = more
    ? Math.ceil(Math.min(total.value, loaded + PAGE_SIZE) / PAGE_SIZE)
    : preservePages ? Math.max(1, Math.ceil(loaded / PAGE_SIZE)) : 1
  const params = { pageSize: PAGE_SIZE }
  if (scope.value !== 'all') params.side = scope.value
  if (readFilter.value === 'unread') params.unreadOnly = true
  try {
    const pages = await Promise.all(Array.from({ length: lastPage - firstPage + 1 }, (_, index) =>
      listNotifications({ ...params, page: firstPage + index })
    ))
    if (!current(id)) return
    const data = pages[0]
    const items = new Map((more ? visibleItems.value : keep).map(item => [item.id, item]))
    for (const page of pages) {
      for (const item of page.notifications) items.set(item.id, item)
    }
    const ordered = [...items.values()].sort((a, b) => Date.parse(b.createdAt) - Date.parse(a.createdAt))
    visibleItems.value = more ? ordered.slice(0, visibleItems.value.length + PAGE_SIZE) : ordered
    total.value = data.total
    roleTotalCount.value = data.allTotal ?? data.total
    unreadBySide.value = data.unreadBySide || { manage: 0, personal: data.unreadCount }
    setNotificationUnreadCount(data.unreadCount)
    hasResult.value = true
    now.value = Date.now()
  } catch {
    if (!current(id)) return
    if (more) {
      loadMoreError.value = '加载更多失败，已加载的通知仍可查看。'
    } else {
      if (switching.value) visibleItems.value = []
      error.value = '通知刷新失败，请重试。'
    }
  } finally {
    if (current(id)) {
      loading.value = loadingMore.value = switching.value = false
    }
  }
}

function loadMore() {
  if (!loading.value && !loadingMore.value && hasMore.value) void loadNotifications({ more: true })
}

async function markSingleRead(item) {
  if (item.readAt || markingIds.value.has(item.id) || markingAll.value || switching.value) return
  const id = markingIds.value.size ? requestId : beginMutation()
  markingIds.value.add(item.id)
  markReadErrors.value.delete(item.id)
  try {
    const updated = await markNotificationRead(item.id)
    if (!current(id)) return
    if (updated?.id === item.id) Object.assign(item, updated)
    item.readAt = updated?.readAt || new Date().toISOString()
    if (readFilter.value === 'unread') total.value = Math.max(0, total.value - 1)
    const side = item.side
    if (unreadBySide.value[side]) unreadBySide.value[side]--
    void refreshNotificationState({ force: true })
    showToast('已标为已读')
  } catch {
    if (current(id)) markReadErrors.value.add(item.id)
  } finally {
    if (current(id)) markingIds.value.delete(item.id)
  }
}

function beginMutation() {
  if (loading.value) pendingLiveRefresh = true
  loading.value = loadingMore.value = false
  loadMoreError.value = markAllError.value = ''
  return ++requestId
}

async function markAllRead() {
  if (isActionDisabled.value || !globalUnreadCount.value) return
  const id = beginMutation()
  markingAll.value = true
  try {
    await markAllNotificationsRead()
    if (!current(id)) return
    const readAt = new Date().toISOString()
    for (const item of visibleItems.value) item.readAt ||= readAt
    if (readFilter.value === 'unread') total.value = 0
    unreadBySide.value = { manage: 0, personal: 0 }
    markReadErrors.value.clear()
    void refreshNotificationState({ force: true })
    showToast('已将全部未读通知标为已读')
  } catch {
    if (current(id)) markAllError.value = '全部已读失败，未读通知仍保留，请重试。'
  } finally {
    if (current(id)) markingAll.value = false
  }
}

function handleOpenNotification({ item, targetUrl }) {
  if (!item.readAt) void markSingleRead(item)
  if (targetUrl) void router.push(targetUrl)
}

function refreshLiveNotifications() {
  if (loading.value || loadingMore.value || mutating.value) {
    pendingLiveRefresh = true
    return
  }
  pendingLiveRefresh = false
  void loadNotifications({ preservePages: true })
}

watch([loading, loadingMore, mutating], values => {
  if (pendingLiveRefresh && !values.some(Boolean)) refreshLiveNotifications()
})

function resetView() {
  requestId++
  pendingLiveRefresh = false
  clearTimeout(toastTimer)
  toastText.value = ''
  scope.value = readFilter.value = 'all'
  visibleItems.value = []
  total.value = roleTotalCount.value = 0
  unreadBySide.value = { manage: 0, personal: 0 }
  hasResult.value = loading.value = loadingMore.value = switching.value = markingAll.value = false
  markingIds.value.clear()
  markReadErrors.value.clear()
  markAllError.value = error.value = loadMoreError.value = ''
  if (mounted && identity.value) void loadNotifications()
}

watch([identity, canManageFeedback], resetView, { flush: 'sync' })

onMounted(() => {
  mounted = true
  window.addEventListener(NOTIFICATION_RECEIVED_EVENT, refreshLiveNotifications)
  clockTimer = setInterval(() => { now.value = Date.now() }, 60000)
  void loadNotifications()
})

onBeforeUnmount(() => {
  mounted = false
  requestId++
  clearInterval(clockTimer)
  clearTimeout(toastTimer)
  window.removeEventListener(NOTIFICATION_RECEIVED_EVENT, refreshLiveNotifications)
})
</script>

<style scoped src="./notificationsPageDesktop.css"></style>
<style scoped src="./notificationsPageMobile.css"></style>
