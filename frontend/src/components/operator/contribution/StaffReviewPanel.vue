<template>
  <section ref="board" class="pcs-review-board" aria-label="待核对工作台" :aria-busy="loading">
    <div v-if="notice" class="pcs-notice-bar" role="status">
      <CheckCircle2 :size="15" aria-hidden="true" />
      <span>{{ notice }}</span>
      <button type="button" class="pcx-text-btn" @click="notice = ''">知道了</button>
    </div>
    <p v-if="error" class="pcx-inline-note is-danger" role="alert">
      {{ error }}
      <button type="button" class="pcx-text-btn" :disabled="loading" @click="loadPage(retryPage, { preferred: active?.receipt.id, scroll: queue?.scrollTop })">重试</button>
    </p>
    <p v-if="loading && !reviews.length" class="pcx-muted" role="status">正在读取待核对投稿…</p>
    <div v-else-if="!reviews.length && !error" class="pcx-card pcs-empty-queue">
      <CheckCircle2 :size="28" class="pcs-empty-icon" aria-hidden="true" />
      <h2>待核对投稿已全部处理完</h2>
      <button type="button" class="pcx-btn is-secondary is-sm" @click="$emit('go-progress')">查看整理进度</button>
    </div>

    <div v-if="active" class="pcs-review-split">
      <aside class="pcs-queue-col" aria-label="待核对投稿队列">
        <header class="pcs-queue-head">
          <h2>待核对 <span class="pcx-count-pill">{{ reviews.length }}</span></h2>
          <span class="pcs-queue-pos">{{ page || hasMore ? '本页 ' : '' }}第 {{ activeIndex + 1 }}/{{ reviews.length }} 份</span>
        </header>
        <div ref="queue" class="pcs-queue-scroll">
          <ul class="pcs-queue-list">
            <li v-for="row in reviews" :key="row.receipt.id">
              <button type="button" class="pcs-queue-item" :class="{ 'is-active': row === active }"
                :aria-current="row === active ? 'true' : undefined" :disabled="loading || saving" @click="select(row)">
                <OperatorAvatar class="pcx-av-32" :avatar="operatorFor(row)?.avatar || ''"
                  :name="row.receipt.operator_name" :rarity="operatorFor(row)?.rarity ?? 3" />
                <span class="pcs-queue-item-body">
                  <span class="pcs-queue-item-top">
                    <strong>{{ row.receipt.operator_name }} · {{ targetLabel(row.receipt.target_id) }}</strong>
                  </span>
                  <span class="pcs-queue-item-meta">
                    <span>{{ row.submitter_name ? row.submitter_name + ' · ' : '' }}{{ contributionDateTime(row.receipt.created_at) }}</span>
                    <span class="pcs-queue-tags">
                      <span class="pcs-qtag">{{ row.receipt.image_count }} 张</span>
                      <span v-if="row.receipt.image_reused?.some(Boolean)" class="pcs-qtag is-info">沿用</span>
                      <span v-if="isLegacy(row.receipt)" class="pcs-qtag">旧版</span>
                      <span v-if="!row.reference" class="pcs-qtag is-warn">无参考</span>
                    </span>
                  </span>
                </span>
              </button>
            </li>
          </ul>
        </div>
        <footer class="pcs-queue-foot">
          <button type="button" class="pcx-btn is-secondary is-sm" :disabled="loading || saving || (!page && activeIndex === 0)" @click="step(-1)">上一份</button>
          <button type="button" class="pcx-btn is-secondary is-sm" :disabled="loading || saving || (!hasMore && activeIndex === reviews.length - 1)" @click="step(1)">下一份</button>
        </footer>
      </aside>

      <AdminReview :key="active.receipt.id" v-model:busy="saving" :review="active" :operator="operatorFor(active)"
        :disabled="loading" :legacy="isLegacy(active.receipt)" @reviewed="advanceReview($event.id, $event)"
        @conflict="advanceReview($event)" @zoom="$emit('zoom', $event)" />
    </div>
  </section>
</template>

<script setup>
import { computed, nextTick, onScopeDispose, ref } from 'vue'
import { CheckCircle2 } from '@lucide/vue'
import { listContributionReviews } from '@/api/operatorContribution.js'
import OperatorAvatar from '@/components/operator/OperatorAvatar.vue'
import { contributionDateTime } from '@/store/operatorContribution.js'
import AdminReview from './AdminReview.vue'
import { contributionImageKind, targetLabel } from './model.js'

const props = defineProps({ operators: { type: Array, required: true }, catalog: { type: Array, required: true } })
const emit = defineEmits(['zoom', 'reviewed', 'go-progress'])
const reviews = ref([])
const activeId = ref('')
const activeIndex = computed(() => Math.max(0, reviews.value.findIndex(row => row.receipt.id === activeId.value)))
const active = computed(() => reviews.value[activeIndex.value])
const page = ref(0)
const hasMore = ref(false)
const loading = ref(false)
const saving = ref(false)
const error = ref('')
const notice = ref('')
const queue = ref(null)
const board = ref(null)
let retryPage = 0
let disposed = false

function operatorFor({ receipt }) {
  return props.operators.find(op => op.id === receipt.operator_id && op.game === receipt.game)
    ?? props.catalog.find(op => op.id === receipt.operator_id)
}

function isLegacy(receipt) {
  const kinds = receipt.image_kinds || []
  return receipt.image_count !== 4 || kinds.includes('panel') || new Set(kinds.map(contributionImageKind)).size !== 4
}

function revealDetail() {
  const heading = board.value?.querySelector('#pcs-detail-title')
  heading?.focus({ preventScroll: true })
  heading?.scrollIntoView({ block: 'start' })
}

async function select(row) {
  if (loading.value || saving.value || row === active.value) return
  activeId.value = row.receipt.id
  await nextTick()
  revealDetail()
}

async function step(delta) {
  const row = reviews.value[activeIndex.value + delta]
  if (row) {
    await select(row)
    const selected = queue.value?.querySelector('[aria-current="true"]')
    if (!selected || !queue.value) return
    const item = selected.getBoundingClientRect()
    const viewport = queue.value.getBoundingClientRect()
    if (item.top < viewport.top) queue.value.scrollTop += item.top - viewport.top
    if (item.bottom > viewport.bottom) queue.value.scrollTop += item.bottom - viewport.bottom
  } else {
    const moved = await loadPage(page.value + delta, { index: delta < 0 ? Infinity : 0 })
    if (moved) revealDetail()
  }
}

async function loadPage(requestedPage, { preferred, index = 0, scroll = 0 } = {}) {
  if (loading.value) return false
  loading.value = true
  error.value = ''
  retryPage = requestedPage
  try {
    let result = await listContributionReviews(requestedPage)
    while (!disposed && !result.items.length && requestedPage > 0) {
      requestedPage--
      result = await listContributionReviews(requestedPage)
      index = Infinity
    }
    if (disposed) return false
    reviews.value = result.items
    page.value = requestedPage
    hasMore.value = result.has_more
    activeId.value = result.items.find(row => row.receipt.id === preferred)?.receipt.id
      ?? result.items[Math.min(index, result.items.length - 1)]?.receipt.id ?? ''
    await nextTick()
    if (queue.value) queue.value.scrollTop = scroll
    return true
  } catch (failure) {
    if (!disposed) error.value = failure?.message || '待核对投稿没读到。'
    return false
  } finally {
    loading.value = false
  }
}

async function advanceReview(id, receipt) {
  const index = activeIndex.value
  const scroll = queue.value?.scrollTop
  const preferred = reviews.value[index + 1]?.receipt.id
  if (receipt) {
    const title = receipt.operator_name + ' · ' + targetLabel(receipt.target_id)
    const result = receipt.status === 'accepted' ? '已采用 ' + receipt.adopted_ids.length + ' 项'
      : receipt.status === 'reshoot' ? '已发回补拍' : '已记为仅复核'
    notice.value = title + '，' + result
  } else {
    notice.value = '核对发生冲突，正在刷新队列…'
  }
  emit('reviewed')
  const loaded = await loadPage(page.value, { preferred, index, scroll })
  if (disposed) return
  if (!loaded) {
    if (!receipt) notice.value = '核对发生冲突，请重试读取队列。'
    reviews.value = reviews.value.filter(row => row.receipt.id !== id).map(row => {
      if (!receipt || row.receipt.game !== receipt.game || row.receipt.operator_id !== receipt.operator_id) return row
      const confirmed_ids = [...new Set([...row.confirmed_ids, ...receipt.adopted_ids.filter(id => row.target_ids.includes(id))])]
      return { ...row, confirmed_ids }
    })
    activeId.value = reviews.value[Math.min(index, reviews.value.length - 1)]?.receipt.id ?? ''
    await nextTick()
    if (queue.value) queue.value.scrollTop = scroll
  } else if (!receipt) {
    const stillPending = reviews.value.some(row => row.receipt.id === id)
    notice.value = stillPending ? '核对发生冲突，队列已刷新。' : '这份已由他人处理'
    if (active.value?.receipt.id === id) {
      const next = reviews.value[activeIndex.value + 1] || reviews.value[activeIndex.value - 1]
      if (next) {
        activeId.value = next.receipt.id
        await nextTick()
      }
    }
  }
  if (active.value) revealDetail()
}

void loadPage(0)
onScopeDispose(() => { disposed = true })
</script>
