<template>
  <div class="page-recruitment">
    <IslandSidebar />
    <main id="main-content" class="recruitment-main" @keydown.esc="onPageEscape">
      <CompactToolHeader mobile-context title="招募档案">
        <template v-if="enabled" #account>
          <div class="account-controls">
          <DataAccountContextBar data-guide-target="account" compact :accounts="state.accounts" :account-id="accountId" :game="game" :is-logged-in="!!identity" :loading="state.accountsLoading" :before-switch="beforeAccountSwitch" :switch-disabled="state.busy || !!savingPool || !!exchangePanel?.isBusy?.()" switch-disabled-reason="正在保存招募档案，请等待完成后再切换账号。" description="本页记录、进度与备份均归属此账号。" />
          </div>
        </template>
        <template v-if="enabled" #actions>
          <div v-if="TUTORIALS_ENABLED" class="guide-entry-wrap"><button ref="guideEntry" type="button" class="recruitment-tutorial-entry" :aria-expanded="guidePicker" @click="openGuide"><CircleHelp :size="15" aria-hidden="true" />{{ guideActive ? '退出教程' : '使用教程' }}</button>
          <RecruitmentGuideChoice v-if="guidePicker" @record="startGuide" @practice="openPractice" @close="dismissPageGuide" /></div>
          <button v-if="state.archive" type="button" class="act-btn archive-toggle" aria-haspopup="dialog" @click="showArchive = true"><Archive :size="15" aria-hidden="true" />导入/导出</button>
        </template>
      </CompactToolHeader>
      <div v-if="!enabled" class="wrap"><p class="card">招募档案暂未开放。</p></div>
      <div v-else class="wrap recruitment-content">
        <RecruitmentGuideHint v-if="TUTORIALS_ENABLED && guideActive && !editorOpen && pageGuideTarget !== 'pools'" :target="pageGuideTarget" :message="pageGuideMessage"><button type="button" @click="openPractice">先练习一下</button></RecruitmentGuideHint>
        <p data-guide-target="login" v-if="!identity" class="card">请先登录再使用招募档案。</p>
        <p data-guide-target="account-setup" v-else-if="!state.accountsLoading && !state.accounts.length && !state.error" class="card">还没有游戏账号。<router-link to="/user/profile#game-accounts">先创建游戏账号</router-link></p>
        <div data-guide-target="archive-state" class="feedback" aria-live="polite"><p v-if="state.error" class="error" role="alert">{{ state.error }}</p><p v-if="state.catalogError">{{ state.catalogError }}</p><p v-if="state.notice" role="status">{{ state.notice }}</p><p v-if="showArchiveSkeleton" class="sr-only skeleton-status" role="status">正在读取档案…</p><button v-if="state.error" type="button" :disabled="state.loading || state.accountsLoading" @click="available ? refresh() : loadAccounts()">重新读取</button></div>
        <RecruitmentSkeleton v-if="showArchiveSkeleton" />
        <template v-if="state.archive">
          <p v-if="state.archive.game_mismatch" class="card error" role="alert">档案所属游戏为 {{ state.archive.game_snapshot }}，与账号当前游戏不一致。可以查看和导出，请核对账号；暂不能修改或导入。</p>
          <section class="account-overview" aria-label="当前账号招募摘要">
            <header class="overview-heading"><h2>抽卡概览</h2></header>
            <div v-if="archiveEmpty" class="overview-empty">
              <strong>还没有招募记录</strong>
              <p>在下方卡池点「记一笔」开始。</p>
              <button type="button" :disabled="!writable" @click="exchangePanel?.openImport()">导入备份</button>
            </div>
            <RecruitmentGoldStatistics v-else class="summary" :summary="state.archive.summary" account :context-version="state.contextVersion">
              <div class="summary-item"><dt><span class="summary-icon" aria-hidden="true"><BookOpen :size="18" /></span><span class="summary-label-full">已知累计抽数</span><span class="summary-label-short" aria-hidden="true">累计抽数</span></dt><dd class="summary-number"><strong>{{ state.archive.summary.known_total_pulls.toLocaleString() }}</strong><small class="number-unit">抽</small></dd></div>
              <div class="summary-item"><dt title="提前金：距上一金 30 抽内出金"><span class="summary-icon" aria-hidden="true"><Gem :size="18" /></span><span class="summary-label-full">提前金 / 绝密次数</span><span class="summary-label-short" aria-hidden="true">提前金/绝密</span></dt><dd class="summary-number"><strong class="summary-gold-count">{{ state.archive.summary.early_gold_count ?? '—' }}<span class="summary-count-separator"> / </span>{{ state.archive.summary.event_count - (state.archive.summary.four_star_count || 0) }}</strong><small class="number-unit">次</small></dd></div>
              <div class="summary-item summary-average"><dt><span class="summary-icon" aria-hidden="true"><ChartNoAxesColumn :size="18" /></span><span class="summary-label-full">平均出绝密抽数</span><span class="summary-label-short" aria-hidden="true">平均出金</span></dt><dd class="summary-number"><strong>{{ state.archive.summary.average_gold_pulls?.toFixed(2) ?? '—' }}</strong><small v-if="state.archive.summary.average_gold_pulls != null" class="number-unit">抽</small></dd></div>
              <div class="summary-item summary-permanent"><dt><span class="summary-icon" aria-hidden="true"><Layers3 :size="18" /></span><span class="summary-label-full">常驻池已知抽数</span><span class="summary-label-short" aria-hidden="true">常驻抽数</span></dt><dd class="summary-number"><strong>{{ state.archive.summary.permanent_known_total_pulls?.toLocaleString() ?? '—' }}</strong><small v-if="state.archive.summary.permanent_known_total_pulls != null" class="number-unit">抽</small></dd></div>
            </RecruitmentGoldStatistics>
            <section v-if="!archiveEmpty" class="recruitment-highlights" :class="{ 'highlights-empty': highlightsEmpty, 'highlights-open': highlightsOpen }" aria-label="抽卡趣闻">
              <header class="overview-heading"><h3>抽卡趣闻</h3><p v-if="highlightsEmpty">暂无记录，记录后查看抽卡趣闻</p><button v-if="!highlightsEmpty" type="button" class="highlights-toggle" :aria-expanded="highlightsOpen" aria-controls="recruitment-highlight-grid" @click="highlightsOpen = !highlightsOpen">{{ highlightsOpen ? '收起' : `展开 ${goldAgentHighlights.length} 项` }}</button></header>
              <div v-if="!highlightsEmpty" id="recruitment-highlight-grid" class="highlight-grid">
                <div v-for="metric in goldAgentHighlights" :key="metric.key" class="summary-item summary-agent" :class="'summary-' + metric.key">
                  <span class="summary-icon" aria-hidden="true"><component :is="metric.icon" :size="18" /></span>
                  <div><span>{{ metric.label }}</span>
                    <p v-if="metric.agents == null" class="summary-empty">—</p>
                    <p v-else-if="!metric.agents.length" class="summary-empty">暂无记录</p>
                    <ul v-else :id="'summary-agents-' + metric.key" class="summary-agent-list"><li v-for="agent in metric.collapsible && !expandedGoldHighlights[metric.key] ? metric.agents.slice(0, 3) : metric.agents" :key="agent.agent_id"><strong>{{ agents.find(item => item.id === agent.agent_id)?.name || agent.name }}</strong><small>{{ agent.count }} 次</small></li></ul>
                    <button v-if="metric.collapsible && metric.agents?.length > 3" type="button" class="summary-agent-toggle" :aria-expanded="!!expandedGoldHighlights[metric.key]" :aria-controls="'summary-agents-' + metric.key" :aria-label="`${metric.label}：${expandedGoldHighlights[metric.key] ? '收起' : '展开全部并列密探'}`" @click="expandedGoldHighlights[metric.key] = !expandedGoldHighlights[metric.key]">{{ expandedGoldHighlights[metric.key] ? '收起' : `另有 ${metric.agents.length - 3} 位并列 · 展开全部` }}</button>
                  </div>
                </div>
              </div>
            </section>
          </section>
          <RecruitmentTimeline ref="timeline" :guide-active="TUTORIALS_ENABLED && guideActive && !editorOpen && pageGuideTarget === 'pools'" :pools="state.archive.pools" :catalog="state.catalog || []" :agents="agents" :pool-summaries="state.archive.pool_summaries || {}" :previews="previews.pools" @load-preview="loadPreview" :busy="state.loading || state.busy" :context-version="state.contextVersion" @select="openPool" @practice="openPractice" />
          <div v-if="!state.archive.pools.length" class="actions"><button type="button" :disabled="!writable" @click="exchangePanel?.openImport()">导入备份</button></div>
        </template>
      </div>
      <SiteFooter />
      <RecruitmentExchange v-if="enabled && state.archive" ref="exchangePanel" v-model:open="showArchive" :account-id="accountId" :account-name="state.accounts.find(account => account.id === accountId)?.name" :identity="identity" :revision="state.archive.archive_revision" :game="state.archive.game_snapshot" :read-only="state.archive.game_mismatch" :busy="state.busy" :context-version="state.contextVersion" :request-version="state.requestVersion" @busy="state.busy = $event" @committed="refresh" />
    </main>
    <RecruitmentPractice v-if="TUTORIALS_ENABLED && practiceOpen" @close="practiceOpen = false" />
    <PoolEditor ref="poolEditor" :open="editorOpen" :pool="selectedPool" :pool-summary="state.archive?.pool_summaries?.[selectedPoolId]" :agents="agents" :catalog="state.catalog || []" :can-record="canRecordPool(selectedPool)" :records="state.records" :records-loading="state.recordsLoading" :records-error="state.recordsError" :records-revision="state.recordsRevision" :has-more="!!state.recordsCursor" :busy="state.busy || state.loading || !!savingPool || !!rosterPrompt" :read-only="!available || !!state.archive?.game_mismatch" :server-error="poolSaveError || state.error" :request-version="state.requestVersion" :guided="TUTORIALS_ENABLED && guideActive" :save-receipt="saveReceipt" @close="editorOpen = false" @save="savePool" @load-more="loadPoolRecords(selectedPoolId, state.recordsCursor)" @load-all="loadAllPoolRecords" @retry="retryPoolReadback" @guide-dismiss="guideActive = false" @guide-start="guideActive = true" @practice="openPractice" />
    <RecruitmentRosterPrompt v-if="rosterPrompt && matches(rosterPrompt.token) && !state.archive?.game_mismatch"
      :agents="rosterPrompt.agents" v-model:selected="rosterPrompt.selected" :busy="rosterPrompt.busy"
      :writable="writable" :failed="rosterPrompt.failed" :added="rosterPrompt.added"
      @close="rosterPrompt = null" @confirm="addToRoster" />
  </div>
</template>

<script setup>
import RecruitmentSkeleton from '@/components/skeleton/RecruitmentSkeleton.vue'
import { computed, nextTick, ref, shallowRef, watch } from 'vue'
import { Archive, BookOpen, ChartNoAxesColumn, CircleHelp, Crown, Gem, Layers3, Shuffle } from '@lucide/vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import SiteFooter from '../../components/SiteFooter.vue'
import CompactToolHeader from '../../components/CompactToolHeader.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import PoolEditor from './PoolEditor.vue'
import RecruitmentGuideChoice from './RecruitmentGuideChoice.vue'
import RecruitmentGuideHint from './RecruitmentGuideHint.vue'
import RecruitmentPractice from './RecruitmentPractice.vue'
import RecruitmentExchange from './RecruitmentExchange.vue'
import RecruitmentTimeline from './RecruitmentTimeline.vue'
import RecruitmentGoldStatistics from './RecruitmentGoldStatistics.vue'
import RecruitmentRosterPrompt from './RecruitmentRosterPrompt.vue'
import { FEATURE_KEYS, isFeatureEnabled, TUTORIALS_ENABLED } from '../../config/features.js'
import { poolAgentOptions, recruitmentPoolCatalog, resolveRecruitmentAgent } from './rules.js'
import { getOperatorCurrent, patchOperatorCurrent } from '../../api/operator.js'
import { isOperatorOwned } from '../../utils/operatorFilters.js'
import { dialog } from '../../utils/dialog.js'
import { useRecruitment } from './useRecruitment.js'

const enabled = isFeatureEnabled(FEATURE_KEYS.RECRUITMENT_ARCHIVE)
// Disabled routes do not initialize personal reads even if mounted directly.
const model = enabled ? useRecruitment() : null
const { state, accountId, identity, game, available, writable, agents, capture, matches, refresh, command, loadPoolRecords, loadAccounts, previews, loadPreview } = model || { state: {}, accountId: '', identity: '', game: '', available: false, writable: false, agents: [], refresh() {} }
const editorOpen = ref(false), selectedPoolId = ref(''), showArchive = ref(false)
const expandedGoldHighlights = ref({}), highlightsOpen = ref(false)
const saveReceipt = ref(null), guideActive = ref(false), practiceOpen = ref(false), guidePicker = ref(false), guideEntry = ref(null)
const timeline = ref(null), exchangePanel = ref(null), poolEditor = ref(null)
const savingPool = shallowRef(null), poolSaveError = ref('')
const rosterPrompt = ref(null)
const selectedPool = computed(() => state.archive?.pools.find(pool => pool.pool_id === selectedPoolId.value))
const showArchiveSkeleton = computed(() => !!identity.value && !state.archive && !state.error &&
  (state.accountsLoading || state.loading && available.value))
const archiveEmpty = computed(() => state.archive?.summary.event_count === 0 && state.archive.summary.known_total_pulls === 0)
const goldAgentHighlights = computed(() => [
  { key: 'most-obtained', label: '抽中最多的绝密', icon: Crown, agents: state.archive?.summary.most_obtained_gold_agents, collapsible: true },
  { key: 'most-non-up', label: '歪得最多的绝密', icon: Shuffle, agents: state.archive?.summary.most_non_up_gold_agents },
  { key: 'most-permanent', label: '常驻池抽中最多的绝密', icon: Layers3, agents: state.archive?.summary.most_permanent_gold_agents, collapsible: true }
])
const highlightsEmpty = computed(() => goldAgentHighlights.value.every(metric => Array.isArray(metric.agents) && metric.agents.length === 0))
const canRecordPool = pool => {
  const directory = recruitmentPoolCatalog(pool, state.catalog || [])
  return !!pool?.snapshot.catalog_pool_id && !!directory?.enabled && !directory.hidden && !state.catalogError
}
const pageGuideTarget = computed(() => {
  if (!identity.value) return 'login'
  if (state.error || state.loading || state.accountsLoading || !state.archive && available.value) return 'archive-state'
  if (!state.accounts.length) return 'account-setup'
  if (!available.value) return 'account'
  return 'pools'
})
const pageGuideMessage = computed(() => {
  if (!identity.value) return '登录后记录自己的抽卡，也可以先练习。'
  if (state.error) return '读取失败不代表没有记录。请重新读取，或先练习。'
  if (state.loading || state.accountsLoading) return '正在读取招募档案，请稍候。'
  if (!state.accounts.length) return '先添加你实际玩的游戏账号，已有账号不需要重建。'
  if (!available.value) return '在这里选择你实际使用的游戏账号。'
  return '正在读取档案，已有记录无需重复录入。'
})
function openGuide() {
  if (!TUTORIALS_ENABLED) return
  if (editorOpen.value) return poolEditor.value?.openGuide()
  if (guideActive.value) return dismissPageGuide()
  guidePicker.value = !guidePicker.value
}
function startGuide() { if (!TUTORIALS_ENABLED) return; guidePicker.value = false; guideActive.value = true }
function openPractice() {
  if (!TUTORIALS_ENABLED) return
  if (state.busy) return
  guidePicker.value = false; guideActive.value = false; practiceOpen.value = true
}
function onPageEscape(event) {
  if (editorOpen.value || (!guidePicker.value && !guideActive.value)) return
  event.preventDefault(); event.stopPropagation(); dismissPageGuide()
}
function dismissPageGuide() {
  guidePicker.value = false; guideActive.value = false
  nextTick(() => guideEntry.value?.focus({ preventScroll: true }))
}
watch(() => state.contextVersion, () => { showArchive.value = false; editorOpen.value = false; selectedPoolId.value = ''; savingPool.value = null; rosterPrompt.value = null; saveReceipt.value = null; poolSaveError.value = ''; guidePicker.value = false; expandedGoldHighlights.value = {}; highlightsOpen.value = false })
watch(() => state.archive?.game_mismatch, mismatch => { if (mismatch) rosterPrompt.value = null })
async function beforeAccountSwitch() {
  if (state.busy || savingPool.value || exchangePanel.value?.isBusy?.()) return false;
  if (poolEditor.value?.hasDraft?.() || exchangePanel.value?.hasDraft?.()) {
    const discard = await dialog.confirm({ title: '放弃当前账号的招募草稿？', message: '切换账号会关闭卡池编辑与备份预览。已保存的记录不受影响。', type: 'danger', confirmText: '放弃并切换', cancelText: '继续处理' });
    return discard && !state.busy && !savingPool.value && !exchangePanel.value?.isBusy?.();
  }
  return true;
}
function openPool(poolId) {
  if (state.loading || state.busy || savingPool.value || !state.archive?.pools.some(pool => pool.pool_id === poolId)) return
  timeline.value?.focusPool(poolId)
  selectedPoolId.value = poolId; saveReceipt.value = null; poolSaveError.value = ''; state.error = ''; editorOpen.value = true; loadPoolRecords(poolId)
}
let loadingAllRecords = null
async function loadAllPoolRecords() {
  const token = { ...capture(), poolId: selectedPoolId.value }, poolId = token.poolId, cursors = new Set()
  if (loadingAllRecords && matches(loadingAllRecords) && loadingAllRecords.poolId === poolId || state.recordsLoading || state.busy) return
  loadingAllRecords = token
  try {
    while (matches(token) && editorOpen.value && poolId === selectedPoolId.value && state.recordsCursor) {
      if (state.records.length >= 20000) { state.recordsError = '历史排序最多支持本池20000条记录，请导出备份核对'; return }
      if (cursors.has(state.recordsCursor)) { state.recordsError = '分页游标重复，尚未读完本池记录，请重新读取'; return }
      cursors.add(state.recordsCursor)
      if (!await loadPoolRecords(poolId, state.recordsCursor)) return
    }
  } finally { if (loadingAllRecords === token) loadingAllRecords = null }
}
async function retryPoolReadback(refreshArchive = true) {
  const token = capture(), poolId = selectedPoolId.value, receipt = saveReceipt.value
  if (receipt && refreshArchive) await refresh()
  if (!matches(token) || poolId !== selectedPoolId.value) return
  let loaded = await loadPoolRecords(poolId)
  const cursors = new Set()
  while (loaded && matches(token) && poolId === selectedPoolId.value && (receipt?.ordered_event_ids || receipt?.deleted_event_ids.length || receipt?.entries.some(entry => !state.records.some(event => event.event_id === entry.event_id))) && state.recordsCursor) {
    if (cursors.has(state.recordsCursor)) { state.recordsError = '分页游标重复，保存顺序尚未核对，请重新读取'; return }
    if (receipt?.ordered_event_ids && state.records.length >= 20000) { state.recordsError = '回读记录超过20000条，保存顺序尚未核对'; return }
    cursors.add(state.recordsCursor)
    loaded = await loadPoolRecords(poolId, state.recordsCursor)
  }
}
async function savePool(payload) {
  const poolId = payload.data.pool_id ?? selectedPoolId.value
  if (!writable.value || rosterPrompt.value || poolId !== selectedPoolId.value || savingPool.value && matches(savingPool.value)) return
  const token = capture()
  const entries = payload.data.entries ?? (payload.data.entry ? [payload.data.entry] : [])
  const candidates = ['pool_records_save', 'event_create', 'batch_create', 'event_update'].includes(payload.operation)
    ? rosterCandidates(entries, payload.data.wish_agent_ids)
    : []
  let prompt
  savingPool.value = token
  poolSaveError.value = ''
  try {
    const beforeSummary = state.archive?.pool_summaries?.[selectedPoolId.value] ? { ...state.archive.pool_summaries[selectedPoolId.value] } : null
    const result = await command(payload.operation, payload.data, { requestId: payload.requestId, expectedRevision: payload.revision })
    if (result && matches(token) && poolId === selectedPoolId.value) {
      state.notice = ''
      saveReceipt.value = { deleted_event_ids: [], ...payload.data, entries: entries.map(entry => ({ ...entry })), revision: result.archive_revision, requestId: payload.requestId, beforeSummary }
      await retryPoolReadback(false)
      if (candidates.length) prompt = await prepareRosterPrompt(token, candidates)
    }
  } catch (error) {
    if (matches(token) && poolId === selectedPoolId.value) {
      poolSaveError.value = state.error || error.message || '保存失败，草稿已保留'
      if (error.status === 409) await loadPoolRecords(selectedPoolId.value)
    }
  } finally { if (savingPool.value === token) savingPool.value = null }
  if (!prompt) return
  // 让「记录并关闭」先退出原编辑器，再把焦点交给名册弹窗。
  await nextTick()
  if (matches(token) && writable.value && poolId === selectedPoolId.value) rosterPrompt.value = prompt
}

function rosterCandidates(entries, wishAgentIds) {
  if (!entries.length) return []
  const pool = wishAgentIds ? { ...selectedPool.value, wish_agent_ids: wishAgentIds } : selectedPool.value
  const options = new Map(poolAgentOptions(pool, state.catalog, agents.value).map(agent => [agent.id, agent]))
  const directory = new Map(agents.value.map(agent => [agent.id, agent]))
  const records = new Map(state.records.map(event => [event.agent_snapshot.agent_id, event]))
  const candidates = new Map()
  for (const id of new Set(entries.map(entry => entry.agent_id))) {
    const record = records.get(id)
    const option = options.get(id) || (record && resolveRecruitmentAgent(record, pool, state.catalog, agents.value)) || directory.get(id)
    const agent = option && !option.placeholder && directory.get(option.operator_id || option.id)
    if (agent) candidates.set(agent.id, agent)
  }
  return [...candidates.values()]
}

async function readRoster({ accountId, game }) {
  const documents = await getOperatorCurrent({ accountId, game }, { fresh: true })
  return Object.assign({}, ...documents.map(document => document.entries))
}

async function prepareRosterPrompt(token, candidates) {
  if (!matches(token) || !writable.value) return
  try {
    const entries = await readRoster(token)
    const unowned = candidates.filter(agent => !isOperatorOwned(entries[agent.id]))
    if (unowned.length) return { token, entries, agents: unowned, selected: unowned.map(agent => agent.id), busy: false, failed: false, added: 0 }
  } catch {
    if (matches(token)) state.notice = '招募记录已保存，暂时无法读取密探名册'
  }
}

async function addToRoster() {
  const prompt = rosterPrompt.value
  if (!prompt || prompt.busy || !prompt.selected.length || !matches(prompt.token) || !writable.value) return
  prompt.busy = true
  const { accountId, game } = prompt.token
  const outstanding = new Set(prompt.selected)
  for (const operatorId of prompt.selected) {
    if (rosterPrompt.value !== prompt || !matches(prompt.token) || !writable.value) break
    const entry = prompt.entries[operatorId]
    const agent = prompt.agents.find(item => item.id === operatorId)
    const baseId = agent.sp_of || agent.spOf || operatorId
    // 名册会同步本体与照影的等级和修为，缺少目标条目时也可能已有共享养成。
    const shared = !entry && state.operators.some(form =>
      (form.sp_of || form.spOf || form.id) === baseId && (prompt.entries[form.id]?.level > 0 || prompt.entries[form.id]?.elite > 0)
    )
    const patch = { star_level: 1, expected_revision: entry?.revision ?? 0 }
    if (!shared && !(entry?.level > 0)) {
      patch.level = 1
      if (!(entry?.elite > 0)) patch.elite = 1
    }
    try {
      prompt.entries[operatorId] = await patchOperatorCurrent({ accountId, operatorId, game, patch })
      prompt.added++
      outstanding.delete(operatorId)
    } catch (error) {
      if (error.status !== 409 || !matches(prompt.token) || !writable.value) continue
      try {
        const entries = await readRoster(prompt.token)
        prompt.entries[operatorId] = entries[operatorId]
        if (isOperatorOwned(entries[operatorId])) outstanding.delete(operatorId)
      } catch {
        // 保留这位密探，供玩家重试。
      }
    }
  }
  if (rosterPrompt.value !== prompt || !matches(prompt.token)) return
  prompt.agents = prompt.agents.filter(agent => outstanding.has(agent.id))
  prompt.selected = [...outstanding]
  prompt.failed = outstanding.size > 0
  prompt.busy = false
}
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
:deep([data-guide-active]){outline:2px solid var(--theme-focus, var(--accent));outline-offset:4px}
.recruitment-tutorial-entry{border:0;border-radius:8px;background:transparent;color:var(--ink-60)}

.archive-toggle{border:1.5px solid var(--line);border-radius:999px;background:transparent;color:var(--ink-60);transition:border-color .2s var(--ease),color .2s var(--ease),background-color .2s var(--ease)}.archive-toggle:hover{border-color:var(--accent);color:var(--ink);background:var(--cream)}.card{background:var(--surface);border:1px solid var(--line);border-radius:16px}.archive-toggle{border:0;border-radius:6px;background:transparent}.account-note{color:var(--ink)}.account-note{margin:4px 0 0;font-size:12px;line-height:1.6}
button{border:1px solid var(--line);border-radius:10px;color:var(--ink);background:var(--surface);cursor:pointer}button:disabled{opacity:.5;cursor:not-allowed}button:focus-visible{outline:2px solid var(--theme-focus, var(--accent));outline-offset:3px}.error{color:var(--theme-danger-text, var(--rouge))}
@media(prefers-reduced-motion:reduce){.archive-toggle{transition:none}}

.account-overview{container-type:inline-size;border:1px solid var(--line);border-radius:14px;background:color-mix(in srgb,var(--surface) 94%,transparent)}
.overview-empty{font-size:13px;line-height:1.6}.overview-empty p{margin:4px 0 10px;color:var(--ink-60)}.overview-empty button{padding:8px 14px;font:inherit}
.overview-heading{display:flex;align-items:baseline;flex-wrap:wrap;gap:4px 14px;margin-bottom:10px}.overview-heading h2,.overview-heading h3{margin:0;font:900 22px/1.4 var(--font-s);color:var(--theme-strong-text,var(--tea))}.overview-heading p{margin:0;font-size:12px;color:var(--ink-60)}
.overview-heading h3{font-size:18px}.summary-label-short,.highlights-toggle{display:none}
.recruitment-highlights{border-top:1px solid var(--line)}.summary-item{min-width:0}.summary-item>div{min-width:0}.summary-item dt{margin:0}.summary-item dd{margin:4px 0 0}.summary-item dt,.summary-item small{font-size:12px;line-height:1.5}.summary-icon{flex:none}.summary-number{display:flex;align-items:baseline;gap:5px;flex-wrap:wrap}.summary-number strong{color:var(--theme-strong-text,var(--tea));font:800 24px/1.25 var(--font-d);white-space:nowrap}.summary-item .number-unit{white-space:nowrap}
.summary-number .summary-gold-count{white-space:normal}
.summary-count-separator{font-size:12px;font-weight:400;color:var(--ink-60)}
.summary .summary-icon{position:absolute;left:9px;top:15px}.summary-agent{display:flex;align-items:flex-start;gap:10px;padding:12px;border-radius:8px;background:color-mix(in srgb,var(--cream) 65%,var(--surface))}.summary-agent .summary-icon{padding-top:2px}.summary-agent>div{flex:1}.highlight-grid{display:grid;gap:10px}
.summary-agent-list{display:flex;flex-wrap:wrap;gap:2px 14px;list-style:none;margin:4px 0 0;padding:0}.summary-agent-list li{display:flex;align-items:baseline;flex-wrap:wrap;gap:0 8px}.summary-agent-list strong{font:700 16px/1.5 var(--font-b);overflow-wrap:anywhere}.summary-agent-list small{white-space:nowrap}.summary-empty{margin:4px 0 0;color:var(--ink-60);font-size:13px}
.summary-agent-toggle{min-height:0;margin-top:4px;padding:4px 0;border:0;background:transparent;color:var(--theme-accent-text, var(--accent-strong));font:12px/1.5 var(--font-b);text-align:left;overflow-wrap:anywhere}
.highlights-empty .overview-heading{margin-bottom:0}
</style>
<style scoped src="./recruitmentWorkspaceDesktop.css"></style>
<style scoped src="./recruitmentWorkspaceMobile.css"></style>
