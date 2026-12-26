<template>
  <div class="achievement-page">
    <main v-if="canAccessArchive" id="main-content" class="achievement-main">
      <CompactToolHeader mobile-context title="成就档案">
        <template #account><DataAccountContextBar compact :accounts="state.accounts" :account-id="accountId" :game="game" :is-logged-in="!!identity" :loading="state.accountsLoading" :before-switch="beforeContextChange" :switch-disabled="state.busy" switch-disabled-reason="正在处理成就档案，请完成后再切换账号。" /></template>
        <template #actions>
          <button class="act-btn" type="button" :disabled="!available || !state.archive || state.busy || state.loading" aria-haspopup="dialog" @click="openExchange"><Archive :size="15" aria-hidden="true" />导入/导出</button>
          <details class="tool-more"><summary>更多</summary><div class="tool-more-content"><button class="act-btn" type="button" :disabled="state.busy || state.loading" @click="manualRefresh">刷新档案</button></div></details>
        </template>
        <template #summary>
          <div class="achievement-summary">
            <div v-for="item in summaryItems" :key="item.key" class="achievement-stat" :class="'stat-' + item.key">
              <span class="achievement-stat-copy">{{ item.label }}<b>{{ item.key === 'total' || !available || state.archive ? summary[item.key] : '—' }}</b></span>
            </div>
          </div>
        </template>
      </CompactToolHeader>
      <div class="wrap achievement-workspace">
        <p v-if="!enabled" class="achievement-notice">成就档案暂未开放。</p>
        <template v-else>
          <div v-if="!available" class="achievement-guest">
            <label>浏览游戏<select v-model="publicGame" aria-label="浏览游戏"><option>代号鸢</option><option>如鸢</option></select></label>
            <p v-if="!identity">游客可以浏览目录。<router-link to="/login?redirect=/achievement">登录后记录</router-link></p>
            <p v-else-if="!state.accountsLoading && !state.accounts.length">请<router-link to="/user/profile#game-accounts">选择或创建已有游戏账号</router-link>；个人记录使用全站统一账号。</p>
          </div>
          <!-- 仅保留导入、撤销等结果说明，常规保存由条目状态体现。 -->
          <div class="achievement-save-feedback" :class="{ 'has-result': !!state.notice }">
            <div class="achievement-save-slot">
              <CircleCheck v-if="state.notice" class="achievement-save-icon" :size="17" aria-hidden="true" />
              <p class="achievement-save-notice" role="status" aria-atomic="true">{{ state.notice }}</p>
            </div>
          </div>
          <div class="achievement-feedback" aria-live="polite"><p v-if="dirtyEditors.length">有 {{ dirtyEditors.length }} 条未保存的行内修改。<button type="button" @click="revealDraft">返回编辑</button></p><p v-if="state.loading || state.accountsLoading" :class="showAchievementSkeleton ? 'sr-only skeleton-status' : undefined" role="status">正在读取成就档案…</p><p v-if="state.error" class="achievement-error" role="alert">{{ state.error }} <router-link v-if="identity && !state.accounts.length" to="/beta?redirect=/achievement">查看体验资格</router-link></p><p v-if="state.catalogError" class="achievement-error" role="alert">{{ state.catalogError }}</p><button v-if="state.error || state.catalogError" type="button" :disabled="state.busy || state.loading" @click="retry">重新读取</button></div>
          <div class="achievement-content">
            <div class="achievement-list-column">
              <AchievementSkeleton v-if="showAchievementSkeleton" />
              <template v-else-if="state.catalog">
                <div class="achievement-toolbar">
                  <div class="achievement-search-row">
                    <label class="achievement-search"><Search :size="16" aria-hidden="true" /><input class="field-unstyled" v-model="filters.query" type="search" aria-label="搜索成就、条件、奖励或密探" placeholder="搜索成就、条件、奖励或密探"></label>
                    <button v-if="hasFilters" class="achievement-reset" type="button" @click="resetFilters"><X :size="15" aria-hidden="true" />清除筛选</button>
                  </div>
                  <div class="achievement-filter-panel">
                    <div class="achievement-filter-band">
                      <div class="achievement-filter-row">
                        <span class="achievement-filter-label">状态</span>
                        <div class="achievement-filter-options" role="group" aria-label="成就状态筛选">
                          <button type="button" value="" :aria-pressed="!filters.status" @click="filters.status = ''">全部</button>
                          <button type="button" value="incomplete" :aria-pressed="filters.status === 'incomplete'" @click="filters.status = 'incomplete'">未完成</button>
                          <button type="button" value="unreviewed" :aria-pressed="filters.status === 'unreviewed'" @click="filters.status = 'unreviewed'">{{ STATUS_FILTER_LABELS.unreviewed }} {{ unreviewedCount }}</button>
                          <button type="button" value="completed" :aria-pressed="filters.status === 'completed'" @click="filters.status = 'completed'">已完成</button>
                          <button v-if="summary.abandoned > 0 || filters.status === 'abandoned'" type="button" value="abandoned" :aria-pressed="filters.status === 'abandoned'" @click="filters.status = 'abandoned'">已放弃 {{ summary.abandoned }}</button>
                        </div>
                      </div>
                      <div class="achievement-filter-row">
                        <span class="achievement-filter-label">分类</span>
                        <div class="achievement-filter-options achievement-filter-options-scroll" role="group" aria-label="游戏分类筛选">
                          <button type="button" value="" :aria-pressed="!filters.category" @click="filters.category = ''">全部</button>
                          <button v-for="category in state.catalog.categories" :key="category.category_id" type="button" :value="category.category_id" :aria-pressed="filters.category === category.category_id" @click="filters.category = category.category_id">{{ category.name }}</button>
                        </div>
                      </div>
                    </div>
                    <div class="achievement-filter-controls">
                      <button ref="moreFiltersTrigger" class="achievement-more-filters" type="button" :aria-expanded="moreFiltersOpen" aria-controls="achievement-advanced-filters" @click="moreFiltersOpen = !moreFiltersOpen"><SlidersHorizontal :size="16" aria-hidden="true" />更多筛选<span v-if="activeAdvancedFilters.length">（{{ activeAdvancedFilters.length }}）</span><ChevronDown :size="15" aria-hidden="true" /></button>
                      <div role="group" aria-label="成就排序">
                        <label class="achievement-check"><input v-model="filters.completedLast" type="checkbox">已完成置底</label>
                      </div>
                    </div>
                    <div id="achievement-advanced-filters" v-show="moreFiltersOpen" class="achievement-advanced-filters">
                      <div class="achievement-filter-band">
                        <div class="achievement-filter-row">
                          <span class="achievement-filter-label">人物</span>
                          <div class="achievement-filter-options" role="group" aria-label="成就人物筛选">
                            <button type="button" value="" :aria-pressed="!filters.person" @click="filters.person = ''">全部</button>
                            <button v-for="person in personOptions" :key="person" type="button" :value="person" :aria-pressed="filters.person === person" @click="filters.person = person">{{ person }}</button>
                            <PlannerSelect v-if="operatorOptions.length" v-model="filters.person" class="achievement-operator-select" :class="{ 'is-selected': selectedOperator }" compact label="指定密探" placeholder="指定密探" :options="operatorOptions" />
                          </div>
                        </div>
                      </div>
                      <div class="achievement-filter-band">
                        <div class="achievement-filter-row">
                          <span class="achievement-filter-label">奖励</span>
                          <div class="achievement-filter-options" role="group" aria-label="成就奖励选项">
                            <button type="button" :aria-pressed="!filters.reward.trim()" @click="clearRewardFilter">全部</button>
                            <button v-for="reward in rewardOptions" :key="reward" type="button" :aria-pressed="filters.reward === reward" @click="filters.reward = reward">{{ achievementRewardName({ name: reward }) }}</button>
                            <label v-if="filters.reward.trim()" class="achievement-check"><input v-model="filters.rewardExclude" type="checkbox">排除此奖励</label>
                          </div>
                        </div>
                        <div class="achievement-filter-row">
                          <span class="achievement-filter-label">关联进度</span>
                          <div class="achievement-filter-options" role="group" aria-label="关联进度筛选">
                            <button type="button" value="" :aria-pressed="!filters.metric" @click="filters.metric = ''">全部</button>
                            <button type="button" value="yuan_bond_variants" :aria-pressed="filters.metric === 'yuan_bond_variants'" @click="filters.metric = 'yuan_bond_variants'">羁绊已记录种数</button>
                          </div>
                        </div>
                      </div>
                      <div class="achievement-filter-row achievement-filter-attributes">
                        <span class="achievement-filter-label">属性</span>
                        <div class="achievement-filter-options" role="group" aria-label="成就属性筛选">
                          <label class="achievement-check"><input v-model="filters.favorite" type="checkbox">仅看关注</label>
                          <label class="achievement-check"><input v-model="filters.hidden" type="checkbox">仅隐藏成就</label>
                          <small v-if="filters.hidden">隐藏属性尚未核验的条目不纳入。</small>
                        </div>
                      </div>
                    </div>
                    <div v-if="activeAdvancedFilters.length" class="achievement-active-filters" role="group" aria-label="已选更多筛选条件">
                      <button v-for="item in activeAdvancedFilters" :key="item.key" type="button" :aria-label="'清除' + item.label" @click="clearAdvancedFilter(item)">{{ item.label }}<X :size="13" aria-hidden="true" /></button>
                    </div>
                  </div>
                  <p class="achievement-results"><span :class="{ 'achievement-results-total': !hasFilters && !rewardSources.length }">{{ hasFilters ? '找到 ' + filtered.length + ' 项' : '全部成就 · 共 ' + filtered.length + ' 项' }}</span><template v-if="rewardSources.length"> · {{ rewardSources.length }} 项分类积分奖励</template> <button class="achievement-undo" type="button" :disabled="!state.undo || !writable" @click="undo">撤销</button></p>
                  <button ref="batchTrigger" class="achievement-batch-toggle" type="button" :disabled="!writable" :aria-pressed="batchMode" @click="batchMode = !batchMode; selectEntries([])"><NotebookPen :size="16" aria-hidden="true" />{{ batchMode ? '退出批量' : '批量记录' }}</button>
                </div>
                <div v-if="batchMode" class="achievement-batch" aria-label="批量记录">
                  <span>目标：{{ account?.name }} · 已选 {{ selected.length }} 条</span>
                  <button type="button" :disabled="!writable || !pageEntries.length" @click="selectEntries(pageEntries)">选择本页（{{ pageEntries.length }} 条）</button>
                  <button v-if="filtered.length > PAGE_SIZE" type="button" :disabled="!writable" @click="selectEntries(filtered, true)">选择全部筛选结果（{{ filtered.length }} 条）</button>
                  <button type="button" :disabled="!selected.length || state.busy" @click="selectEntries([])">取消选择</button>
                  <button v-for="(label, value) in STATUS_LABELS" :key="value" type="button" :disabled="!writable || !selected.length" @click="bulkSave({ status: value })">标记{{ label }}</button>
                  <button v-if="filters.status === 'unreviewed'" type="button" :disabled="!writable || !selected.some(id => isUnreviewed(recordFor(id)))" @click="bulkSave({ status: 'incomplete' }, true)">忽略（标为已核对）</button>
                  <button type="button" :disabled="!writable || !selected.length" @click="bulkSave({ favorite: false })">移除关注</button>
                </div>
                <section v-if="rewardSources.length" class="achievement-reward-sources" aria-label="分类积分奖励来源">
                  <h2>分类积分奖励来源</h2>
                  <p>以下奖励需累计分类积分获得，并非单条成就直接奖励。<template v-if="filters.status || filters.person || filters.favorite || filters.hidden || filters.metric">状态、人物、关注、隐藏及关联进度筛选仅作用于单条成就。</template></p>
                  <ul><li v-for="source in rewardSources" :key="`${source.category_id}:${source.at}`"><strong class="achievement-reward-item"><AchievementRewardIcon :reward="source" />{{ achievementRewardName(source) }} × {{ source.quantity }}</strong><span>{{ source.category_name }} · 累计 {{ source.at }} 分</span></li></ul>
                </section>
                <div v-if="pageGroups.length" class="achievement-groups" tabindex="-1" aria-label="成就列表">
                  <section v-for="group in pageGroups" :key="group.category_id" class="achievement-group" :aria-label="group.name">
                    <header class="achievement-group-heading"><h2>{{ group.name }}</h2><i class="achievement-chapter-rule" aria-hidden="true"></i><span>本类已完成 <span class="achievement-group-done">{{ available && !state.archive ? '—' : group.completed }}</span> / 共 {{ group.total }} 项</span></header>
                    <AchievementPointRewards v-if="group.pointTrack" :key="`${state.contextVersion}:${group.category_id}`" :category-name="group.name" :track="group.pointTrack" :points="group.points" :record-state="pointRecordState" :always-expanded="filters.category === group.category_id" />
                    <div v-if="group.entries.length" class="achievement-column-headings" aria-hidden="true"><span>成就</span><span>奖励</span><span>操作</span></div>
                    <ul v-if="group.entries.length" class="achievement-list">
                      <AchievementRow v-for="entry in group.entries" :key="entry.achievement_id" :entry="entry" :linked-metrics="state.archive?.linked_metrics" :legacy-reward="state.catalog?.legacy_rewards?.[entry.achievement_id]" :record="recordFor(entry.achievement_id)" :editor="editorFor(entry.achievement_id)" :writable="writable" :record-ready="!available || !!state.archive" :saving="state.savingIds.includes(entry.achievement_id)" :error="state.failedIds.includes(entry.achievement_id) ? state.error : ''" :pending-removal="state.pendingRemoval.includes(entry.achievement_id) ? filters.status : ''" :batch-mode="batchMode" :selected="selected.includes(entry.achievement_id)" @select="toggleSelection(entry.achievement_id)" @quick-save="saveInline" @edit="openEditor(entry.achievement_id, $event)" @cancel="cancelEditor(entry.achievement_id, $event)" @save="saveEditor(entry, $event)" />
                    </ul>
                    <div v-else class="achievement-empty"><p>当前筛选下没有匹配的单条成就。</p><button type="button" @click="resetFilters">清除条件并查看全部</button></div>
                  </section>
                </div>
                <div v-else class="achievement-empty"><p v-if="rewardSources.length">没有匹配的单条成就，上方已列出分类积分奖励来源。</p><p v-else-if="!entries.length">暂无可发布成就资料。资料核验后才会收录，当前不是完整游戏成就库。</p><template v-else><p>没有匹配的成就：{{ filterDescription }}。</p><button type="button" @click="resetFilters">清除条件并查看全部</button></template></div>
                <nav v-if="filtered.length > PAGE_SIZE" class="achievement-pagination" aria-label="成就分页"><button type="button" :disabled="page === 0" @click="page--">上一页</button><span>第 {{ page + 1 }} / {{ pageCount }} 页 · 每页最多 {{ PAGE_SIZE }} 条</span><button type="button" :disabled="page + 1 >= pageCount" @click="page++">下一页</button></nav>
              </template>
            </div>

          </div>
        </template>
      </div>
      <SiteFooter />
    </main>
    <main v-else id="main-content" class="achievement-main"><p class="wrap archive-access-state" role="status">请先登录后使用成就档案。</p></main>

    <AchievementExchange v-if="canAccessArchive" ref="exchangePanel" :open="exchangeOpen" :catalog="state.catalog" :linked-metrics="state.archive?.linked_metrics" :account-id="accountId" :account-name="account?.name || ''" :identity="identity" :game="game" :revision="state.archive?.revision" :context-version="state.contextVersion" :can-record="available && !!state.archive && !state.loading" @close="exchangeOpen = false" @busy="state.busy = $event" @committed="acceptImport" />
  </div>
</template>

<script setup>
import AchievementSkeleton from '@/components/skeleton/AchievementSkeleton.vue'
import { computed, nextTick, onMounted, onScopeDispose, reactive, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRoute } from 'vue-router'
import { Archive, ChevronDown, CircleCheck, NotebookPen, Search, SlidersHorizontal, X } from '@lucide/vue'
import SiteFooter from '../../components/SiteFooter.vue'
import CompactToolHeader from '../../components/CompactToolHeader.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import PlannerSelect from '../../components/operator/PlannerSelect.vue'
import { auth } from '../../store/auth.js'
import { FEATURE_KEYS, isFeatureEnabled } from '../../config/features.js'
import { dialog } from '../../utils/dialog.js'
import { useUnsavedChanges } from '../../utils/useUnsavedChanges.js'
import AchievementRow from './AchievementRow.vue'
import AchievementExchange from './AchievementExchange.vue'
import AchievementPointRewards from './AchievementPointRewards.vue'
import AchievementRewardIcon from './AchievementRewardIcon.vue'
import { achievementRewardName } from './rewardImages.js'
import { achievementPoints, pointRewardTrack } from './pointRewards.js'
import { useAchievement } from './useAchievement.js'
import { achievementRewardOptions, isUnreviewed, PAGE_SIZE, pointRewardSources, progressValidationError, STATUS_FILTER_LABELS, STATUS_LABELS, summarizeAchievements } from './rules.js'

const canAccessArchive = computed(() => !!auth.accessToken && !!auth.userInfo)
const enabled = isFeatureEnabled(FEATURE_KEYS.ACHIEVEMENT_ARCHIVE)
const route = useRoute()
const model = enabled ? useAchievement() : null
// 路由会阻断关闭的入口；模板仍保留关闭状态，避免测试/直接挂载触发私有请求。
const { state, identity, accountId, account, game, publicGame, available, writable, entries, filters, personOptions, operatorOptions, page, batchMode, selected, filtered, pageEntries, summary, unreviewedCount, recordFor, capture, matches, refresh, loadAccounts, save, undo, selectEntries, toggleSelection, resetFilters } = model || {
  state: {}, summary: {}, filters: {}, entries: [], filtered: [], pageEntries: [], selected: [], recordFor() {}
}
watch(() => route?.query?.linked_metric, value => { if (enabled) filters.metric = value === 'yuan_bond_variants' ? value : '' }, { immediate: true })
const showAchievementSkeleton = computed(() => !state.catalog && !state.error && !state.catalogError &&
  (state.accountsLoading || state.loading && (!identity.value || available.value)))
const summaryItems = [
  { key: 'total', label: '已收录' },
  { key: 'completed', label: '已完成' },
  { key: 'incomplete', label: '未完成' },
  { key: 'favorite', label: '我的关注' }
]
const moreFiltersOpen = ref(false), moreFiltersTrigger = ref(null)
const selectedOperator = computed(() => operatorOptions.value.find(option => option.value === filters.person))
const personLabel = computed(() => filters.person && '人物：' + (selectedOperator.value?.label || filters.person))
const activeAdvancedFilters = computed(() => [
  { key: 'person', label: personLabel.value, active: filters.person, clear: '' },
  { key: 'reward', label: '奖励：' + (filters.rewardExclude ? '不含' : '') + filters.reward?.trim(), active: filters.reward?.trim() },
  { key: 'metric', label: '羁绊已记录种数', active: filters.metric, clear: '' },
  { key: 'favorite', label: '仅看关注', active: filters.favorite, clear: false },
  { key: 'hidden', label: '仅隐藏成就', active: filters.hidden, clear: false }
].filter(item => item.active))
function clearRewardFilter() {
  filters.reward = ''
  filters.rewardExclude = false
}
async function clearAdvancedFilter(item) {
  if (item.key === 'reward') clearRewardFilter()
  else filters[item.key] = item.clear
  await nextTick()
  moreFiltersTrigger.value?.focus({ preventScroll: true })
}
const rewardOptions = computed(() => achievementRewardOptions(state.catalog))
const rewardSources = computed(() => pointRewardSources(state.catalog, filters))
const pointRecordState = computed(() => state.loading || state.accountsLoading ? 'loading' : !available.value ? 'unavailable' : state.archive ? 'ready' : 'error')
const pageGroups = computed(() => (state.catalog?.categories || []).map(category => {
  const categoryEntries = entries.value.filter(entry => entry.category_id === category.category_id)
  const pointTrack = pointRewardTrack(state.catalog, category.category_id)
  const categoryRecords = categoryEntries.map(entry => recordFor(entry.achievement_id))
  return { ...category, ...summarizeAchievements(categoryEntries, categoryRecords), pointTrack,
    points: pointTrack && pointRecordState.value === 'ready' ? achievementPoints(categoryEntries, categoryRecords, pointTrack.itemKey) : null,
    entries: pageEntries.value.filter(entry => entry.category_id === category.category_id) }
}).filter(group => group.entries.length || (group.pointTrack && filters.category === group.category_id)))
const exchangeOpen = ref(false), exchangePanel = ref(null), batchTrigger = ref(null), editors = reactive({})
const pageCount = computed(() => Math.max(1, Math.ceil((filtered.value?.length || 0) / PAGE_SIZE)))
const hasFilters = computed(() => !!(filters.query?.trim() || filters.status || filters.category || activeAdvancedFilters.value.length))
const filterDescription = computed(() => [
  filters.query?.trim() && '搜索“' + filters.query.trim() + '”',
  filters.category && state.catalog?.categories.find(item => item.category_id === filters.category)?.name,
  personLabel.value,
  filters.reward?.trim() && (filters.rewardExclude ? `不含“${filters.reward.trim()}”奖励` : `奖励“${filters.reward.trim()}”`),
  filters.metric && '关联进度：羁绊已记录种数',
  STATUS_FILTER_LABELS[filters.status],
  filters.favorite && '仅看关注',
  filters.hidden && '仅隐藏成就'
].filter(Boolean).join('、') || '全部条件')
const dirtyEditors = computed(() => Object.entries(editors).filter(([, editor]) => editor.progress !== editor.baseProgress || editor.note !== editor.baseNote || editor.completed_on !== editor.baseDate).map(([id]) => id))
const dirty = computed(() => !!dirtyEditors.value.length || !!exchangePanel.value?.hasDraft())
const confirmDiscard = useUnsavedChanges(dirty, '成就档案草稿')
async function beforeContextChange() {
  const token = capture()
  return !state.busy && await confirmDiscard() && matches(token) && !state.busy
}
onBeforeRouteLeave(() => !state.busy)
watch(() => state.contextVersion, () => { for (const id of Object.keys(editors)) delete editors[id]; exchangeOpen.value = false }, { flush: 'sync' })
watch(() => filtered.value?.length, () => { if (model && page.value >= pageCount.value) page.value = pageCount.value - 1 })
function editorFor(id) {
  if (!editors[id]) {
    const record = recordFor(id)
    editors[id] = { progressOpen: false, noteOpen: false, progress: record.progress == null ? '' : String(record.progress), baseProgress: record.progress == null ? '' : String(record.progress), note: record.note || '', baseNote: record.note || '', completed_on: record.completed_on || '', baseDate: record.completed_on || '' }
  }
  return editors[id]
}
watch(() => state.archive, () => {
  for (const [id, editor] of Object.entries(editors)) {
    const record = recordFor(id)
    for (const [field, base, value] of [['progress', 'baseProgress', record.progress == null ? '' : String(record.progress)], ['note', 'baseNote', record.note || ''], ['completed_on', 'baseDate', record.completed_on || '']]) {
      if (editor[field] === editor[base]) editor[field] = editor[base] = value
    }
  }
})
function openEditor(id, field) {
  if (!writable.value) return
  const editor = editorFor(id)
  if (editor[field + 'Open']) return cancelEditor(id, field)
  editor[field + 'Open'] = true
}
async function cancelEditor(id, field) {
  const token = capture(), editor = editorFor(id)
  const changed = field === 'progress' ? editor.progress !== editor.baseProgress : editor.note !== editor.baseNote || editor.completed_on !== editor.baseDate
  if (state.busy || (changed && !await dialog.confirm({ title: '放弃未保存修改？', message: '当前行的' + (field === 'progress' ? '进度' : '备注') + '尚未保存。', confirmText: '放弃修改', cancelText: '继续编辑' })) || !matches(token) || state.busy) return
  const record = recordFor(id)
  if (field === 'progress') editor.progress = editor.baseProgress = record.progress == null ? '' : String(record.progress)
  else { editor.note = editor.baseNote = record.note || ''; editor.completed_on = editor.baseDate = record.completed_on || '' }
  editor[field + 'Open'] = false
}
async function saveEditor(entry, field) {
  if (!writable.value) return
  const id = entry.achievement_id, editor = editorFor(id), token = capture(), patch = { achievement_id: id }
  if (field === 'progress') {
    if (progressValidationError(entry, editor.progress) || editor.progress === editor.baseProgress) return
    patch.progress = editor.progress === '' ? null : Number(editor.progress)
  } else {
    if (editor.note.length > 500) return
    if (editor.note !== editor.baseNote) patch.note = editor.note
    if (recordFor(id).status === 'completed' && editor.completed_on !== editor.baseDate) patch.completed_on = editor.completed_on || null
  }
  if (Object.keys(patch).length === 1 || !await save([patch]) || !matches(token)) return
  const record = recordFor(id)
  if (field === 'progress') editor.progress = editor.baseProgress = record.progress == null ? '' : String(record.progress)
  else {
    editor.note = editor.baseNote = record.note || ''
    if ('completed_on' in patch || editor.completed_on === editor.baseDate) editor.completed_on = editor.baseDate = record.completed_on || ''
  }
  editor[field + 'Open'] = field === 'note' && editor.completed_on !== editor.baseDate
}
async function revealDraft() {
  const id = dirtyEditors.value[0]
  resetFilters()
  const index = filtered.value.findIndex(entry => entry.achievement_id === id)
  page.value = Math.max(0, Math.floor(index / PAGE_SIZE))
  await nextTick()
  document.getElementById('note-' + id)?.querySelector('textarea')?.focus()
  if (!editors[id]?.noteOpen) document.getElementById('progress-' + id)?.querySelector('input')?.focus()
}
async function openExchange() {
  if (!await beforeContextChange()) return
  for (const id of Object.keys(editors)) delete editors[id]
  exchangeOpen.value = true
}
function acceptImport(archive) { state.pendingRemoval = []; state.savedIds = []; state.archive = archive; state.undo = null; state.notice = '导入已保存到当前账号。' }
async function saveInline(patch) {
  if (!writable.value) return
  if ('status' in patch && recordFor(patch.achievement_id).status === patch.status) return
  await save([patch])
}
async function bulkSave(patch, ignoreUnreviewed = false) {
  if (!writable.value || !selected.value.length) return
  if (ignoreUnreviewed && filters.status !== 'unreviewed') return
  const token = capture(), ids = [...selected.value]
  const removingFavorite = patch.favorite === false
  const abandoning = patch.status === 'abandoned'
  const targetIds = ignoreUnreviewed ? ids.filter(id => isUnreviewed(recordFor(id)))
    : abandoning ? ids.filter(id => recordFor(id).status !== 'completed') : ids
  if (ignoreUnreviewed && !targetIds.length) return
  if (!targetIds.length) { state.notice = '所选成就均已完成，无需放弃。'; return }
  const skipped = ids.length - targetIds.length
  const confirmation = await dialog.confirm(ignoreUnreviewed ? {
    title: '确认批量忽略？',
    message: `将把 ${account.value.name} · ${game.value} 的 ${targetIds.length} 条未核对成就标为已核对。忽略后仍计入「未完成」，并从「未核对」列表移出。可在「未完成」中照常标记完成。`,
    confirmText: '确认忽略', cancelText: '取消'
  } : {
    title: removingFavorite ? '确认批量移除关注？' : '确认批量记录？',
    message: removingFavorite
      ? `目标：${account.value.name} · ${game.value}，将移除明确选中的 ${ids.length} 条成就的关注，完成状态、进度和备注保持不变。`
      : abandoning
        ? `目标：${account.value.name} · ${game.value}，将把 ${targetIds.length} 条标记为“已放弃”，置底显示，可随时恢复。${skipped ? `其中 ${skipped} 条已完成，已跳过。` : ''}`
        : `目标：${account.value.name} · ${game.value}，将把明确选中的 ${ids.length} 条标记为“${STATUS_LABELS[patch.status]}”。`,
    confirmText: removingFavorite ? '移除关注' : '确认记录', cancelText: '取消'
  })
  if (!confirmation || !matches(token)) return
  if (ignoreUnreviewed && (filters.status !== 'unreviewed' || targetIds.some(id => !isUnreviewed(recordFor(id))))) return
  const selectedIds = new Set(selected.value)
  const filteredIds = new Set(filtered.value.map(entry => entry.achievement_id))
  if (ids.some(id => !selectedIds.has(id) || !filteredIds.has(id))) return
  if (await save(targetIds.map(id => ({ achievement_id: id, ...patch }))) && matches(token)) {
    if (removingFavorite) state.notice = `已移除所选 ${ids.length} 条成就的关注，可撤销。`
    selectEntries([])
    batchMode.value = false
    await nextTick()
    if (matches(token)) batchTrigger.value?.focus({ preventScroll: true })
  }
}
async function manualRefresh() {
  if (!await beforeContextChange()) return
  for (const id of Object.keys(editors)) delete editors[id]; exchangeOpen.value = false
  await loadAccounts(); await refresh()
}
async function retry() { if (identity.value && !state.accounts.length) await loadAccounts(); await refresh() }
const reactivate = () => { if (document.visibilityState === 'visible' && !state.busy && !state.loading && !dirty.value && !exchangeOpen.value) manualRefresh() }
onMounted(() => document.addEventListener('visibilitychange', reactivate))
onScopeDispose(() => document.removeEventListener('visibilitychange', reactivate))
</script>

<style src="./achievementShared.css"></style>
<style src="./achievementDesktop.css"></style>
<style src="./achievementMobile.css"></style>
