<template>
  <DataExchangeDialog :open="open" v-model:tab="tab" :account-name="accountName" :game="game" :busy="loading || committing || exporting" :before-close="closeDialog"
    :backdrop-dirty="!!(pastedText || filename)" :backdrop-busy="readingFile !== null || !!submittedIntent" :confirm-backdrop-discard="confirmBackdropDiscard" @update:open="emit('update:open', $event)">
    <template #import>
      <input ref="fileInput" class="file-input" type="file" aria-label="选择招募记录 JSON" accept=".json,application/json"
        :disabled="!canImport || loading || committing || !!submittedIntent" @change="selectFile">
      <div ref="importContent" tabindex="-1">
        <BackupImportPanel ref="importButton" feature="招募" :account-name="accountName" :filename="filename" :source-name="documentData?.source_account?.name"
          :sources="importSources" :done="importSuccess" :disabled="!canImport || loading || committing || !!submittedIntent"
          @choose="fileInput.value = ''; fileInput.click()" @again="restartImport">
          <template #intro><p v-if="readOnly" class="backup-import-hint">当前账号暂不能导入，仍可导出。</p></template>
          <p v-if="loading && !committing" role="status">正在核对文件中的招募记录…</p>
          <template v-if="!pasteMode && !success">
            <div v-if="preview" class="preview recruitment-import-preview">
              <BackupImportSummary :counts="[['新增记录', eventCount], ['已有记录', duplicateEvents], ['冲突或跳过', preview.stats.conflicts + preview.stats.skipped]]">确认导入后才会写入当前账号，请先核对抽数和档案变化。</BackupImportSummary>
              <p class="total-change">已知累计抽数 <span>{{ preview.current_known_total }} <span aria-label="变为">→</span> <strong>{{ preview.candidate_known_total }}</strong> 抽</span></p>
              <p v-if="otherCount" class="backup-import-hint">另有 {{ otherCount }} 项批次或档案信息将导入。</p>
              <p v-if="!preview.stats.added && !preview.stats.conflicts && !preview.stats.skipped" class="backup-import-hint">这些记录已在档案中，无需再次导入。</p>
              <ul v-if="preview.risks.length" class="risks"><li v-for="risk in preview.risks" :key="risk">{{ risk }}</li></ul>
              <p v-if="!preview.can_commit" class="error" role="alert">请先处理需要确认的内容。</p>
            </div>
            <div v-if="documentData && (options.confirm_count_change || (recordsOnly && preview?.can_commit === false) || preview?.items.some(item => item.status === 'count_overlap') || (!recordsOnly && options.state_strategy === 'use_backup' && preview?.items.some(item => item.entity_type === 'state' && item.status === 'add')))" class="backup-import-warning">
              <p>{{ !recordsOnly && options.state_strategy === 'use_backup' ? '备份进度将替换现有进度，同时替换心愿密探，请核对抽数与选择变化。' : '请核对上方抽数和下方明细，确认每一段抽卡只计一次。' }}</p>
              <label class="check"><input v-model="options.confirm_count_change" type="checkbox" :disabled="!canImport || loading || committing || !!submittedIntent">{{ !recordsOnly && options.state_strategy === 'use_backup' ? '我已核对，确认使用备份进度、心愿及本次抽数变化' : '我已核对，确认这些记录不会重复计数' }}</label>
            </div>
            <BackupImportDetails v-if="preview">
              <ol class="preview-items"><li v-for="item in visibleItems" :key="item.entity_type + ':' + item.id"><div><strong>{{ itemName(item) }}</strong><span>{{ statusLabel(item.status) }}</span></div><p v-if="item.status !== 'add' && item.status !== 'duplicate'">{{ item.reason }}</p></li></ol>
              <div v-if="preview.items.length > 50" class="backup-import-actions"><button class="backup-import-text" type="button" :disabled="previewPage === 0" @click="previewPage--">上一页</button><span>{{ previewPage + 1 }} / {{ Math.ceil(preview.items.length / 50) }}</span><button class="backup-import-text" type="button" :disabled="(previewPage + 1) * 50 >= preview.items.length" @click="previewPage++">下一页</button></div>
            </BackupImportDetails>
            <ImportMoreOptions v-if="documentData && !recordsOnly && preview" summary="冲突时怎么处理">
              <label>恢复状态<select v-model="options.state_strategy" :disabled="!canImport || loading || committing || !!submittedIntent"><option value="keep_current">保留当前状态（空档案使用备份状态）</option><option value="use_backup">使用备份中的进度、基准与心愿</option></select></label>
            </ImportMoreOptions>
            <div v-if="submittedIntent?.status === 'retry'" class="backup-import-actions" role="status"><p>正在等待确认导入结果，请查询本次结果，无需重新上传。</p><button class="backup-import-text" type="button" :disabled="!canImport || committing" @click="retryCommit">{{ committing ? '正在确认结果…' : '重试上次导入' }}</button></div>
          </template>
          <div v-if="(tab === 'import' && error) || expired" class="backup-import-actions">
            <p v-if="error" ref="errorPanel" class="error" role="alert" tabindex="-1">{{ error }}</p>
            <p v-else role="status">预览已过期，请重试后确认。</p>
            <button v-if="documentData && !submittedIntent && (!preview || expired)" class="backup-import-text" type="button" :disabled="!canImport || loading || committing" @click="generatePreview">重试</button>
          </div>
          <p v-if="notice && !success" class="action-feedback" role="status">{{ notice }}</p>
          <ImportMoreOptions :open="pasteHelpActive || undefined" @toggle="pasteHelpActive && ($event.currentTarget.open = true)">
            <div class="backup-import-actions">
              <button class="btn ghost" type="button" :aria-pressed="pasteMode" :disabled="!canImport || loading || committing || !!submittedIntent" @click="editPaste">粘贴内容</button>
              <button v-if="pastedText && !pasteMode && !submittedIntent" class="backup-import-text" type="button" :disabled="loading || committing" @click="editPaste">修改粘贴内容</button>
            </div>
            <form v-if="pasteMode" id="recruitment-paste-form" @submit.prevent="previewPaste">
              <label for="recruitment-paste-input">备份内容</label>
              <p id="recruitment-paste-hint">请粘贴 AI 返回的完整内容。</p>
              <textarea id="recruitment-paste-input" ref="pasteInput" v-model="pastedText" class="paste-input" aria-describedby="recruitment-paste-hint" :disabled="loading || committing" spellcheck="false" autocomplete="off" placeholder="在这里粘贴备份内容" />
              <button class="btn ghost" type="submit" :disabled="!canImport || !pastedText.trim() || loading || committing || !!submittedIntent">{{ loading ? '正在核对…' : '核对内容' }}</button>
            </form>
            <button class="backup-import-text" type="button" :disabled="!game || guideLoading" @click="downloadGuide">{{ guideLoading ? '正在获取规范…' : '获取 AI 导入规范' }}</button>
            <ImportGuide :sources="importSources" detail />
          </ImportMoreOptions>
        </BackupImportPanel>
      </div>
    </template>
    <template #import-footer><button v-if="!pasteMode && !success && preview" class="primary" type="button" :disabled="!canImport || !preview.can_commit || !preview.stats.added || expired || loading || committing || !!submittedIntent" @click="commit">{{ committing ? '正在导入…' : '确认导入 ' + (eventCount || preview.stats.added) + ' 条' }}</button></template>
    <template #export>
      <BackupExportPanel title="招募备份" contents="抽卡记录和进度" :notice="exportNotice">
        <template #feedback>
          <p v-if="tab === 'export' && error" ref="errorPanel" class="error" role="alert" tabindex="-1">{{ error }}</p>
        </template>
        <ImportMoreOptions summary="更多下载方式">
          <div>
            <button class="btn ghost" type="button" :disabled="!canExport || exporting || loading || committing" @click="exportFile('csv')">下载记录表格</button>
            <small>用 Excel 查看，不能用来恢复</small>
          </div>
        </ImportMoreOptions>
      </BackupExportPanel>
    </template>
    <template #export-footer><button class="primary" type="button" :disabled="!canExport || exporting || loading || committing" @click="exportFile('json')">{{ exporting ? '正在下载…' : '下载备份' }}</button></template>
  </DataExchangeDialog>
</template>

<script setup>
import { createRecruitmentId } from './createRecruitmentId.js'
import DataExchangeDialog from '../../components/DataExchangeDialog.vue'
import ImportGuide from '../../components/ImportGuide.vue'
import ImportMoreOptions from '../../components/ImportMoreOptions.vue'
import { computed, nextTick, onScopeDispose, reactive, ref, watch } from 'vue'
import { commitRecruitmentImport, exportRecruitment, previewRecruitmentImport, getRecruitmentCatalog } from '../../api/recruitment.js'
import { getOperatorCatalog } from '../../api/operator.js'
import { RECORD_IMPORT_SCHEMA, recruitmentImportGuide } from './recruitmentImportGuide.js'
import { usePendingBackupRestore } from '../../utils/pendingBackupRestore.js'
import { dialog } from '../../utils/dialog.js'
import { downloadFile, MAX_IMPORT_BYTES, recruitmentCsv } from './rules.js'
import { backupDownloadNotice, backupFilename, unwrapFullBackup } from '../../utils/backupFile.js'
import BackupExportPanel from '../../components/BackupExportPanel.vue'
import BackupImportPanel from '../../components/BackupImportPanel.vue'
import BackupImportSummary from '../../components/BackupImportSummary.vue'
import BackupImportDetails from '../../components/BackupImportDetails.vue'
const props = defineProps({ open: Boolean, accountId: String, accountName: String, identity: String, revision: Number, game: String, readOnly: Boolean, busy: Boolean, contextVersion: Number, requestVersion: Number })
const emit = defineEmits(['committed', 'busy', 'update:open'])
const documentData = ref(null), filename = ref(''), preview = ref(null), previewPage = ref(0), loading = ref(false), exporting = ref(false), committing = ref(false), error = ref(''), notice = ref(''), fileInput = ref(null), errorPanel = ref(null), expired = ref(false)
const readingFile = ref(null)
const pasteMode = ref(false), pastedText = ref(''), pasteInput = ref(null)
const tab = ref('import'), exportNotice = ref(''), importContent = ref(null), importButton = ref(null), success = ref(null)
const importSources = [
  { title: '本站招募备份', from: '在招募页「导入/导出 → 导出」下载完整备份。' },
  { title: 'AI 整理的抽卡记录', from: '把导入规范和抽卡截图或表格一起交给 AI，再选择它生成的备份文件或粘贴内容。' },
]
const pasteHelpActive = computed(() => pasteMode.value || !!pastedText.value.trim())
watch(() => props.open, open => {
  if (!open) { exportNotice.value = ''; return }
  tab.value = 'import'
  if (documentData.value && !preview.value && !submittedIntent.value) void generatePreview()
})
function closeDialog() {
  if (loading.value || committing.value || exporting.value) return false
  if (!submittedIntent.value) { clearPreview(); loading.value = false }
  return true
}
async function confirmBackdropDiscard() {
  const token = capture()
  const discard = await dialog.confirm({
    title: '放弃未保存修改？',
    message: '关闭后需要重新选择文件或粘贴内容。',
    type: 'danger',
    confirmText: '放弃修改',
    cancelText: '继续编辑',
  })
  if (!discard || !matches(token) || !props.open || readingFile.value !== null || loading.value || committing.value || exporting.value || submittedIntent.value) return false
  pasteMode.value = false
  pastedText.value = ''
  documentData.value = null
  filename.value = ''
  error.value = ''
  notice.value = ''
  return true
}
function openPaste() {
  if (!canImport.value || loading.value || committing.value || submittedIntent.value) return
  clearPreview(); documentData.value = null; success.value = null; error.value = ''; notice.value = ''; filename.value = ''
  pasteMode.value = true; tab.value = 'import'; emit('update:open', true)
}
async function editPaste() {
  openPaste()
  await nextTick(); pasteInput.value?.focus()
}
async function previewPaste() {
  if (!canImport.value || loading.value || committing.value || submittedIntent.value || !pastedText.value.trim()) return
  clearPreview(); error.value = ''; documentData.value = null
  const token = capture()
  try {
    await readImport(pastedText.value, '粘贴的 JSON', token, true)
  } catch (failure) { if (matches(token)) await showError(failure.message || '无法读取粘贴内容') }
}
const submittedIntent = ref(null), guideLoading = ref(false)
const recordsOnly = computed(() => documentData.value?.schema === RECORD_IMPORT_SCHEMA)
const options = reactive({ state_strategy: 'keep_current', confirm_count_change: false })
const canExport = computed(() => !!props.identity && !!props.accountId && !props.busy)
const canImport = computed(() => canExport.value && !props.readOnly)
const importSuccess = computed(() => success.value ? [
  `已导入 ${success.value.events} 条招募记录`,
  success.value.other ? `另有 ${success.value.other} 项批次或档案信息` : '',
  success.value.duplicates ? `${success.value.duplicates} 项已有内容未重复添加` : '',
  success.value.skipped ? `跳过 ${success.value.skipped} 项` : '',
].filter(Boolean).join(' · ') : '')
function restartImport() {
  success.value = null; filename.value = ''; notice.value = ''; error.value = ''
}
async function openImport() {
  if (!canImport.value) return
  tab.value = 'import'
  emit('update:open', true)
  await nextTick()
  importButton.value?.focus()
}
defineExpose({ openImport, hasDraft: () => !!documentData.value || !!submittedIntent.value || !!pastedText.value, isBusy: () => committing.value || loading.value || exporting.value })
const deletedEventIds = computed(() => new Set(documentData.value?.events.filter(event => event.deleted_at).map(event => event.event_id) || []))
const eventCount = computed(() => preview.value?.items.filter(item => item.entity_type === 'event' && item.status === 'add' && !deletedEventIds.value.has(item.id)).length || 0)
const duplicateEvents = computed(() => preview.value?.items.filter(item => item.entity_type === 'event' && item.status === 'duplicate').length || 0)
const otherCount = computed(() => (preview.value?.stats.added || 0) - eventCount.value)
const visibleItems = computed(() => preview.value?.items.slice(previewPage.value * 50, (previewPage.value + 1) * 50) || [])
const itemNames = computed(() => {
  const names = new Map(), document = documentData.value
  if (!document) return names
  if (document.schema === RECORD_IMPORT_SCHEMA) return names
  for (const pool of document.pools) names.set('pool:' + pool.pool_id, pool.snapshot.name)
  for (const agent of document.temporary_agents) names.set('agent:' + agent.agent_id, agent.name)
  for (const event of document.events) names.set('event:' + event.event_id, (names.get('pool:' + event.pool_id) || '历史卡池') + ' · ' + event.agent_snapshot.name + (event.deleted_at ? '（删除标记）' : '') + ' · ' + (event.agent_snapshot.rarity === 4 ? '4星计次' : event.pull_span == null ? '抽数未知' : event.pull_span + ' 抽'))
  for (const batch of document.batches) names.set('batch:' + batch.batch_id, '计数批次 · ' + batch.total_pull_count + ' 抽')
  return names
})
let generation = 0, alive = true, expiryTimer = null, requestId = '', binding = null
const capture = () => ({ generation, identity: props.identity, accountId: props.accountId, contextVersion: props.contextVersion, game: props.game })
const sameOwner = token => alive && token.identity === props.identity && token.accountId === props.accountId && token.contextVersion === props.contextVersion && token.game === props.game
const matches = token => sameOwner(token) && token.generation === generation
function clearPreview() { generation++; preview.value = null; binding = null; requestId = ''; expired.value = false; previewPage.value = 0; clearTimeout(expiryTimer) }
watch([() => props.identity, () => props.accountId, () => props.contextVersion, () => props.game], () => {
  exportNotice.value = ''
  readingFile.value = null
  emit('update:open', false); success.value = null; pasteMode.value = false; pastedText.value = ''; clearPreview(); submittedIntent.value = null; documentData.value = null; filename.value = ''; error.value = ''; notice.value = ''; loading.value = false; committing.value = false; exporting.value = false; options.state_strategy = 'keep_current'; options.confirm_count_change = false
  if (fileInput.value) fileInput.value.value = ''
})
watch([() => props.revision, () => props.requestVersion, () => props.readOnly], () => {
  const hadPreview = !!preview.value || loading.value
  clearPreview(); loading.value = false
  if (hadPreview && documentData.value) error.value = '档案已变化，请重试预览。'
})
watch([() => options.state_strategy, () => options.confirm_count_change], async () => {
  clearPreview(); submittedIntent.value = null
  if (props.open && documentData.value && !loading.value) await generatePreview()
})
async function showError(message) { error.value = message; await nextTick(); errorPanel.value?.focus() }
function selectFile(event) {
  return readBackupFile(event.target.files?.[0])
}
async function readBackupFile(input) {
  if (committing.value || submittedIntent.value) return
  clearPreview(); documentData.value = null; notice.value = ''; error.value = ''; success.value = null
  const token = capture()
  if (!input || !canImport.value) return
  filename.value = input.name
  readingFile.value = token.generation
  try {
    const file = await unwrapFullBackup(input, 'recruitment')
    if (!matches(token)) return
    if (file.size > MAX_IMPORT_BYTES) throw new Error('文件超过 5 MiB，请选择完整且符合限制的招募档案备份')
    const text = await file.text()
    if (!matches(token)) return
    pastedText.value = ''; pasteMode.value = false
    await readImport(text, file.name, token)
  } catch (failure) { if (matches(token)) await showError(failure.message || '无法读取此备份') }
  finally { if (readingFile.value === token.generation) readingFile.value = null }
}
usePendingBackupRestore(['recruitment'], () => canImport.value && !loading.value && !exporting.value && !committing.value && !submittedIntent.value, async ({ file }, confirmOpened) => {
  await openImport()
  if (props.open && confirmOpened()) await readBackupFile(file)
})
async function readImport(text, name, token, allowCodeBlock = false) {
  if (new Blob([text]).size > MAX_IMPORT_BYTES) throw new Error('内容超过 5 MiB，请精简后重新导入')
  let content = text.replace(/^\uFEFF/, '').trim()
  if (allowCodeBlock && content.startsWith('```')) {
    const block = content.match(/^```(?:json)?[ \t]*\r?\n([\s\S]*?)\r?\n```$/i)
    if (!block) throw new Error('请只复制一个完整 JSON 代码块，不要包含解释文字或多个代码块')
    content = block[1]
  }
  let data
  try { data = JSON.parse(content) }
  catch { throw new Error('JSON 格式不完整或包含额外文字，请重新复制完整 JSON；不要包含解释、多个 JSON 或省略号') }
  const recordImport = data?.schema === RECORD_IMPORT_SCHEMA
  if (!Array.isArray(data?.events) || (recordImport
    ? data.batches !== undefined && !Array.isArray(data.batches)
    : data?.schema !== 'yuanhub.recruitment.v1' || !Array.isArray(data.batches) || !Array.isArray(data.pools) || !Array.isArray(data.temporary_agents))) throw new Error('请选择符合导入规范的记录 JSON 或完整备份；CSV 和规范说明文件不能直接导入')
  if (data.game !== props.game) throw new Error('文件游戏与当前账号不一致，请切换到对应游戏账号')
  if (data.events.length > 20000) throw new Error('备份超过 20,000 条结果，不能部分导入')
  options.state_strategy = 'keep_current'; options.confirm_count_change = false
  await nextTick()
  if (!sameOwner(token)) return
  documentData.value = data; filename.value = name; pasteMode.value = false
  await nextTick()
  if (!sameOwner(token)) return
  tab.value = 'import'; emit('update:open', true)
  await nextTick(); importContent.value?.focus({ preventScroll: true })
  await generatePreview()
}

async function downloadGuide() {
  if (!props.game || guideLoading.value) return
  const token = capture(); guideLoading.value = true; error.value = ''; notice.value = ''
  try {
    const [catalog, operators] = await Promise.all([
      getRecruitmentCatalog(token.game, { waitForFresh: true }),
      getOperatorCatalog({ waitForFresh: true })
    ])
    if (!sameOwner(token)) return
    const guide = recruitmentImportGuide(token.game, catalog, operators)
    downloadFile(JSON.stringify(guide, null, 2), 'YuanHub-招募档案导入规范-' + token.game + '.json', 'application/json;charset=utf-8')
    notice.value = '已下载导入规范和当前公共目录，请交给 AI 与原始资料一起使用'
  } catch (failure) { if (sameOwner(token)) await showError(failure.message || '获取目录失败，请稍后重试') }
  finally { guideLoading.value = false }
}
async function exportFile(format) {
  if (!canExport.value || exporting.value || loading.value || committing.value) return
  const token = capture(); exporting.value = true; error.value = ''; exportNotice.value = ''
  try {
    const document = await exportRecruitment(token.accountId)
    if (!sameOwner(token)) return
    const filename = backupFilename('招募', props.accountName, token.game, format)
    if (format === 'json') {
      const json = JSON.stringify(document)
      if (new Blob([json]).size > MAX_IMPORT_BYTES || document.events.length > 20000) throw new Error('快照超过可恢复备份的 5 MiB / 20,000 条结果限制，未生成截断文件')
      downloadFile(json, filename, 'application/json;charset=utf-8')
    }
    else downloadFile(recruitmentCsv({ accountId: document.source_account.account_id, accountName: props.accountName, game: document.game, baseline: document.baseline, pools: document.pools, events: document.events, batches: document.batches }), filename, 'text/csv;charset=utf-8')
    exportNotice.value = backupDownloadNotice(filename)
  } catch (failure) { if (sameOwner(token)) await showError(failure.message || '导出失败') }
  finally { if (sameOwner(token)) exporting.value = false }
}
async function generatePreview() {
  if (!canImport.value || !documentData.value || loading.value || committing.value || submittedIntent.value) return
  clearPreview(); const token = capture(), document = documentData.value, selectedOptions = { ...options }, revision = props.revision
  loading.value = true; error.value = ''; notice.value = ''
  try {
    const response = await previewRecruitmentImport({ accountId: token.accountId, document, options: selectedOptions })
    if (!matches(token)) return
    if (response.target_revision !== revision) { emit('committed'); await showError('云端档案已变化，请刷新后重新预览'); return }
    preview.value = response; binding = { token, document, options: selectedOptions, revision, documentHash: response.document_hash, previewToken: response.preview_token }
    requestId = createRecruitmentId()
    const remaining = Date.parse(response.expires_at) - Date.now()
    expired.value = !Number.isFinite(remaining) || remaining <= 0
    if (!expired.value) expiryTimer = setTimeout(() => { expired.value = true }, remaining)
  } catch (failure) { if (matches(token)) await showError(failure.message || '预览失败') }
  finally { if (matches(token)) loading.value = false }
}
async function commit() {
  const approved = binding
  if (!canImport.value || committing.value || expired.value || Date.now() >= Date.parse(preview.value?.expires_at) || !preview.value?.can_commit || !preview.value?.stats.added || !approved || !matches(approved.token) || approved.revision !== props.revision) return
  submittedIntent.value = { ...approved, requestId, status: 'sending', result: { events: eventCount.value, other: otherCount.value, duplicates: preview.value.stats.duplicates, skipped: preview.value.stats.conflicts + preview.value.stats.skipped } }
  return submitIntent()
}
async function retryCommit() {
  if (!canImport.value || committing.value || !submittedIntent.value || !sameOwner(submittedIntent.value.token)) return
  return submitIntent()
}
async function submitIntent() {
  const approved = submittedIntent.value
  approved.status = 'sending'
  committing.value = true; emit('busy', true); error.value = ''; notice.value = ''
  try {
    await commitRecruitmentImport({ accountId: approved.token.accountId, document: approved.document, options: approved.options, previewToken: approved.previewToken, documentHash: approved.documentHash, expectedRevision: approved.revision, requestId: approved.requestId })
    if (!sameOwner(approved.token) || submittedIntent.value !== approved) return
    success.value = approved.result; pastedText.value = ''; pasteMode.value = false; submittedIntent.value = null; clearPreview(); documentData.value = null; filename.value = ''; if (fileInput.value) fileInput.value.value = ''; notice.value = '导入已完成'; emit('committed')
  } catch (failure) {
    if (!sameOwner(approved.token) || submittedIntent.value !== approved) return
    if (failure.status === 409) { submittedIntent.value = null; clearPreview(); emit('committed'); await showError('档案或预览已变化，请重新生成预览后导入') }
    else if (failure.status >= 400 && failure.status < 500 && failure.status !== 408) { submittedIntent.value = null; await showError(failure.message || '导入请求被拒绝') }
    else { approved.status = 'retry'; await showError((failure.message || '网络异常') + '。响应未确认，可重试上次导入。') }
  } finally { if (sameOwner(approved.token)) { committing.value = false; emit('busy', false) } }
}
const statusLabel = status => ({ add: '新增', duplicate: '已有相同内容', conflict: '冲突，保留当前', skip: '跳过', count_overlap: '可能重复计数' })[status] || status
function itemName(item) {
  return item.display_name || itemNames.value.get(item.entity_type + ':' + item.id) || ({ pool: '卡池', agent: '临时密探', event: '绝密记录', batch: '计数批次', state: '基准、进度与当前池' })[item.entity_type]
}
onScopeDispose(() => { alive = false; generation++; clearTimeout(expiryTimer) })
</script>

<style scoped>
.recruitment-import-preview { display: grid; gap: 8px; }
.recruitment-import-preview p { margin: 0; }
button { min-height: var(--control-h); border: 1px solid var(--line); border-radius: 10px; background: var(--surface); color: var(--ink); padding: 7px 16px; font: inherit; cursor: pointer; }
button:disabled { opacity: .5; cursor: not-allowed; }
button.primary { background: var(--tea); color: var(--on-strong); border-color: var(--tea); }
button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.hint { color: var(--ink-60); }
.file-input { display: none; }
.total-change { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 6px; padding: 12px 14px; background: var(--cream); border-radius: 10px; font-variant-numeric: tabular-nums; }
.preview-items { list-style: none; padding: 0; margin: 0 0 12px; }
.preview-items li { padding: 12px 0; border-bottom: 1px solid var(--line); }
.preview-items li > div { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: baseline; gap: 4px 12px; }
.preview-items strong { font-weight: 500; }
.preview-items p { font-size: 13px; margin: 6px 0 0; }
.preview-items span { color: var(--ink-60); font-size: 13px; }
.error, .risks { color: var(--theme-danger-text, var(--rouge)); }
.risks { padding-left: 20px; font-size: 13px; }
.paste-input { display: block; margin-block: 8px; }
</style>
<style scoped src="./recruitmentExchangeDesktop.css"></style>
<style scoped src="./recruitmentExchangeMobile.css"></style>
