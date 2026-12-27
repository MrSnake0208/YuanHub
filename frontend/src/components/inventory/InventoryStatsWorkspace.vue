<template>
  <div ref="workspace" class="inventory-ledger sh-stats-workspace" :class="{ 'is-page-contained': pageContained }" @keydown.esc="customOpen = false">
    <!-- 统计单栏控制条：左四账簿切换，右时段即时切换（手机：账簿单独一行 + 时段按钮横向滚动、日历图标同行） -->
    <div class="sh-stats-bar">
      <div class="sh-seg sh-ledger-seg" role="tablist" aria-label="统计账簿" @keydown="onWorkspaceTabKeydown" @focusin="onWorkspaceTabFocus" @focusout="onWorkspaceTabFocus">
        <button
          v-for="tab in books"
          :key="tab.id"
          type="button"
          role="tab"
          :id="'inventory-ledger-' + tab.id" aria-controls="inventory-ledger-panel"
          :tabindex="ledger === tab.id ? 0 : -1"
          class="sh-seg-btn"
          :class="{ 'is-active': ledger === tab.id }"
          :aria-selected="ledger === tab.id"
          @click="$emit('update:ledger', tab.id)"
        >
          {{ tab.label }}
        </button>
      </div>

      <template v-if="schedule">
        <span v-if="latestDate && !isPhone" class="sh-muted sh-num" style="font-size: 12px">最近盘点 {{ formatCnDate(latestDate) }}</span>
      </template>
      <div v-else class="sh-period-area">
        <div class="sh-period-group" role="group" aria-label="统计时段">
          <!-- 手机端时段按钮多时会横向滚动；自定义日历按钮留在滚动区外，浮层不被裁切 -->
          <div class="sh-period-scroll">
            <button
              v-for="p in periods"
              :key="p.id"
              type="button"
              class="sh-period-chip"
              :class="{ 'is-active': periodId === p.id }" :aria-pressed="periodId === p.id"
              @click="selectPreset(p.id)"
            >
              {{ p.label }}
            </button>
          </div>

          <div class="sh-menu-wrap">
            <button
              type="button"
              class="sh-date-range-btn"
              :class="{ 'is-active': periodId === 'custom' || customOpen }"
              :aria-expanded="customOpen"
              aria-label="自定义时段"
              @click="customOpen = !customOpen"
            >
              <CalendarDays :size="14" />
              <span class="sh-date-btn-text">自定义</span>
            </button>

            <div v-if="customOpen" class="sh-custom-date-pop">
              <InventoryMiniCalendar
                mode="range"
                :from="fromDate"
                :to="toDate"
                @update-range="applyCustomRange"
                @close="customOpen = false"
              />
            </div>
          </div>
        </div>

        <!-- 选了自定义后，桌面在时段行内回显，手机在下方紧凑回显 -->
        <button
          v-if="periodId === 'custom'"
          type="button"
          class="sh-custom-echo sh-num"
          @click="customOpen = !customOpen"
        >
          <span>{{ formatCnDate(fromDate) }}</span><span aria-hidden="true">–</span><span>{{ formatCnDate(toDate) }}</span>
        </button>
      </div>
    </div>

    <div id="inventory-ledger-panel" role="tabpanel" :aria-labelledby="'inventory-ledger-' + ledger" tabindex="0">
      <div v-if="ledger === 'heartPaper' && pickupFailed" class="sh-empty-bar" role="alert">
        这次没读到心纸估算。<button type="button" class="sh-btn-ghost" @click="loadPickups">重新读取</button>
      </div>
      <div v-if="loading && !(schedule && pickups)" class="sh-empty-bar" role="status">正在读取统计…</div>
      <div v-else-if="error" class="sh-empty-bar" role="alert">
        <span>{{ error }}</span>
        <button type="button" class="sh-btn-ghost" @click="$emit('retry')">重新读取</button>
      </div>
      <!-- 四个账簿主体 -->
      <template v-else>
        <p v-if="(!emptyLedger || schedule) && favoritesError && ['resources', 'base', 'heartPaper'].includes(ledger)" class="sh-empty-bar" role="alert">
          {{ favoritesError }} <button type="button" class="sh-btn-ghost" @click="$emit('retry-favorites')">重新读取特别关注</button>
        </p>
        <ResourceBalanceReport
          v-if="!emptyLedger && ledger === 'resources'"
          :records="records"
          :from="fromDate"
          :to="toDate"
          :load-mailbox="loadMailbox"
          :favorites="favorites"
          :load-agent-records="loadAgentRecords"
          :read-mailbox="readMailbox"
          :mailbox-revision="mailboxRevision"
          @jump-history="forwardJump"
        />
        <BaseHarvestReport
          v-else-if="!emptyLedger && ledger === 'base'"
          :base="baseData"
          @jump-history="forwardJump"
        />
        <HeartPaperChangeReport
          v-else-if="ledger === 'heartPaper' && (!emptyLedger || pickups || schedule)"
          :key="accountId + ':' + game" :schedule="schedule" :empty-period="emptyLedger"
          @switch-view="heartView = $event ? 'schedule' : 'changes'"
          :records="records"
          :from="fromDate"
          :to="toDate"
          :favorites="favorites"
          :change-count="changeCount"
          :save-heart-count="saveHeartCount" :heart-saves="heartSaves"
          :period-days="dates.length"
          :pickups="pickups" @reload-pickups="loadPickups" :pickup-loading="pickupLoading" :save-pickup="savePickup" :pickup-version="pickupVersion"
          @count-hearts="$emit('count-hearts')" @update-operator="$emit('update-operator')"
          :account-id="accountId"
          :game="game"
          @jump-history="forwardJump"
        />
        <AcquiredPeriodReport
          v-else-if="!emptyLedger"
          :entries="acquiredEntries"
          @jump-history="forwardJump"
        />
        <div v-if="emptyLedger && !schedule" class="sh-empty-bar" role="status">
          <div class="sh-empty-left">
            <PackageOpen :size="18" class="sh-muted" />
            <strong>{{ currentLedgerLabel }}在 <span class="sh-no-wrap">{{ rangeCn }}</span> 暂无记录</strong>
          </div>
          <div class="sh-empty-actions">
            <button
              v-if="periodId !== '30d'"
              type="button"
              class="sh-btn-ghost"
              @click="selectPreset('30d')"
            >
              切回近 30 日
            </button>
            <button
              type="button"
              class="sh-btn-primary sh-empty-primary"
              @click="$emit('open-record', $event.currentTarget)" :disabled="recordDisabled"
            >
              <Plus :size="14" />
              <span>记一笔</span>
            </button>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { usePersistedTab } from '../../utils/persistedTab.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { operatorHeartPickups } from '../../api/operator.js'
import { CalendarDays, PackageOpen, Plus } from '@lucide/vue'
import { acquiredEntries as summarizeAcquired, baseHarvest, formatCnDate } from './inventoryLedger.js'
import { resourceRangeDates } from '../../data/inventory/resourceBalance.js'
import { localDayKey } from '../../data/inventory/acquiredStats.js'
import { onWorkspaceTabKeydown, onWorkspaceTabFocus } from '../../utils/workspaceTabs.js'
import InventoryMiniCalendar from './InventoryMiniCalendar.vue'
import ResourceBalanceReport from './ResourceBalanceReport.vue'
import BaseHarvestReport from './BaseHarvestReport.vue'
import HeartPaperChangeReport from './HeartPaperChangeReport.vue'
import AcquiredPeriodReport from './AcquiredPeriodReport.vue'

const props = defineProps({
  ledger: { type: String, required: true },
  books: { type: Array, required: true },
  periods: { type: Array, required: true },
  periodId: { type: String, required: true },
  fromDate: { type: String, required: true },
  toDate: { type: String, required: true },
  records: { type: Array, required: true },
  favorites: { type: Set, required: true },
  favoritesError: String,
  loading: Boolean,
  error: String,
  recordDisabled: Boolean,
  loadMailbox: Function,
  loadAgentRecords: Function,
  readMailbox: Function,
  mailboxRevision: Number,
  changeCount: Function,
  saveHeartCount: Function,
  heartSaves: Map,
  pickupVersion: Number,
  accountId: { type: String, default: '' },
  game: { type: String, default: '' }
})
const emit = defineEmits(['update:ledger', 'select-period', 'select-range', 'jump-history', 'open-record', 'retry', 'retry-favorites', 'update-operator', 'count-hearts'])

const pickups = shallowRef(null)
const pickupFailed = ref(false)
const pickupLoading = ref(false)
const { isPhone } = useViewportTier()
const customOpen = ref(false)
const heartView = usePersistedTab('yh_inventory_stats_heart_view', 'changes', ['changes', 'schedule'])
const schedule = computed(() => props.ledger === 'heartPaper' && heartView.value === 'schedule' && !!(pickups.value || pickupLoading.value))
const latestDate = computed(() => Object.values(pickups.value?.items || {}).reduce((day, item) =>
  item.latest?.date > day ? item.latest.date : day, ''))
watch(() => schedule.value && pickups.value?.today, today => {
  if (today && (props.fromDate > today || props.toDate < today)) {
    customOpen.value = false
    emit('select-period', '30d', today)
  }
})
let sequence = 0

async function loadPickups({ keepDraft = false } = {}) {
  const { accountId, game } = props
  const seq = ++sequence
  if (props.ledger !== 'heartPaper' || !accountId || !game || props.error) return
  pickupLoading.value = !pickups.value
  pickupFailed.value = false
  try {
    const data = await operatorHeartPickups(accountId, game)
    if (seq !== sequence) return
    if (data?.account_id !== accountId || data.game !== game || !data.items) throw new Error()
    pickups.value = data
  } catch (error) {
    if (seq !== sequence) return
    if (!keepDraft || [401, 403, 404].includes(error?.status)) pickups.value = null
    pickupFailed.value = error?.status !== 404
  } finally {
    if (seq === sequence) pickupLoading.value = false
  }
}

async function savePickup(body) {
  const { accountId, game } = props
  try {
    const data = await operatorHeartPickups(accountId, game, body)
    if (data?.account_id !== accountId || data.game !== game || !data.items) throw new Error()
    if (accountId !== props.accountId || game !== props.game) return
    if (!pickups.value || data.revision >= pickups.value.revision) {
      sequence++
      pickups.value = data
      pickupFailed.value = pickupLoading.value = false
    }
  } catch (error) {
    if (error?.status === 409 && accountId === props.accountId && game === props.game) {
      await loadPickups({ keepDraft: true })
    }
    throw error
  }
}
watch([() => props.ledger, () => props.accountId, () => props.game], () => {
  pickups.value = null
  pickupFailed.value = pickupLoading.value = false
  sequence++
}, { flush: 'sync' })
watch([() => props.loading, () => props.pickupVersion, () => props.ledger, () => props.accountId,
  () => props.game, () => props.records, () => props.error], ([loading, version], [wasLoading, previousVersion]) => {
  // 日程切回近 30 日只更新扫描记录，同一批估算不受时段影响。
  if (schedule.value && pickups.value && version === previousVersion && wasLoading) return
  if (!loading || (pickups.value && version !== previousVersion)) void loadPickups()
}, { immediate: true })

const workspace = ref(null)
const pageContained = ref(false)
let layoutObserver

function measurePage() {
  const page = document.scrollingElement
  pageContained.value = page.scrollHeight <= page.clientHeight
}

onMounted(() => {
  layoutObserver = new ResizeObserver(measurePage)
  layoutObserver.observe(workspace.value)
  layoutObserver.observe(document.body)
  window.addEventListener('resize', measurePage)
})
onBeforeUnmount(() => {
  layoutObserver?.disconnect()
  window.removeEventListener('resize', measurePage)
})

const dates = computed(() => resourceRangeDates(props.fromDate, props.toDate))
const rangeCn = computed(() => [props.fromDate, props.toDate].filter((day, i, days) => days.indexOf(day) === i).map(formatCnDate).join(' – '))
const currentLedgerLabel = computed(() => props.books.find(book => book.id === props.ledger)?.label)
const baseData = computed(() => baseHarvest(props.records, dates.value, [...props.favorites]))
const acquiredEntries = computed(() => summarizeAcquired(props.records))
const emptyLedger = computed(() => {
  if (props.ledger === 'resources') return !props.records.length
  if (props.ledger === 'base') return !baseData.value.rank.length && !baseData.value.value && !baseData.value.records.length
  if (props.ledger === 'heartPaper') return !Object.values(pickups.value?.items || {}).some(item => item.latest?.date <= props.toDate)
    && !Object.values(pickups.value?.after_scan || {}).some(change => change.date <= props.toDate)
    && !props.records.some(record =>
    record.record_type === 'stock_snapshot' && localDayKey(record.effective_at) >= props.fromDate)
  return !acquiredEntries.value.length
})

function selectPreset(id) {
  customOpen.value = false
  emit('select-period', id)
}
function applyCustomRange(range) {
  customOpen.value = false
  emit('select-range', range)
}
function forwardJump(payload) {
  emit('jump-history', { from: props.fromDate, to: props.toDate, ...payload })
}
</script>
