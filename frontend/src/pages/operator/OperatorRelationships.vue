<template>
  <section class="relationships" aria-label="信赖与传闻">
    <p v-if="loading" :class="{ 'sr-only': showLoadingSkeleton }" role="status">正在读取信赖与传闻…</p>
    <OperatorSkeleton v-if="showLoadingSkeleton" />
    <p v-if="error || localError" role="alert">{{ localError || error }} <button type="button" :disabled="saving || loading" @click="refresh">重新读取</button></p>
    <p v-if="favoriteError" role="alert">{{ favoriteError }}</p>
    <p v-if="!scope.enabled">请登录并选择游戏账号。</p>
    <template v-if="data && catalog">
      <p v-if="(ownedCount ?? operators.length) === 0" v-show="!showLoadingSkeleton">当前账号没有已拥有密探，<router-link :to="entryHref">去录入密探</router-link>。</p>
      <p v-else-if="!operators.length" v-show="!showLoadingSkeleton">没有符合筛选的密探。</p>
      <div v-show="!showLoadingSkeleton" class="backpack catalog-portrait-grid">
        <ul class="slot-grid relationships-list">
          <li v-for="operator in operators" :key="operator.id" class="slot relationship-card" :class="['rarity-r' + (operator.rarity || 3), { 'is-favorite': favoriteIds.has(operator.id) }]">
            <div class="slot-ic is-agent">
              <img v-if="operator.avatar" v-fade-in="operator.avatar" class="slot-avatar" :src="avatarUrl(operator.avatar)" :alt="operator.name" loading="lazy" />
              <div v-else class="slot-ph"><span class="ph-mono">{{ operator.name?.slice(0, 1) }}</span></div>
              <span v-if="profIcon(operator.prof)" class="prof-badge" role="img" :aria-label="'属性：' + operator.prof"><img :src="profIcon(operator.prof)" alt="" aria-hidden="true" /></span>
              <button type="button" class="favorite-btn relationship-favorite" :class="{ on: favoriteIds.has(operator.id), busy: favoriteBusyIds.has(operator.id) }" :aria-busy="favoriteBusyIds.has(operator.id)" :aria-label="(favoriteIds.has(operator.id) ? '取消特别关注' : '特别关注') + operator.name" :aria-pressed="favoriteIds.has(operator.id)" :disabled="favoriteLoading || favoriteBusyIds.has(operator.id)" @click="$emit('favorite', operator)"><Star :size="16" :fill="favoriteIds.has(operator.id) ? 'currentColor' : 'none'" aria-hidden="true" /></button>
              <span class="slot-count relationship-badge" :class="{ zero: value(operator.id, 'trust') == null }">{{ trustState(operator.id).conflict ? '待核对' : value(operator.id, 'trust') == null ? '未记录' : '信赖 ' + value(operator.id, 'trust') }}</span>
              <button type="button" class="edit-icon-btn relationship-edit" :disabled="!ready || !!preview" :aria-label="'编辑' + operator.name + '的进度'" aria-haspopup="dialog" @click="edit(operator.id)"><Pencil :size="15" aria-hidden="true" /></button>
            </div>
            <span class="slot-name">{{ operator.name }}</span>
            <small v-if="domain(operator.id, 'rumors')" class="relationship-rumors">{{ rumorText(operator.id) }}</small>
            <small v-if="trustState(operator.id).conflict" class="relationship-conflict">历史记录冲突：{{ trustSourcesText(operator.id) }}</small>
          </li>
        </ul>
      </div>
      <OperatorRelationshipDialog v-if="editing" :key="scope.key + editing" :name="operatorMap[editing]?.name || editing"
        :draft="draft" :baseline="baseline" :trust-rule="domain(editing, 'trust')" :rumor-rule="domain(editing, 'rumors')"
        :saving="saving" :ready="ready" :dirty="dirty" :error="localError || error"
        :shared-name="owner(editing) !== editing ? operatorMap[owner(editing)]?.name || owner(editing) : ''"
        :conflict="trustState(editing).conflict" :conflict-sources="trustSourcesText(editing)" :resolve-trust="resolveTrust"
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
import { computed, ref, watch } from 'vue'
import { Pencil, Star } from '@lucide/vue'
import { avatarUrl } from '../../api/request.js'
import OperatorRelationshipDialog from '../../components/operator/OperatorRelationshipDialog.vue'
import OperatorSkeleton from '../../components/operator/OperatorSkeleton.vue'
import { operatorImageFade as vFadeIn } from '../../utils/operatorImageFade.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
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
import { RELATIONSHIP_KINDS, RELATIONSHIP_BACKUP_LIMIT, relationshipOwner, relationshipTrustState, relationshipValue, parseRelationshipValue, makeRelationshipBackup, readRelationshipBackup, previewRelationshipImport } from '../../utils/operatorRelationships.js'
const props = defineProps({ accountId: String, accountName: String, game: String, userId: String, loggedIn: Boolean, entryHref: { type: [String, Object], default: '/operator/quick' }, profIcon: { type: Function, default: () => '' }, favoriteIds: { type: Set, default: () => new Set() }, favoriteBusyIds: { type: Set, default: () => new Set() }, favoriteLoading: Boolean, favoriteError: String, ownedCount: { type: Number, default: null }, operators: { type: Array, default: () => [] }, allOperators: { type: Array, default: () => [] } })
defineEmits(['favorite'])
const { isPhone } = useViewportTier()
const scope = computed(() => ({ key: JSON.stringify([props.userId, props.loggedIn, props.accountId, props.game]), accountId: props.accountId, game: props.game, enabled: !!props.loggedIn && !!props.accountId }))
const { data, catalog, loading, saving, error, ready, reload, save } = useOperatorRelationships(scope)
const showLoadingSkeleton = computed(() => isPhone.value && loading.value && !error.value && !localError.value)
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
const trustSourcesText = id => trustState(id).sources.map(source => (operatorMap.value[source.id]?.name || source.id) + ' ' + source.value).join('、')
const owner = id => relationshipOwner(id, 'trust', rules.value)
const domain = (id, kind) => rules.value[relationshipOwner(id, kind, rules.value)]?.[kind]
const rumorText = id => {
  const count = value(id, 'rumors')
  if (count == null) return '传闻未记录'
  const max = domain(id, 'rumors')?.max
  return '传闻 ' + count + (max != null ? '/' + max : '')
}
async function beforeLeave() {
  if (saving.value) return false
  const key = scope.value.key
  if (!await confirmDiscard() || key !== scope.value.key || saving.value) return false
  clearImport(); backupOpen.value = false; editing.value = ''; resolveTrust.value = false; return true
}
async function edit(id) {
  if (!ready.value || !await beforeLeave()) return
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
}, { flush: 'sync' })
async function restoreBackup(file, confirmOpened) {
  if (await openBackup() && confirmOpened()) await readBackupFile(file)
}
defineExpose({ beforeLeave, saving, openBackup, restoreBackup, ready })
</script>
<style scoped src="./operatorPortraitGrid.css"></style>
<style scoped src="./operatorRelationshipsMobile.css"></style>
