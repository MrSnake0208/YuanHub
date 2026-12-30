<template>
  <div class="page-quick">
    <main id="main-content" class="quick-main">
      <header class="page-header page-header--mobile-context quick-header">
        <div class="wrap quick-header-wrap">
          <router-link class="page-header-back quick-back-link" to="/operator">
            <ArrowLeft :size="16" aria-hidden="true" />
            <span>返回密探名册</span>
          </router-link>

          <div class="quick-title-cluster">
            <h1 class="page-header-title">快捷录入</h1>

            <div class="quick-header-account">
              <DataAccountContextBar
                compact
                :accounts="accounts"
                :account-id="accountId"
                :game="gameFilter"
                :is-logged-in="auth.isLoggedIn"
                :loading="accountsLoading"
                :error="accountError"
                :before-switch="confirmQuickDiscard"
                :switch-disabled="saving"
                switch-disabled-reason="正在保存，请等待完成后再切换账号。"
              />
            </div>

            <span v-if="sessionSavedCount > 0" class="session-badge">本次已存 {{ sessionSavedCount }} 位</span>
          </div>
        </div>
      </header>

      <section class="workbench-section">
        <div class="wrap">
          <!-- 登录门槛与加载 / 错误状态 -->
          <div v-if="!auth.isLoggedIn" class="state err">
            请先登录后再使用快捷录入
            <router-link class="link" to="/login">去登录</router-link>
          </div>
          <template v-else-if="accountsLoading && !accounts.length && !accountError && !catalogError && !currentError">
            <p class="sr-only skeleton-status" role="status">正在加载快捷录入数据…</p>
            <QuickEntrySkeleton />
          </template>
          <div v-else-if="accountError" class="state err" role="alert">
            {{ accountError }}
            <button class="link" type="button" @click="loadAccounts().then(() => reloadCurrent())">重试读取账号</button>
          </div>
          <p v-else-if="accountsLoading" class="state" role="status">正在加载快捷录入数据…</p>
          <div v-else-if="!accounts.length" class="state err">
            尚未创建游戏账号，请先前往个人中心统一创建
            <router-link class="link" to="/user/profile#game-accounts">去创建</router-link>
          </div>
          <div v-else-if="!accountId" class="state err" role="alert">
            请先选择游戏账号
            <button class="link" type="button" @click="loadAccounts().then(() => reloadCurrent())">重试读取账号</button>
          </div>
          <div v-else-if="catalogError && !catalogOperators.length" class="state err" role="alert">
            {{ catalogError }}
            <button class="link" type="button" @click="loadCatalog">重试</button>
          </div>
          <template v-else-if="(catalogLoading && !backendCatalog || currentLoading) && !currentError && !catalogError">
            <p class="sr-only skeleton-status" role="status">
              {{ catalogLoading && !backendCatalog ? '正在加载快捷录入数据…' : '正在读取已有养成，以保留命盘和星石…' }}
            </p>
            <QuickEntrySkeleton />
          </template>
          <p v-else-if="currentLoading && !currentError" class="state" role="status">正在读取已有养成，以保留命盘和星石…</p>
          <p v-else-if="catalogLoading && !currentError" class="state" role="status">正在加载快捷录入数据…</p>
          <div v-else-if="currentError || !currentReady" class="state err" role="alert">
            {{ currentError || '尚未读取当前账号的已有养成，暂不能保存' }}
            <button class="link" type="button" @click="reloadCurrent()">重试读取养成</button>
          </div>

          <div v-else class="workbench-grid">
            <!-- 左栏：搜索筛选 + 双路径录入区 -->
            <div class="workbench-left">
              <!-- 搜索与筛选条（品质/属性/职业默认收起，保证首屏直接露出密探） -->
              <div class="filter-bar">
                <div class="search-row">
                  <label class="search-box">
                    <Search :size="15" class="search-ic" aria-hidden="true" />
                    <input
                      v-model.trim="search"
                      type="search"
                      placeholder="搜索密探"
                      aria-label="搜索密探名称、别名或 ID"
                      :disabled="saving"
                    />
                    <button
                      v-if="search"
                      type="button"
                      class="search-clear"
                      aria-label="清空搜索"
                      @click="search = ''"
                    >
                      <X :size="14" aria-hidden="true" />
                    </button>
                  </label>

                  <button
                    type="button"
                    class="filter-toggle-btn"
                    :class="{ open: filtersExpanded || activeAttrFilterCount > 0 }"
                    :aria-expanded="filtersExpanded"
                    @click="filtersExpanded = !filtersExpanded"
                  >
                    <ListFilter :size="15" aria-hidden="true" />
                    <span>筛选</span>
                    <span v-if="activeAttrFilterCount > 0" class="filter-count-dot">{{ activeAttrFilterCount }}</span>
                  </button>

                  <label class="quick-sort" :class="{ active: sort.mode !== 'default' }">
                    <ArrowUpDown v-if="isPhone" :size="16" aria-hidden="true" />
                    <span v-else>排序</span>
                    <select
                      class="field-unstyled field-select"
                      aria-label="快捷录入排序"
                      :value="isPhone ? mobileValue : sort.mode"
                      :disabled="saving"
                      @change="setSort($event.target.value)"
                    >
                      <option v-for="option in isPhone ? mobileSortOptions : sortOptions" :key="option.value" :value="option.value">
                        {{ option.label }}
                      </option>
                    </select>
                  </label>
                  <button
                    v-if="!isPhone && sort.mode !== 'default'"
                    type="button"
                    class="quick-sort-direction"
                    :disabled="saving"
                    :aria-label="sort.direction === 'asc' ? '当前从低到高，切换为从高到低' : '当前从高到低，切换为从低到高'"
                    @click="setSort(sort.mode, sort.direction === 'asc' ? 'desc' : 'asc')"
                  >
                    {{ sort.direction === 'asc' ? '从低到高' : '从高到低' }}
                  </button>

                  <div class="path-switch" role="tablist" aria-label="录入方式">
                    <button
                      type="button"
                      role="tab"
                      class="path-tab"
                      :class="{ active: activePath === 'quick' }"
                      :aria-selected="activePath === 'quick'"
                      :disabled="saving"
                      @click="selectPath('quick')"
                    >
                      <span class="lbl-long">逐行编辑</span><span class="lbl-short">逐行</span>
                    </button>
                    <button
                      type="button"
                      role="tab"
                      class="path-tab"
                      :class="{ active: activePath === 'batch' }"
                      :aria-selected="activePath === 'batch'"
                      :disabled="saving"
                      @click="selectPath('batch')"
                    >
                      <span class="lbl-long">批量录入</span><span class="lbl-short">批量</span>
                    </button>
                  </div>
                </div>

                <!-- 展开的品质 / 属性 / 职业筛选区 -->
                <div v-if="filtersExpanded" class="filter-drawer">
                  <div class="filter-row">
                    <span class="filter-row-label">品质</span>
                    <div class="filter-chips" role="group" aria-label="按品质筛选">
                      <button
                        v-for="opt in OPERATOR_RARITY_OPTIONS"
                        :key="String(opt.value)"
                        type="button"
                        class="f-chip"
                        :class="{ on: rarityFilter === opt.value }"
                        @click="rarityFilter = opt.value"
                      >
                        {{ opt.label }}
                      </button>
                    </div>
                  </div>
                  <div class="filter-row">
                    <span class="filter-row-label">属性</span>
                    <div class="filter-chips" role="group" aria-label="按属性筛选">
                      <button type="button" class="f-chip" :class="{ on: profFilter === 'all' }" @click="profFilter = 'all'">全部</button>
                      <button
                        v-for="p in profOptions"
                        :key="p"
                        type="button"
                        class="f-chip"
                        :class="{ on: profFilter === p }"
                        @click="profFilter = p"
                      >
                        {{ p }}
                      </button>
                    </div>
                  </div>
                  <div class="filter-row">
                    <span class="filter-row-label">职业</span>
                    <div class="filter-chips" role="group" aria-label="按职业筛选">
                      <button type="button" class="f-chip" :class="{ on: subProfFilter === 'all' }" @click="subProfFilter = 'all'">全部</button>
                      <button
                        v-for="s in subProfOptions"
                        :key="s"
                        type="button"
                        class="f-chip"
                        :class="{ on: subProfFilter === s }"
                        @click="subProfFilter = s"
                      >
                        {{ s }}
                      </button>
                    </div>
                  </div>
                </div>

                <!-- 状态过滤与计数行 -->
                <div class="status-strip">
                  <div class="status-tabs" role="group" aria-label="按建档状态筛选">
                    <button
                      type="button"
                      class="status-pill"
                      :class="{ on: ownershipFilter === 'all' }"
                      @click="ownershipFilter = 'all'"
                    >
                      全部 <span>{{ gameOperators.length }}</span>
                    </button>
                    <button
                      type="button"
                      class="status-pill"
                      :class="{ on: ownershipFilter === 'unowned' }"
                      @click="ownershipFilter = 'unowned'"
                    >
                      未建档 <span>{{ unownedCount }}</span>
                    </button>
                    <button
                      type="button"
                      class="status-pill"
                      :class="{ on: ownershipFilter === 'owned' }"
                      @click="ownershipFilter = 'owned'"
                    >
                      已有 <span>{{ ownedCount }}</span>
                    </button>
                    <button
                      type="button"
                      class="status-pill"
                      :class="{ on: ownershipFilter === 'dirty', accent: diffList.length > 0 }"
                      @click="ownershipFilter = 'dirty'"
                    >
                      待保存 <span>{{ diffList.length }}</span>
                    </button>
                  </div>

                  <div class="status-right">
                    <button
                      v-if="hasAnyFilter"
                      type="button"
                      class="reset-filter-link"
                      @click="resetAllFilters"
                    >
                      重置筛选
                    </button>
                    <span v-if="hasAnyFilter" class="result-count">命中 {{ filteredOperators.length }} 位</span>
                  </div>
                </div>
              </div>

              <!-- 路径 A：批量录入 -->
              <BatchWorkspace
                v-if="activePath === 'batch'"
                ref="batchRef"
                :operators="filteredOperators"
                :saved-map="savedMap"
                :staged-map="stagedMap"
                :catalog-map="catalogMap"
                :saving="saving"
                @stamp="onBatchStamp"
                @selection-change="onBatchSelectionChange"
              />

              <!-- 路径 B：逐行编辑 -->
              <QuickEditWorkspace
                v-else
                :operators="filteredOperators"
                :saved-map="savedMap"
                :staged-map="stagedMap"
                :catalog-map="catalogMap"
                :linked-map="linkedMap"
                :saving="saving"
                :highlighted-id="highlightedOpId"
                @update-op="onQuickUpdateOp"
                @revert="revertOperator"
              />
            </div>

            <!-- 右栏：同页待保存清单（≤1199px 退化为固定底栏 + 底部抽屉） -->
            <StagingPanel
              :diffs="diffList"
              :linked-pairs="linkedPairsNotice"
              :account-label="currentAccountLabel"
              :active-path="activePath"
              :saving="saving"
              :save-error="saveError"
              :saved-feedback="savedFeedback"
              :session-saved-count="sessionSavedCount"
              :batch-selected-count="batchSelection.total"
              :batch-applicable-count="batchSelection.applicable"
              @revert="revertOperator"
              @clear-all="clearAllStaged"
              @save="saveStagedChanges"
              @focus-op="focusOperatorInQuickEdit"
              @go-roster="goBack"
              @dismiss-saved="savedFeedback = null"
              @stamp-batch="triggerMobileBatchStamp"
              @clear-batch="batchRef?.clearSelection()"
            />
          </div>
        </div>
      </section>

      <SiteFooter>
        <template #big>快捷录入<br /><span>逐行编辑 · 批量录入</span></template>
        <template #fine>
          <b>YuanHub</b> · 密探养成档案· 快捷录入<br />
          数据仅供参考，请以游戏内实际养成为准
        </template>
      </SiteFooter>
    </main>

    <!-- 轻提示浮条（pointer-events:none，不占位不重排） -->
    <div v-if="toastMessage" class="quick-toast" :class="{ err: toastKind === 'error' }" role="status" aria-live="polite">
      <TriangleAlert v-if="toastKind === 'error'" :size="15" aria-hidden="true" />
      <CircleCheck v-else :size="15" aria-hidden="true" />
      <span>{{ toastMessage }}</span>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ArrowLeft, ArrowUpDown, CircleCheck, ListFilter, Search, TriangleAlert, X } from '@lucide/vue'
import SiteFooter from '../../components/SiteFooter.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import QuickEntrySkeleton from '@/components/skeleton/QuickEntrySkeleton.vue'
import QuickEditWorkspace from '@/components/operator/quick/QuickEditWorkspace.vue'
import BatchWorkspace from '@/components/operator/quick/BatchWorkspace.vue'
import StagingPanel from '@/components/operator/quick/StagingPanel.vue'
import {
  clampGrowth,
  encodeStarLevel,
  formatRecordSummary,
  isRecordOwned,
  isSpOperator,
  matchesFilters,
  normalizeSavedRecord,
  recordsEqual,
  starLabel,
} from '@/components/operator/quick/quickEntryUtils.js'
import {
  getOperatorCatalog,
  getOperatorCurrent,
  importOperator,
  listOperatorAccounts,
  patchOperatorCurrent,
} from '../../api/operator.js'
import { avatarUrl, catalogAvatar } from '../../api/images.js'
import { auth } from '../../store/auth.js'
import { activeAccount } from '../../store/activeAccount.js'
import { useAccountListUpdates } from '../../store/accountList.js'
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { dialog } from '../../utils/dialog.js'
import { useUnsavedChanges } from '../../utils/useUnsavedChanges.js'
import { AGENT_PROFS } from '../../data/inventory/catalog.js'
import { operatorAgents } from '../../store/operatorCatalog.js'
import {
  compareCatalogOrder,
  OPERATOR_RARITY_OPTIONS,
  subProfOptions as deriveSubProfOptions,
} from '../../utils/operatorFilters.js'
import { compareOperatorEntries } from '../../utils/operatorSort.js'
import { mobileSortOptions, sortOptions, useSortPreference } from '../../composables/useOperatorSort.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import '../../styles/page-header.css'

const router = useRouter()
const route = useRoute()

const accounts = ref([])
useAccountListUpdates((next) => {
  accounts.value = next
})

const accountId = computed({
  get() {
    return activeAccount.id
  },
  set(v) {
    activeAccount.set(v)
  },
})

const gameFilter = computed({
  get() {
    return activeAccount.gameFor(accountId.value)
  },
  set(v) {
    activeAccount.setGame(v, accountId.value)
  },
})

const accountsLoading = ref(false)
const accountError = ref('')
const catalogLoading = ref(false)
const catalogError = ref('')
const catalogVersion = ref('')
const backendCatalog = ref(null)

const currentEntries = ref([])
const currentLoading = ref(false)
const currentError = ref('')
const currentLoadedContext = ref('')

const saving = ref(false)
const saveError = ref('')
const savedFeedback = ref(null)
const sessionSavedCount = ref(0)
const sessionSavedIds = new Set()

const activePath = ref(resolveQueryPath())
const pathChosen = ref(Boolean(resolveQueryPath(true)))
const stagedMap = ref({})
let stagedOrigins = {}

const search = ref('')
const rarityFilter = ref('all')
const profFilter = ref('all')
const subProfFilter = ref('all')
const ownershipFilter = ref('all')
const filtersExpanded = ref(false)
const highlightedOpId = ref('')
const batchRef = ref(null)
const batchSelection = reactive({ total: 0, applicable: null })

const toastMessage = ref('')
const toastKind = ref('success')
let toastTimer = null

let currentLoadToken = 0
let accountLoadToken = 0
let contextSequence = 0
let disposed = false
let initialized = false
let pendingSubmission = null
const contextDrafts = new Map()
const inactiveDraftDirty = ref(false)

function resolveQueryPath(strict = false) {
  if (route.query.mode === 'supplement') return 'quick'
  if (route.query.mode === 'batch') return 'batch'
  return strict ? '' : 'quick'
}

const contextKey = computed(() =>
  auth.isLoggedIn && accountId.value
    ? JSON.stringify([auth.userInfo?.id || '', accountId.value, gameFilter.value])
    : ''
)

const currentReady = computed(
  () =>
    !!contextKey.value &&
    currentLoadedContext.value === contextKey.value &&
    !currentLoading.value &&
    !currentError.value
)

function isCurrentContext(sequence) {
  return !disposed && sequence === contextSequence
}

const currentAccount = computed(() =>
  accounts.value.find((a) => a.id === accountId.value) || null
)

const currentAccountLabel = computed(() => {
  const name = currentAccount.value?.name || '未命名账号'
  return `${gameFilter.value} · ${name}`
})

// —— 目录归一化与版本过滤 ——
function normalizeCatalogOperator(op) {
  const rawSub = op.subProf || op.sub_prof || ''
  const rawAvatar = catalogAvatar(op) || ''
  return {
    id: op.operatorId || op.operator_id || op.id || '',
    name: op.name || '',
    alias: op.alias || '',
    rarity: op.rarity != null ? Number(op.rarity) : 3,
    prof: Array.isArray(op.prof) ? op.prof.join('、') : op.prof || '未知',
    subProf: Array.isArray(rawSub) ? rawSub : rawSub ? [rawSub] : [],
    games: op.games || op.games_list || [],
    discs: op.discs || op.discs_list || [],
    starStones: op.starStones || op.star_stones || [],
    spOf: op.spOf || op.sp_of || '',
    avatar: rawAvatar,
    avatarSrc: rawAvatar ? avatarUrl(rawAvatar) : '',
  }
}

function matchesGame(item, game) {
  if (!game || game === 'all') return true
  const games = item && item.games
  if (!games || games.length === 0) return true
  return games.indexOf(game) !== -1
}

const catalogOperators = computed(() => {
  if (backendCatalog.value !== null) {
    return backendCatalog.value.map(normalizeCatalogOperator)
  }
  return operatorAgents.value.map((e) => ({
    id: e.id,
    name: e.name,
    alias: e.alias || '',
    rarity: Number(e.rarity) || 3,
    prof: (e.profs || []).join('、') || '未知',
    subProf: e.subProf || '',
    games: Array.isArray(e.games) && e.games.length ? e.games : ['如鸢', '代号鸢'],
    discs: e.discs || [],
    starStones: e.starStones || e.star_stones || [],
    spOf: e.spOf || e.sp_of || '',
    avatar: e.avatar || '',
    avatarSrc: e.avatar ? avatarUrl(e.avatar) : '',
  }))
})

const gameOperators = computed(() =>
  catalogOperators.value
    .filter((op) => matchesGame(op, gameFilter.value))
    .sort(compareCatalogOrder)
)

const catalogMap = computed(() => {
  const map = {}
  for (const op of gameOperators.value) {
    map[op.id] = op
  }
  return map
})

const linkedMap = computed(() => {
  const groups = new Map()
  for (const op of gameOperators.value) {
    const baseId = op.spOf || op.id
    if (!groups.has(baseId)) groups.set(baseId, [])
    groups.get(baseId).push(op.id)
  }
  const map = {}
  for (const ids of groups.values()) {
    if (ids.length < 2) continue
    for (const id of ids) {
      map[id] = ids.filter((other) => other !== id)
    }
  }
  return map
})

const profOptions = AGENT_PROFS
const subProfOptions = computed(() => deriveSubProfOptions(gameOperators.value))

// —— 当前养成归一化 ——
function normalizeCurrentEntry(e) {
  const item = e || {}
  return {
    id: item.id || '',
    huaji: item.huaji || null,
    elite: item.elite != null ? item.elite : 0,
    starLevel: item.starLevel != null ? item.starLevel : item.star_level != null ? item.star_level : 0,
    level: item.level != null ? item.level : 0,
    discs: Array.isArray(item.discs) ? item.discs : [],
    starStones: Array.isArray(item.starStones) ? item.starStones : Array.isArray(item.star_stones) ? item.star_stones : [],
    revision: item.revision ?? 0,
  }
}

const currentMap = computed(() => {
  const map = {}
  for (const entry of currentEntries.value) {
    map[entry.id] = entry
  }
  return map
})

const savedMap = computed(() => {
  const map = {}
  for (const op of gameOperators.value) {
    const raw = currentMap.value[op.id]
    if (!raw) continue
    map[op.id] = normalizeSavedRecord(raw, op)
  }
  return map
})

const ownedCount = computed(() => {
  let count = 0
  for (const op of gameOperators.value) {
    const rec = savedMap.value[op.id]
    if (rec && rec.owned) count += 1
  }
  return count
})

const unownedCount = computed(() => gameOperators.value.length - ownedCount.value)

const activeAttrFilterCount = computed(() => {
  let n = 0
  if (rarityFilter.value !== 'all') n += 1
  if (profFilter.value !== 'all') n += 1
  if (subProfFilter.value !== 'all') n += 1
  return n
})

const hasAnyFilter = computed(() =>
  Boolean(search.value || activeAttrFilterCount.value > 0 || ownershipFilter.value !== 'all')
)

function stagedStarLabel(record, op) {
  if (!isRecordOwned(record)) return '未建档'
  return starLabel(record.star, record.node, op, record.stageUnknown).replace('星', ' 星')
}

const diffList = computed(() => {
  const list = []
  for (const op of gameOperators.value) {
    if (!Object.prototype.hasOwnProperty.call(stagedMap.value, op.id)) continue
    const next = stagedMap.value[op.id]
    const prev = savedMap.value[op.id] || null
    if (sameGrowth(growthSnapshot(prev), growthSnapshot(next, stagedOrigins[op.id]))) continue
    const prevOwned = isRecordOwned(prev)
    const nextOwned = isRecordOwned(next)
    const beforeStar = stagedStarLabel(prev, op)
    const afterStar = stagedStarLabel(next, op)
    list.push({
      id: op.id,
      op,
      starChange: beforeStar === afterStar ? '' : `${op.name} ${beforeStar} → ${afterStar}`,
      beforeText: formatRecordSummary(prev, op),
      afterText: formatRecordSummary(next, op),
      isNew: !prevOwned && nextOwned,
      isRemoved: prevOwned && !nextOwned,
      autoLinked: Boolean(next.autoLinkedFrom),
    })
  }
  return list
})

const linkedPairsNotice = computed(() => {
  const seen = new Set()
  const pairs = []
  for (const item of diffList.value) {
    const peers = linkedMap.value[item.id] || []
    for (const peerId of peers) {
      const key = [item.id, peerId].sort().join('|')
      if (seen.has(key)) continue
      seen.add(key)
      const a = catalogMap.value[item.id]?.name || item.id
      const b = catalogMap.value[peerId]?.name || peerId
      pairs.push(`${a}与${b}`)
    }
  }
  return pairs
})

const dirtyIdSet = computed(() => new Set(diffList.value.map((d) => d.id)))

const { isPhone } = useViewportTier()
const { sort, mobileValue, setSort, restore } = useSortPreference(
  () => `yuanhub:operator-workbench:quick-sort:${accountId.value || 'guest'}:${gameFilter.value}`
)
watch(contextKey, restore, { immediate: true })

// 只在目录、账号就绪状态或排序选择变化时取快照，保存时静默刷新练度不移动行。
const orderedOperators = shallowRef([])
watch([gameOperators, currentReady, sort], ([operators, ready, { mode, direction }]) => {
  if (!ready || mode === 'default') {
    orderedOperators.value = ready ? operators : []
    return
  }
  const entries = operators.map(op => {
    const saved = savedMap.value[op.id]
    const raw = currentMap.value[op.id]
    return {
      ...op,
      owned: Boolean(saved?.owned),
      level: saved?.level ?? 0,
      elite: saved?.elite ?? 0,
      starLevel: raw?.starLevel ?? 0,
      huaji: raw?.huaji,
    }
  })
  entries.sort((a, b) => Number(b.owned) - Number(a.owned) || compareOperatorEntries(a, b, mode, direction))
  orderedOperators.value = entries.map(entry => catalogMap.value[entry.id])
})

const filteredOperators = computed(() => {
  const dirtyIds = dirtyIdSet.value
  return orderedOperators.value.filter((op) => {
    if (
      !matchesFilters(op, {
        search: search.value,
        rarity: rarityFilter.value,
        prof: profFilter.value,
        subProf: subProfFilter.value,
      })
    ) {
      return false
    }
    const rec = savedMap.value[op.id]
    const isOwned = Boolean(rec && rec.owned)
    const isDirty = dirtyIds.has(op.id)

    if (ownershipFilter.value === 'owned' && !isOwned) return false
    if (ownershipFilter.value === 'unowned' && isOwned) return false
    if (ownershipFilter.value === 'dirty' && !isDirty) return false
    return true
  })
})

// —— 未保存修改保护（路由离开 + 切账号） ——
const quickDirty = computed(() => inactiveDraftDirty.value || diffList.value.length > 0)
const confirmQuickDiscard = useUnsavedChanges(quickDirty, '快捷录入草稿')

function showToast(msg, kind = 'success') {
  toastMessage.value = msg
  toastKind.value = kind
  if (toastTimer) clearTimeout(toastTimer)
  toastTimer = setTimeout(() => {
    toastMessage.value = ''
  }, kind === 'error' ? 3600 : 2600)
}

function selectPath(nextPath) {
  if (saving.value) return
  activePath.value = nextPath
  pathChosen.value = true
}

function resetAllFilters() {
  search.value = ''
  rarityFilter.value = 'all'
  profFilter.value = 'all'
  subProfFilter.value = 'all'
  ownershipFilter.value = 'all'
}

// —— 编辑 / 批量加入 / 撤销 ——
function growthSnapshot(rec, origin) {
  if (!isRecordOwned(rec)) return { owned: false, star: 0, node: 0, level: 0, elite: 0 }
  return {
    owned: true,
    star: rec.star,
    node: rec.node ?? 0,
    awakened: rec.awakened ?? (rec.star === 6 || (origin?.awakened === true && rec.star === origin.star)),
    stageUnknown: Boolean(rec.stageUnknown),
    level: rec.level,
    elite: rec.elite,
  }
}

function sameStage(a, b) {
  return a.star === b.star && a.node === b.node &&
    a.awakened === b.awakened && a.stageUnknown === b.stageUnknown
}

function sameGrowth(a, b) {
  return recordsEqual(a, b) && (!a.owned || sameStage(a, b))
}

function replaceStaged(nextMap) {
  const origins = {}
  for (const id of Object.keys(nextMap)) {
    origins[id] = stagedOrigins[id] ?? growthSnapshot(savedMap.value[id])
  }
  stagedOrigins = origins
  stagedMap.value = nextMap
}

function setStagedEntry(id, nextRec, syncLinked = false) {
  const nextMap = { ...stagedMap.value }
  const saved = savedMap.value[id] || null

  if (recordsEqual(saved, nextRec)) {
    delete nextMap[id]
  } else {
    nextMap[id] = { ...nextRec }
  }

  // SP <-> 本体同步等级与修为（仅在练度变更且对方已拥有或已在待保存清单中时同步）
  if (syncLinked && isRecordOwned(nextRec)) {
    const peers = linkedMap.value[id] || []
    const clamped = clampGrowth(nextRec.level, nextRec.elite)
    for (const peerId of peers) {
      const peerCur = nextMap[peerId] || savedMap.value[peerId]
      if (isRecordOwned(peerCur)) {
        const syncedPeer = {
          ...peerCur,
          level: clamped.level,
          elite: clamped.elite,
          autoLinkedFrom: id,
        }
        if (recordsEqual(savedMap.value[peerId], syncedPeer)) {
          delete nextMap[peerId]
        } else {
          nextMap[peerId] = syncedPeer
        }
      }
    }
  }

  replaceStaged(nextMap)
  saveError.value = ''
  savedFeedback.value = null
}

function onQuickUpdateOp({ id, next, growthChanged }) {
  setStagedEntry(id, next, growthChanged)
}

function onBatchStamp({ ids, star, level, elite, overwriteOwnedGrowth }) {
  const nextMap = { ...stagedMap.value }
  const idSet = new Set(ids)
  let applied = 0

  for (const id of ids) {
    const saved = savedMap.value[id]
    const prevOwned = Boolean(saved && saved.owned)
    const keepOldGrowth = prevOwned && !overwriteOwnedGrowth
    let clamped = keepOldGrowth
      ? clampGrowth(saved.level, saved.elite)
      : clampGrowth(level, elite)

    // 同批勾选且选择保留已有练度时，若联动对象已有练度则沿用，防止 SP/本体练度冲突
    if (!prevOwned && !overwriteOwnedGrowth) {
      const peers = linkedMap.value[id] || []
      for (const peerId of peers) {
        const peerRec = nextMap[peerId] || savedMap.value[peerId]
        if (peerRec && peerRec.owned) {
          clamped = clampGrowth(peerRec.level, peerRec.elite)
          break
        }
      }
    }

    const candidate = {
      owned: true,
      star,
      node: prevOwned && saved.star === star ? saved.node || 0 : 0,
      level: clamped.level,
      elite: clamped.elite,
    }
    if (recordsEqual(saved, candidate)) {
      delete nextMap[id]
    } else {
      nextMap[id] = candidate
      applied += 1
    }

    if (!keepOldGrowth) {
      const peers = linkedMap.value[id] || []
      for (const peerId of peers) {
        if (idSet.has(peerId)) continue
        const peerCur = nextMap[peerId] || savedMap.value[peerId]
        if (isRecordOwned(peerCur)) {
          const syncedPeer = {
            ...peerCur,
            level: clamped.level,
            elite: clamped.elite,
            autoLinkedFrom: id,
          }
          if (recordsEqual(savedMap.value[peerId], syncedPeer)) {
            delete nextMap[peerId]
          } else {
            nextMap[peerId] = syncedPeer
          }
        }
      }
    }
  }

  // 若同组联动成员均在本次批量中且保留/覆盖混用导致练度不一致，以组内最终写入练度对齐
  for (const id of ids) {
    const cur = nextMap[id]
    if (!cur || !cur.owned) continue
    const peers = linkedMap.value[id] || []
    for (const peerId of peers) {
      const peerCur = nextMap[peerId]
      if (!peerCur || !peerCur.owned) continue
      if (peerCur.level !== cur.level || peerCur.elite !== cur.elite) {
        const syncedPeer = {
          ...peerCur,
          level: cur.level,
          elite: cur.elite,
          autoLinkedFrom: peerCur.autoLinkedFrom || id,
        }
        if (recordsEqual(savedMap.value[peerId], syncedPeer)) {
          delete nextMap[peerId]
        } else {
          nextMap[peerId] = syncedPeer
        }
      }
    }
  }

  replaceStaged(nextMap)
  saveError.value = ''
  savedFeedback.value = null
  showToast(applied > 0 ? `已加入 ${applied} 位，可切到「逐行编辑」单独调整` : '所选密探与原档一致，无新增改动')
}

function onBatchSelectionChange(payload) {
  batchSelection.total = payload.total
  batchSelection.applicable = payload.applicable
}

function triggerMobileBatchStamp() {
  batchRef.value?.stampSelection()
}

function revertOperator(id) {
  const nextMap = { ...stagedMap.value }
  delete nextMap[id]
  const peers = linkedMap.value[id] || []
  for (const peerId of peers) {
    const peerEntry = nextMap[peerId]
    const peerSaved = savedMap.value[peerId]
    if (peerEntry?.autoLinkedFrom === id && peerSaved && peerEntry.star === peerSaved.star) {
      delete nextMap[peerId]
    }
  }
  replaceStaged(nextMap)
  saveError.value = ''
}

function clearAllStaged() {
  replaceStaged({})
  saveError.value = ''
}

function focusOperatorInQuickEdit(id) {
  activePath.value = 'quick'
  pathChosen.value = true
  ownershipFilter.value = 'all'
  search.value = catalogMap.value[id]?.name || ''
  highlightedOpId.value = id
  nextTick(() => {
    document.getElementById(`quick-row-${id}`)?.scrollIntoView({ behavior: 'smooth', block: 'center' })
  })
}

// —— 数据加载 ——
const beginOperators = useCatalogUpdates('operator', (data) => {
  backendCatalog.value = data && Array.isArray(data.operators) ? data.operators : null
  catalogVersion.value = (data && data.catalog_version) || ''
})

async function loadCatalog() {
  const acceptOperators = beginOperators()
  catalogLoading.value = true
  catalogError.value = ''
  try {
    const data = await getOperatorCatalog()
    if (disposed) return
    acceptOperators(data)
  } catch (err) {
    if (disposed) return
    backendCatalog.value = null
    catalogError.value = humanErr(err, '图鉴加载失败，当前显示本地兜底目录')
  } finally {
    if (!disposed) catalogLoading.value = false
  }
}

async function loadAccounts() {
  const token = ++accountLoadToken
  const userId = auth.userInfo?.id
  const requestedAccountId = accountId.value
  const valid = () => !disposed && token === accountLoadToken && auth.isLoggedIn && auth.userInfo?.id === userId
  if (!auth.isLoggedIn) {
    accounts.value = []
    return
  }
  accountsLoading.value = true
  accountError.value = ''
  try {
    const list = await listOperatorAccounts()
    if (!valid()) return
    accounts.value = Array.isArray(list) ? list : []
    activeAccount.syncAccounts(accounts.value)
    const queryId = !initialized && accountId.value === requestedAccountId ? route.query.account : null
    const rememberedId = accounts.value.some((a) => a.id === activeAccount.id) ? activeAccount.id : ''
    const candidate =
      queryId && accounts.value.some((a) => a.id === queryId)
        ? queryId
        : rememberedId || (accounts.value.length ? accounts.value[0].id : '')
    if (accountId.value !== candidate) accountId.value = candidate
  } catch (err) {
    if (!valid()) return
    accountError.value = humanErr(err, '子账号加载失败')
  } finally {
    if (valid()) accountsLoading.value = false
  }
}

async function reloadCurrent({ silent = false } = {}) {
  const loadToken = ++currentLoadToken
  const sequence = contextSequence
  const requestedContext = contextKey.value
  const valid = () => isCurrentContext(sequence) && loadToken === currentLoadToken && contextKey.value === requestedContext

  if (!silent) {
    currentLoadedContext.value = ''
    currentError.value = ''
    currentEntries.value = []
    currentLoading.value = false
  }
  if (!requestedContext) return { ok: false, error: '未选择游戏账号' }

  const requestedAccountId = accountId.value
  const requestedGame = gameFilter.value
  if (!silent) currentLoading.value = true

  try {
    const data = await getOperatorCurrent({
      accountId: requestedAccountId,
      game: requestedGame,
    }, { fresh: silent })
    if (!valid()) return { ok: false, error: '' }
    const list = Array.isArray(data) ? data : data ? [data] : []
    const combined = {}
    for (const doc of list) {
      const entriesObj = doc && doc.entries ? doc.entries : {}
      for (const id of Object.keys(entriesObj)) {
        combined[id] = normalizeCurrentEntry({ id, ...entriesObj[id] })
      }
    }
    currentEntries.value = Object.values(combined)
    currentLoadedContext.value = requestedContext
    const remaining = { ...stagedMap.value }
    for (const id of Object.keys(remaining)) {
      if (sameGrowth(growthSnapshot(savedMap.value[id]), growthSnapshot(remaining[id], stagedOrigins[id]))) delete remaining[id]
    }
    replaceStaged(remaining)

    // 账号初次进入（未显式指定 query.mode 且未手动切换路径）按已有密探数决定默认路径
    if (!silent && !pathChosen.value) {
      activePath.value = ownedCount.value === 0 ? 'batch' : 'quick'
    }
    return { ok: true }
  } catch (err) {
    const msg = humanErr(err, '已有养成加载失败，暂不能保存；请重试以保护命盘和星石')
    if (valid() && !silent) currentError.value = msg
    return { ok: false, error: msg }
  } finally {
    if (valid() && !silent) currentLoading.value = false
  }
}

// —— 提交保存（后台刷新命盘星石 + 一次 v2 listed 导入） ——
function resolveSharedGrowthForEntry(id, next, workingStaged) {
  if (isRecordOwned(next)) {
    return { level: next.level, elite: next.elite }
  }
  const peers = linkedMap.value[id] || []
  for (const peerId of peers) {
    const peerStaged = workingStaged[peerId]
    if (isRecordOwned(peerStaged)) {
      return { level: peerStaged.level, elite: peerStaged.elite }
    }
    const peerSaved = savedMap.value[peerId]
    if (isRecordOwned(peerSaved)) {
      return { level: peerSaved.level, elite: peerSaved.elite }
    }
  }
  return { level: 0, elite: 0 }
}

function buildSubmissionDocument(entries, account, game) {
  const now = new Date().toISOString()
  return {
    format: 'myshare-operator-exchange',
    version: 2,
    exported_at: now,
    catalog_version: catalogVersion.value || '',
    producer: { platform: 'yuanhub', version: '1' },
    accounts: [{ id: account.id, name: account.name }],
    records: [
      {
        account_id: account.id,
        record_id: 'yuanhub:quick:' + Date.now() + ':' + Math.random().toString(16).slice(2, 8),
        record_type: 'operator_snapshot',
        game,
        effective_at: now,
        snapshot_scope: 'listed',
        entries: entries.map((e) => ({
          id: e.id,
          name: e.name || undefined,
          alias: undefined,
          rarity: e.rarity,
          prof: e.prof,
          subProf: e.subProf,
          games: e.games,
          elite: e.elite,
          starLevel: e.starLevel,
          level: e.level,
          discs: e.discs,
          starStones: e.starStones,
        })),
      },
    ],
  }
}

function buildEntriesPayload(diffs) {
  const workingStaged = stagedMap.value
  const entries = []
  const awakenedDowngrades = []

  for (const item of diffs) {
    const op = item.op
    const next = workingStaged[op.id]
    if (!next) continue
    const existing = currentMap.value[op.id] || {}
    const saved = savedMap.value[op.id]
    const growth = resolveSharedGrowthForEntry(op.id, next, workingStaged)
    const owned = isRecordOwned(next)
    const starLevel = !owned
      ? 0
      : next.stageUnknown && !(next.star > 0)
        ? Number(existing.starLevel) || 0
        : encodeStarLevel(op, next.star, next.node)

    // SP 在页面最高 5 星，仅改为未拥有或星阶低于 5 时才降级觉醒；仅改练度时不得 patch，后端会保留觉醒
    const isSp = isSpOperator(op)
    const minKeepStar = isSp ? 5 : 6
    const shouldDowngradeAwakened =
      Boolean(saved?.awakened) &&
      (!owned || (!next.stageUnknown && next.star < minKeepStar))
    if (shouldDowngradeAwakened) {
      const nextStage = !owned
        ? 0
        : isSp
          ? 6 * (Math.max(1, Math.min(5, Math.trunc(Number(next.star) || 1))) - 1) + 1
          : encodeStarLevel(op, next.star, next.node)
      awakenedDowngrades.push({
        operatorId: op.id,
        expectedRevision: Number(existing.revision) || 0,
        huaji: {
          owned,
          stage: nextStage === 31 ? 25 : nextStage,
          awakened: false,
        },
      })
    }

    entries.push({
      id: op.id,
      name: op.name || op.id,
      elite: growth.elite,
      starLevel,
      level: growth.level,
      discs: existing.discs || [],
      starStones: existing.starStones || [],
      rarity: op.rarity,
      prof: op.prof ? String(op.prof).split('、') : [],
      subProf: Array.isArray(op.subProf)
        ? op.subProf
        : op.subProf
          ? String(op.subProf).split('、')
          : [],
      games: op.games || [],
    })
  }

  return { entries, awakenedDowngrades }
}

async function saveStagedChanges() {
  if (saving.value || diffList.value.length === 0) return
  if (!auth.isLoggedIn) {
    router.push('/login')
    return
  }
  const sequence = contextSequence
  const removing = diffList.value.filter((item) => item.isRemoved).map((item) => item.op.name)
  if (removing.length > 0) {
    const confirmed = await dialog.confirm({
      title: '保存后这些密探会变为未拥有',
      message: `${removing.join('、')} 将从「${currentAccountLabel.value}」的档案中移除养成记录。`,
      type: 'danger',
      confirmText: '确认保存',
      cancelText: '继续编辑',
    })
    if (!confirmed || !isCurrentContext(sequence)) return
  }
  await commitSave()
}

function mergeStagedGrowth() {
  const merged = {}
  const latest = {}
  const conflicts = []
  for (const [id, draft] of Object.entries(stagedMap.value)) {
    const base = stagedOrigins[id]
    const current = growthSnapshot(savedMap.value[id])
    const next = growthSnapshot(draft, base)
    latest[id] = current
    if (base.owned && next.owned && current.owned) {
      const stage = sameStage(base, next) ? current : next
      merged[id] = {
        ...stage,
        level: next.level === base.level ? current.level : next.level,
        elite: next.elite === base.elite ? current.elite : next.elite,
      }
    } else {
      merged[id] = next
    }
    if (draft.autoLinkedFrom) merged[id].autoLinkedFrom = draft.autoLinkedFrom
  }

  // 同组每项只选一次，优先采用玩家修改，其次采用最新档案的变化。
  const synced = new Set()
  for (const id of Object.keys(merged)) {
    if (!linkedMap.value[id] || synced.has(id)) continue
    const group = [id, ...linkedMap.value[id]].filter((key) => merged[key]?.owned)
    if (!group.length) continue
    for (const field of ['level', 'elite']) {
      const source = group.find((key) => stagedMap.value[key][field] !== stagedOrigins[key][field])
        ?? group.find((key) => latest[key][field] !== stagedOrigins[key][field])
        ?? group[0]
      for (const key of group) merged[key][field] = merged[source][field]
    }
    for (const key of group) synced.add(key)
  }

  for (const op of gameOperators.value) {
    const id = op.id
    const next = merged[id]
    if (!next) continue
    const base = stagedOrigins[id]
    const current = latest[id]
    if (next.owned) next.elite = clampGrowth(next.level, next.elite).elite
    if (sameGrowth(current, next)) {
      delete merged[id]
      continue
    }
    const changes = []
    const label = (rec) => rec.owned ? stagedStarLabel(rec, op) : '未拥有'
    if (base.owned !== next.owned || base.owned !== current.owned) {
      if (!sameGrowth(base, current) && label(current) !== label(next)) {
        changes.push(`${label(current)} → ${label(next)}`)
      }
    } else if (!sameStage(base, current) && !sameStage(base, next) && !sameStage(current, next)) {
      changes.push(`${label(current)} → ${label(next)}`)
    }
    if (current.owned && next.owned) {
      for (const [field, prefix] of [['level', 'Lv'], ['elite', '修']]) {
        if (current[field] !== base[field] && stagedMap.value[id][field] !== base[field] && current[field] !== next[field]) {
          changes.push(`${prefix}${current[field]} → ${prefix}${next[field]}`)
        }
      }
    }
    if (changes.length) conflicts.push(`${op.name}：${changes.join('、')}`)
  }
  stagedOrigins = latest
  replaceStaged(merged)
  return conflicts
}

async function commitSave() {
  if (saving.value || !currentReady.value || diffList.value.length === 0) return
  const account = currentAccount.value
  if (!account || accountError.value || accountsLoading.value) return

  const sequence = contextSequence
  const game = gameFilter.value
  const label = currentAccountLabel.value
  const diffsSnapshot = diffList.value
  const fingerprint = (diffs) => JSON.stringify([
    contextKey.value,
    diffs.map((d) => [d.id, stagedMap.value[d.id]]),
  ])

  saving.value = true
  saveError.value = ''

  try {
    let doc
    let awakenedDowngrades = []
    let savedIds = diffsSnapshot.map((d) => d.id)

    if (pendingSubmission?.fingerprint === fingerprint(diffsSnapshot)) {
      doc = pendingSubmission.doc
      awakenedDowngrades = pendingSubmission.awakenedDowngrades
      savedIds = pendingSubmission.savedIds
    } else {
      // 后台静默读取最新命盘与星石，不销毁表单、不闪骨架屏
      const refreshed = await reloadCurrent({ silent: true })
      if (!isCurrentContext(sequence)) return
      if (!refreshed.ok) {
        saveError.value = refreshed.error || '读取最新命盘与星石失败，暂未保存，请重试'
        showToast('读取最新命盘与星石失败，暂未保存', 'error')
        return
      }
      const conflicts = mergeStagedGrowth()
      const latestDiffs = diffList.value
      if (latestDiffs.length === 0) return
      if (conflicts.length) {
        const lines = conflicts.slice(0, 3)
        if (conflicts.length > 3) lines.push(`还有 ${conflicts.length - 3} 位`)
        const confirmed = await dialog.confirm({
          title: '要覆盖新记录吗？',
          message: ['你修改期间，记录有更新：', ...lines].join('\n'),
          confirmText: '覆盖保存',
          cancelText: '先不保存',
        })
        if (!isCurrentContext(sequence) || !confirmed) return
      }
      const built = buildEntriesPayload(latestDiffs)
      doc = buildSubmissionDocument(built.entries, account, game)
      awakenedDowngrades = built.awakenedDowngrades
      savedIds = latestDiffs.map((d) => d.id)
      pendingSubmission = { fingerprint: fingerprint(latestDiffs), doc, awakenedDowngrades, savedIds }
    }

    while (awakenedDowngrades.length > 0) {
      const downgrade = awakenedDowngrades[0]
      await patchOperatorCurrent({
        accountId: account.id,
        operatorId: downgrade.operatorId,
        game,
        patch: {
          expected_revision: downgrade.expectedRevision,
          huaji: downgrade.huaji,
          reason: 'manual_correction',
        },
      })
      awakenedDowngrades.shift()
      if (!isCurrentContext(sequence)) return
    }

    const result = await importOperator(doc)
    if (!isCurrentContext(sequence)) return

    if (
      Number(result?.superseded) > 0 ||
      Number(result?.accepted || 0) + Number(result?.duplicates || 0) !== doc.records.length
    ) {
      pendingSubmission = null
      saveError.value = '本次记录未应用到当前档案，草稿已保留；请核对最新数据后重新保存。'
      showToast('保存未生效，请重试', 'error')
      await reloadCurrent({ silent: true })
      return
    }

    pendingSubmission = null
    for (const id of savedIds) {
      sessionSavedIds.add(id)
    }
    sessionSavedCount.value = sessionSavedIds.size
    replaceStaged({})
    savedFeedback.value = {
      count: savedIds.length,
      accountLabel: label,
      warnings: Array.isArray(result?.warnings) ? result.warnings : [],
    }
    showToast(`已保存 ${savedIds.length} 位密探到「${label}」`)
    await reloadCurrent({ silent: true })
  } catch (err) {
    if (!isCurrentContext(sequence)) return
    if (err?.status === 409) pendingSubmission = null
    saveError.value = humanErr(err, '保存失败，草稿已保留；请重试')
    showToast(saveError.value, 'error')
  } finally {
    if (isCurrentContext(sequence)) saving.value = false
  }
}

function goBack() {
  router.push('/operator')
}

function humanErr(err, fallback = '操作失败，请刷新后重试；仍失败时请反馈。') {
  if (!err) return fallback
  const msg = err.message
  if (/Failed to fetch|NetworkError|fetch/i.test(msg)) return '网络异常，请稍后重试'
  if (err.code === 'huaji_conflict') return '已觉醒密探状态冲突，请刷新后核对再试'
  if (err.code === 'shared_growth_conflict') return 'SP 与本体等级或修为不一致，请统一后再保存'
  if (['schema_validation_failed', 'invalid_training_workspace', 'invalid_combat_stats'].includes(err.code)) {
    const detail = err.payload?.error ?? err.payload?.data?.error
    const fieldPath = detail?.fieldPath ?? detail?.field_path
    const field = typeof fieldPath === 'string' ? fieldPath.split('.').pop().toLowerCase() : ''
    if (field === 'level') return '等级超出允许范围，请核对后再试'
    if (field === 'elite') return '修为超出当前等级允许的上限，请核对后再试'
  }
  return typeof msg === 'string' && /[\u4e00-\u9fff]/.test(msg) ? msg : fallback
}

// —— 上下文草稿缓存（旧版草稿格式安全忽略） ——
function captureDraft() {
  return {
    version: 2,
    origins: { ...stagedOrigins },
    staged: JSON.parse(JSON.stringify(stagedMap.value)),
    activePath: activePath.value,
    pathChosen: pathChosen.value,
    ids: [...sessionSavedIds],
    search: search.value,
    rarity: rarityFilter.value,
    prof: profFilter.value,
    subProf: subProfFilter.value,
    ownership: ownershipFilter.value,
    submission: pendingSubmission,
  }
}

function restoreDraft(draft) {
  const validDraft = draft && draft.version === 2 && draft.staged && typeof draft.staged === 'object' && !Array.isArray(draft.staged)
  if (!validDraft) {
    replaceStaged({})
    const queryPath = resolveQueryPath(true)
    activePath.value = queryPath || 'quick'
    pathChosen.value = Boolean(queryPath)
    sessionSavedIds.clear()
    sessionSavedCount.value = 0
    resetAllFilters()
    pendingSubmission = null
    return
  }

  stagedOrigins = draft.origins
  stagedMap.value = draft.staged
  const queryPath = resolveQueryPath(true)
  activePath.value = queryPath || (draft.activePath === 'batch' ? 'batch' : 'quick')
  pathChosen.value = Boolean(queryPath || draft.pathChosen)
  sessionSavedIds.clear()
  if (Array.isArray(draft.ids)) {
    for (const id of draft.ids) sessionSavedIds.add(id)
  }
  sessionSavedCount.value = sessionSavedIds.size
  search.value = typeof draft.search === 'string' ? draft.search : ''
  rarityFilter.value = draft.rarity ?? 'all'
  profFilter.value = draft.prof ?? 'all'
  subProfFilter.value = draft.subProf ?? 'all'
  ownershipFilter.value = draft.ownership ?? 'all'
  pendingSubmission = draft.submission || null
}

function storedDraftIsDirty(draft) {
  if (!draft || draft.version !== 2 || !draft.staged || typeof draft.staged !== 'object') return false
  return Object.keys(draft.staged).length > 0
}

watch(
  () => [auth.isLoggedIn, auth.userInfo?.id, accountId.value, gameFilter.value],
  (next, previous) => {
    const previousKey = previous[0] && previous[2] ? JSON.stringify([previous[1] || '', previous[2], previous[3]]) : ''
    const userChanged = next[0] !== previous[0] || next[1] !== previous[1]
    if (userChanged) contextDrafts.clear()
    else if (previousKey) contextDrafts.set(previousKey, captureDraft())

    contextSequence += 1
    currentLoadToken += 1
    currentLoadedContext.value = ''
    currentEntries.value = []
    currentError.value = ''
    currentLoading.value = false
    saving.value = false
    saveError.value = ''
    savedFeedback.value = null
    highlightedOpId.value = ''

    const draft = contextDrafts.get(contextKey.value)
    contextDrafts.delete(contextKey.value)
    inactiveDraftDirty.value = [...contextDrafts.values()].some(storedDraftIsDirty)
    restoreDraft(draft)

    if (userChanged) {
      accountLoadToken += 1
      accounts.value = []
      accountsLoading.value = false
      accountError.value = ''
      if (initialized && next[0]) {
        const token = accountLoadToken + 1
        void loadAccounts().then(() => {
          if (!disposed && token === accountLoadToken && auth.isLoggedIn && auth.userInfo?.id === next[1]) {
            void reloadCurrent()
          }
        })
      }
    } else if (initialized && !accountsLoading.value) {
      void reloadCurrent()
    }
  },
  { flush: 'sync' }
)

onMounted(async () => {
  const token = accountLoadToken + 1
  await Promise.all([loadCatalog(), loadAccounts()])
  if (disposed) return
  initialized = true
  if (auth.isLoggedIn && token !== accountLoadToken) await loadAccounts()
  if (disposed) return
  await reloadCurrent()
})

onBeforeUnmount(() => {
  disposed = true
  contextSequence += 1
  currentLoadToken += 1
  accountLoadToken += 1
  contextDrafts.clear()
  pendingSubmission = null
  if (toastTimer) clearTimeout(toastTimer)
})
</script>

<style scoped>
.quick-main {
  min-width: 0;
}

.quick-main button:focus-visible,
.quick-main a:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 2px;
}

/* ---- 页头 ---- */
.quick-back-link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 13px;
  font-weight: 700;
  color: var(--ink-60);
  text-decoration: none;
}

.quick-back-link:hover {
  color: var(--theme-strong-text, var(--tea));
  text-decoration: underline;
}

.quick-title-cluster h1 {
  margin: 0;
  font-family: var(--font-s);
  font-weight: 900;
  font-size: 30px;
  line-height: 1.2;
  letter-spacing: 0.035em;
  color: var(--theme-strong-text, var(--tea));
}

.quick-header-account {
  display: inline-flex;
  align-items: center;
  min-width: 0;
}

.quick-header-account :deep(.data-account-context-bar.is-compact) {
  min-height: 0;
}

.session-badge {
  font-size: 12px;
  font-weight: 700;
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--cream);
  border: 1px solid var(--line);
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}

/* ---- 录入方式切换分段条（与搜索、筛选同行） ---- */
.path-switch {
  flex: none;
  display: inline-flex;
  min-height: var(--control-h);
  padding: 3px;
  gap: 2px;
  border-radius: 10px;
  background: var(--paper);
  border: 1px solid var(--line);
}

.path-tab {
  min-height: 0;
  padding: 0 14px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--ink-60);
  font-size: 13px;
  font-weight: 800;
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: background-color 0.16s, color 0.16s;
}

.path-tab.active {
  background: var(--tea);
  color: var(--on-strong);
}

.path-tab:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.path-switch .lbl-short {
  display: none;
}

/* ---- 搜索与筛选条 ---- */
.workbench-left {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
}

.filter-bar {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 16px;
  padding: 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 9px;
}

.search-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.search-box {
  flex: 1;
  min-width: 0;
  min-height: var(--control-h);
  padding: 0 10px;
  border-radius: 10px;
  border: 1px solid var(--line);
  background: var(--cream);
  display: flex;
  align-items: center;
  gap: 7px;
}

.search-box:focus-within {
  border-color: var(--theme-focus, var(--accent));
}

.search-ic {
  color: var(--ink-35);
  flex: none;
}

.search-box input {
  flex: 1;
  min-width: 0;
  min-height: 30px;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--ink);
  font-size: 13.5px;
  box-shadow: none;
}

.search-box input:focus-visible {
  box-shadow: none;
  outline: none;
}

.search-clear {
  width: 24px;
  height: 24px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}

.quick-sort,
.quick-sort-direction,
.filter-toggle-btn {
  flex: none;
  min-height: var(--control-h);
  padding: 0 12px;
  border-radius: 10px;
  border: 1px solid var(--line);
  background: var(--paper);
  color: var(--ink);
  font-size: 13px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
}

.quick-sort,
.quick-sort-direction {
  padding: 0 8px;
  white-space: nowrap;
}

.quick-sort select {
  --field-select-end: 24px;
  --field-chevron-offset: 8px;
  min-width: 0;
  outline: none;
  min-height: calc(var(--control-h) - 2px);
  padding: 0 var(--field-select-end) 0 0;
  border: none;
  background-color: transparent;
  color: inherit;
  font: inherit;
  cursor: pointer;
}

.quick-sort:focus-within {
  outline: 2px solid var(--theme-focus, var(--accent));
}

.quick-sort:has(:disabled),
.quick-sort-direction:disabled {
  opacity: 0.5;
}

.filter-toggle-btn.open {
  background: var(--yellow);
  border-color: var(--yellow-deep);
}

.filter-count-dot {
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border-radius: 999px;
  background: var(--tea);
  color: var(--on-strong);
  font-family: var(--font-d);
  font-size: 11px;
  font-weight: 800;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.filter-drawer {
  padding-top: 9px;
  border-top: 1px dashed var(--line);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.filter-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.filter-row-label {
  flex: none;
  width: 34px;
  line-height: 30px;
  font-size: 12px;
  font-weight: 800;
  color: var(--ink-60);
}

.filter-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.f-chip {
  min-height: 30px;
  padding: 0 10px;
  border-radius: 8px;
  border: 1px solid var(--line);
  background: var(--paper);
  color: var(--ink-60);
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
}

.f-chip.on {
  background: var(--tea);
  border-color: var(--tea);
  color: var(--on-strong);
}

.status-strip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
}

.status-tabs {
  display: flex;
  align-items: center;
  gap: 5px;
  overflow-x: auto;
  scrollbar-width: none;
  max-width: 100%;
}

.status-tabs::-webkit-scrollbar {
  display: none;
}

.status-pill {
  flex: none;
  min-height: 30px;
  padding: 0 10px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: var(--paper);
  color: var(--ink-60);
  font-size: 12.5px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
  font-variant-numeric: tabular-nums;
}

.status-pill span {
  font-family: var(--font-d);
  font-size: 11.5px;
  opacity: 0.8;
}

.status-pill.on {
  background: var(--yellow);
  border-color: var(--yellow-deep);
  color: var(--ink);
}

.status-pill.accent:not(.on) {
  border-color: var(--accent);
  color: var(--theme-accent-text, var(--accent-strong));
}

.status-right {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-left: auto;
}

.reset-filter-link {
  border: none;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 2px;
}

.result-count {
  font-size: 12px;
  color: var(--ink-35);
  font-variant-numeric: tabular-nums;
}

/* ---- 加载 / 错误态 ---- */
.state {
  background: var(--surface);
  border: 1.5px dashed var(--line);
  border-radius: 20px;
  color: var(--ink-35);
  padding: 56px 32px;
  text-align: center;
  font-weight: 700;
  margin-top: 12px;
}

.state.err {
  color: var(--ink-60);
}

.state .link {
  margin-left: 10px;
  background: none;
  border: none;
  color: var(--theme-accent-text, var(--accent-strong));
  font-weight: 800;
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 3px;
}

/* ---- 轻提示 ---- */
.quick-toast {
  position: fixed;
  left: 50%;
  top: 18px;
  transform: translateX(-50%);
  z-index: var(--z-toast);
  pointer-events: none;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 9px 16px;
  border-radius: 999px;
  background: var(--tea);
  color: var(--on-strong);
  font-size: 13px;
  font-weight: 700;
}

.quick-toast.err {
  background: var(--theme-danger-text, var(--rouge));
}
</style>
<style scoped src="./operatorQuickDesktop.css"></style>
<style scoped src="./operatorQuickMobile.css"></style>
