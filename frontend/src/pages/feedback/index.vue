<template>
  <div class="feedback-page feedback-center page-feedback">
    <main id="main-content">
      <div class="feedback-workspace">
        <header class="page-header page-header--mobile-context">
          <div class="wrap"><div class="page-header-row"><div class="page-header-identity">
            <h1 class="page-header-title">反馈中心</h1>
            <p class="page-header-description">查看处理进度，补充反馈。</p>
          </div></div></div>
        </header>

        <section class="feedback-content">
          <div class="wrap feedback-mine-wrap">
            <div class="feedback-product-tabs" role="tablist" aria-label="反馈产品" @keydown="handleProductKeydown">
              <button
                v-for="entry in products"
                :id="'feedback-tab-' + entry.key"
                :key="entry.key"
                type="button"
                role="tab"
                aria-controls="feedback-product-panel"
                :aria-selected="productKey === entry.key"
                :tabindex="productKey === entry.key ? 0 : -1"
                @click="switchProduct(entry.key)"
              >
                <span class="feedback-product-icon-box">
                  <img :src="entry.icon" :class="['feedback-product-icon', entry.key]" alt="" />
                  <span v-if="unreadProducts.includes(entry.key)" class="feedback-product-dot">
                    <span class="sr-only skeleton-status">有未读回复</span>
                  </span>
                </span>
                {{ entry.name }}
              </button>
            </div>

            <div id="feedback-product-panel" class="feedback-product-panel" role="tabpanel" :aria-labelledby="'feedback-tab-' + productKey">
              <div class="feedback-product-strip">
                <p>{{ product.tagline }}</p>
                <div class="feedback-product-links">
                  <template v-if="productKey === 'yuanhub'">
                    <RouterLink v-if="hasPublishedHelp" to="/help">先查常见问题<ChevronRight :size="13" aria-hidden="true" /></RouterLink>
                  </template>
                  <template v-else>
                    <a v-if="product.externalUrl" :href="product.externalUrl" target="_blank" rel="noopener noreferrer">{{ product.externalLabel }}<ArrowUpRight :size="13" aria-hidden="true" /></a>
                    <RouterLink :to="product.connection">连接设置<ChevronRight :size="13" aria-hidden="true" /></RouterLink>
                  </template>
                </div>
                <button v-if="!isInitialEmpty" class="feedback-primary-action feedback-product-new" type="button" @click="openNewFeedback">
                  <Plus :size="16" aria-hidden="true" />新建反馈
                </button>
              </div>

              <section v-if="isInitialEmpty" class="feedback-product-empty">
                <img :src="product.icon" :class="['feedback-empty-icon', productKey]" alt="" />
                <h2>还没有 {{ product.name }} 的反馈</h2>
                <p>{{ product.emptyDescription }}</p>
                <button class="feedback-primary-action" type="button" @click="openNewFeedback">
                  <Plus :size="16" aria-hidden="true" />反馈 {{ product.name }} 问题
                </button>
              </section>
              <FeedbackTicketWorkspace
                v-else
                workflow
                player
                :items="feedbacks"
                :selected-id="selectedId"
                :selected-item="selectedDetail"
                :preview-selection="previewSelection && !replyDirty && !replyBusy"
                :loading="loading"
                :error="error"
                :total="totalCount"
                :page="page"
                :page-size="PAGE_SIZE"
                :total-pages="totalPages"
                :category-label="categoryLabel"
                :show-category="isYuanHub"
                :status-label="statusLabel"
                :format-date="formatDate"
                :unread-feedback-ids="unreadFeedbackIds"
                :unread-reply-ids="unreadReplyIds"
                :empty-message="hasFilters ? '没有找到符合条件的反馈' : `还没有 ${product.name} 的反馈`"
                @select="selectTicket"
                @close="closeDetail"
                @escape="handleDetailEscape"
                @retry="loadFeedback()"
                @page="changePage"
              >
                <template #search>
                  <div class="feedback-list-head">
                    <div class="feedback-list-query">
                      <form class="feedback-search" role="search" @submit.prevent="searchFeedback">
                        <Search :size="15" aria-hidden="true" />
                        <input v-model="q" type="search" name="feedback-search" aria-label="搜索反馈内容或工单编号" :placeholder="`搜索 ${product.name} 反馈或编号…`" />
                        <button type="submit" title="搜索" aria-label="搜索"><ArrowRight :size="16" aria-hidden="true" /></button>
                      </form>
                      <select v-if="isYuanHub" :value="filterCategory" aria-label="按相关功能筛选" :disabled="!categoryOptions.length" @change="changeCategory">
                        <option value="">全部功能</option>
                        <option v-for="option in categoryOptions" :key="option.key" :value="option.key">{{ feedbackCategoryLabel(option) }}</option>
                      </select>
                    </div>
                    <div class="feedback-list-status" role="group" aria-label="工单状态">
                      <button v-for="status in statusTabs" :key="status" type="button" :aria-pressed="filterStatus === status" @click="setFilter(status)">{{ status }}</button>
                    </div>
                    <p v-if="isYuanHub && accessError" class="feedback-form-error" role="alert">{{ accessError }} <button class="feedback-button" type="button" @click="loadAccess">重试</button></p>
                  </div>
                </template>
                <template #empty>
                  <button v-if="hasFilters" class="feedback-button" type="button" @click="clearFilters">清除筛选</button>
                  <button v-else class="feedback-button" type="button" @click="openNewFeedback">新建反馈</button>
                </template>
                <template #detail-header="{ item }">
                  <header class="feedback-mine-detail-head">
                    <div class="feedback-mine-detail-top">
                      <button class="fw-back" type="button" aria-label="返回反馈列表" :disabled="replyBusy" @click="closeDetail"><ArrowLeft :size="20" aria-hidden="true" /></button>
                      <h2 id="ticket-detail-title" tabindex="-1">{{ ticketTitle(item) }}</h2>
                      <button v-if="canResolve(item)" class="feedback-button feedback-resolve-button" type="button" :disabled="detailLoading || replyBusy" :aria-expanded="confirmingResolve" aria-controls="feedback-resolve-confirm" @click="toggleResolve">
                        <CheckCircle2 :size="15" aria-hidden="true" />{{ isPhone ? '标记完成' : '问题已解决 · 标记完成' }}
                      </button>
                    </div>
                    <div v-if="item.status" class="feedback-mine-detail-meta">
                      <span class="feedback-player-status" :class="'status-' + item.status">{{ statusLabel(item.status, item.hasAdminReply, item) }}</span>
                      <span v-if="isYuanHub" class="feedback-mine-category">{{ categoryLabel(item.workArea) }}</span>
                      <span>提交于 <time :datetime="item.createdAt">{{ formatDate(item.createdAt) }}</time></span>
                      <button class="feedback-ticket-id" type="button" :title="'复制工单编号 ' + item.id" :aria-label="'复制工单编号 ' + item.id" @click="copyTicketId(item.id)">
                        <code>#{{ item.id }}</code><Copy :size="12" aria-hidden="true" />
                      </button>
                    </div>
                  </header>
                  <div v-if="confirmingResolve && canResolve(item)" id="feedback-resolve-confirm" class="feedback-resolve-confirm" role="group" aria-label="确认标记完成">
                    <p>结案后将移至「已完成」，不能再追加消息。<template v-if="replyDirty">未发送的补充也会清除。</template></p>
                    <div>
                      <button class="feedback-button" type="button" :disabled="updatingStatus" @click="confirmingResolve = false">取消</button>
                      <button class="feedback-primary-action" type="button" :disabled="updatingStatus" @click="closeFeedback(item.id)">确认标记完成</button>
                    </div>
                  </div>
                </template>
                <template #detail="{ item }">
                  <FeedbackTicketDetail
                    :key="item.id"
                    player
                    :item="item"
                    :loading="detailLoading"
                    :error="detailError"
                    :format-date="formatDate"
                    :viewer-user-id="currentUserId()"
                    viewer-actor-mode="REPORTER"
                  />
                  <button v-if="detailError && !item.viewerIsReporter" type="button" class="feedback-button feedback-detail-retry" @click="loadFeedbackDetail(item.id)">重新加载</button>
                </template>
                <template #detail-actions="{ item }">
                  <template v-if="!detailLoading && item.viewerIsReporter">
                    <p v-if="actionError" class="feedback-action-error" role="alert">{{ actionError }}</p>
                    <FeedbackWorkbenchComposer
                      v-if="canResolve(item) && item.quota?.canAppend"
                      v-model="replyContent"
                      player
                      :media="replyMedia"
                      :busy="replying || updatingStatus || confirmingResolve"
                      :sending="replying"
                      @submit="submitReply(item.id)"
                    />
                    <p v-else-if="canResolve(item)" class="feedback-closure" role="status">
                      连续补充已达 {{ item.quota?.pendingLimit }} 条，请等待管理员回复后继续补充。
                    </p>
                    <div v-else class="feedback-closure">
                      <p role="status">
                        <strong>{{ item.mergedIntoId ? '此反馈已合并' : item.status === 'RESOLVED' ? '此反馈已处理完成' : '此反馈已关闭' }}</strong>
                        <template v-if="item.handler?.userName"> · {{ item.handler.userName }} 处理于 {{ formatDate(item.handledAt || item.updatedAt) }}</template>
                        · 无法继续补充
                      </p>
                      <button type="button" class="feedback-button" @click="openNewFeedback">新建反馈</button>
                    </div>
                  </template>
                </template>
              </FeedbackTicketWorkspace>
            </div>
          </div>
          <div v-if="publicNotice" class="feedback-public-notice" role="status">
            <span>{{ publicNotice }}</span>
            <button type="button" aria-label="关闭提示" title="关闭" @click="publicNotice = ''"><X :size="16" aria-hidden="true" /></button>
          </div>
        </section>
      </div>
      <SiteFooter />
    </main>

    <Teleport to="body">
      <div v-if="showNewForm" class="modal-mask feedback-new-mask" :style="newFormViewportStyle" role="presentation" v-on="backdropClose">
        <div ref="newFormPanel" class="modal feedback-modal" role="dialog" aria-modal="true" aria-labelledby="feedback-modal-title" tabindex="-1" @keydown.esc.prevent="closeNewFeedback">
          <div class="modal-head">
            <h2 id="feedback-modal-title">
              <span class="feedback-product-icon-box"><img :src="product.icon" :class="['feedback-product-icon', productKey]" alt="" /></span>
              反馈 {{ product.name }}
            </h2>
            <button type="button" aria-label="关闭提交反馈弹窗" @click="closeNewFeedback"><X :size="20" /></button>
          </div>
          <form @submit.prevent="submitFeedback">
            <div ref="newFormBody" class="feedback-new-body" @focusin="revealNewFeedbackControl">
              <div class="feedback-form-grid">
                <label v-if="isYuanHub">
                  <span>相关功能 <em>*</em></span>
                  <select v-model="newFeedback.category" class="feedback-form-control" required :disabled="!categoryOptions.length">
                    <option value="">{{ accessError ? '相关功能加载失败' : categoryOptions.length ? '请选择相关功能' : categoryCatalog.length ? '暂无可选相关功能' : '正在加载相关功能' }}</option>
                    <option v-for="option in categoryOptions" :key="option.key" :value="option.key">{{ feedbackCategoryLabel(option) }}</option>
                  </select>
                </label>
                <label>
                  <span>反馈内容 <em>*</em></span>
                  <textarea v-model="newFeedback.content" class="feedback-form-control" rows="6" maxlength="1000" :placeholder="product.placeholder" required @paste="handleNewMediaPaste"></textarea>
                  <small>{{ newFeedback.content.length }} / 1000</small>
                </label>
                <FeedbackAttachmentPicker :media="newMedia" :busy="submitting" />
                <label class="feedback-consent">
                  <input v-model="newFeedback.clientInfoConsent" type="checkbox" />
                  <span>附带 IP、浏览器、系统和网站版本信息供你和授权站务排查（可选，保留 30 天）。</span>
                </label>
              </div>
              <div v-if="formError" class="feedback-form-error" role="alert">{{ formError }}</div>
              <div v-if="isYuanHub && accessError" class="feedback-form-error" role="alert">{{ accessError }} <button class="feedback-button" type="button" @click="loadAccess">重试</button></div>
            </div>
            <div class="modal-foot">
              <button type="button" class="feedback-button" @click="closeNewFeedback">取消</button>
              <button type="submit" class="feedback-primary-action" :disabled="formBusy || !newFeedback.content.trim() || (isYuanHub && !newFeedback.category)">
                <Send :size="16" />{{ submitting ? '提交中…' : '提交反馈' }}
              </button>
            </div>
          </form>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import SiteFooter from '@/components/SiteFooter.vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { toolEntries } from '../../config/toolEntries.js'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { NOTIFICATION_RECEIVED_EVENT, subscribeFeedbackNotificationRefresh } from '@/store/notificationRealtime.js'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter, onBeforeRouteLeave, onBeforeRouteUpdate } from 'vue-router'
import { ArrowLeft, ArrowRight, ArrowUpRight, CheckCircle2, ChevronRight, Copy, Plus, Search, Send, X } from '@lucide/vue'
import FeedbackAttachmentPicker from '@/components/feedback/FeedbackAttachmentPicker.vue'
import FeedbackTicketDetail from '@/components/feedback/FeedbackTicketDetail.vue'
import FeedbackTicketWorkspace from '@/components/feedback/FeedbackTicketWorkspace.vue'
import FeedbackWorkbenchComposer from '@/components/feedback/FeedbackWorkbenchComposer.vue'
import { FEEDBACK_PRODUCT_CATEGORIES, feedbackCategoryLabel, feedbackProductForCategory } from '@/utils/feedbackCategories.js'
import {
  appendMyFeedbackMessage,
  createFeedback,
  getFeedback,
  getFeedbackAccess,
  getMyFeedbackUnreadProducts,
  listMyFeedback,
  updateMyFeedbackStatus
} from '@/api/feedback.js'
import { markFeedbackNotificationsRead, NOTIFICATION_STATE_EVENT } from '@/api/notifications.js'
import { listHelpArticles } from '@/api/helpArticles.js'
import { auth } from '@/store/auth.js'
import {
  notificationUnreadState,
  refreshNotificationUnreadDetails,
  removeNotificationUnreadItems
} from '@/store/notificationUnread.js'
import { useFeedbackMedia } from '@/utils/feedbackMedia.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'
import { useModalFocus, modalFocusState } from '@/composables/useModalFocus.js'
import { feedbackPrefill } from '@/utils/feedbackPublic.js'
import '@/styles/page-header.css'

const products = [
  {
    key: 'yuanhub', name: 'YuanHub', icon: '/brand/yuanhub-logo.webp',
    tagline: '网站功能、数据与账号',
    emptyDescription: '使用网页工具遇到异常或有新想法？提交后可在这里查看回复。',
    placeholder: '描述遇到的问题、希望改进的地方，或者你的想法……'
  },
  {
    key: 'maayuan', name: 'MaaYuan', icon: '/icons/maa.webp',
    tagline: '电脑版自动化与识别',
    emptyDescription: '使用 MaaYuan 遇到识别或流程问题？提交后可在这里跟进回复。',
    placeholder: '描述在 MaaYuan 里遇到的问题，附上版本号、日志或截图会更快定位……',
    externalLabel: '官网', externalUrl: 'https://maayuan.com',
    connection: { path: '/user/profile', query: { connect: 'maayuan' } }
  },
  {
    key: 'yuanassist', name: 'YuanAssist', icon: '/icons/yuanassist.webp',
    tagline: '安卓助手 App 与数据同步',
    emptyDescription: '安卓助手遇到闪退、同步异常或有功能建议？提交后可在这里查看回复。',
    placeholder: '描述在 YuanAssist 里遇到的问题，附上版本号、手机型号和截图会更快定位……',
    externalLabel: '下载安卓版', externalUrl: toolEntries.yuanassist,
    connection: '/user/profile'
  }
]
const PRODUCT_STORAGE_KEY = 'yuanhub:feedback-product'
const PAGE_SIZE = 20
const statusTabs = ['全部', '处理中', '已完成', '已关闭']
const route = useRoute()
const router = useRouter()
const { isPhone } = useViewportTier()
const productKey = ref(productFromRoute())
const product = computed(() => products.find(entry => entry.key === productKey.value))
const isYuanHub = computed(() => productKey.value === 'yuanhub')
const unreadProducts = ref([])
const hasPublishedHelp = ref(false)
const feedbacks = ref([])
const access = ref({ availableAreas: [] })
const accessError = ref('')
const categoryCatalog = ref([])
const loading = ref(true)
const listLoaded = ref(false)
const error = ref('')
const page = ref(1)
const totalCount = ref(0)
const q = ref('')
const submittedQuery = ref('')
const filterStatus = ref('全部')
const filterCategory = ref('')
const selectedId = ref('')
const selectedDetail = ref(null)
const previewSelection = ref(false)
const detailLoading = ref(false)
const detailError = ref('')
const actionError = ref('')
const confirmingResolve = ref(false)
const showNewForm = ref(false)
const newFormPanel = ref(null)
const newFormBody = ref(null)
const newFormViewportStyle = ref({})
useBodyScrollLock(showNewForm)
useModalFocus(() => showNewForm.value, newFormPanel, {
  preventScroll: true,
  initialFocus: () => newFormPanel.value?.querySelector(isPhone.value ? '.modal-head button' : isYuanHub.value ? 'select:not(:disabled)' : 'textarea'),
  onEscape: closeNewFeedback
})
function revealNewFeedbackControl() {
  nextTick(() => {
    const body = newFormBody.value, target = document.activeElement
    if (!showNewForm.value || !body?.contains(target)) return
    const bounds = body.getBoundingClientRect(), rect = target.getBoundingClientRect()
    // 只滚动正文，避免将背景页面或整个弹窗推到键盘后面。
    if (rect.top < bounds.top + 12 || rect.height > bounds.height - 24) body.scrollTop += rect.top - bounds.top - 12
    else if (rect.bottom > bounds.bottom - 12) body.scrollTop += rect.bottom - bounds.bottom + 12
  })
}
watch(showNewForm, (open, _, onCleanup) => {
  if (!open) return
  const viewport = window.visualViewport
  const updateViewport = () => {
    const height = viewport?.height || window.innerHeight
    newFormViewportStyle.value = { top: `${viewport?.offsetTop || 0}px`, height: `${height}px`, bottom: 'auto', '--feedback-new-viewport-height': `${height}px` }
    revealNewFeedbackControl()
  }
  updateViewport()
  window.addEventListener('resize', updateViewport)
  viewport?.addEventListener('resize', updateViewport)
  viewport?.addEventListener('scroll', updateViewport)
  onCleanup(() => {
    window.removeEventListener('resize', updateViewport)
    viewport?.removeEventListener('resize', updateViewport)
    viewport?.removeEventListener('scroll', updateViewport)
    newFormViewportStyle.value = {}
  })
}, { flush: 'post' })
const submitting = ref(false)
const formError = ref('')
const replying = ref(false)
const updatingStatus = ref(false)
const replyContent = ref('')
const newFeedback = ref({ category: '', content: '', clientInfoConsent: false })
const newMedia = useFeedbackMedia()
const replyMedia = useFeedbackMedia()
const publicNotice = ref('')
const newFeedbackDirty = computed(() => showNewForm.value && (
  Boolean(newFeedback.value.content.trim() || newFeedback.value.category || newFeedback.value.clientInfoConsent) || newMedia.items.length > 0
))
const replyDirty = computed(() => Boolean(replyContent.value.trim() || replyMedia.items.length))
const replyBusy = computed(() => replying.value || updatingStatus.value || replyMedia.uploading || replyMedia.optimizing)
const formBusy = computed(() => submitting.value || newMedia.uploading || newMedia.optimizing)
onBeforeRouteLeave(() => !(formBusy.value || replyBusy.value))
onBeforeRouteUpdate(() => !(formBusy.value || replyBusy.value))
const confirmNewFeedbackDiscard = useUnsavedChanges(newFeedbackDirty, '反馈草稿', { allowHashChange: true })
const confirmReplyDiscard = useUnsavedChanges(replyDirty, '补充消息草稿', { allowHashChange: true })
const unreadFeedbackIds = computed(() => notificationUnreadState.feedbackRefIds)
function unreadReplies(item) {
  if (item.refType !== 'FEEDBACK') return []
  if (item.events?.length) return item.events.filter(event => event.kind === 'FEEDBACK_REPLY')
  return item.kind === 'FEEDBACK_REPLY' ? [item] : []
}

const unreadReplyIds = computed(() => notificationUnreadState.unreadNotifications
  .filter(item => unreadReplies(item).length)
  .map(item => item.refId))
let loadRequestId = 0
let detailRequestId = 0
let unreadRequestId = 0
let isMounted = false
let stopNotificationRefresh

const categoryOptions = computed(() => access.value.availableAreas.filter(option => feedbackProductForCategory(option.key) === 'yuanhub'))
const totalPages = computed(() => Math.max(1, Math.ceil(totalCount.value / PAGE_SIZE)))
const hasFilters = computed(() => Boolean(submittedQuery.value || filterCategory.value || filterStatus.value !== '全部'))
const isInitialEmpty = computed(() => listLoaded.value && !loading.value && !error.value && !hasFilters.value && totalCount.value === 0 && !selectedId.value)

function validProduct(key) {
  return products.find(entry => entry.key === key)?.key
}

function productFromRoute() {
  const explicit = validProduct(route.query.product)
  if (explicit) return explicit
  if (route.query.new === '1') {
    const options = Object.values(FEEDBACK_PRODUCT_CATEGORIES).map(key => ({ key }))
    const category = feedbackPrefill(route.query, options).category
    if (category) return feedbackProductForCategory(category)
    if (route.query.category || route.query.area) return 'yuanhub'
  }
  try { return validProduct(localStorage.getItem(PRODUCT_STORAGE_KEY)) || 'yuanhub' }
  catch { return 'yuanhub' }
}

function rememberProduct(key) {
  try { localStorage.setItem(PRODUCT_STORAGE_KEY, key) } catch { /* Optional preference. */ }
}

function resetFilters() {
  page.value = 1
  q.value = ''
  submittedQuery.value = ''
  filterCategory.value = ''
  filterStatus.value = '全部'
}

function activateProduct(key) {
  rememberProduct(key)
  if (productKey.value === key) return
  productKey.value = key
  resetFilters()
  feedbacks.value = []
  totalCount.value = 0
  listLoaded.value = false
  if (isMounted) void loadFeedback()
}

function switchProduct(key) {
  if (key !== productKey.value) return router.push({ query: { product: key } })
}

async function handleProductKeydown(event) {
  const index = products.findIndex(entry => entry.key === productKey.value)
  const nextIndex = { ArrowLeft: (index + products.length - 1) % products.length,
    ArrowRight: (index + 1) % products.length, Home: 0, End: products.length - 1 }[event.key]
  if (!Number.isInteger(nextIndex)) return
  event.preventDefault()
  const key = products[nextIndex].key
  await switchProduct(key)
  await nextTick()
  if (key === productKey.value) document.getElementById('feedback-tab-' + key)?.focus()
}

function statusParam() {
  return { '处理中': 'OPEN', '已完成': 'RESOLVED', '已关闭': 'DISMISSED' }[filterStatus.value]
}

function categoryLabel(category) {
  const option = categoryCatalog.value.find(item => item.key === category)
  return option ? feedbackCategoryLabel(option) : category || '其他模块'
}

function statusLabel(status, _hasAdminReply, item) {
  if (item?.mergedIntoId) return '已合并'
  return { OPEN: '处理中', RESOLVED: '已完成', DISMISSED: '已关闭' }[status] || status || '未知状态'
}

function formatDate(value) {
  if (!value) return ''
  return new Date(value).toLocaleDateString('zh-CN', { month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' })
}

function ticketTitle(item) {
  return item.title || String(item.content || '').trim().split('\n', 1)[0].slice(0, 100) || '反馈工单详情'
}

async function copyTicketId(id) {
  try {
    await navigator.clipboard.writeText(id)
    publicNotice.value = '工单编号已复制。'
  } catch {
    publicNotice.value = '复制失败，请选中编号手动复制。'
  }
}

async function loadAccess() {
  accessError.value = ''
  try {
    const data = await getFeedbackAccess()
    if (!isMounted) return
    const rawAreas = data.availableCategories || data.available_categories || data.availableAreas || data.available_areas || []
    const catalog = data.categoryCatalog || data.category_catalog || rawAreas
    if (!catalog.length) throw new Error('相关功能目录为空')
    categoryCatalog.value = catalog
    access.value.availableAreas = rawAreas.map(option => ({ ...option, builtinKey: option.builtinKey ?? option.builtin_key }))
  } catch (e) {
    if (!isMounted) return
    access.value.availableAreas = []
    accessError.value = `相关功能加载失败：${e.message || '请重试'}`
  }
}

async function loadFeedback({ background = false } = {}) {
  if (background && loading.value) return
  const requestId = ++loadRequestId
  const userId = currentUserId()
  const isCurrent = () => isMounted && requestId === loadRequestId && currentUserId() === userId
  if (!background) loading.value = true
  error.value = ''
  try {
    const data = await listMyFeedback({
      product: productKey.value,
      page: page.value,
      pageSize: PAGE_SIZE,
      status: statusParam(),
      category: filterCategory.value || undefined,
      q: submittedQuery.value || undefined
    })
    if (!isCurrent()) return
    totalCount.value = Number(data.total ?? data.items.length)
    if (page.value > totalPages.value) {
      page.value = totalPages.value
      await loadFeedback()
      return
    }
    feedbacks.value = data.items
    listLoaded.value = true
    if (!background && !isPhone.value && !selectedId.value && !showNewForm.value && feedbacks.value.length) {
      void openTicket(feedbacks.value[0].id, { preview: true })
    }
  } catch (e) {
    if (!isCurrent()) return
    if (background) publicNotice.value = '反馈列表暂未刷新。'
    else error.value = e.message || '反馈加载失败'
  } finally {
    if (isCurrent()) loading.value = false
  }
}

async function refreshUnreadProducts() {
  const requestId = ++unreadRequestId
  const userId = currentUserId()
  if (!isMounted || !userId) return
  try {
    const keys = await getMyFeedbackUnreadProducts(userId)
    if (isMounted && requestId === unreadRequestId && currentUserId() === userId) unreadProducts.value = keys
  } catch {
    // 保留上次成功的红点，等待下一次路由或通知刷新。
  }
}

async function canLeaveDetail() {
  return !replyBusy.value && await confirmReplyDiscard()
}

async function clearFilters() {
  if (!await canLeaveDetail()) return
  resetFilters()
  resetDetail()
  await loadFeedback()
}

async function setFilter(status) {
  if (filterStatus.value === status || !await canLeaveDetail()) return
  filterStatus.value = status
  reloadFromFirstPage()
}

async function changeCategory(event) {
  const select = event.target
  const value = select.value
  if (!await canLeaveDetail()) {
    select.value = filterCategory.value
    return
  }
  filterCategory.value = value
  reloadFromFirstPage()
}

async function searchFeedback() {
  if (!await canLeaveDetail()) return
  submittedQuery.value = q.value.trim()
  reloadFromFirstPage()
}

function reloadFromFirstPage() {
  page.value = 1
  resetDetail()
  void loadFeedback()
}

async function changePage(nextPage) {
  if (nextPage < 1 || nextPage > totalPages.value || loading.value || !await canLeaveDetail()) return
  page.value = nextPage
  resetDetail()
  await loadFeedback()
}

async function selectTicket(id) {
  const ticketId = String(id)
  if (selectedId.value === ticketId) {
    if (!previewSelection.value || replyBusy.value) return
    previewSelection.value = false
    await loadFeedbackDetail(ticketId, { background: !detailLoading.value })
    return
  }
  if (await canLeaveDetail()) await openTicket(ticketId)
}

function openTicket(id, { preview = false } = {}) {
  resetDetail()
  previewSelection.value = preview
  selectedId.value = id
  selectedDetail.value = feedbacks.value.find(item => item.id === id) || { id }
  return loadFeedbackDetail(id)
}

function handleNewMediaPaste(event) {
  if (!submitting.value) newMedia.handlePaste(event)
}

function currentUserId() {
  const user = auth.userInfo || {}
  return String(user.id || user.userId || user.user_id || '')
}

function isCurrentDetail(requestId, id, userId) {
  return isMounted && requestId === detailRequestId && selectedId.value === id && currentUserId() === userId
}

async function loadFeedbackDetail(id, { background = false } = {}) {
  const requestId = ++detailRequestId
  const userId = currentUserId()
  const isCurrent = () => isCurrentDetail(requestId, id, userId)
  if (!background) {
    detailLoading.value = true
    detailError.value = ''
  }
  try {
    const unread = await refreshNotificationUnreadDetails()
    if (!isCurrent()) return false
    const detail = await getFeedback(id)
    if (!isCurrent() || (background && replyBusy.value)) return false
    if (!detail.viewerIsReporter) throw new Error('该工单不属于我的反馈')
    const key = validProduct(detail.product) || feedbackProductForCategory(detail.workArea)
    if (!background || !showNewForm.value) activateProduct(key)
    const firstReply = unread.filter(item => item.refId === id).flatMap(unreadReplies)
      .sort((a, b) => Date.parse(a.createdAt) - Date.parse(b.createdAt))[0]
    const firstUnreadMessageId = firstReply && detail.messages
      .findLast(message => message.isAdmin && Date.parse(message.createdAt) <= Date.parse(firstReply.createdAt))?.id
    replaceTicket(detail, firstUnreadMessageId)
    if (previewSelection.value) return isCurrent()
    try {
      const marked = await markFeedbackNotificationsRead(id, unread)
      if (isMounted && currentUserId() === userId && marked.length) removeNotificationUnreadItems(marked.map(item => item.id))
    } catch { /* 标记失败时保留未读。 */ }
    return isCurrent()
  } catch (e) {
    if (isCurrent() && !background) detailError.value = e.message || '详情加载失败'
    return false
  } finally {
    if (isCurrent() && !background) detailLoading.value = false
  }
}

function replaceTicket(detail, firstUnreadMessageId) {
  selectedDetail.value = {
    ...detail,
    firstUnreadMessageId: firstUnreadMessageId || selectedDetail.value?.firstUnreadMessageId || null
  }
  const index = feedbacks.value.findIndex(item => item.id === detail.id)
  if (index >= 0) feedbacks.value[index] = {
    ...feedbacks.value[index],
    ...detail,
    imageCount: detail.messages.reduce((total, message) => total + message.images.length, 0),
    fileCount: detail.messages.reduce((total, message) => total + message.files.length, 0),
    messageCount: detail.messages.length
  }
}

function resetDetail() {
  detailRequestId += 1
  detailLoading.value = false
  selectedDetail.value = null
  selectedId.value = ''
  previewSelection.value = false
  detailError.value = ''
  actionError.value = ''
  confirmingResolve.value = false
  clearReply()
}

async function closeDetail() {
  if (route.query.id && String(route.query.id) === selectedId.value) {
    await router.replace({ query: { ...route.query, product: productKey.value, id: undefined } })
  } else if (await canLeaveDetail()) {
    resetDetail()
  }
}

function clearReply() {
  replyMedia.clear()
  replyContent.value = ''
}

function canResolve(item) {
  return item.viewerIsReporter && item.status === 'OPEN' && !item.mergedIntoId
}

function toggleResolve() {
  confirmingResolve.value = !confirmingResolve.value
}

async function submitReply(id) {
  const content = replyContent.value.trim()
  if (!content || replyBusy.value || detailLoading.value) return
  const requestId = ++detailRequestId
  const userId = currentUserId()
  replying.value = true
  actionError.value = ''
  try {
    const mediaIds = await replyMedia.uploadAll()
    if (!isCurrentDetail(requestId, id, userId)) return
    const detail = await appendMyFeedbackMessage(id, { content, mediaIds })
    if (!isCurrentDetail(requestId, id, userId)) return
    replaceTicket(detail)
    clearReply()
    void loadFeedback({ background: true })
  } catch (e) {
    if (isCurrentDetail(requestId, id, userId)) actionError.value = e.message || '发送失败'
  } finally {
    replying.value = false
  }
}

async function closeFeedback(id) {
  if (replyBusy.value || detailLoading.value) return
  const requestId = ++detailRequestId
  const userId = currentUserId()
  updatingStatus.value = true
  actionError.value = ''
  try {
    const detail = await updateMyFeedbackStatus(id, 'RESOLVED')
    if (!isCurrentDetail(requestId, id, userId)) return
    replaceTicket(detail)
    clearReply()
    confirmingResolve.value = false
    publicNotice.value = '工单已标记完成。'
    void loadFeedback({ background: true })
  } catch (e) {
    if (isCurrentDetail(requestId, id, userId)) actionError.value = e.message || '操作失败'
  } finally {
    updatingStatus.value = false
  }
}

function resetNewFeedback() {
  showNewForm.value = false
  formError.value = ''
  newFeedback.value = { category: '', content: '', clientInfoConsent: false }
  newMedia.clear()
}

async function closeNewFeedback() {
  if (!formBusy.value && await confirmNewFeedbackDiscard()) resetNewFeedback()
}

async function submitFeedback() {
  const content = newFeedback.value.content.trim()
  if (!content || formBusy.value || replyBusy.value) return
  const category = FEEDBACK_PRODUCT_CATEGORIES[productKey.value] || newFeedback.value.category
  if (isYuanHub.value && !categoryOptions.value.some(option => option.key === category)) {
    formError.value = '请选择有效的相关功能'
    return
  }
  if (replyDirty.value && (!await confirmReplyDiscard() || formBusy.value || replyBusy.value)) return
  const payload = { ...newFeedback.value, type: 'OTHER', category, publicConsent: false, content }
  const userId = currentUserId()
  submitting.value = true
  formError.value = ''
  try {
    const mediaIds = await newMedia.uploadAll()
    if (!isMounted || currentUserId() !== userId) return
    const created = await createFeedback({ ...payload, mediaIds })
    if (!isMounted || currentUserId() !== userId) return
    resetNewFeedback()
    publicNotice.value = '反馈已提交。管理员回复后会收到站内通知，你也可以在这里继续补充。'
    resetFilters()
    await Promise.all([loadFeedback(), openTicket(created.id)])
  } catch (e) {
    if (isMounted && currentUserId() === userId) formError.value = e.message || '提交失败'
  } finally {
    submitting.value = false
  }
}

function handleWindowKeydown(event) {
  if (event.key === 'Escape' && !isPhone.value && selectedId.value && !modalFocusState.active) handleDetailEscape()
}

function handleDetailEscape() {
  if (updatingStatus.value) return
  if (confirmingResolve.value) confirmingResolve.value = false
  else void closeDetail()
}

async function refreshOpenFeedback(notification) {
  if (notification.side === 'manage' || !isMounted || previewSelection.value || detailLoading.value || replyBusy.value || selectedId.value !== String(notification.refId)) return false
  return await loadFeedbackDetail(selectedId.value, { background: true }) === true
}

function prefilledCategory() {
  return feedbackPrefill(route.query, categoryOptions.value).category
}

function openNewFeedback() {
  if (showNewForm.value) return
  newFeedback.value.category = isYuanHub.value ? prefilledCategory() : ''
  showNewForm.value = true
}

function syncRoute() {
  resetDetail()
  resetNewFeedback()
  const key = productFromRoute()
  if (key !== productKey.value) activateProduct(key)
  else rememberProduct(key)
  if (route.query.id) void openTicket(String(route.query.id))
  else if (route.query.new === '1') openNewFeedback()
  void refreshUnreadProducts()
}

watch([() => route.query.product, () => route.query.id, () => route.query.new, () => route.query.type, () => route.query.category, () => route.query.area], () => {
  if (isMounted) syncRoute()
})

watch(categoryOptions, () => {
  if (isYuanHub.value && showNewForm.value && !newFeedback.value.category) newFeedback.value.category = prefilledCategory()
})

onMounted(() => {
  isMounted = true
  void listHelpArticles().then(articles => {
    if (isMounted) hasPublishedHelp.value = articles.length > 0
  }).catch(() => {})
  stopNotificationRefresh = subscribeFeedbackNotificationRefresh(refreshOpenFeedback)
  window.addEventListener('keydown', handleWindowKeydown)
  window.addEventListener(NOTIFICATION_RECEIVED_EVENT, refreshUnreadProducts)
  window.addEventListener(NOTIFICATION_STATE_EVENT, refreshUnreadProducts)
  syncRoute()
  void loadAccess()
  void loadFeedback()
})

onBeforeUnmount(() => {
  stopNotificationRefresh?.()
  isMounted = false
  window.removeEventListener('keydown', handleWindowKeydown)
  window.removeEventListener(NOTIFICATION_RECEIVED_EVENT, refreshUnreadProducts)
  window.removeEventListener(NOTIFICATION_STATE_EVENT, refreshUnreadProducts)
})
const backdropClose = useBackdropClose(closeNewFeedback, { busy: () => formBusy.value })
</script>

<style src="../../styles/feedback-workspace.css"></style>
<style src="../../styles/feedback-workspaceDesktop.css"></style>
<style src="../../styles/feedback-workspaceMobile.css"></style>
<style scoped>
.feedback-form-grid em { color: var(--feedback-danger); font-style: normal; }
.feedback-modal .modal-head h2 { color: var(--feedback-text); }
.feedback-modal .modal-head button { color: var(--feedback-text-muted); }
.feedback-modal form { background: var(--feedback-panel-deep); }
.feedback-form-grid label > span { color: var(--feedback-text-muted); }
.feedback-form-grid small { color: var(--feedback-text-dim); }
.feedback-form-grid select option { background: var(--feedback-panel-deep); color: var(--feedback-text); }
</style>
<style scoped src="./feedbackMine.css"></style>
<style scoped src="./feedbackMineDesktop.css"></style>
<style scoped src="./feedbackMineMobile.css"></style>
