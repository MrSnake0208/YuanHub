<template>
  <div class="bonds-page bonds-codex">
    <IslandSidebar />
    <main v-if="canAccessArchive" id="main-content" class="bonds-main">
      <CompactToolHeader mobile-context mobile-description title="羁绊图鉴">
        <template #description>作者：线线&amp;<a href="https://yoyo-yuan.github.io/yuan-bonds/" target="_blank" rel="noopener noreferrer">悠扬</a> · 独立创作</template>
        <template #account><DataAccountContextBar compact :accounts="state.accounts" :account-id="accountId" :game="game" :is-logged-in="!!identity" :loading="state.accountsLoading" :error="state.accountsError" :switch-disabled="state.busy" switch-disabled-reason="正在保存或处理文件，请等待完成。" /></template>
        <template #actions>
          <button type="button" class="bond-header-action" :disabled="state.busy" aria-haspopup="dialog" @click="exchangeOpen = true"><Archive :size="15" aria-hidden="true" />导入/导出</button>
          <button type="button" class="bond-header-action" :disabled="state.busy" :aria-expanded="settingsOpen" aria-controls="bond-settings" @click="settingsOpen = !settingsOpen"><Settings :size="15" aria-hidden="true" />设置</button>
        </template>
      </CompactToolHeader>
      <div class="wrap bond-workspace">
        <div v-if="!available" class="bond-toolbar bond-public"><label>浏览游戏<select v-model="publicGame" :disabled="state.busy"><option>代号鸢</option><option>如鸢</option></select></label><p>选择游戏账号后即可收录羁绊。</p><button v-if="state.accountsError" type="button" @click="loadAccounts">重读账号</button></div>
        <nav class="bond-tabs" role="tablist" aria-label="羁绊图鉴分类" @keydown="onWorkspaceTabKeydown" @focusin="onWorkspaceTabFocus" @focusout="onWorkspaceTabFocus">
          <button v-for="(label, key) in bondTabs" :key="key" :id="'bond-tab-' + key" type="button" role="tab" :aria-controls="'bond-panel-' + key" :aria-selected="tab === key" :tabindex="tab === key ? 0 : -1" @click="tab = key">{{ label }}</button>
        </nav>
        <section v-show="settingsOpen" id="bond-settings" class="bond-secondary-panel" aria-label="羁绊设置">
          <div class="bond-settings-heading"><h2>设置与更多操作</h2><button type="button" :disabled="state.loading || state.busy" @click="refresh"><RefreshCw :size="14" aria-hidden="true" />刷新资料</button></div>
        </section>
        <p v-if="state.notice" class="bond-feedback" role="status">{{ state.notice }}</p>
        <p v-if="state.error" class="bond-error" role="alert">{{ state.error }} <button type="button" :disabled="state.busy || state.loading" @click="refresh">重新读取</button></p>
        <div v-show="tab === 'yuan'" id="bond-panel-yuan" role="tabpanel" aria-labelledby="bond-tab-yuan">
        <section class="bond-summary" aria-label="账号羁绊进度">
          <div class="bond-collection-stat">
            <span>图鉴收集进度</span>
            <strong data-testid="collection-progress">{{ collectionCount == null ? '—' : collectionCount }} / {{ state.catalog ? activeTotal : '—' }}</strong>
            <div class="bond-progress-line"><progress :value="collectionCount || 0" :max="activeTotal || 1" :aria-label="collectionCount == null ? '收集进度未读取' : '图鉴收集进度'" /><small>{{ collectionCount == null ? '—' : collectionPercent + '%' }}</small></div>
          </div>
          <div><span>下一档羁缘</span><strong data-testid="next-threshold">{{ !summary ? '—' : !thresholds.length ? '资料尚未配置' : nextThreshold == null ? '全部达标' : '还差 ' + (nextThreshold - summary.triggered_count) + ' 种' }}</strong><small>达标后需在成就页确认完成</small></div>
          <div class="bond-owned-stat"><span>我的密探</span><strong data-testid="owned-progress">{{ ownedCount == null ? '—' : ownedCount }} / {{ state.operatorError || state.loading ? '—' : gameOperators.length }}</strong><small><span class="bond-desktop-copy">基于当前账号的密探库统计</span><span class="bond-mobile-copy">按当前账号统计</span></small></div>
        </section>
        <section class="bond-browser" aria-label="羁绊图鉴列表">
          <form class="bond-filters" @submit.prevent>
            <div class="bond-find-choices">
              <fieldset :disabled="state.busy"><legend>行动</legend><div class="bond-choice-heading"><span aria-hidden="true">行动</span><button type="button" aria-label="全部行动" :aria-pressed="!filters.action" @click="filters.action = ''">全部</button></div><div class="bond-choice-options">
                <button type="button" class="bond-all-choice" :aria-pressed="!filters.action" @click="filters.action = ''">全部行动</button>
                <button v-for="(label, value) in ACTIONS" :key="value" type="button" :aria-pressed="filters.action === value" @click="filters.action = value">{{ label }}</button>
              </div></fieldset>
              <fieldset :disabled="state.busy"><legend>天气</legend><div class="bond-choice-heading"><span aria-hidden="true">天气</span><button type="button" aria-label="全部天气" :aria-pressed="!filters.weather" @click="filters.weather = ''">全部</button></div><div class="bond-choice-options">
                <button type="button" class="bond-all-choice" :aria-pressed="!filters.weather" @click="filters.weather = ''">全部天气</button>
                <button v-for="(label, value) in WEATHERS" :key="value" type="button" :aria-pressed="filters.weather === value" @click="filters.weather = value"><img :src="weatherIconBase + value + '.webp'" class="bond-weather-icon" width="20" height="20" alt="" aria-hidden="true" />{{ label }}</button>
              </div></fieldset>
            </div>
            <div class="bond-search-row">
              <label class="bond-search"><Search :size="18" aria-hidden="true" /><input v-model="filters.query" type="search" :disabled="state.busy" aria-label="搜索密探或配对" aria-describedby="bond-search-help" placeholder="搜索密探或配对"></label>
              <button type="button" :aria-expanded="filtersOpen" :aria-controls="isPhone ? 'bond-operator-filters bond-advanced-filters' : 'bond-advanced-filters'" @click="filtersOpen = !filtersOpen">{{ filtersOpen ? '收起筛选' : '更多筛选' }}<template v-if="isPhone && !filtersOpen && advancedFilterCount">（{{ advancedFilterCount }}）</template><ChevronDown :size="15" :class="{ 'is-flipped': filtersOpen }" aria-hidden="true" /></button>
            </div>
            <p id="bond-search-help" class="bond-search-help">多个名称用空格或顿号分隔，可查找指定配对。</p>

            <div class="bond-common-filters">
              <div class="bond-record-options" role="group" aria-label="收录状态"><span>收录状态</span>
                <button v-for="option in [{ value: '', label: '全部' }, { value: 'missing', label: '未收录' }, { value: 'collected', label: '已收录' }]" :key="option.value" type="button" :disabled="state.busy || !state.archive" :aria-pressed="filters.recorded === option.value" @click="filters.recorded = option.value">{{ option.label }}</button>
              </div>
              <label class="bond-check"><input v-model="filters.onlyOwned" type="checkbox" :disabled="state.busy || !state.owned" aria-describedby="bond-owned-help"><span id="bond-owned-help" class="bond-desktop-copy">仅显示成员均已拥有的组合</span><span class="bond-mobile-copy">仅看全员已拥有</span></label>
          <div class="bond-view-options" role="group" aria-label="列表展示方式">
            <span>查看方式</span>
            <button type="button" :disabled="state.busy" :aria-pressed="view === 'codex'" @click="view = 'codex'">按密探</button>
            <button type="button" :disabled="state.busy" :aria-pressed="view === 'find'" @click="view = 'find'">按配对</button>
          </div>
            </div>
            <BondOperatorFilters v-show="!isPhone || filtersOpen" id="bond-operator-filters"
              v-model:sort-order="sortOrder" v-model:quality="operatorFilters.quality" v-model:prof="operatorFilters.prof" v-model:sub-prof="operatorFilters.subProf"
              :operators="state.operators" :disabled="state.busy" />
            <div v-show="filtersOpen" id="bond-advanced-filters" class="bond-advanced-filters">
              <label>效果<select v-model="filters.effect" :disabled="state.busy"><option value="">全部效果</option><option value="positive">一拍即合</option><option value="negative">貌合神离</option></select></label>
              <label>资料范围<select v-model="filters.status" :disabled="state.busy"><option value="active">当前图鉴</option><option value="">含历史资料</option><option value="retired">历史下架</option><option value="invalid">误录</option></select></label>
            </div>
          </form>

          <p v-if="state.ownedError" class="bond-hint" role="status">{{ state.ownedError }}</p><p v-else-if="available && !state.owned && !state.loading" class="bond-hint">尚未填写密探拥有资料，默认显示全部组合。<router-link to="/operator">前往我的密探</router-link></p>
          <p v-if="state.operatorError" class="bond-error" role="alert">{{ state.operatorError }} 暂以密探ID展示；请刷新重试。</p>
          <template v-if="state.loading && !state.catalog && !state.catalogError">
            <p class="sr-only skeleton-status" role="status">正在读取目录与账号记录…</p>
            <BondsSkeleton />
          </template>
          <p v-else-if="state.catalogError" class="bond-error" role="alert">{{ state.catalogError }} <button type="button" @click="refresh">重试目录读取</button></p>
          <p v-else-if="!state.loading && !state.catalog?.entries.length" class="bond-empty">当前游戏尚无已发布羁绊资料；这不代表你的游戏进度为零。</p>
          <template v-else-if="state.catalog?.entries.length">
            <div class="bond-results-toolbar">
              <p class="bond-find-count" role="status"><span class="bond-result-conditions">{{ filters.action ? ACTIONS[filters.action] : '全部行动' }} · {{ filters.weather ? WEATHERS[filters.weather] : '全部天气' }}｜</span>找到 {{ resultGroupCount }} {{ view === 'find' ? '组配对' : '位密探' }}<template v-if="filtered.length !== resultGroupCount"> · {{ filtered.length }} 个天气条目</template></p>
              <p v-if="batchMode" class="bond-state-legend"><Square :size="14" aria-hidden="true" />未选择 <SquareCheck :size="14" aria-hidden="true" />已选择 · 点击天气切换选择</p>
              <p v-else class="bond-state-legend"><Plus :size="14" aria-hidden="true" />未收录 <Check :size="14" aria-hidden="true" />已收录 · 点击天气切换</p>
              <button v-if="hasFilters" type="button" class="bond-clear-filters" :disabled="state.busy" @click="clearFilters">清空筛选</button>
              <button type="button" class="bond-batch-toggle" :disabled="state.busy || !batchMode && !writable" :aria-pressed="batchMode" aria-controls="bond-batch-toolbar" @click="batchMode = !batchMode">{{ batchMode ? '退出批量' : '批量收录' }}</button>
            </div>
            <div v-if="batchMode" id="bond-batch-toolbar" class="bond-batch-toolbar" role="group" aria-label="批量收录">
              <label class="bond-batch-check bond-select-page"><input type="checkbox" :checked="pageAllSelected" :indeterminate="pagePartSelected" :disabled="!writable || !pageEntryIds.length" @change="toggleSelection(pageEntryIds)">全选本页{{ view === 'codex' ? '已展开' : '' }}（{{ pageEntryIds.length }} 条）</label>
              <span>已选择 {{ selected.length }} 条</span>
              <span v-if="state.saveProgress" role="status">{{ state.saveProgress }}</span>
              <button type="button" :disabled="!writable || !selected.length || !selectedCanCollect" @click="saveSelected(true)">收录选中项</button>
              <button type="button" :disabled="!writable || !selected.length" @click="saveSelected(false)">取消选中项收录</button>
            </div>
            <p v-if="!filtered.length" class="bond-empty">没有匹配的组合。</p>
            <div v-if="view === 'find'" class="bond-find-results">
              <div v-if="filtered.length" class="bond-find-list">
              <section v-for="pair in groups.slice(page * 20, (page + 1) * 20)" :key="pair.key" class="bond-find-pair" :class="{ 'has-many-weather': pair.entries.length > 1 }" :aria-label="pair.members.map(operatorName).join('与')">
                <div class="bond-find-heading"><h2>{{ pair.members.map(operatorName).join(' × ') }}<small v-if="!filters.action">{{ ACTIONS[pair.action] }}</small></h2><span v-if="pairEffect(pair)" class="bond-effect" :class="pairEffect(pair)">{{ pairEffect(pair) === 'positive' ? '一拍即合' : '貌合神离' }}</span>
                  <button v-if="batchMode" type="button" class="bond-select-group" :disabled="!writable" :aria-pressed="entriesSelected(pair.entries)" :aria-label="selectionText(pair.entries) + ' ' + pair.members.map(operatorName).join('与') + ' · ' + ACTIONS[pair.action]" @click="selectEntries(pair.entries)">{{ selectionText(pair.entries) }}</button>
                </div>
                <div class="bond-find-conditions bond-condition-grid">
                <div v-for="entry in pair.entries" :key="entry.bond_id" class="bond-find-entry bond-condition-wrap">
                  <button type="button" class="bond-condition bond-find-record" :aria-busy="savingId === entry.bond_id && state.busy" :class="{ 'is-recorded': recorded(entry.bond_id), 'is-selected': batchMode && selectedIds.has(entry.bond_id), 'is-saving': savingId === entry.bond_id && state.busy, 'has-compact-state': recorded(entry.bond_id) || (writable || state.busy) && entry.status === 'active' }" :aria-pressed="batchMode ? selectedIds.has(entry.bond_id) : recorded(entry.bond_id)" :disabled="!writable || !batchMode && entry.status !== 'active' && !recorded(entry.bond_id)" :aria-label="entryLabel(entry)" @click="batchMode ? select(entry.bond_id) : toggleEntry(entry)">
                    <img :src="weatherIconBase + entry.weather + '.webp'" class="bond-weather-icon" alt="" aria-hidden="true" />
                    <component :is="batchMode ? selectionIcon(entry) : savingId === entry.bond_id && state.busy ? LoaderCircle : recorded(entry.bond_id) ? Check : Plus" class="bond-mobile-state" :size="16" aria-hidden="true" />
                    <span class="bond-condition-copy bond-find-weather">{{ WEATHERS[entry.weather] }}</span>
                    <span v-if="entry.status !== 'active'" class="bond-condition-history">{{ STATUS[entry.status] }}</span>
                    <span class="bond-condition-status"><component v-if="batchMode" :is="selectionIcon(entry)" :size="12" aria-hidden="true" />{{ savingId === entry.bond_id && state.busy ? '保存中…' : available && !state.archive ? '记录未读取' : recorded(entry.bond_id) ? '已收录' : '未收录' }}</span>
                  </button>
                  <span v-if="!pairEffect(pair)" class="bond-effect" :class="entry.effect">{{ entry.effect === 'positive' ? '一拍即合' : '貌合神离' }}</span>
                </div>
                </div>
              </section>
              </div>
            </div>
            <div v-else class="bond-groups">
              <details v-for="(group, index) in pageGroups" :key="group.id" class="bond-agent-group" :open="agentIsOpen(group, index)" @toggle="agentOpen.set(group.id, $event.currentTarget.open)">
                <summary class="bond-agent-heading">
                  <OperatorAvatar :avatar="operatorFor(group.id).avatar || ''" :name="operatorName(group.id)" :rarity="operatorFor(group.id).rarity" />
                  <h2>{{ operatorName(group.id) }}</h2>
                  <div class="bond-agent-tags">
                    <span v-if="operatorFor(group.id).rarity" class="bond-tag bond-rarity">{{ isMovieOperator(operatorFor(group.id)) ? '电影' : OPERATOR_RARITY_LABELS[operatorFor(group.id).rarity] }}</span>
                    <span v-for="prof in tokens(operatorFor(group.id).prof)" :key="prof" class="bond-tag bond-element" :style="{ '--bond-element': elementAppearance(prof)?.color }">{{ prof }}</span>
                    <span v-for="prof in subProfList(operatorFor(group.id))" :key="prof" class="bond-tag">{{ prof }}</span>
                    <span v-if="state.owned?.get(group.id) === false" class="bond-tag">未拥有</span>
                  </div>
                  <button v-if="batchMode" type="button" class="bond-select-group bond-select-agent-heading" :disabled="!writable" :aria-pressed="entriesSelected(agentEntries.get(group.id))" :aria-label="selectionText(agentEntries.get(group.id)) + ' ' + operatorName(group.id) + '的全部天气'" @click.prevent.stop="selectEntries(agentEntries.get(group.id))" @keydown.enter.stop @keydown.space.stop>{{ selectionText(agentEntries.get(group.id)) }}</button>
                  <div class="bond-agent-progress"><span>{{ collectionCount == null ? '—' : group.collected }} / {{ group.total }}</span><progress :value="collectionCount == null ? 0 : group.collected" :max="group.total || 1" :aria-label="operatorName(group.id) + '当前图鉴收集进度'" /></div>
                  <ChevronDown class="bond-fold-icon" :size="16" aria-hidden="true" />
                </summary>
                <div class="bond-agent-pairs">
                  <button v-if="batchMode" type="button" class="bond-select-group bond-select-agent-mobile" :disabled="!writable" :aria-pressed="entriesSelected(agentEntries.get(group.id))" :aria-label="selectionText(agentEntries.get(group.id)) + ' ' + operatorName(group.id) + '的全部天气'" @click="selectEntries(agentEntries.get(group.id))">{{ selectionText(agentEntries.get(group.id)) }}</button>
                  <section v-for="pair in group.pairs" :key="pair.key" class="bond-pair" :aria-label="operatorName(group.id) + '与' + pair.members.map(operatorName).join('、')">
                    <div class="bond-pair-heading"><span>与</span><h3>{{ pair.members.map(operatorName).join('、') }}</h3><span class="bond-effect" :class="pair.effect">{{ pair.effect === 'positive' ? '一拍即合' : '貌合神离' }}</span><span v-if="pairAction(pair)" class="bond-pair-action">行动：{{ ACTIONS[pairAction(pair)] }}</span>
                      <button v-if="batchMode && pairAction(pair)" type="button" class="bond-select-group" :disabled="!writable" :aria-pressed="entriesSelected(pair.entries)" :aria-label="selectionText(pair.entries) + ' ' + [operatorName(group.id), ...pair.members.map(operatorName)].join('与') + ' · ' + ACTIONS[pairAction(pair)]" @click="selectEntries(pair.entries)">{{ selectionText(pair.entries) }}</button>
                    </div>
                    <div v-for="actionGroup in groupBonds(pair.entries)" :key="actionGroup.key" class="bond-action-group">
                      <div v-if="!pairAction(pair) && batchMode" class="bond-action-heading-row">
                        <h4 class="bond-action-heading">行动：{{ ACTIONS[actionGroup.action] }}</h4>
                        <button type="button" class="bond-select-group" :disabled="!writable" :aria-pressed="entriesSelected(actionGroup.entries)" :aria-label="selectionText(actionGroup.entries) + ' ' + [operatorName(group.id), ...pair.members.map(operatorName)].join('与') + ' · ' + ACTIONS[actionGroup.action]" @click="selectEntries(actionGroup.entries)">{{ selectionText(actionGroup.entries) }}</button>
                      </div>
                      <h4 v-else-if="!pairAction(pair)" class="bond-action-heading">行动：{{ ACTIONS[actionGroup.action] }}</h4>
                    <div class="bond-condition-grid">
                      <div v-for="entry in actionGroup.entries" :key="entry.bond_id" class="bond-condition-wrap">
                        <button type="button" class="bond-condition" :aria-busy="savingId === entry.bond_id && state.busy" :class="{ 'is-recorded': recorded(entry.bond_id), 'is-selected': batchMode && selectedIds.has(entry.bond_id), 'is-saving': savingId === entry.bond_id && state.busy, 'has-compact-state': recorded(entry.bond_id) || (writable || state.busy) && entry.status === 'active' }" :aria-pressed="batchMode ? selectedIds.has(entry.bond_id) : recorded(entry.bond_id)" :disabled="!writable || !batchMode && entry.status !== 'active' && !recorded(entry.bond_id)" :aria-label="entryLabel(entry)" @click="batchMode ? select(entry.bond_id) : toggleEntry(entry)">
                          <img :src="weatherIconBase + entry.weather + '.webp'" class="bond-weather-icon" alt="" aria-hidden="true" />
                          <component :is="batchMode ? selectionIcon(entry) : savingId === entry.bond_id && state.busy ? LoaderCircle : recorded(entry.bond_id) ? Check : Plus" class="bond-mobile-state" :size="16" aria-hidden="true" />
                          <span class="bond-condition-copy"><span>{{ WEATHERS[entry.weather] }}</span></span>
                          <span v-if="entry.status !== 'active'" class="bond-condition-history">{{ STATUS[entry.status] }}</span>
                          <span class="bond-condition-status"><component v-if="batchMode" :is="selectionIcon(entry)" :size="12" aria-hidden="true" /><Check v-else-if="recorded(entry.bond_id)" :size="12" aria-hidden="true" />{{ savingId === entry.bond_id && state.busy ? '保存中…' : available && !state.archive ? '记录未读取' : recorded(entry.bond_id) ? '已收录' : !batchMode && writable && entry.status === 'active' ? '标记收录' : '未收录' }}</span>
                        </button>
                      </div>
                    </div>
                    </div>
                  </section>
                </div>
              </details>
            </div>
            <nav v-if="resultGroupCount > 20" class="bond-pagination" aria-label="图鉴分页"><button type="button" :disabled="state.busy || page === 0" @click="page--">上一页</button><span>第 {{ page + 1 }} / {{ Math.ceil(resultGroupCount / 20) }} 页</span><button type="button" :disabled="state.busy || (page + 1) * 20 >= resultGroupCount" @click="page++">下一页</button></nav>
          </template>
        </section>
        </div>
        <BattleBondPanel v-show="tab === 'battle'" :state="state" :available="available" :writable="writable" :operator-for="operatorFor" @toggle="saveBattle" @refresh="refresh" />
      </div>
      <BondExchange v-model:open="exchangeOpen" :identity="identity" :account-id="accountId" :account-name="account?.name || ''" :game="game" :revision="state.archive?.revision" :catalog-version="state.catalog?.catalog_version" :generation="state.generation" :accounts="state.accounts" :can-use="!state.busy && available && !!state.archive && !!state.catalog && !state.loading && !state.error && !state.catalogError" @busy="state.busy = $event" @target="activeAccount.set($event)" @committed="acceptImport" />
      <SiteFooter />
    </main>
    <main v-else id="main-content" class="bonds-main"><p class="wrap archive-access-state" role="status">请先登录并确认内测资格后使用羁绊图鉴。</p></main>
  </div>
</template>

<script setup>
import BondsSkeleton from '@/components/skeleton/BondsSkeleton.vue'
import { computed, ref, watch } from 'vue'
import { Archive, Search, Settings, ChevronDown, RefreshCw, Check, Plus, Square, SquareCheck, LoaderCircle } from '@lucide/vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import SiteFooter from '../../components/SiteFooter.vue'
import CompactToolHeader from '../../components/CompactToolHeader.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import OperatorAvatar from '../../components/operator/OperatorAvatar.vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { activeAccount } from '../../store/activeAccount.js'
import { auth } from '../../store/auth.js'
import { beta } from '../../store/beta.js'
import { OPERATOR_RARITY_LABELS, subProfList, tokens } from '../../utils/operatorFilters.js'
import { isMovieOperator } from '../../utils/operatorForms.js'
import { onWorkspaceTabFocus, onWorkspaceTabKeydown } from '../../utils/workspaceTabs.js'
import { elementAppearance } from '../../data/inventory/elementColors.js'
import BondExchange from './BondExchange.vue'
import BattleBondPanel from './BattleBondPanel.vue'
import BondOperatorFilters from './BondOperatorFilters.vue'
import { useBondPreference, useBonds } from './useBonds.js'
import { ACTIONS, STATUS, WEATHERS, groupBonds } from './rules.js'

const canAccessArchive = computed(() => !!auth.accessToken && !!auth.userInfo && beta.canUseBetaFeatures)
const { state, identity, accountId, account, available, game, publicGame, writable, filters, operatorFilters, operatorFilterCount, sortOrder, filtered, groups, operatorGroups, pageGroups, selected, page, summary, recorded, refresh, loadAccounts, save, saveBattle, select } = useBonds()
const { isPhone } = useViewportTier()
const bondTabs = { yuan: '鸢报羁绊', battle: '战斗羁绊' }
const tab = useBondPreference('yuanhub:bonds:tab', 'yuan', 'battle')
const view = useBondPreference('yuanhub:bonds:view', 'codex', 'find')
const settingsOpen = ref(false), exchangeOpen = ref(false), filtersOpen = ref(false), batchMode = ref(false), savingId = ref('')
const weatherIconBase = import.meta.env.BASE_URL + 'assets/bond-weather/'
watch(view, () => { page.value = 0; selected.value = [] })
const agentOpen = ref(new Map())
const agentIsOpen = (group, index) => agentOpen.value.get(group.id) ?? (index === 0)
watch([page, view, filters, operatorFilters, sortOrder, () => state.generation], () => { agentOpen.value = new Map() })
const resultGroupCount = computed(() => view.value === 'find' ? groups.value.length : operatorGroups.value.length)
const advancedFilterCount = computed(() => operatorFilterCount.value + Number(Boolean(filters.effect)) + Number(filters.status !== 'active'))
const hasFilters = computed(() => filters.query.trim() || filters.weather || filters.action || advancedFilterCount.value || filters.recorded || filters.onlyOwned)
function clearFilters() {
  Object.assign(filters, { query: '', weather: '', action: '', effect: '', status: 'active', recorded: '', onlyOwned: false })
  Object.assign(operatorFilters, { quality: 'all', prof: '', subProf: '' })
}
watch(batchMode, () => { selected.value = [] })
const activeTotal = computed(() => state.catalog?.entries.filter(e => e.status === 'active').length || 0)
const collectionCount = computed(() => available.value && summary.value ? summary.value.active_triggered_count : null)
const collectionPercent = computed(() => activeTotal.value ? Math.round(collectionCount.value * 100 / activeTotal.value) : 0)
const thresholds = computed(() => state.catalog?.achievement_targets || [])
const nextThreshold = computed(() => summary.value ? thresholds.value.find(t => t > summary.value.triggered_count) : null)
const gameOperators = computed(() => state.operators.filter(op => op.games?.includes(game.value)))
const ownedCount = computed(() => available.value && state.owned && !state.loading && !state.operatorError ? gameOperators.value.filter(op => state.owned.get(op.id) === true).length : null)
const operators = computed(() => new Map(state.operators.map(op => [op.id, op])))
const operatorFor = id => operators.value.get(id) || { id }
const operatorName = id => operatorFor(id).name || id
const selectedCanCollect = computed(() => selected.value.every(id => state.catalog?.entries.some(entry => entry.bond_id === id && entry.status === 'active')))
const selectedIds = computed(() => new Set(selected.value))
const agentEntries = computed(() => new Map(pageGroups.value.map(group => [group.id, group.pairs.flatMap(pair => pair.entries)])))
const pageEntryIds = computed(() => {
  const entries = view.value === 'find'
    ? groups.value.slice(page.value * 20, (page.value + 1) * 20).flatMap(pair => pair.entries)
    : pageGroups.value.filter(agentIsOpen).flatMap(group => agentEntries.value.get(group.id))
  return [...new Set(entries.map(entry => entry.bond_id))]
})
const pageSelectedCount = computed(() => pageEntryIds.value.filter(id => selectedIds.value.has(id)).length)
const pageAllSelected = computed(() => pageEntryIds.value.length > 0 && pageSelectedCount.value === pageEntryIds.value.length)
const pagePartSelected = computed(() => pageSelectedCount.value > 0 && !pageAllSelected.value)
const entriesSelected = entries => entries.every(entry => selectedIds.value.has(entry.bond_id))
const selectionText = entries => entriesSelected(entries) ? '取消' : '全选'
const selectionIcon = entry => selectedIds.value.has(entry.bond_id) ? SquareCheck : Square
const selectEntries = entries => toggleSelection(entries.map(entry => entry.bond_id))
function toggleSelection(ids) {
  if (!writable.value) return
  const scope = new Set(ids)
  selected.value = ids.every(id => selectedIds.value.has(id))
    ? selected.value.filter(id => !scope.has(id))
    : [...new Set([...selected.value, ...scope])]
}
// 同一配对可能包含多种行动，只合并完全一致的展示。
const pairAction = pair => pair.entries.length && pair.entries.every(entry => entry.action === pair.entries[0].action) ? pair.entries[0].action : ''
const pairEffect = pair => pair.entries.length && pair.entries.every(entry => entry.effect === pair.entries[0].effect) ? pair.entries[0].effect : ''
function entryLabel(entry) {
  const isRecorded = recorded(entry.bond_id)
  const description = entry.members.map(operatorName).join('、') + '，' + WEATHERS[entry.weather] + '，' + ACTIONS[entry.action] + '，' + (entry.effect === 'positive' ? '一拍即合' : '貌合神离') + (isRecorded ? '，已收录' : '，未收录')
  if (batchMode.value) return (selectedIds.value.has(entry.bond_id) ? '已选择' : '批量选择') + '，' + description
  return description + (isRecorded ? '，点击取消' : '，点击收录')
}
async function toggleEntry(entry) {
  savingId.value = entry.bond_id
  await save([{ bond_id: entry.bond_id, triggered: !recorded(entry.bond_id) }])
  savingId.value = ''
}
function saveSelected(triggered) { return save(selected.value.map(bond_id => ({ bond_id, triggered })), true) }
function acceptImport(result) { if (result.account_id === accountId.value && result.game === game.value) { state.archive = result; state.busy = false; state.notice = '导入已保存到当前账号。' } }
</script>

<style src="./bondsShared.css"></style>
<style src="./bondsDesktop.css"></style>
<style src="./bondsMobile.css"></style>
