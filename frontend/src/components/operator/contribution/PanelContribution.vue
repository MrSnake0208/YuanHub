<template>
  <main id="main-content" class="pcx-page">
    <div v-if="overview?.can_manage" class="pcx-admin-toolbar">
      <button type="button" class="pcx-btn is-secondary is-sm" :aria-pressed="staff" :disabled="uploading" @click="toggleStaff">{{ staff ? '返回玩家视图' : '站务视图' }}</button>
      <template v-if="staff">
        <button type="button" class="pcx-btn is-secondary is-sm" :aria-pressed="staffPanel === ''" @click="staffPanel = ''">整理进度</button>
        <button type="button" class="pcx-btn is-secondary is-sm" :aria-pressed="staffPanel === 'reviews'" @click="openReviews">待核对</button>
        <button type="button" class="pcx-btn is-secondary is-sm" :aria-pressed="staffPanel === 'config'" @click="staffPanel = 'config'">征集名单</button>
      </template>
    </div>
    <p v-if="view !== 'overview' && windowState.phase !== 'unconfigured'" class="pcx-window pcx-compact-window">
      <span v-if="windowState.phase === 'ended'" class="pcx-badge">收集已结束</span>
      <template v-else>
        <span v-if="open" class="pcx-badge">剩 {{ windowState.daysLeft }} 天</span>
        <span v-else>{{ contributionDateTime(windowState.startsAt) }}开始 · </span>
        收集到 {{ contributionLastDay }}
      </template>
    </p>
    <div class="pcx-shell" :data-view="view">
      <section class="pcx-side" aria-labelledby="pcx-overview-title">
        <header class="pcx-ov-head">
          <router-link class="pcx-back touch-target" :to="rosterRoute"><ChevronLeft :size="16" aria-hidden="true" />我的密探</router-link>
          <h1 id="pcx-overview-title">面板共建</h1>
          <p v-if="windowState.phase === 'ended'" class="pcx-window"><span class="pcx-badge">收集已结束</span></p>
          <p v-else-if="open" class="pcx-window">
            <span class="pcx-badge">剩 {{ windowState.daysLeft }} 天</span>
            收集到 {{ contributionLastDay }}
          </p>
          <p v-else-if="windowState.phase === 'upcoming'" class="pcx-window">{{ contributionDateTime(windowState.startsAt) }}开始 · 收集到 {{ contributionLastDay }}</p>
          <p v-if="open || windowState.phase === 'upcoming'" class="pcx-ov-lead">用你的截图，帮忙把这几位密探的数值逐项核对一遍，核对通过就计入进度。</p>
        </header>

        <div v-if="error" class="pcx-card pcx-error" role="alert">
          <p><strong>共建进度没读到。</strong>这不代表没有缺口，已选的图还在。</p>
          <button type="button" class="pcx-btn is-secondary" @click="$emit('refresh')"><RefreshCw :size="14" aria-hidden="true" />重试</button>
        </div>
        <div v-else-if="!overview" class="skeleton-panel" aria-busy="true">
          <span class="sr-only skeleton-status" role="status">正在读取共建进度</span>
          <span class="skeleton-fill skeleton-title"></span>
          <span v-for="n in 4" :key="n" class="skeleton-fill pcx-skel-row"></span>
        </div>
        <template v-else>
          <section class="pcx-ov-block" aria-labelledby="pcx-mine-title">
            <h2 id="pcx-mine-title">我的投稿</h2>
            <ul v-if="receipts.length" class="pcx-op-list">
              <li v-for="row in receipts" :key="row.id">
                <button type="button" class="pcx-op-row" :class="{ 'is-active': historyId === row.id }" :disabled="uploading" @click="openReceipt(row)">
                  <OperatorAvatar v-if="operatorFor(row)" class="pcx-av-36" :avatar="operatorFor(row).avatar || ''" :name="row.operator_name" :rarity="operatorFor(row).rarity ?? 3" />
                  <span class="pcx-op-main">
                    <strong>{{ row.operator_name }} · {{ targetLabel(row.target_id) }}</strong>
                    <small class="pcx-muted">{{ contributionDateTime(row.created_at) }} · {{ row.image_count }} 张</small>
                  </span>
                  <span class="pcx-status" :class="'is-' + row.status">{{ RECEIPT_LABEL[row.status] }}</span>
                </button>
              </li>
            </ul>
            <p v-else class="pcx-muted pcx-empty-line">还没有投稿。</p>
            <p v-if="historyError" class="pcx-inline-note is-danger" role="alert">{{ historyError }}</p>
            <button v-if="hasMore" type="button" class="pcx-text-btn" :disabled="historyBusy" @click="$emit('more-history')">{{ historyBusy ? '读取中…' : '更多投稿' }}</button>
          </section>

          <section class="pcx-ov-block" aria-labelledby="pcx-ops-title">
            <h2 id="pcx-ops-title">本轮 {{ operators.length }} 位</h2>
            <p v-if="!operators.length" class="pcx-muted pcx-empty-line">{{ windowState.phase === 'unconfigured' ? '征集名单还没发布。' : '本轮还没有开放的项目。' }}</p>
            <ul v-else class="pcx-op-list">
              <li v-for="op in operators" :key="keyOf(op)">
                <button type="button" class="pcx-op-row" :class="{ 'is-active': op === active && view === 'op' }"
                  :aria-current="op === active && view === 'op' ? 'true' : undefined" :disabled="uploading" @click="openOperator(op)">
                  <OperatorAvatar class="pcx-av-40" :avatar="op.avatar || ''" :name="op.name" :rarity="op.rarity ?? 3" />
                  <span class="pcx-op-main">
                    <strong>{{ op.name }} <small v-if="multipleGames" class="pcx-muted">{{ op.game }}</small></strong>
                    <span class="pcx-op-meter" aria-hidden="true"><i :style="{ width: op.done * 100 / op.items.length + '%' }"></i></span>
                    <small class="pcx-muted">已确认 {{ op.done }}/{{ op.items.length }} 项</small>
                  </span>
                  <span v-if="op.done === op.items.length" class="pcx-status is-accepted">已收齐</span>
                  <span v-else-if="open && op.now.length" class="pcx-can">你能补 {{ op.now.length }} 项</span>
                  <span v-else-if="open && !op.record && recordsStatus === 'ready'" class="pcx-muted pcx-op-tail">未记录</span>
                  <ChevronRight v-else :size="16" class="pcx-op-chev" aria-hidden="true" />
                </button>
              </li>
            </ul>
          </section>
        </template>
      </section>

      <section v-if="staff && staffPanel === 'config'" class="pcx-main">
        <ContributionConfig :key="overview.revision" :overview="overview" :catalog="catalog" @saved="$emit('refresh')" />
      </section>
      <section v-else-if="staff && staffPanel === 'reviews'" class="pcx-main pcx-review-list">
        <h2>待核对投稿</h2>
        <p v-if="reviewError" class="pcx-inline-note is-danger" role="alert">{{ reviewError }} <button class="pcx-text-btn" type="button" @click="loadReviews(reviewPage)">重试</button></p>
        <p v-else-if="reviewLoading" class="pcx-muted" role="status">正在读取待核对投稿…</p>
        <p v-else-if="!reviews.length" class="pcx-muted">目前没有待核对投稿。</p>
        <ul v-if="reviews.length" class="pcx-op-list">
          <li v-for="row in reviews" :key="row.receipt.id">
            <button type="button" class="pcx-op-row" :aria-expanded="reviewId === row.receipt.id" @click="reviewId = reviewId === row.receipt.id ? '' : row.receipt.id">
              <span class="pcx-op-main"><strong>{{ row.receipt.operator_name }} · {{ targetLabel(row.receipt.target_id) }}</strong>
                <small>{{ contributionDateTime(row.receipt.created_at) }} · {{ row.receipt.image_count }} 张</small></span>
              <ChevronDown :size="16" aria-hidden="true" />
            </button>
            <AdminReview v-if="reviewId === row.receipt.id" :review="row" @zoom="zoom = $event" @reviewed="onReviewed" />
          </li>
        </ul>
        <div class="pcx-review-actions">
          <button v-if="reviewPage > 0" type="button" class="pcx-btn is-secondary is-sm" :disabled="reviewLoading" @click="loadReviews(reviewPage - 1)">上一页</button>
          <button v-if="moreReviews" type="button" class="pcx-btn is-secondary is-sm" :disabled="reviewLoading" @click="loadReviews(reviewPage + 1)">下一页</button>
        </div>
      </section>

      <section v-else-if="history" class="pcx-main pcx-history" aria-label="我的投稿详情">
        <button type="button" class="pcx-back touch-target" @click="backToOverview"><ChevronLeft :size="16" aria-hidden="true" />共建总览</button>
        <ContributionReceipt :receipt="history" :status="history.status" :operator="operatorFor(history)" @zoom="zoom = $event" />
        <button v-if="operatorFor(history)?.items.some(item => item.id === receiptTarget(history))" type="button" class="pcx-btn is-secondary" @click="openOperator(operatorFor(history), receiptTarget(history))">查看这一项</button>
      </section>

      <section v-else-if="active && selected" class="pcx-main" aria-labelledby="pcx-op-title">
        <header class="pcx-gap-head">
          <button type="button" class="pcx-back touch-target pcx-back-ov" :disabled="uploading" @click="backToOverview"><ChevronLeft :size="16" aria-hidden="true" />共建总览</button>
          <div class="pcx-gap-id">
            <OperatorAvatar class="pcx-av-52" :avatar="active.avatar || ''" :name="active.name" :rarity="active.rarity ?? 3" />
            <div>
              <h2 id="pcx-op-title">{{ active.name }}</h2>
              <p class="pcx-muted">{{ active.game }}<template v-if="active.prof.length"> · {{ active.prof.join(' · ') }}</template></p>
            </div>
          </div>
          <p class="pcx-gap-count" :class="{ 'is-full': active.done === active.items.length }">
            <span :key="active.done" class="pcx-gap-num">{{ active.done }}<small>/{{ active.items.length }}</small></span>
            <span class="pcx-gap-num-label">已确认</span>
          </p>
        </header>

        <div v-if="error" class="pcx-card pcx-error" role="alert">
          <p><strong>共建进度没读到。</strong>这不代表没有缺口，已选的图还在。</p>
          <button type="button" class="pcx-btn is-secondary" @click="$emit('refresh')"><RefreshCw :size="14" aria-hidden="true" />重试</button>
        </div>
        <div v-else class="pcx-op-body">
          <section v-if="open" class="pcx-card pcx-fitcard" aria-label="你能补">
            <template v-if="active.record">
              <div v-if="nowItems.length" class="pcx-fitcard-row">
                <span class="pcx-fitcard-tag is-now">现在能补</span>
                <span class="pcx-fitcard-items">
                  <button v-for="item in nowItems" :key="item.id" type="button" class="pcx-pill is-now" :aria-pressed="item.id === selected.id" :disabled="uploading" @click="select(item, true)">{{ item.label }}</button>
                </span>
              </div>
              <p v-else class="pcx-muted pcx-fitcard-none">按现有记录，暂时没有可以补的项。</p>
              <div v-if="laterSegments.length" class="pcx-fitcard-row">
                <span class="pcx-fitcard-tag">升级时顺路</span>
                <span class="pcx-fitcard-items">
                  <button v-for="segment in laterSegments" :key="segment.from" type="button" class="pcx-pill" :disabled="uploading" @click="select(segment.items[0], true)">{{ segmentLabel(segment) }}</button>
                </span>
              </div>
            </template>
            <p v-else-if="recordsStatus === 'loading'" class="pcx-fitcard-who" role="status">正在读取你的养成记录…</p>
            <p v-else-if="recordsStatus === 'error'" class="pcx-fitcard-who">养成记录没读到，仍可查看每一项需要的状态。</p>
            <p v-else class="pcx-fitcard-who">你还没在「我的密探」记录{{ active.name }}的养成。</p>
          </section>

          <div ref="detail" class="pcx-detail">
            <div v-if="staff" class="pcx-admin-bar">
              <span class="pcx-admin-tag">站务</span>
              <span>{{ selected.label }}</span>
              <button v-if="!isFilled(selected.state)" type="button" class="pcx-btn is-secondary is-sm" :disabled="organizing" @click="organize([selected.id], true)">标为站务整理</button>
              <button v-else-if="selected.state === 'staff'" type="button" class="pcx-btn is-secondary is-sm" :disabled="organizing" @click="organize([selected.id], false)">撤回整理</button>
              <button v-if="unconfirmed.length" type="button" class="pcx-btn is-secondary is-sm" :disabled="organizing" @click="organize(unconfirmed, true)">「{{ selectedGroup.label }}」剩余 {{ unconfirmed.length }} 项标为整理</button>
              <button v-if="staffTargets.length" type="button" class="pcx-btn is-secondary is-sm" :disabled="organizing" @click="organize(staffTargets, false)">撤回本组 {{ staffTargets.length }} 项整理</button>
              <p v-if="organizeError" class="pcx-inline-note is-danger" role="alert">{{ organizeError }}</p>
            </div>

            <ContributionReceipt v-if="!staff && selected.receipt" :receipt="selected.receipt" :status="selected.status" :item="selected" :group="selectedGroup" :operator="active" @zoom="zoom = $event" />
            <section v-if="isFilled(selected.state) && (staff || !selected.receipt)" class="pcx-card pcx-done-card">
              <p class="pcx-eyebrow">已确认</p>
              <h3>{{ selected.label }}</h3>
              <p class="pcx-muted">{{ selected.state === 'staff' ? '站务整理' : '玩家实拍' }} · {{ contributionDate(selected.progress.at) }}确认</p>
            </section>
            <section v-else-if="!isFilled(selected.state) && (staff || !selected.receipt || selected.status === 'reshoot')" class="pcx-card pcx-gap-card">
              <p class="pcx-eyebrow" :class="{ 'is-now': open && selectedFit === 'now' }">{{ open && selectedFit === 'now' ? '你现在能拍' : '还缺这一项' }}</p>
              <h3>{{ selected.label }}</h3>
              <p v-if="!open" class="pcx-muted">{{ windowState.phase === 'ended' ? '征集已结束。此前提交的图仍会核对。' : '征集开始后可以提交截图。' }}</p>
              <template v-else>
                <div class="pcx-fit">
                  <p><span class="pcx-muted">需要的状态：</span><strong>{{ requirementOf(selected) }}</strong></p>
                  <p v-if="selectedFit === 'now'" class="pcx-fit-own is-now">按你的记录，正好能拍。</p>
                  <p v-else-if="selectedFit === 'later'" class="pcx-fit-own">你还没到这一步。到了就能拍，升级时别一口气跳过去。</p>
                  <p v-else-if="selectedFit === 'past'" class="pcx-fit-own is-past">
                    按记录已过这一步。
                    <button v-if="nowItems.length" type="button" class="pcx-text-btn is-inline" :disabled="uploading" @click="select(nowItems[0], true)">看你现在能补的</button>
                  </p>
                </div>
                <ol class="pcx-steps"><li v-for="step in stepsOf(selected, active.name)" :key="step">{{ step }}</li></ol>
                <ShotGuide v-if="staff" v-bind="shotPropsOf(selected)" />
              </template>
            </section>

            <section v-if="!isPhone && canSubmit" class="pcx-card" aria-label="提交截图">
              <h3 class="pcx-card-title">{{ submitLabel }}</h3>
              <SubmitPanel :key="draftKey" v-bind="submitProps" @pick="pick" @remove="remove" @retry-preview="loadReusedPreview" @zoom="zoom = $event" @submit="submit" />
            </section>
            <p v-if="isPhone && canSubmit && draft?.images.length" class="pcx-card pcx-draft-line"><ImageIcon :size="15" aria-hidden="true" />已选 {{ draft.images.length }} 张图，还没提交{{ draft.failed ? '（上次上传失败）' : '' }}</p>
          </div>

          <div class="pcx-groups">
            <GroupGrid v-for="group in active.groups" :key="group.key" :group="group" :open="openGroups.includes(group.key)"
              :selected-id="selected.id" :now-ids="nowIds" :disabled="uploading" @toggle="toggleGroup(group.key)" @select="select($event)" />
          </div>
        </div>

        <div v-if="isPhone && canSubmit" class="pcx-mobile-bar">
          <button type="button" class="pcx-btn is-primary" :disabled="uploading" @click="sheetOpen = true">{{ draft?.images.length ? `继续提交（已选 ${draft.images.length} 张）` : submitLabel }}</button>
        </div>
      </section>
    </div>

    <Teleport to="body">
      <div v-if="showSheet" class="pcx-mask" :style="sheetViewport" v-on="sheetBackdrop">
        <section ref="sheetPanel" class="pcx-sheet" :class="{ 'is-short': shortSheet }" role="dialog" aria-modal="true" aria-labelledby="pcx-sheet-title" tabindex="-1" @focusin="revealSheetControl">
          <header>
            <h2 id="pcx-sheet-title">{{ submitLabel }}</h2>
            <button type="button" class="pcx-icon-btn touch-target" aria-label="收起，已选的图会保留" :disabled="uploading" @click="closeSheet"><X :size="20" aria-hidden="true" /></button>
          </header>
          <div ref="sheetBody" class="pcx-sheet-body">
            <SubmitPanel :key="draftKey" v-bind="submitProps" in-sheet :disabled="!canSubmit" @pick="pick" @remove="remove" @retry-preview="loadReusedPreview" @zoom="zoom = $event" @submit="submit" @cancel="closeSheet" />
          </div>
        </section>
      </div>
      <div v-if="zoom" ref="zoomPanel" class="pcx-zoom" role="dialog" aria-modal="true" aria-label="放大查看截图" tabindex="-1" v-on="zoomBackdrop">
        <button type="button" class="pcx-zoom-close touch-target" aria-label="关闭放大" @click="closeZoom"><X :size="22" aria-hidden="true" /></button>
        <div class="pcx-zoom-scroll" tabindex="0" aria-label="滚动查看大图">
          <div class="pcx-shot pcx-zoom-image">
            <img :src="zoom.url" alt="投稿截图原图" />
            <i v-if="zoom.mark" class="pcx-image-mark" :style="{ left: zoom.mark.x * 100 + '%', top: zoom.mark.y * 100 + '%' }" aria-hidden="true"></i>
          </div>
        </div>
        <p v-if="isPhone" class="pcx-zoom-hint">可左右拖动查看数值</p>
      </div>
    </Teleport>
  </main>
</template>

<script setup>
import { computed, nextTick, onScopeDispose, reactive, ref, watch } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate, useRoute, useRouter } from 'vue-router'
import { ChevronDown, ChevronLeft, ChevronRight, Image as ImageIcon, RefreshCw, X } from '@lucide/vue'
import { getContributionImage, listContributionReviews, submitContribution, updateContributionProgress } from '@/api/operatorContribution.js'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { contributionDate, contributionDateTime, contributionIdentity, contributionLastDay, contributionWindow } from '@/store/operatorContribution.js'
import { createUuid } from '@/utils/createUuid.js'
import { IMAGE_UPLOAD_PROFILES, ImageUploadError, prepareImageUpload } from '@/utils/imageUpload.js'
import OperatorAvatar from '@/components/operator/OperatorAvatar.vue'
import AdminReview from './AdminReview.vue'
import ContributionConfig from './ContributionConfig.vue'
import ContributionReceipt from './ContributionReceipt.vue'
import GroupGrid from './GroupGrid.vue'
import ShotGuide from './ShotGuide.vue'
import SubmitPanel from './SubmitPanel.vue'
import { CONTRIBUTION_IMAGE_GROUPS, contributionRoute, fitOf, isFilled, missingImageGroups, RECEIPT_LABEL, receiptTarget, requirementOf, segments, shotPropsOf, stepsOf, targetLabel } from './model.js'
import '@/styles/skeleton.css'
import './contribution.css'

const props = defineProps({
  overview: Object,
  operators: { type: Array, required: true },
  receipts: { type: Array, required: true },
  catalog: { type: Array, required: true },
  recordsStatus: String,
  error: String,
  historyError: String,
  historyBusy: Boolean,
  hasMore: Boolean,
  accountId: String
})
const emit = defineEmits(['refresh', 'more-history', 'received'])
const route = useRoute()
const router = useRouter()
const { isPhone, isDesktop } = useViewportTier()
const windowState = contributionWindow
const rosterRoute = computed(() => {
  const query = { ...route.query }
  delete query.contribute
  delete query.contribute_game
  delete query.item
  return { path: '/operator', query }
})
const staff = ref(false)
const staffPanel = ref('')
const historyId = ref('')
const history = computed(() => props.receipts.find(row => row.id === historyId.value))
const open = computed(() => windowState.value.phase === 'open')
const multipleGames = computed(() => new Set(props.operators.map(op => op.game)).size > 1)
const keyOf = op => op.game + ':' + op.id
const operatorFor = row => props.operators.find(op => op.id === row.operator_id && op.game === row.game)
const queryOperator = computed(() => props.operators.find(op => op.id === route.query.contribute && (!route.query.contribute_game || op.game === route.query.contribute_game)))
const active = computed(() => queryOperator.value || (isDesktop.value ? props.operators[0] : null))
const selected = computed(() => {
  const op = active.value
  return op?.items.find(item => item.id === route.query.item) || op?.now[0] || op?.items.find(item => !isFilled(item.state)) || op?.items[0]
})
const view = computed(() => {
  if (staff.value && staffPanel.value || history.value) return 'detail'
  return active.value ? 'op' : 'overview'
})
const selectedGroup = computed(() => active.value?.groups.find(group => group.key === selected.value?.group))
const selectedFit = computed(() => selected.value ? fitOf(selected.value, active.value?.record) : 'unknown')
const unconfirmed = computed(() => selectedGroup.value?.items.filter(item => !isFilled(item.state)).map(item => item.id) || [])
const staffTargets = computed(() => selectedGroup.value?.items.filter(item => item.state === 'staff').map(item => item.id) || [])
const openGroups = ref([])
const detail = ref(null)
const nowItems = computed(() => open.value ? active.value?.now || [] : [])
const nowIds = computed(() => nowItems.value.map(item => item.id))
const laterSegments = computed(() => !open.value ? [] : segments(active.value?.items.filter(item =>
  item.group === 'level' && item.state === 'missing' && fitOf(item, active.value.record) === 'later') || []).slice(0, 3))
const segmentLabel = segment => segment.from === segment.to ? `${segment.from} 级` : `${segment.from}–${segment.to} 级（${segment.items.length} 项）`

watch(() => active.value && keyOf(active.value), () => { openGroups.value = [] }, { immediate: true })
watch([() => active.value && keyOf(active.value), () => selected.value?.group], ([, key]) => {
  if (key && !openGroups.value.includes(key)) openGroups.value.push(key)
}, { immediate: true })

function toggleGroup(key) {
  openGroups.value = openGroups.value.includes(key) ? openGroups.value.filter(value => value !== key) : [...openGroups.value, key]
}

function backToOverview() {
  historyId.value = ''
  staffPanel.value = ''
  void router.push(contributionRoute()).then(scrollToTop)
}

function openReceipt(row) {
  staffPanel.value = ''
  historyId.value = row.id
  if (!isDesktop.value) scrollToTop()
}

function openOperator(op, itemId) {
  historyId.value = ''
  staffPanel.value = ''
  const item = op.items.find(value => value.id === itemId) || op.now[0] || op.items.find(value => !isFilled(value.state)) || op.items[0]
  void router.push(contributionRoute(op, item)).then(() => {
    if (!isDesktop.value) scrollToTop()
  })
}

function scrollToTop() {
  window.scrollTo({ top: 0, behavior: 'instant' })
}

async function select(item, reveal = false) {
  if (uploading.value) return
  await router.replace(contributionRoute(active.value, item))
  if (!openGroups.value.includes(item.group)) openGroups.value.push(item.group)
  if (isPhone.value || reveal) {
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    await nextTick()
    detail.value?.scrollIntoView({ block: 'start', behavior: reduced ? 'instant' : 'smooth' })
  }
}

const drafts = reactive(new Map())
const draftKey = computed(() => selected.value ? JSON.stringify([contributionIdentity.value, props.accountId, keyOf(active.value), selected.value.id]) : '')
const emptyDraft = { images: [], reuseInitialized: false, failed: false, busy: false, error: '' }
const draft = computed(() => drafts.get(draftKey.value))
const uploading = ref(false)
const canSubmit = computed(() => !!(
  open.value && !props.error && !staff.value && selected.value && !isFilled(selected.value.state) && selected.value.status !== 'pending'
))
const submitLabel = computed(() => selected.value?.status === 'reshoot' ? '重新选图' : '我来补这张图')
const submitProps = computed(() => ({
  operator: active.value, item: selected.value, draft: draft.value || emptyDraft
}))
const sheetOpen = ref(false)
const showSheet = computed(() => sheetOpen.value && !!selected.value && (canSubmit.value || uploading.value))
const submitVisible = computed(() => canSubmit.value && !history.value && (!isPhone.value || showSheet.value))
const reusableKinds = ['star', 'oddity']
const reuseSource = computed(() => props.receipts.find(row => row.game === active.value?.game &&
  row.operator_id === active.value?.id && row.image_kinds?.some(kind => reusableKinds.includes(kind))))
const sheetPanel = ref(null)
const sheetBody = ref(null)
const { viewportStyle: sheetViewport, shortViewport: shortSheet, revealFocusedControl: revealSheetControl } = useModalViewport(showSheet, sheetBody, sheetPanel)
const zoom = ref(null)
const zoomOpen = computed(() => !!zoom.value)
const zoomPanel = ref(null)
const closeSheet = () => { if (!uploading.value) sheetOpen.value = false }
const closeZoom = () => { zoom.value = null }
const sheetBackdrop = useBackdropClose(closeSheet, { busy: uploading })
const zoomBackdrop = useBackdropClose(closeZoom)
useModalFocus(showSheet, sheetPanel, { initialFocus: () => sheetPanel.value, onEscape: closeSheet, preventRestoreScroll: true })
useModalFocus(zoomOpen, zoomPanel, { initialFocus: () => zoomPanel.value?.querySelector('button'), onEscape: closeZoom, preventRestoreScroll: true })
useBodyScrollLock(showSheet)
useBodyScrollLock(zoomOpen)
watch(isPhone, phone => { if (!phone) closeSheet() })
watch(draftKey, () => { closeSheet(); closeZoom() })
watch(open, value => { if (!value) closeSheet() })
onBeforeRouteLeave(() => !uploading.value)
onBeforeRouteUpdate(() => !uploading.value)

watch([submitVisible, draftKey, reuseSource], ([visible, , source]) => {
  if (!visible || !source || uploading.value || draft.value?.reuseInitialized) return
  const current = ensureDraft()
  current.reuseInitialized = true
  for (const kind of reusableKinds) {
    const index = source.image_kinds.indexOf(kind)
    if (index < 0 || current.images.some(image => image.kind === kind)) continue
    current.images.push({ kind, reuse: { kind, submission_id: source.id, index }, url: null })
    void loadReusedPreview(current.images.at(-1))
  }
}, { immediate: true })

function ensureDraft() {
  if (!draft.value) drafts.set(draftKey.value, { ...emptyDraft, images: [] })
  return draft.value
}

function setDraftImages(images) {
  Object.assign(ensureDraft(), { error: '', failed: false, requestId: null, images })
}

async function loadReusedPreview(image) {
  const current = draft.value
  if (!image.reuse || !current?.images.includes(image) || image.previewLoading || image.url) return
  const key = draftKey.value
  const { submission_id, index } = image.reuse
  image.previewLoading = true
  image.previewError = false
  try {
    const blob = await getContributionImage(submission_id, index)
    if (drafts.get(key) === current && current.images.includes(image)) image.url = URL.createObjectURL(blob)
  } catch {
    image.previewError = true
  } finally {
    image.previewLoading = false
  }
}

function releaseImage(image) {
  if (image.url) URL.revokeObjectURL(image.url)
}

const mimeByExtension = { jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', webp: 'image/webp' }
function pick(kind, files, append) {
  if (!files.length || uploading.value) return
  const group = CONTRIBUTION_IMAGE_GROUPS.find(group => group.kind === kind)
  if (!group) return
  const current = ensureDraft()
  const previous = current.images.filter(image => image.kind === kind)
  const keep = append ? current.images : current.images.filter(image => image.kind !== kind)
  const types = files.map(file => mimeByExtension[file.name.split('.').at(-1)?.toLowerCase()])
  if (files.length + (append ? previous.length : 0) > group.limit) {
    current.error = `${group.title}最多可选 ${group.limit} 张。`
    return
  }
  if (files.some((file, index) => !types[index] || (file.type && file.type !== types[index]) || file.size < 1)) {
    current.error = '请选择 JPG、PNG 或 WebP 截图。'
    return
  }
  const maxSourceBytes = IMAGE_UPLOAD_PROFILES.FEEDBACK.maxSourceBytes
  if (files.some(file => file.size > maxSourceBytes)) {
    current.error = `单张原图不能超过 ${maxSourceBytes / (1024 * 1024)} MiB。`
    return
  }
  const added = files.map((file, index) => ({
    kind,
    file: file.type ? file : new File([file], file.name, { type: types[index] }),
    url: URL.createObjectURL(file)
  }))
  if (!append) previous.forEach(releaseImage)
  setDraftImages([...keep, ...added])
}

function remove(image) {
  if (uploading.value || !draft.value?.images.includes(image)) return
  releaseImage(image)
  setDraftImages(draft.value.images.filter(value => value !== image))
}

async function submit() {
  const current = draft.value
  if (!canSubmit.value || !current || missingImageGroups(current.images).length || uploading.value) return
  const owner = contributionIdentity.value
  const key = draftKey.value
  if (route.query.item !== selected.value.id) {
    await router.replace(contributionRoute(active.value, selected.value))
    if (key !== draftKey.value || !canSubmit.value || uploading.value || missingImageGroups(current.images).length) return
  }
  const images = CONTRIBUTION_IMAGE_GROUPS.flatMap(group => current.images.filter(image => image.kind === group.kind))
  const uploads = images.filter(image => !image.reuse)
  current.requestId ||= createUuid()
  const payload = current.payload?.request_id === current.requestId ? current.payload : {
    request_id: current.requestId,
    game: active.value.game,
    operator_id: active.value.id,
    target_id: selected.value.id,
    image_kinds: uploads.map(image => image.kind),
    reused_images: images.flatMap(image => image.reuse ? [image.reuse] : []),
    cultivation: { ...active.value.record }
  }
  current.payload = payload
  current.busy = uploading.value = true
  current.error = ''
  try {
    const files = []
    try {
      for (const { file } of uploads) {
        const prepared = await prepareImageUpload(file, IMAGE_UPLOAD_PROFILES.FEEDBACK)
        if (key !== draftKey.value || drafts.get(key) !== current || owner !== contributionIdentity.value) return
        files.push(prepared.file)
      }
    } catch (failure) {
      current.failed = true
      current.error = failure instanceof ImageUploadError ? failure.message : '图片处理失败，请更换截图后重试。'
      return
    }
    const receipt = await submitContribution(payload, files)
    current.images.forEach(releaseImage)
    drafts.delete(key)
    if (owner === contributionIdentity.value) {
      sheetOpen.value = false
      emit('received', receipt)
      emit('refresh')
    }
  } catch (failure) {
    current.failed = true
    current.error = (failure?.status && failure.message ? failure.message + '。' : '图片没传上去，可能是网络不稳。') + '图和目标都还在，可以重试。'
  } finally {
    current.busy = uploading.value = false
    if (!open.value || !isPhone.value) closeSheet()
  }
}

const reviews = ref([])
const reviewPage = ref(0)
const reviewId = ref('')
const reviewLoading = ref(false)
const moreReviews = ref(false)
const reviewError = ref('')
let reviewGeneration = 0

function toggleStaff() {
  staff.value = !staff.value
  staffPanel.value = ''
  historyId.value = ''
}

function openReviews() {
  staffPanel.value = 'reviews'
  void loadReviews(0)
}

async function loadReviews(page) {
  const read = ++reviewGeneration
  reviewLoading.value = true
  reviewError.value = ''
  try {
    const result = await listContributionReviews(page)
    if (read !== reviewGeneration) return
    reviews.value = result.items
    moreReviews.value = result.has_more
    reviewPage.value = page
  } catch (failure) {
    if (read === reviewGeneration) reviewError.value = failure?.message || '待核对投稿没读到。'
  } finally {
    if (read === reviewGeneration) reviewLoading.value = false
  }
}

function onReviewed() {
  reviewId.value = ''
  void loadReviews(0)
  emit('refresh')
}

const organizing = ref(false)
const organizeError = ref('')
async function organize(target_ids, organized) {
  organizing.value = true
  organizeError.value = ''
  try {
    await updateContributionProgress({ game: active.value.game, operator_id: active.value.id, target_ids, organized })
    emit('refresh')
  } catch (failure) {
    organizeError.value = failure?.message || '整理结果未保存。'
  } finally {
    organizing.value = false
  }
}

onScopeDispose(() => {
  reviewGeneration++
  drafts.forEach(value => value.images.forEach(releaseImage))
  drafts.clear()
})
</script>
