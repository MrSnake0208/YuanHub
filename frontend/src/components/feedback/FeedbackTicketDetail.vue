<template>
  <div class="feedback-ticket-detail" :class="{ 'is-workbench-thread': workflow || player, 'is-player-thread': player }">
    <div v-if="loading && player" class="player-thread-skeleton" role="status">
      <span class="sr-only skeleton-status">正在加载详情…</span>
      <i v-for="i in 3" :key="i" class="skeleton-fill" aria-hidden="true" />
    </div>
    <div v-else-if="loading" class="detail-state" role="status">正在加载详情…</div>
    <div v-else-if="error" class="detail-state error" role="alert">{{ error }}</div>

    <div v-if="showReporter && !workflow" class="detail-reporter">
      <span>提交人</span>
      <strong>{{ item.reporterName || item.reporter?.userName || '未知用户' }}</strong>
      <code>{{ item.reporter?.id || item.reporterUserId || '' }}</code>
    </div>

    <!-- 应用诊断信息：版本与 Build 即使未勾选 consent 也会记录；旧工单没有该字段时不渲染。 -->
    <p v-if="showReporter && !workflow && diagnosticsLine" class="detail-build" :title="diagnosticsTitle">
      {{ diagnosticsLine }}
    </p>

    <component v-if="item.diagnosticReport" :is="workflow || player ? 'details' : 'section'" class="detail-section" aria-label="MaaYuan 诊断摘要">
      <summary v-if="workflow || player"><Stethoscope :size="15" aria-hidden="true" />MaaYuan 百宝箱诊断 · {{ diagnosticLabel(diagnosticOutcomeLabels, item.diagnosticReport.outcome) }} · {{ diagnosticLabel(diagnosticResourceLabels, item.diagnosticReport.resource) || '未提供' }}</summary>
      <h3 v-else>MaaYuan 百宝箱诊断</h3>
      <p class="detail-content detail-diagnostic">{{ diagnosticLabel(diagnosticOutcomeLabels, item.diagnosticReport.outcome) }} · {{ item.diagnosticReport.resourceVersion }}<br />
        资源：{{ diagnosticLabel(diagnosticResourceLabels, item.diagnosticReport.resource) || '未提供' }} · 界面文字：{{ diagnosticLabel(diagnosticUiScriptLabels, item.diagnosticReport.uiScript) || '未提供' }}<br />
        密探：{{ (item.diagnosticReport.operatorIds || []).join('、') || '未识别' }}
      </p>
      <template v-if="item.diagnosticReport.issues?.length">
        <p v-for="(issue, index) in item.diagnosticReport.issues" :key="index" class="detail-content detail-diagnostic">
          {{ diagnosticCodeLabel(issue.code) }} · 阶段：{{ diagnosticLabel(diagnosticStageLabels, issue.stage) }}<br />
          原因：{{ issue.reason ? diagnosticReason(issue.reason).label : '未知（客户端未提供）' }}<br />
          <template v-if="diagnosticReason(issue.reason).hint">排查提示：{{ diagnosticReason(issue.reason).hint }}<br /></template>
          异常类型：{{ issue.errorType || '未提供' }} · 次数：{{ issue.count }}<br />
          密探：{{ (issue.operatorIds || []).join('、') || '未识别' }}
          <template v-if="issue.code === 'identity_unresolved'"><br />
            OCR 读到：{{ (issue.ocrSamples || []).join('、') || '未提供' }}<br />
            候选：{{ (issue.candidateOperatorIds || []).map(candidateOperatorLabel).join('、') || '未提供' }}
          </template>
        </p>
      </template>
      <p v-else class="detail-content detail-diagnostic">
        错误码：{{ (item.diagnosticReport.issueCodes || []).map(diagnosticCodeLabel).join('、') }}
      </p>
    </component>

    <section v-if="(!(workflow || player) || item.content) && !item.messages?.length" class="detail-section" :class="{ 'detail-message is-reporter': workflow || player, 'is-mine': player }">
      <h3>反馈内容</h3>
      <MessageBody :workflow="workflow || player">
        <p class="detail-content">{{ item.content }}</p>
      </MessageBody>
    </section>

    <section v-if="item.messages && item.messages.length" class="detail-section conversation-section">
      <h3 v-if="!workflow && !player">沟通记录 <span>{{ item.messages.length }}</span></h3>
      <template v-for="msg in item.messages" :key="msg.id">
        <div v-if="(workflow || player) && item.firstUnreadMessageId === msg.id" class="fw-new-divider">新消息</div>
        <article class="detail-message" :class="messageClasses(msg)">
          <header>
            <template v-if="workflow">
              <strong>{{ msg.author?.userName || (msg.isAdmin ? '管理员' : item.reporterName || reporterLabel) }}</strong>
              <span class="fw-message-role">{{ msg.isAdmin ? '管理员' : '玩家' }}</span>
            </template>
            <span v-else-if="msg.isAdmin" class="detail-admin-label">
              <ShieldCheck :size="13" aria-hidden="true" />
              <strong>管理员</strong>
            </span>
            <strong v-else>{{ isOwnMessage(msg) ? '我' : reporterLabel }}</strong>
            <time :datetime="msg.createdAt">{{ formatDate(msg.createdAt) }}</time>
          </header>
          <MessageBody :workflow="workflow || player">
            <p v-if="!(workflow || player) || msg.content">{{ msg.content }}</p>
            <div v-if="msg.images && msg.images.length" class="detail-media-grid">
              <button
                v-for="image in msg.images"
                :key="image.id"
                type="button"
                :disabled="!imageReady(msg, image)"
                :aria-label="imageReady(msg, image) ? '查看截图 ' + image.id : undefined"
                aria-haspopup="dialog"
                @click="openLightbox(msg, image, $event.currentTarget)"
              >
                <span v-if="imageFailed(msg, image)" class="detail-media-fallback" role="img" aria-label="反馈附件无法加载">图片暂时无法加载</span>
                <span v-else-if="image.privateStorage && !imageSource(image)" role="status">正在加载截图…</span>
                <img v-else :src="imageSource(image)" :alt="'反馈附件 ' + image.id" loading="lazy" @error="markImageError(msg, image, $event.currentTarget.src)" />
              </button>
            </div>
            <div v-if="msg.files && msg.files.length" class="detail-file-list">
              <div v-for="file in msg.files" :key="file.id" class="detail-file-row">
                <component :is="fileIcon(file)" :size="20" aria-hidden="true" />
                <span class="detail-file-copy">
                  <strong :title="file.name">{{ file.name }}</strong>
                  <small>{{ fileType(file) }} · {{ formatSize(file.size) }}</small>
                  <small v-if="downloadErrors[file.id]" class="detail-file-error" role="alert">{{ downloadErrors[file.id] }}</small>
                </span>
                <button
                  type="button"
                  :disabled="downloadingId === file.id"
                  :aria-label="`下载附件 ${file.name}`"
                  :title="downloadingId === file.id ? '正在下载' : '下载附件'"
                  @click="downloadFile(file)"
                >
                  <LoaderCircle v-if="downloadingId === file.id" :size="17" class="is-spinning" aria-hidden="true" />
                  <Download v-else :size="17" aria-hidden="true" />
                </button>
              </div>
            </div>
          </MessageBody>
        </article>
      </template>
    </section>

    <section
      v-if="!workflow && !player && !loading && (item.status === 'RESOLVED' || item.status === 'DISMISSED')"
      class="detail-closure"
      :class="item.status === 'RESOLVED' ? 'is-resolved' : 'is-dismissed'"
      role="status"
    >
      <CheckCircle2 v-if="item.status === 'RESOLVED'" :size="20" class="detail-closure-icon" aria-hidden="true" />
      <CircleX v-else :size="20" class="detail-closure-icon" aria-hidden="true" />
      <div>
        <strong>{{ item.status === 'RESOLVED' ? '此反馈已处理完成' : '此反馈已关闭' }}</strong>
        <p>
          {{ item.status === 'RESOLVED'
            ? '当前工单已结案，无法继续补充；如仍有问题，请新建一条反馈。'
            : '当前工单已关闭，无法继续补充；如果情况有变化，可以重新提交反馈。' }}
        </p>
        <div v-if="item.handler?.userName" class="detail-closure-meta">
          <span>最近处理</span>
          <strong>{{ item.handler.userName }}</strong>
          <time v-if="item.updatedAt" :datetime="item.updatedAt">{{ formatDate(item.updatedAt) }}</time>
        </div>
      </div>
    </section>

    <div v-if="!loading && !error && $slots.management" class="detail-management-area">
      <slot name="management" :item="item" />
    </div>

    <div v-if="($slots.actions || $slots.composer) && !loading && (item.status === 'OPEN' || showClosedActions)" class="detail-action-area">
      <slot name="actions" :item="item" />
      <slot name="composer" :item="item" />
    </div>
    <ImageLightbox v-model:index="activeImageIndex" :images="lightboxImages" original-link />
  </div>
</template>

<script setup>
import { computed, h, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { CheckCircle2, CircleX, Download, File, FileArchive, FileJson, FileText, LoaderCircle, ShieldCheck, Stethoscope } from '@lucide/vue'
import ImageLightbox from '@/components/ImageLightbox.vue'
import { downloadFeedbackAttachment } from '@/api/feedback.js'
import { discardPrivateImage, getPrivateImage, privateImageSession } from '@/api/privateImageCache.js'
import { downloadBlob } from '@/utils/downloadFile.js'
import { rewriteLegacyMediaUrl } from '@/utils/helpImageUrl.js'
import { formatBuildInfo } from '@/config/buildInfo.js'
import { diagnosticCodeLabel, diagnosticLabel, diagnosticOutcomeLabels, diagnosticReason, diagnosticResourceLabels, diagnosticStageLabels, diagnosticUiScriptLabels } from '@/data/maayuanDiagnostics.js'
import { getOperator } from '@/store/operatorCatalog.js'

const MessageBody = ({ workflow }, { slots }) => {
  const content = slots.default()
  return workflow ? h('div', { class: 'fw-message-bubble' }, content) : content
}
MessageBody.props = { workflow: Boolean }

const props = defineProps({
  item: { type: Object, required: true },
  loading: { type: Boolean, default: false },
  error: { type: String, default: '' },
  workflow: Boolean,
  player: Boolean,
  showReporter: { type: Boolean, default: false },
  showClosedActions: { type: Boolean, default: false },
  reporterLabel: { type: String, default: '我' },
  viewerUserId: { type: String, default: '' },
  viewerActorMode: {
    type: String,
    default: 'REPORTER',
    validator: value => ['REPORTER', 'ADMIN'].includes(value)
  },
  formatDate: { type: Function, required: true }
})

function candidateOperatorLabel(id) {
  const operator = getOperator(id)
  return operator ? `${operator.name}（${id}）` : id
}

function isOwnMessage(message) {
  const authorId = String(message?.author?.id || '').trim()
  const viewerUserId = String(props.viewerUserId || '').trim()
  const senderKind = String(
    message?.senderKind || (message?.isAdmin ? 'ADMIN' : 'REPORTER')
  ).trim().toUpperCase()

  return Boolean(
    authorId &&
    viewerUserId &&
    authorId === viewerUserId &&
    senderKind === props.viewerActorMode
  )
}

function messageClasses(message) {
  if (props.player) return message.isAdmin ? 'is-admin' : 'is-mine'
  if (props.workflow) {
    if (!message.isAdmin) return 'is-reporter'
    return isOwnMessage(message) ? 'is-mine' : 'is-teammate'
  }
  return [message.isAdmin ? 'is-admin' : 'is-reporter', isOwnMessage(message) ? 'is-self' : 'is-other']
}

const failedImages = ref(new Set())
const privateImages = reactive(new Map())
const privateImageIds = computed(() => {
  if (props.error) return new Set()
  return new Set((props.item?.messages || []).flatMap(message =>
    (message.images || []).filter(image => image.privateStorage).map(image => image.id)
  ))
})

function imageSource(image) {
  return image.privateStorage ? privateImages.get(image.id)?.url : rewriteLegacyMediaUrl(image.url)
}

function imageFailed(message, image) {
  return image.privateStorage
    ? Boolean(props.error || privateImages.get(image.id)?.failed)
    : failedImages.value.has(imageKey(message, image))
}

function releasePrivateImages(keep) {
  for (const [id, entry] of privateImages) {
    if (keep?.has(id)) continue
    if (entry.url) URL.revokeObjectURL(entry.url)
    privateImages.delete(id)
  }
}

async function loadPrivateImage(ticketId, mediaId) {
  const entry = reactive({ url: '', failed: false })
  privateImages.set(mediaId, entry)
  try {
    const blob = await getPrivateImage('feedback', ticketId, mediaId, async () =>
      (await downloadFeedbackAttachment(ticketId, mediaId)).blob)
    if (privateImages.get(mediaId) === entry) entry.url = URL.createObjectURL(blob)
  } catch {
    entry.failed = true
  }
}

watch(privateImageSession, () => releasePrivateImages(), { flush: 'sync' })
onBeforeUnmount(() => releasePrivateImages())
watch([() => props.item?.id, privateImageIds, () => props.loading], ([id, ids, loading], [previousId]) => {
  releasePrivateImages(id === previousId ? ids : undefined)
  // 列表可能保留上次的详情，等本次详情请求成功再读取私图缓存。
  if (loading) return
  for (const mediaId of ids) {
    if (!privateImages.has(mediaId)) void loadPrivateImage(id, mediaId)
  }
}, { immediate: true })
const downloadingId = ref('')
const downloadErrors = ref({})
const lightboxImageKey = ref('')
const lightboxImages = computed(() => (props.item.messages || []).flatMap(message =>
  (message.images || []).filter(image => imageReady(message, image))
    .map(image => ({ key: imageKey(message, image), src: imageSource(image), alt: '反馈截图 ' + image.id }))
))
const activeImageIndex = computed({
  get: () => lightboxImages.value.findIndex(image => image.key === lightboxImageKey.value),
  set: index => { lightboxImageKey.value = lightboxImages.value[index]?.key || '' }
})

function imageReady(message, image) {
  return Boolean(imageSource(image)) && !imageFailed(message, image)
}

function openLightbox(message, image, trigger) {
  trigger.focus({ preventScroll: true })
  lightboxImageKey.value = imageKey(message, image)
}

// 只在后端确实返回了产品版本时展示，避免旧工单或缺失字段出现占位版本号。
const diagnosticsLine = computed(() => {
  const info = props.item?.diagnostics
  return info && info.productVersion ? formatBuildInfo(info) : ''
})
const diagnosticsTitle = computed(() => {
  const info = props.item?.diagnostics
  if (!info || !info.buildTime || info.buildTime === 'unknown') return diagnosticsLine.value
  return diagnosticsLine.value + ' · 构建于 ' + info.buildTime
})

function imageKey(message, image) {
  return `${message.id || ''}:${image.id || image.url || ''}`
}

function markImageError(message, image, src) {
  if (!image.privateStorage) {
    failedImages.value.add(imageKey(message, image))
    return
  }
  const entry = privateImages.get(image.id)
  if (entry?.url !== src) return
  discardPrivateImage('feedback', props.item.id, image.id)
  URL.revokeObjectURL(entry.url)
  entry.url = ''
  entry.failed = true
}

function extension(file) {
  return String(file?.name || '').split('.').pop().toLowerCase()
}

function fileIcon(file) {
  return { zip: FileArchive, json: FileJson, txt: FileText, log: FileText }[extension(file)] || File
}

function fileType(file) {
  return extension(file).toUpperCase() || 'FILE'
}

function formatSize(size) {
  const bytes = Number(size || 0)
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MiB`
}

async function downloadFile(file) {
  if (downloadingId.value) return
  downloadingId.value = file.id
  downloadErrors.value = { ...downloadErrors.value, [file.id]: '' }
  try {
    const result = await downloadFeedbackAttachment(props.item.id, file.id)
    downloadBlob(result.blob, file.name || 'attachment')
  } catch (error) {
    downloadErrors.value = {
      ...downloadErrors.value,
      [file.id]: error?.message || '下载失败'
    }
  } finally {
    downloadingId.value = ''
  }
}

watch(() => props.item?.id, () => {
  failedImages.value = new Set()
  downloadingId.value = ''
  downloadErrors.value = {}
  lightboxImageKey.value = ''
})
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.detail-state { color: var(--feedback-text-muted); }
.detail-state.error { color: var(--feedback-danger); }
.detail-reporter { border-bottom: 1px solid var(--feedback-line); }
.detail-reporter span,.detail-reporter code { color: var(--feedback-text-dim); }
.detail-reporter strong { color: var(--feedback-text); }
/* 应用诊断行：低视觉权重，单行显示，不参与对话消息的左右布局。 */
.detail-build { color: var(--feedback-text-dim); }
.detail-section { border-bottom: 1px solid var(--feedback-line); }
.detail-section h3 { color: var(--feedback-text); }
.detail-section h3 span { color: var(--feedback-text-dim); }
.detail-content,.detail-message p { color: var(--feedback-text); }
.detail-diagnostic { overflow-wrap: anywhere; }
.detail-message { background: transparent; }
.detail-message header strong { color: var(--feedback-text); }
.detail-admin-label { color: var(--theme-strong-text, var(--tea)); }
.detail-message.is-admin header strong { color: var(--theme-strong-text, var(--tea)); }
.detail-message header time { color: var(--feedback-text-dim); }
.detail-message > p { border: 1px solid var(--feedback-line); border-radius: 7px; background: var(--surface); }
.detail-message.is-reporter > p { border-color: var(--feedback-line); background: var(--surface); }
.detail-message.is-reporter.is-self > p {
  border-color: color-mix(in srgb, var(--feedback-line-strong) 74%, var(--tea));
  border-right: 2px solid color-mix(in srgb, var(--tea) 58%, var(--feedback-line-strong));
  background: color-mix(in srgb, var(--feedback-panel) 86%, var(--tea) 14%);
}
.detail-message.is-reporter.is-self header > strong { color: var(--theme-strong-text, var(--tea)); }
.detail-message.is-admin > p { border-color: var(--yellow-deep); background: var(--yellow); }
.detail-message.is-admin.is-self > p { border-right: 3px solid var(--tea); }
.detail-message.is-admin.is-other > p { border-left: 3px solid var(--tea); }
.feedback-ticket-detail:not(.is-workbench-thread) .detail-media-grid > button {
  display: block;
  overflow: hidden;
  aspect-ratio: 4 / 3;
  padding: 0;
  border: 1px solid var(--feedback-line);
  border-radius: 6px;
  background: var(--feedback-panel);
  color: var(--feedback-text-muted);
  cursor: zoom-in;
}
.feedback-ticket-detail:not(.is-workbench-thread) .detail-media-grid > button:disabled { cursor: default; }
.detail-media-fallback { color: var(--feedback-text-muted); }
.detail-file-row { border: 1px solid var(--feedback-line); border-radius: 6px; background: var(--feedback-panel); color: var(--feedback-text-muted); }
.detail-file-copy strong { color: var(--feedback-text); }
.detail-file-copy small { color: var(--feedback-text-dim); }
.detail-file-copy .detail-file-error { color: var(--feedback-danger); }
.detail-file-row button { border: 1px solid var(--feedback-line); border-radius: 6px; background: var(--feedback-panel-deep); color: var(--feedback-text); cursor: pointer; }
.detail-file-row button:disabled { opacity: .55; cursor: default; }
.is-spinning { animation: detail-file-spin .8s linear infinite; }
@keyframes detail-file-spin { to { transform: rotate(360deg); } }
.detail-closure { border: 1px solid var(--feedback-line); border-radius: 7px; background: var(--feedback-panel); }
.detail-closure-icon { color: var(--feedback-text-dim); }
.detail-closure.is-resolved .detail-closure-icon { color: var(--feedback-success); }
.detail-closure.is-dismissed .detail-closure-icon { color: var(--feedback-danger); }
.detail-closure > div > strong { color: var(--feedback-text); }
.detail-closure p { color: var(--feedback-text-muted); }
.detail-closure-meta { border-top: 1px solid var(--feedback-line); }
.detail-closure-meta span { color: var(--feedback-text-dim); }
.detail-closure-meta strong { color: var(--feedback-text); }
.detail-closure-meta time { color: var(--feedback-text-dim); }
.detail-action-area { background: var(--theme-surface, rgba(255, 253, 246, .96)); border-top: 1px solid var(--feedback-line); backdrop-filter: blur(10px); }
</style>
<style scoped src="./feedbackTicketDetailDesktop.css"></style>
<style scoped src="./feedbackTicketDetailMobile.css"></style>
<style scoped src="./feedbackTicketDetailWorkflow.css"></style>
