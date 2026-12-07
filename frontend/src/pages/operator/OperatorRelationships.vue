<template>
  <section class="rel-workspace" aria-label="信赖与传闻">
    <p v-if="loading || ownedLoading" :class="{ 'sr-only': showLoadingSkeleton }" role="status">正在读取信赖与传闻…</p>
    <p v-if="error || localError" role="alert">{{ localError || error }} <button type="button" :disabled="saving || loading" @click="refresh">重新读取</button></p>
    <p v-if="favoriteError" role="alert">{{ favoriteError }}</p>
    <p v-if="!scope.enabled">请登录并选择游戏账号。</p>
    <template v-if="showLoadingSkeleton">
      <div class="ledger-card is-skeleton" aria-hidden="true">
        <div class="sk-line sk-title"></div>
        <div class="ledger-grid">
          <div v-for="i in 4" :key="i" class="ledger-cell">
            <div class="sk-box"></div>
            <div class="sk-col">
              <div class="sk-line sk-sm"></div>
              <div class="sk-line sk-num"></div>
            </div>
          </div>
        </div>
      </div>
      <div class="rel-card-grid" aria-hidden="true">
        <div v-for="i in 6" :key="i" class="rel-card is-skeleton">
          <div class="sk-avatar"></div>
          <div class="sk-body">
            <div class="sk-line sk-name"></div>
            <div class="sk-line sk-bar"></div>
            <div class="sk-line sk-sub"></div>
          </div>
        </div>
      </div>
    </template>
    <div v-else-if="data && catalog && !ownedOperators.length" class="rel-empty-card">
      <h2 class="rel-empty-title">当前账号还没有已拥有密探</h2>
      <p class="rel-empty-desc">先录入已拥有的密探，即可在此登记信赖档位、传闻数量，并查看剩余未领的白金币与阴符汇总。</p>
      <router-link class="rel-cta-primary" :to="entryHref">去录入密探</router-link>
    </div>
    <template v-else-if="data && catalog">
      <section class="ledger-card" aria-label="未领信赖奖励汇总">
        <div class="ledger-head">
          <div class="ledger-title-group">
            <h2 class="ledger-title">未领信赖奖励</h2>
            <span class="ledger-meta">
              已记录 <b>{{ summary.trustCovered }}</b> / {{ summary.trustTotal }} 组
              <span class="ledger-dot" aria-hidden="true">·</span>
              满档 <b>{{ maxedGroupCount }}</b>
            </span>
          </div>
          <button
            v-if="summary.trustConflicts > 0"
            type="button"
            class="ledger-conflict-pill"
            @click="statusFilter = statusFilter === 'conflict' ? 'all' : 'conflict'"
          >
            <CircleAlert :size="14" aria-hidden="true" />
            <span>待核对 {{ summary.trustConflicts }} 组</span>
          </button>
        </div>

        <div class="ledger-grid">
          <div
            v-for="item in rewardCards"
            :key="item.key"
            class="ledger-cell"
            :class="['is-' + item.slug, { 'is-zero': item.quantity === 0 }]"
          >
            <div class="ledger-icon-wrap" :class="'seal-' + item.slug">
              <img v-if="item.icon" :src="item.icon" alt="" class="ledger-item-img" @load="showItemIcon" @error="hideFailedItemIcon" />
              <span v-else class="ledger-seal-text" aria-hidden="true">{{ item.seal }}</span>
            </div>
            <div class="ledger-cell-info">
              <span class="ledger-cell-name">{{ item.name }}</span>
              <strong class="ledger-cell-num">{{ summary.overflow ? '—' : formatNum(item.quantity) }}</strong>
            </div>
          </div>
        </div>

        <div class="ledger-foot">
          <span v-if="summary.overflow" class="ledger-foot-note" role="alert">奖励合计超出可显示范围</span>
          <template v-else-if="unrecordedGroupCount > 0">
            <span class="ledger-foot-note">
              另有 <b>{{ unrecordedGroupCount }}</b> 组未记录信赖（未知不计入剩余奖励）
            </span>
            <button
              type="button"
              class="ledger-foot-link"
              @click="statusFilter = statusFilter === 'unrecorded' ? 'all' : 'unrecorded'"
            >
              {{ statusFilter === 'unrecorded' ? '查看全部' : '去登记未记录' }}
            </button>
          </template>
          <template v-else-if="allRewardsClaimed">
            <span class="ledger-foot-done">
              <CircleCheck :size="14" aria-hidden="true" />
              全部已收录密探的信赖奖励均已达标
            </span>
          </template>
          <template v-else>
            <span class="ledger-foot-note">
              共享信赖只计一次，待核对与资料待补的记录暂不计入
            </span>
          </template>
        </div>
      </section>
      <div class="rel-toolbar">
        <slot name="toolbar" :result-count="displayedOperators.length" :count-status-matches="countStatusMatches" :reset="resetFilters" />
        <div class="rel-filter-row" role="group" aria-label="信赖状态筛选">
          <button v-for="pill in filterPills" :key="pill.key" type="button" class="rel-filter-pill"
            :class="{ 'is-active': statusFilter === pill.key, 'is-danger': pill.key === 'conflict' }"
            :aria-pressed="statusFilter === pill.key" @click="statusFilter = pill.key">
            {{ pill.label }}<span class="rel-pill-count">{{ pill.count }}</span>
          </button>
        </div>
      </div>
      <div v-if="!displayedOperators.length" class="rel-empty-card is-compact">
        <SearchX :size="24" class="rel-empty-ic" aria-hidden="true" />
        <p class="rel-empty-desc">没有符合当前筛选条件的密探。</p>
        <button type="button" class="rel-cta-ghost" @click="resetFilters">重置筛选</button>
      </div>
      <ul v-else class="rel-card-grid">
        <li v-for="{ operator, trust, rule, progress, status, sharedName, rumors, conflictText, remainingBrief } in displayedOperators"
          :key="operator.id" class="rel-card" :class="'is-' + status">
          <button type="button" class="rel-card-trigger" :disabled="!ready || !!preview"
            :aria-label="'编辑' + operator.name + '的信赖与传闻进度'" aria-haspopup="dialog" @click="edit(operator.id, $event.currentTarget)">
            <span class="rel-avatar" :class="'rarity-r' + (operator.rarity || 3)">
              <img v-if="operator.avatar" v-fade-in="operator.avatar" :src="avatarUrl(operator.avatar)" alt="" loading="lazy" />
              <span v-else class="rel-avatar-ph">{{ operator.name?.slice(0, 1) }}</span>
              <span v-if="profIcon(operator.prof)" class="rel-prof-dot" :title="operator.prof">
                <img :src="profIcon(operator.prof)" alt="" />
              </span>
            </span>
            <span class="rel-card-main">
              <span class="rel-card-top">
                <span class="rel-card-name">{{ operator.name }}</span>
                <span v-if="status === 'conflict'" class="rel-tag is-conflict">待核对</span>
                <span v-else-if="sharedName" class="rel-tag is-shared" :title="'与 ' + sharedName + ' 共享信赖'">
                  <Link2 :size="11" aria-hidden="true" />共享
                </span>
                <span v-else-if="rule?.milestones.length === 15" class="rel-tag is-cap">15档</span>
              </span>
              <span class="rel-card-progress">
                <span class="rel-progress-meta">
                  <span v-if="status === 'conflict'" class="rel-val-conflict">信赖冲突</span>
                  <span v-else-if="status === 'unrecorded'" class="rel-val-unrecorded">未记录</span>
                  <span v-else-if="status === 'maxed'" class="rel-val-max">已满档 · {{ formatNum(rule.max) }}</span>
                  <span v-else class="rel-val-active">
                    信赖 <b>{{ formatNum(trust) }}</b>
                    <small v-if="rule">/ {{ formatNum(rule.max) }}</small>
                  </span>
                  <span v-if="progress.status === 'ready'" class="rel-tier-ratio">{{ progress.level }}/{{ progress.maxLevel }}档</span>
                </span>
                <span class="rel-bar-track" aria-hidden="true">
                  <span class="rel-bar-fill" :class="{ 'is-max': status === 'maxed', 'is-conflict': status === 'conflict' }"
                    :style="{ width: (status === 'conflict' ? 100 : rule?.max ? Math.min(100, Math.round(trust / rule.max * 100)) : 0) + '%' }"></span>
                </span>
              </span>
              <span class="rel-card-bottom">
                <span v-if="status === 'conflict'" class="rel-bottom-text is-danger" :title="conflictText">{{ conflictText }} · 点此核对</span>
                <span v-else-if="status === 'unrecorded'" class="rel-bottom-text is-muted">
                  点击登记信赖<span v-if="rule?.milestones.length">（共 {{ rule.milestones.length }} 档）</span>
                </span>
                <span v-else-if="status === 'maxed'" class="rel-bottom-text is-done">已收录信赖奖励全部达标</span>
                <span v-else class="rel-bottom-text" :title="remainingBrief">{{ remainingBrief }}</span>
                <span v-if="rumors != null" class="rel-rumor-chip">传闻 {{ formatNum(rumors) }}</span>
              </span>
            </span>
          </button>
          <button type="button" class="rel-fav-btn" :class="{ 'is-on': favoriteIds.has(operator.id) }"
            :aria-busy="favoriteBusyIds.has(operator.id)" :aria-pressed="favoriteIds.has(operator.id)"
            :aria-label="(favoriteIds.has(operator.id) ? '取消特别关注' : '特别关注') + operator.name"
            :disabled="favoriteLoading || favoriteBusyIds.has(operator.id)" @click.stop="$emit('favorite', operator)">
            <Star :size="15" :fill="favoriteIds.has(operator.id) ? 'currentColor' : 'none'" aria-hidden="true" />
          </button>
        </li>
      </ul>
    </template>
    <template v-if="data && catalog">
      <OperatorRelationshipDialog v-if="editing" :key="scope.key + editing" :operator="operatorMap[editing] || { id: editing, name: editing }"
        :draft="draft" :baseline="baseline" :trust-rule="domain(editing, 'trust')" :rumor-rule="domain(editing, 'rumors')"
        :saving="saving" :ready="ready" :dirty="dirty" :error="localError || error"
        :shared-name="sharedNames[editing] || ''"
        :conflict="trustState(editing).conflict" :conflict-sources="namedSources(trustState(editing).sources)" :resolve-trust="resolveTrust"
        @trust="draft.trust = $event" @rumors="draft.rumors = $event" @resolve="resolveTrust = $event" @save="saveDraft" @close="cancel" @reload="refresh" />
      <DataExchangeDialog v-model:open="backupOpen" v-model:tab="backupTab" title="信赖与传闻备份" :account-name="accountName" :game="game" :busy="saving" :backdrop-busy="readingFile !== null" :before-close="cancel">
        <template #import>
          <input ref="backupFileInput" type="file" hidden accept="application/json,.json" :disabled="!ready || dirty" @change="readFile" />
          <BackupImportPanel feature="信赖与传闻" :account-name="accountName" :filename="importFilename || (preview ? '粘贴的备份内容' : '')"
            :sources="relationshipImportSources" :done="notice" :disabled="!ready || dirty" @choose="backupFileInput.click()" @again="clearImport">
            <template v-if="preview">
              <BackupImportSummary :counts="[['将修改', preview.changes], ['冲突', preview.conflicts]]">确认后才写入。{{ overwrite ? '冲突项采用备份中的值。' : '冲突项保留当前记录，仅补充未记录项。' }}</BackupImportSummary>
              <BackupImportDetails v-if="preview.changes"><ul>
                <template v-for="(fields, id) in preview.entries" :key="id"><li v-for="(next, kind) in fields" :key="id + kind">{{ operatorMap[id]?.name || id }} · {{ labels[kind] }}：{{ value(id, kind) ?? '未记录' }} → {{ next }}</li></template>
              </ul></BackupImportDetails>
              <ImportMoreOptions summary="冲突时怎么处理">
                <label><input v-model="overwrite" type="checkbox" :disabled="saving || dirty" @change="prepareImport" />使用备份覆盖冲突值（默认保留当前记录）</label>
              </ImportMoreOptions>
            </template>
            <div v-if="(!editing && localError) || error" class="backup-import-actions">
              <p role="alert">{{ localError || error }}</p>
              <button v-if="error && !ready" class="backup-import-text" type="button" :disabled="saving || loading" @click="refresh">重新读取</button>
              <button v-else-if="localError && importText.trim() && !preview" class="backup-import-text" type="button" :disabled="!ready || dirty" @click="prepareImport">重试</button>
            </div>
            <ImportMoreOptions :open="importPasteActive || undefined" @toggle="importPasteActive && ($event.currentTarget.open = true)">
              <label>备份内容<textarea v-model="importText" rows="4" :disabled="saving || dirty" @input="importFromFile = false; importFilename = ''; localError = ''; notice = ''; preview = null; fileSequence++" /></label>
              <button class="btn ghost" type="button" :disabled="!ready || dirty || !importText.trim()" @click="prepareImport">核对内容</button>
              <ImportGuide :sources="relationshipImportSources" detail />
            </ImportMoreOptions>
          </BackupImportPanel>
        </template>
        <template #import-footer><button v-if="preview && !notice" class="btn primary" type="button" :disabled="!ready || !preview.changes" @click="restore">{{ saving ? '恢复中…' : '确认导入 ' + preview.changes + ' 条' }}</button></template>
        <template #export>
          <BackupExportPanel title="信赖与传闻备份" contents="信赖与传闻记录" :notice="exportNotice">
            <template #feedback>
              <p v-if="error || localError" role="alert">{{ localError || error }}</p>
            </template>
          </BackupExportPanel>
        </template>
        <template #export-footer><button class="btn primary" type="button" :disabled="!ready" @click="download">下载备份</button></template>
      </DataExchangeDialog>
    </template>
  </section>
</template>
<script setup>
import { hideFailedItemIcon, itemIconUrl, itemName, showItemIcon } from '../../store/itemCatalog.js'
import { computed, ref, watch } from 'vue'
import { CircleAlert, CircleCheck, Link2, SearchX, Star } from '@lucide/vue'
import { avatarUrl } from '../../api/request.js'
import OperatorRelationshipDialog from '../../components/operator/OperatorRelationshipDialog.vue'
import { operatorImageFade as vFadeIn } from '../../utils/operatorImageFade.js'
import DataExchangeDialog from '../../components/DataExchangeDialog.vue'
import ImportGuide from '../../components/ImportGuide.vue'
import ImportMoreOptions from '../../components/ImportMoreOptions.vue'
import { downloadBlob } from '../../utils/downloadFile.js'
import { backupDownloadNotice, backupFilename, unwrapFullBackup } from '../../utils/backupFile.js'
import BackupExportPanel from '../../components/BackupExportPanel.vue'
import BackupImportPanel from '../../components/BackupImportPanel.vue'
import BackupImportSummary from '../../components/BackupImportSummary.vue'
import BackupImportDetails from '../../components/BackupImportDetails.vue'
import { useOperatorRelationships } from '../../composables/useOperatorRelationships.js'
import { useUnsavedChanges } from '../../utils/useUnsavedChanges.js'
import { RELATIONSHIP_KINDS, RELATIONSHIP_BACKUP_LIMIT, relationshipRewardTotals, relationshipProgress, relationshipSummary, relationshipOwner, relationshipTrustState, relationshipValue, parseRelationshipValue, makeRelationshipBackup, readRelationshipBackup, previewRelationshipImport } from '../../utils/operatorRelationships.js'
const sortBy = defineModel('sortBy', { type: String, default: 'default' })
const props = defineProps({ accountId: String, accountName: String, game: String, userId: String, loggedIn: Boolean, entryHref: { type: [String, Object], default: '/operator/quick' }, profIcon: { type: Function, default: () => '' }, favoriteIds: { type: Set, default: () => new Set() }, favoriteBusyIds: { type: Set, default: () => new Set() }, favoriteLoading: Boolean, favoriteError: String, ownedLoading: Boolean, ownedOperators: Array, operators: { type: Array, default: () => [] }, allOperators: { type: Array, default: () => [] } })
const emit = defineEmits(['favorite', 'resetFilters'])
const scope = computed(() => ({ key: JSON.stringify([props.userId, props.loggedIn, props.accountId, props.game]), accountId: props.accountId, game: props.game, enabled: !!props.loggedIn && !!props.accountId }))
const { data, catalog, loading, saving, error, ready, reload, save } = useOperatorRelationships(scope)
const showLoadingSkeleton = computed(() => scope.value.enabled && (props.ownedLoading || (loading.value && !(data.value && catalog.value))) && !error.value && !localError.value)
const rules = computed(() => catalog.value?.operators || {}), records = computed(() => data.value?.entries || {})
const operatorMap = computed(() => Object.fromEntries(props.allOperators.map(item => [item.id, item])))
const labels = { trust: '信赖值', rumors: '传闻数量' }
const editing = ref(''), draft = ref({ trust: '', rumors: '' }), baseline = ref({ trust: '', rumors: '' })
const localError = ref(''), notice = ref(''), importText = ref(''), importFilename = ref(''), overwrite = ref(false), preview = ref(null)
const relationshipImportSources = [
  { title: '本站信赖与传闻备份', from: '在「更多 → 信赖与传闻备份」的导出页签下载的完整备份。' },
]
const backupFileInput = ref(null), importFromFile = ref(false)
const importPasteActive = computed(() => !importFromFile.value && !!importText.value.trim())
const resolveTrust = ref(false)
const backupOpen = ref(false), backupTab = ref('import')
const exportNotice = ref('')
watch(backupOpen, open => { if (open) backupTab.value = 'import'; else exportNotice.value = '' })
async function openBackup() {
  if (!ready.value || !await beforeLeave()) return false
  backupTab.value = 'import'
  backupOpen.value = true
  return true
}
const dirty = computed(() => !!editing.value && (resolveTrust.value || RELATIONSHIP_KINDS.some(kind => draft.value[kind] !== baseline.value[kind])))
const hasUnsaved = computed(() => dirty.value || !!importText.value.trim() || saving.value)
const confirmDiscard = useUnsavedChanges(hasUnsaved, '信赖与传闻草稿')
const value = (id, kind) => relationshipValue(id, kind, records.value, rules.value)
const trustState = id => relationshipTrustState(id, records.value, rules.value)
const namedSources = sources => sources.map(source => ({ ...source, name: operatorMap.value[source.id]?.name || source.id }))
const owner = id => relationshipOwner(id, 'trust', rules.value)
const domain = (id, kind) => rules.value[relationshipOwner(id, kind, rules.value)]?.[kind]
const formatNum = number => number.toLocaleString('zh-CN')
const rewardItems = [
  { slug: 'baijinbi' },
  { slug: 'yinfu_yi', name: '阴符·异', seal: '异' },
  { slug: 'yinfu', name: '阴符', seal: '符' },
  { slug: 'bingshucanjuan' },
]
const ownedOperators = computed(() => props.ownedOperators ?? props.operators)
const summary = computed(() => relationshipSummary(ownedOperators.value, records.value, rules.value))
const rewardCards = computed(() => {
  const quantities = new Map(summary.value.rewards.map(item => [item.item_key, item.quantity]))
  return rewardItems.map(item => ({ ...item,
    ...(item.seal ? {} : { name: itemName(item.slug), icon: itemIconUrl(item.slug) }),
    quantity: quantities.get('item:' + item.slug) ?? 0 }))
})

const sharedNames = computed(() => {
  const groups = new Map()
  for (const operator of props.allOperators) {
    const group = owner(operator.id)
    if (!groups.has(group)) groups.set(group, [])
    groups.get(group).push(operator)
  }
  return Object.fromEntries(props.allOperators.map(operator => [
    operator.id, groups.get(owner(operator.id)).filter(member => member.id !== operator.id).map(member => member.name).join('、'),
  ]))
})

const operatorStates = computed(() => new Map(ownedOperators.value.map(operator => {
  const { value: trust, conflict, sources } = trustState(operator.id)
  const rule = domain(operator.id, 'trust')
  const progress = relationshipProgress(trust, rule)
  const status = conflict ? 'conflict' : trust == null ? 'unrecorded' : progress.status === 'ready' && !progress.next ? 'maxed' : 'active'
  const totals = relationshipRewardTotals(progress)
  const byKey = new Map(totals.map(item => [item.item_key, item]))
  const priority = rewardItems.slice(0, 3).map(item => byKey.get('item:' + item.slug)).filter(Boolean)
  const shown = priority.length ? priority : totals
  return [operator.id, {
    operator, trust, rule, progress, status,
    sharedName: sharedNames.value[operator.id],
    rumors: records.value[operator.id]?.rumors ?? null,
    conflictText: conflict ? namedSources(sources).map(source => source.name + ' ' + formatNum(source.value)).join(' / ') : '',
    coins: byKey.get('item:baijinbi')?.quantity ?? 0,
    remainingBrief: shown.length ? '剩 ' + shown.map(item => item.name + '×' + formatNum(item.quantity)).join(' · ')
      : progress.status === 'invalid' ? '记录超过上限，请核对' : '奖励资料待补',
  }]
})))
const groupStates = computed(() => [...new Map([...operatorStates.value.values()].map(state => [owner(state.operator.id), state.status])).values()])
const unrecordedGroupCount = computed(() => groupStates.value.filter(status => status === 'unrecorded').length)
const maxedGroupCount = computed(() => groupStates.value.filter(status => status === 'maxed').length)
const allRewardsClaimed = computed(() => summary.value.trustTotal > 0 && maxedGroupCount.value === summary.value.trustTotal)

const statusFilter = ref('all')
const candidates = computed(() => props.operators.map(operator => operatorStates.value.get(operator.id)).filter(Boolean))
const filterPills = computed(() => {
  const counts = { all: candidates.value.length, active: 0, unrecorded: 0, maxed: 0, conflict: 0 }
  for (const state of candidates.value) counts[state.status]++
  return [['all', '全部'], ['active', '未满档'], ['unrecorded', '未记录'], ['maxed', '已满档'], ['conflict', '待核对']]
    .filter(([key]) => key !== 'conflict' || summary.value.trustConflicts)
    .map(([key, label]) => ({ key, label, count: counts[key] }))
})
function countStatusMatches(entries) {
  return statusFilter.value === 'all' ? entries.length : entries.filter(entry => operatorStates.value.get(entry.id)?.status === statusFilter.value).length
}
const displayedOperators = computed(() => {
  const list = candidates.value.filter(state => statusFilter.value === 'all' || state.status === statusFilter.value)
  if (sortBy.value === 'coins-desc') return list.sort((a, b) => b.coins - a.coins)
  if (sortBy.value === 'trust-desc') return list.sort((a, b) => (b.trust ?? -1) - (a.trust ?? -1))
  if (sortBy.value === 'trust-asc') return list.sort((a, b) => (a.trust ?? Infinity) - (b.trust ?? Infinity))
  return list
})
watch(() => summary.value.trustConflicts, conflicts => {
  if (!conflicts && statusFilter.value === 'conflict') statusFilter.value = 'all'
})
function resetFilters() {
  statusFilter.value = 'all'
  sortBy.value = 'default'
  emit('resetFilters')
}

async function beforeLeave() {
  if (saving.value) return false
  const key = scope.value.key
  if (!await confirmDiscard() || key !== scope.value.key || saving.value) return false
  clearImport(); backupOpen.value = false; editing.value = ''; resolveTrust.value = false; return true
}
async function edit(id, trigger) {
  if (!ready.value || !await beforeLeave()) return
  trigger.focus({ preventScroll: true })
  editing.value = id; localError.value = ''; notice.value = ''
  draft.value = Object.fromEntries(RELATIONSHIP_KINDS.map(kind => [kind, value(id, kind) == null ? '' : String(value(id, kind))]))
  baseline.value = { ...draft.value }
}
async function cancel() { if (!await beforeLeave()) return false; localError.value = ''; return true }
async function saveDraft() {
  localError.value = ''; notice.value = ''
  const key = scope.value.key, id = editing.value, patch = {}
  try {
    for (const kind of RELATIONSHIP_KINDS) if (draft.value[kind] !== baseline.value[kind] || (kind === 'trust' && resolveTrust.value)) {
      if (kind === 'trust' && trustState(id).conflict && !resolveTrust.value) throw new Error('请先勾选已核对，再统一共享信赖值')
      patch[kind] = parseRelationshipValue(draft.value[kind])
      if (patch[kind] != null && domain(id, kind) && patch[kind] > domain(id, kind).max) throw new Error(labels[kind] + '超过已核准上限')
    }
    if (!Object.keys(patch).length) return
    if (await save({ [id]: patch }) && key === scope.value.key) { editing.value = ''; resolveTrust.value = false; preview.value = null }
  } catch (err) { if (key === scope.value.key) localError.value = err.message }
}
async function refresh() { if (await beforeLeave()) { localError.value = ''; notice.value = ''; await reload() } }
function download() {
  if (!ready.value) return
  localError.value = ''; exportNotice.value = ''
  try {
    const document = makeRelationshipBackup(props.game, records.value)
    const filename = backupFilename('信赖与传闻', props.accountName, props.game)
    downloadBlob(new Blob([JSON.stringify(document, null, 2)], { type: 'application/json;charset=utf-8' }), filename)
    exportNotice.value = backupDownloadNotice(filename)
  } catch (err) { localError.value = err.message }
}
let fileSequence = 0
const readingFile = ref(null)
function clearImport() {
  readingFile.value = null
  fileSequence++; importText.value = ''; importFilename.value = ''; importFromFile.value = false
  preview.value = null; localError.value = ''; notice.value = ''; overwrite.value = false
}
function readFile(event) {
  const file = event.target.files?.[0]
  event.target.value = ''
  return readBackupFile(file)
}
async function readBackupFile(input) {
  if (!input) return
  clearImport()
  const key = scope.value.key, sequence = fileSequence
  importFilename.value = input.name
  readingFile.value = sequence
  try {
    const file = await unwrapFullBackup(input, 'relationships')
    if (key !== scope.value.key || sequence !== fileSequence) return
    if (file.size > RELATIONSHIP_BACKUP_LIMIT) throw new Error('备份不能超过 1 MiB')
    const text = await file.text()
    if (key !== scope.value.key || sequence !== fileSequence) return
    importText.value = text
    importFromFile.value = true
    if (!text.trim()) throw new Error('备份文件没有内容，请重新选择。')
    prepareImport()
  } catch (err) { if (key === scope.value.key && sequence === fileSequence) localError.value = err.message }
  finally { if (readingFile.value === sequence) readingFile.value = null }
}
function prepareImport() {
  if (!ready.value || dirty.value || !importText.value.trim()) return
  localError.value = ''; notice.value = ''; preview.value = null
  try {
    const incoming = readRelationshipBackup(importText.value, props.game, props.allOperators)
    preview.value = { ...previewRelationshipImport(incoming, records.value, rules.value, overwrite.value), key: scope.value.key, revision: data.value.revision }
  } catch (err) { localError.value = err.message }
}
async function restore() {
  const pending = preview.value
  if (!pending || pending.key !== scope.value.key || pending.revision !== data.value?.revision) { preview.value = null; localError.value = '档案已变化，请重试预览。'; return }
  if (await save(pending.entries, pending.revision) && pending.key === scope.value.key) { importText.value = ''; preview.value = null; notice.value = `已更新 ${pending.changes} 个进度值。` }
}
watch(() => scope.value.key, () => {
  clearImport(); backupOpen.value = false; editing.value = ''; resolveTrust.value = false
  draft.value = { trust: '', rumors: '' }; baseline.value = { ...draft.value }
  statusFilter.value = 'all'
}, { flush: 'sync' })
async function restoreBackup(file, confirmOpened) {
  if (await openBackup() && confirmOpened()) await readBackupFile(file)
}
defineExpose({ beforeLeave, saving, openBackup, restoreBackup, ready })
</script>
<style scoped src="./operatorRelationshipsMobile.css"></style>
