<template>
  <div>
    <IslandSidebar />
    <DraftGuard v-if="guardReady" ref="draftGuard" :dirty="dirty || busy || uploading" />
    <main id="main-content" class="adm-catalog adm-main adm-main-workspace adm-changelog" :class="{ 'adm-show-detail': mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="更新日志管理">
          <template v-if="!loading && !loadError" #context>共 <b>{{ total }}</b> 条</template>
          <template #actions>
            <button class="adm-icon touch-target" type="button" aria-label="刷新日志" title="刷新日志" :disabled="operationLocked" @click="reloadSelected">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <button v-if="canWrite" ref="newTrigger" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新建日志" :disabled="operationLocked" @click="startNew">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新建日志</span>
            </button>
          </template>
        </AdminPageHeader>

        <div class="adm-toolbar">
          <div v-if="entries.length && !loadError" class="adm-changelog-pager" aria-label="日志分页" role="group">
            <button class="adm-btn adm-btn-sm" type="button" :disabled="operationLocked || page <= 1" @click="changePage(page - 1)">上一页</button>
            <span>第 {{ page }} 页</span>
            <button class="adm-btn adm-btn-sm" type="button" :disabled="operationLocked || !hasNext" @click="changePage(page + 1)">下一页</button>
          </div>
          <span class="adm-count" aria-live="polite">显示 <b>{{ loading || loadError ? '—' : entries.length }}</b> / 共 {{ loading || loadError ? '—' : total }}</span>
        </div>

        <div class="adm-split">
          <section class="adm-pane adm-pane-list" aria-label="更新日志条目">
            <div ref="listBody" class="adm-pane-body">
              <p v-if="loading" class="adm-sr-only" role="status">正在加载日志…</p>
              <ul v-if="loading && !entries.length" class="adm-catalog-list" aria-hidden="true">
                <li v-for="n in 6" :key="n" class="adm-catalog-row adm-return-target adm-catalog-skeleton adm-catalog-skeleton-article">
                  <i v-for="line in 3" :key="line" class="skeleton-fill skeleton-line" />
                </li>
              </ul>
              <div v-else-if="loadError" class="adm-empty" role="alert">
                <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ loadError }}</strong>
                <button class="adm-btn adm-btn-sm" type="button" :disabled="operationLocked" @click="reloadSelected">重试</button>
              </div>
              <div v-else-if="!entries.length" class="adm-empty">
                <FileText :size="28" aria-hidden="true" /><strong>暂无更新日志</strong>
              </div>
              <ul v-else class="adm-catalog-list">
                <li v-for="entry in entries" :key="entry.id">
                  <button :id="'adm-changelog-' + entry.id" type="button" class="adm-catalog-row adm-return-target" :aria-pressed="selected?.id === entry.id"
                    :disabled="operationLocked" @click="selectEntry(entry)">
                    <span class="adm-catalog-title">
                      <strong class="adm-trunc" :title="entryTitle(entry)">{{ entryTitle(entry) }}</strong>
                      <span v-if="statusLabel(entry) !== '已发布'" class="adm-badge" :class="statusClass(entry)">{{ statusLabel(entry) }}</span>
                      <span v-if="selected?.id === entry.id && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                    </span>
                    <span class="adm-catalog-meta adm-trunc">
                      <time v-if="entry.updatedAt" :datetime="entry.updatedAt" :title="'更新于 ' + formatTime(entry.updatedAt)">{{ formatTime(entry.updatedAt) }}</time>
                    </span>
                    <span class="adm-mono adm-catalog-meta adm-trunc" :title="entry.id">{{ displayedRevision(entry)?.versionLabel || entry.id }}</span>
                  </button>
                </li>
              </ul>
            </div>
          </section>

          <section class="adm-pane adm-pane-detail adm-detail-fill" aria-label="编辑更新日志" :aria-busy="loading || busy">
            <div v-if="loading && !selected" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
              <i class="skeleton-fill skeleton-title" /><i v-for="n in 5" :key="n" class="skeleton-fill skeleton-control" />
            </div>
            <div v-else-if="!selected" class="adm-empty">
              <FileText :size="28" aria-hidden="true" />
              <strong>{{ loadError ? '暂时无法读取日志' : '暂无可编辑的日志' }}</strong>
              <span v-if="canWrite && !loadError">通过「新建日志」添加第一条。</span>
            </div>
            <template v-else>
              <button ref="backTrigger" class="adm-back" type="button" :disabled="operationLocked" @click="backToList">
                <ArrowLeft :size="18" aria-hidden="true" />返回列表
              </button>
              <header class="adm-pane-head">
                <div class="adm-changelog-heading">
                  <h2>
                    <span class="adm-trunc" :title="form.title">{{ isNew ? '新建日志' : form.title || '未命名日志' }}</span>
                    <span v-if="!isNew" class="adm-badge" :class="statusClass(selected)">{{ statusLabel(selected) }}</span>
                  </h2>
                  <p v-if="!isNew" class="adm-pane-sub adm-trunc">{{ [displayedRevision(selected)?.versionLabel, displayedRevision(selected)?.releaseDate].filter(Boolean).join(' · ') }}</p>
                </div>
                <div v-if="reviewable || canWithdraw || canStartRevision" ref="menuAnchor" class="adm-pane-tools adm-pop-anchor"
                  @focusout="closeMenuOnBlur" @keydown.esc.stop.prevent="closeMenu(true)">
                  <button ref="menuTrigger" class="adm-icon touch-target" type="button" aria-label="更多日志操作" title="更多日志操作"
                    aria-controls="adm-changelog-menu" :aria-expanded="menuOpen" :disabled="operationLocked || !!conflict" @click="menuOpen = !menuOpen">
                    <Ellipsis :size="16" aria-hidden="true" />
                  </button>
                  <div v-if="menuOpen" id="adm-changelog-menu" class="adm-pop">
                    <button v-if="canStartRevision" type="button" @click="closeMenu(true); saveDraft()"><FilePenLine :size="15" aria-hidden="true" />建立修订草稿</button>
                    <button v-if="reviewable" type="button" @click="closeMenu(true); reject()"><Undo2 :size="15" aria-hidden="true" />退回</button>
                    <button v-if="canWithdraw" type="button" class="adm-changelog-danger" @click="closeMenu(true); withdraw()">
                      <Archive :size="15" aria-hidden="true" />撤回公开版本
                    </button>
                  </div>
                </div>
              </header>

              <div v-if="conflict || actionError" class="adm-alert adm-changelog-feedback" role="alert">
                <TriangleAlert :size="16" aria-hidden="true" />
                <span v-if="conflict">服务器版本{{ conflict.version > 0 ? '为 r' + conflict.version : '未知' }}，本地基于 r{{ selected.version }}。本地内容已保留。</span>
                <span v-else>{{ actionError }}</span>
                <button v-if="conflict" type="button" class="adm-btn adm-btn-sm" :disabled="operationLocked" @click="reloadSelected">读取最新</button>
              </div>
              <div v-if="loadError && mobileDetail" class="adm-alert adm-changelog-feedback adm-changelog-mobile-error" role="alert">{{ loadError }}</div>

              <div ref="editorBody" class="adm-pane-body">
                <div class="adm-form" :class="{ 'adm-form-busy': busy }">
                  <p v-if="working?.rejectionReason" class="adm-changelog-notice" role="status">退回原因：{{ working.rejectionReason }}</p>
                  <fieldset class="adm-fieldset" :disabled="!editable">
                    <legend>日志信息</legend>
                    <div class="adm-grid-2 adm-changelog-fields">
                      <label class="adm-field"><span>标题</span><input v-model="form.title" maxlength="120" required /></label>
                      <label class="adm-field"><span>版本标签</span><input v-model="form.versionLabel" maxlength="40" required placeholder="例如 v1.6.0" /></label>
                      <label class="adm-field">
                        <span>日期（北京时间）</span>
                        <input v-model="form.releaseDate" type="date" :max="today" required @focus="refreshToday" />
                      </label>
                      <div class="adm-changelog-notify">
                        <label><input v-model="form.notify" type="checkbox" aria-describedby="changelog-notify-help" />在今日一览提醒玩家</label>
                        <small id="changelog-notify-help">关闭后只出现在更新日志页</small>
                      </div>
                    </div>
                  </fieldset>

                  <div class="adm-changelog-editor">
                    <div class="adm-changelog-editor-head">
                      <div><strong>正文</strong> <small>{{ editable ? '所见即所得编辑' : '只读' }}</small></div>
                      <button type="button" class="adm-btn adm-btn-sm" :aria-pressed="preview" @click="preview = !preview">{{ preview ? '返回正文' : '预览' }}</button>
                    </div>
                  <div v-if="editable && editor && !preview" class="adm-changelog-toolbar" role="toolbar" aria-label="正文格式工具栏">
                    <button type="button" :aria-pressed="editor.isActive('paragraph')" aria-label="正文段落" @click="editor.chain().focus().setParagraph().run()">正文</button>
                    <button type="button" :aria-pressed="editor.isActive('heading', { level: 2 })" aria-label="二级标题" @click="editor.chain().focus().toggleHeading({ level: 2 }).run()">H2</button>
                    <button type="button" :aria-pressed="editor.isActive('heading', { level: 3 })" aria-label="三级标题" @click="editor.chain().focus().toggleHeading({ level: 3 }).run()">H3</button>
                    <button type="button" :aria-pressed="editor.isActive('bold')" aria-label="粗体" @click="editor.chain().focus().toggleBold().run()"><b>B</b></button>
                    <button type="button" :aria-pressed="editor.isActive('italic')" aria-label="斜体" @click="editor.chain().focus().toggleItalic().run()"><i>I</i></button>
                    <button type="button" :aria-pressed="editor.isActive('bulletList')" aria-label="无序列表" title="无序列表" @click="editor.chain().focus().toggleBulletList().run()"><List :size="15" aria-hidden="true" /></button>
                    <button type="button" :aria-pressed="editor.isActive('orderedList')" aria-label="有序列表" title="有序列表" @click="editor.chain().focus().toggleOrderedList().run()"><ListOrdered :size="15" aria-hidden="true" /></button>
                    <button type="button" :aria-pressed="editor.isActive('blockquote')" aria-label="引用" @click="editor.chain().focus().toggleBlockquote().run()">引用</button>
                    <button type="button" :aria-pressed="editor.isActive('link')" aria-label="设置链接" @click="setLink">链接</button>
                    <button type="button" aria-label="上传并插入图片" :disabled="uploading" @click="chooseImage">{{ imageUploadStage === 'optimizing' ? '优化中…' : (uploading ? '上传中…' : '图片') }}</button>
                    <button v-if="editor.isActive('image')" type="button" aria-label="修改图片说明" @click="editImageAlt">图片说明</button>
                    <button type="button" aria-label="撤销" title="撤销" :disabled="!editor.can().undo()" @click="editor.chain().focus().undo().run()"><Undo2 :size="15" aria-hidden="true" /></button>
                    <button type="button" aria-label="重做" title="重做" :disabled="!editor.can().redo()" @click="editor.chain().focus().redo().run()"><Redo2 :size="15" aria-hidden="true" /></button>
                    <input ref="imageInput" hidden type="file" accept="image/jpeg,image/png,image/webp" @change="uploadImage">
                  </div>
                    <EditorContent v-if="editor" v-show="!preview" class="adm-changelog-editor-surface" :editor="editor" aria-label="更新日志正文编辑器" />
                    <section v-if="preview" class="adm-changelog-preview" aria-label="发布效果预览">
                      <header>
                        <span class="adm-badge adm-badge-warn">{{ form.versionLabel || '版本标签' }}</span>
                        <p><time v-if="form.releaseDate" :datetime="form.releaseDate">{{ form.releaseDate }}</time>{{ form.releaseDate ? ' · ' : '' }}{{ form.notify ? '在今日一览提醒' : '不在今日一览提醒' }}</p>
                        <h2>{{ form.title || '标题' }}</h2>
                      </header>
                      <ChangelogContent :body="body" />
                    </section>
                  </div>
                </div>
              </div>

              <footer class="adm-pane-foot adm-save-wrap-mobile">
                <span class="adm-save-state" :class="{ 'adm-save-state-dirty': dirty && !busy }" role="status">
                  {{ busy ? '正在保存…' : uploading ? '正在处理图片…' : dirty ? '有未保存修改' : isNew ? '尚未创建' : selected.version > 0 ? 'r' + selected.version + ' · 已保存' : '已保存' }}
                </span>
                <button v-if="isNew || dirty || conflict" class="adm-btn touch-target" type="button" :disabled="operationLocked" @click="discardChanges">放弃修改</button>
                <button class="adm-btn adm-btn-primary touch-target" type="button" :disabled="operationLocked || !!conflict || !primaryEnabled"
                  :aria-label="busy ? '正在保存' : undefined" @click="runPrimary">
                  <LoaderCircle v-if="busy" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                  <span :class="{ 'adm-btn-saving-label': busy }">{{ primaryLabel }}</span>
                </button>
              </footer>
            </template>
          </section>
        </div>
      </div>
    </main>
  </div>
</template>

<script setup>
import { Archive, ArrowLeft, Ellipsis, FilePenLine, FileText, List, ListOrdered, LoaderCircle, Plus, Redo2, RefreshCw, TriangleAlert, Undo2 } from '@lucide/vue'
import { computed, defineComponent, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef, toRef, watch } from 'vue'
import { EditorContent, useEditor } from '@tiptap/vue-3'
import IslandSidebar from '../../components/IslandSidebar.vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import '@/styles/skeleton.css'
import ChangelogContent from '../../components/changelog/ChangelogContent.vue'
import {
  approveChangelog,
  createChangelogDraft,
  listAdminChangelog,
  rejectChangelog,
  saveChangelogDraft,
  submitChangelog,
  withdrawChangelog
} from '../../api/changelog.js'
import { uploadMedia } from '../../api/media.js'
import { productVersionLabel } from '../../config/buildInfo.js'
import { IMAGE_UPLOAD_PROFILES, prepareImageUpload } from '../../utils/imageUpload.js'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '../../utils/authPermissions.js'
import { BUSINESS_TIMEZONE, dateInZone } from '../../utils/businessDay.js'
import { changelogExtensions, emptyChangelogBody, isChangelogBodyEmpty } from '../../utils/changelogContent.js'
import { dialog } from '@/utils/dialog.js'
import { useUnsavedChanges } from '../../utils/useUnsavedChanges.js'

const entries = ref([])
const selected = ref(null)
const loading = ref(true)
const busy = ref(false)
const uploading = ref(false)
const switching = ref(false)
const imageUploadStage = ref('')
const body = shallowRef(emptyChangelogBody())
const conflict = ref(null)
const preview = ref(false)
const loadError = ref('')
const actionError = ref('')
const page = ref(1)
const total = ref(0)
const mobileDetail = ref(false)
const menuOpen = ref(false)
const menuAnchor = ref(null)
const menuTrigger = ref(null)
const listBody = ref(null)
const editorBody = ref(null)
const backTrigger = ref(null)
const newTrigger = ref(null)
let listScrollY = 0
let previousEntryId = ''
let savedReleaseDate = ''
const hasNext = ref(false)
const imageInput = ref(null)
const today = ref(dateInZone(BUSINESS_TIMEZONE))
const form = reactive({ title: '', versionLabel: '', releaseDate: '', notify: true })
const bodyBaseline = ref('')
let mounted = false
let loadRequestId = 0
let operationId = 0
let contentRevision = 0

const currentUserId = computed(function () {
  const user = auth.userInfo || {}
  return String(user.id || user.userId || user.user_id || '')
})
const identity = computed(() => auth.accessToken ? currentUserId.value : '')
const operationLocked = computed(() => loading.value || busy.value || uploading.value || switching.value)
const isNew = computed(() => !!selected.value && !selected.value.id)
const dirty = computed(() => {
  if (!selected.value) return false
  const revision = displayedRevision(selected.value)
  return form.title !== (revision?.title || '') ||
    form.versionLabel !== (revision?.versionLabel || '') ||
    form.releaseDate !== savedReleaseDate || form.notify !== (revision?.notify !== false) ||
    JSON.stringify(body.value) !== bodyBaseline.value
})
const guardReady = ref(false)
const draftGuard = ref(null)
const DraftGuard = defineComponent({
  props: { dirty: Boolean },
  setup(props, { expose }) {
    expose({ confirm: useUnsavedChanges(toRef(props, 'dirty'), '更新日志草稿') })
    return () => null
  }
})
const confirmDiscard = () => draftGuard.value.confirm()
const canWrite = computed(function () { return hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.CHANGELOG_WRITE) })
const canReview = computed(function () { return hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.CHANGELOG_REVIEW) })
const working = computed(function () { return selected.value && selected.value.workingRevision })
const canEditDraft = computed(function () {
  return canWrite.value && !conflict.value && (!working.value || working.value.state === 'DRAFT')
})
const editable = computed(() => canEditDraft.value && !operationLocked.value)
const reviewable = computed(function () {
  return canReview.value && working.value && working.value.state === 'IN_REVIEW' &&
    (working.value.authoredBy !== currentUserId.value || auth.adminAccess?.superAdmin === true)
})
const canWithdraw = computed(function () {
  return canReview.value && selected.value && selected.value.publishedRevision && !selected.value.withdrawnAt
})

const submittable = computed(() => canEditDraft.value && working.value?.state === 'DRAFT' && !dirty.value)
const canStartRevision = computed(() => canEditDraft.value && selected.value?.id && !working.value && !dirty.value)
const primaryLabel = computed(() => reviewable.value ? '审核并发布' : submittable.value ? '提交审核' : '保存草稿')
const primaryEnabled = computed(() => reviewable.value || submittable.value || (editable.value && (dirty.value || isNew.value)))

const editor = useEditor({
  content: emptyChangelogBody(),
  extensions: changelogExtensions(),
  editable: false,
  onUpdate: ({ editor: instance }) => { body.value = instance.getJSON() }
})

watch([editable, editor], function ([value, instance], oldValues) {
  if (!instance) return
  instance.setEditable(value, false)
  if (!oldValues?.[1]) resetBody(displayedRevision(selected.value)?.body)
}, { immediate: true })

function resetBody(content) {
  if (editor.value) {
    editor.value.commands.setContent(content || emptyChangelogBody(), { emitUpdate: false })
    body.value = editor.value.getJSON()
  } else {
    body.value = content || emptyChangelogBody()
  }
  bodyBaseline.value = JSON.stringify(body.value)
}

function displayedRevision(entry) { return entry && (entry.workingRevision || entry.publishedRevision) }
function entryTitle(entry) { return displayedRevision(entry)?.title || '未命名日志' }
function statusLabel(entry) {
  if (entry.workingRevision?.state === 'IN_REVIEW') return '待审核'
  if (entry.workingRevision) return entry.publishedRevision ? '修订草稿' : '草稿'
  if (entry.withdrawnAt) return '已撤回'
  return entry.publishedRevision ? '已发布' : '草稿'
}
function statusClass(entry) {
  const status = statusLabel(entry)
  if (status === '待审核') return 'adm-badge-warn'
  if (status === '已撤回') return 'adm-badge-danger'
  return status === '已发布' ? 'adm-badge-line' : 'adm-badge-info'
}
function formatTime(value) {
  if (!value) return ''
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? '' : date.toLocaleString('zh-CN', { hour12: false })
}
function refreshToday() { today.value = dateInZone(BUSINESS_TIMEZONE) }

async function load(nextPage, preferredId) {
  const requestId = ++loadRequestId
  const userId = identity.value
  loading.value = true
  loadError.value = ''
  try {
    let result = await listAdminChangelog({ page: nextPage })
    const ownsResult = () => mounted && requestId === loadRequestId && userId === identity.value
    if (!ownsResult()) return
    // 冲突写入会把该日志移到列表前面，不能把别的条目当作最新版本载入。
    if (conflict.value && preferredId && !result.data.some(item => item.id === preferredId)) {
      if (nextPage !== 1) result = await listAdminChangelog({ page: 1 })
      if (!ownsResult()) return
      if (!result.data.some(item => item.id === preferredId)) throw new Error('当前列表未找到这条日志的最新版本，本地修改仍保留。')
    }
    entries.value = result.data
    page.value = result.page
    total.value = result.total
    hasNext.value = result.hasNext
    const next = result.data.find(function (item) { return item.id === preferredId }) || result.data[0] || null
    applyEntry(next)
    if (!next) mobileDetail.value = false
    if (listBody.value && !preferredId) listBody.value.scrollTop = 0
  } catch (error) {
    if (!mounted || requestId !== loadRequestId || userId !== identity.value) return
    loadError.value = error?.message || '更新日志加载失败'
  } finally {
    if (mounted && requestId === loadRequestId && userId === identity.value) loading.value = false
  }
}

async function switchEditor(action) {
  if (operationLocked.value) return
  const userId = identity.value
  const revision = contentRevision
  switching.value = true
  try {
    if (await confirmDiscard() && mounted && userId === identity.value && revision === contentRevision) {
      await action()
      return true
    }
    return false
  } finally { if (mounted && userId === identity.value) switching.value = false }
}
function closeMenu(restore = false) {
  menuOpen.value = false
  if (restore) menuTrigger.value?.focus()
}
function closeMenuOnBlur(event) {
  if (!menuAnchor.value?.contains(event.relatedTarget)) closeMenu()
}
function closeMenuOnOutside(event) {
  if (menuOpen.value && !menuAnchor.value?.contains(event.target)) closeMenu()
}
async function showDetail() {
  if (!window.matchMedia('(max-width: 767px)').matches) return
  listScrollY = window.scrollY
  mobileDetail.value = true
  await nextTick()
  window.scrollTo({ top: 0, behavior: 'instant' })
  backTrigger.value?.focus({ preventScroll: true })
}
async function showList(id) {
  mobileDetail.value = false
  await nextTick()
  window.scrollTo({ top: listScrollY, behavior: 'instant' })
  const row = document.getElementById('adm-changelog-' + id) || newTrigger.value
  row?.focus({ preventScroll: true })
}
async function selectEntry(entry) {
  if (entry === selected.value || await switchEditor(() => applyEntry(entry))) await showDetail()
}
function changePage(nextPage) { return switchEditor(() => load(nextPage)) }
function applyEntry(entry) {
  contentRevision += 1
  selected.value = entry
  const revision = displayedRevision(entry)
  refreshToday()
  form.title = revision?.title || ''
  form.versionLabel = revision?.versionLabel || ''
  savedReleaseDate = form.releaseDate = revision?.releaseDate || today.value
  form.notify = revision?.notify !== false
  actionError.value = ''
  conflict.value = null
  preview.value = false
  closeMenu()
  resetBody(revision?.body)
  if (editorBody.value) editorBody.value.scrollTop = 0
}
async function startNew() {
  if (await switchEditor(() => {
    previousEntryId = selected.value?.id || previousEntryId
    applyEntry({ id: '', version: 0, workingRevision: null, publishedRevision: null, updatedAt: null })
    // 默认填入当前产品版本，仍允许手动改成历史版本标签。
    form.versionLabel = productVersionLabel
  })) await showDetail()
}
async function backToList() {
  const id = selected.value?.id
  if (await switchEditor(() => {
    if (isNew.value) applyEntry(entries.value.find(entry => entry.id === previousEntryId) || entries.value[0] || null)
    else if (dirty.value && conflict.value) {
      const latest = conflict.value
      applyEntry(selected.value)
      conflict.value = latest
    } else if (dirty.value) applyEntry(selected.value)
  })) await showList(id)
}
function discardChanges() {
  if (operationLocked.value) return
  if (conflict.value) return reloadSelected()
  if (isNew.value) {
    applyEntry(entries.value.find(entry => entry.id === previousEntryId) || entries.value[0] || null)
    if (mobileDetail.value) return showList('')
  } else {
    return switchEditor(() => applyEntry(selected.value))
  }
}

function validateForm() {
  if (!form.title.trim()) return '请填写标题'
  if (!form.versionLabel.trim()) return '请填写版本标签'
  if (!form.releaseDate) return '请填写日期'
  refreshToday()
  if (form.releaseDate > today.value) return '日期不能晚于北京时间今天'
  if (!editor.value || isChangelogBodyEmpty(editor.value.getJSON())) return '请填写正文'
  return ''
}
function localPayload() { return { ...form, body: editor.value.getJSON(), expectedVersion: selected.value.version } }
function replaceEntry(entry) {
  const index = entries.value.findIndex(function (item) { return item.id === entry.id })
  if (index >= 0) entries.value.splice(index, 1, entry)
  else {
    entries.value.unshift(entry)
    total.value += 1
  }
  applyEntry(entry)
}
async function mutate(action) {
  if (operationLocked.value || !selected.value) return
  const requestId = ++operationId
  const entry = selected.value
  const userId = identity.value
  const ownsResult = () => mounted && requestId === operationId && userId === identity.value && entry === selected.value
  busy.value = true
  actionError.value = ''
  try {
    const result = await action()
    if (ownsResult()) replaceEntry(result)
  }
  catch (error) {
    if (!ownsResult()) return
    actionError.value = error?.message || '操作失败'
    if (error?.status === 409 || error?.code === 'version_conflict') {
      conflict.value = {}
      try {
        const latest = await listAdminChangelog()
        if (ownsResult()) conflict.value = latest.data.find(item => item.id === entry.id) || {}
      } catch {
        // 无法读取最新版本时，仍保留本地草稿并允许重试。
      }
    }
  } finally { if (mounted && requestId === operationId && userId === identity.value) busy.value = false }
}
async function saveDraft() {
  if (!editable.value || !selected.value) return
  const error = validateForm()
  if (error) { actionError.value = error; return }
  await mutate(function () {
    return selected.value.id ? saveChangelogDraft(selected.value.id, localPayload()) : createChangelogDraft(localPayload())
  })
}
function submit() {
  if (submittable.value) return mutate(() => submitChangelog(selected.value.id, selected.value.version))
}
function runPrimary() {
  if (reviewable.value) return approve()
  if (submittable.value) return submit()
  return saveDraft()
}
function approve() {
  if (operationLocked.value || conflict.value || !reviewable.value) return
  return confirmTransition(
    { title: '审核通过并发布？', message: '审核通过后将立即公开此版本。', confirmText: '审核并发布' },
    entry => approveChangelog(entry.id, entry.version)
  )
}
async function reject() {
  if (operationLocked.value || conflict.value || !reviewable.value) return
  const entry = selected.value
  const reason = await promptForEntry({ title: '退回草稿', inputLabel: '退回原因', confirmText: '退回草稿' })
  if (reason && reviewable.value && !conflict.value) return mutate(() => rejectChangelog(entry.id, entry.version, reason))
}
function withdraw() {
  if (operationLocked.value || conflict.value || !canWithdraw.value) return
  return confirmTransition(
    { title: '撤回公开版本？', message: '撤回后，公开页面将不再显示此条目。', type: 'danger', confirmText: '撤回公开版本' },
    entry => withdrawChangelog(entry.id, entry.version),
    { discard: true }
  )
}
async function confirmTransition(options, action, { discard = false } = {}) {
  const entry = selected.value
  const userId = identity.value
  const stillSelected = () => mounted && entry === selected.value && userId === identity.value
  switching.value = true
  try {
    if (discard && (!await confirmDiscard() || !stillSelected())) return
    if (!await dialog.confirm(options) || !stillSelected()) return
    switching.value = false
    await mutate(() => action(entry))
  } finally { if (mounted && userId === identity.value) switching.value = false }
}
function reloadSelected() { return switchEditor(() => load(page.value, selected.value?.id)) }

async function promptForEntry(options) {
  const userId = identity.value
  const revision = contentRevision
  const value = await dialog.prompt({ maxLength: null, ...options })
  return mounted && userId === identity.value && revision === contentRevision && !operationLocked.value ? value : null
}

async function setLink() {
  if (!editable.value) return
  const current = editor.value.getAttributes('link').href || ''
  const href = await promptForEntry({ title: '编辑链接', message: '请输入 http/https 或站内 / 路径。清空地址可移除链接。', inputLabel: '链接地址', value: current })
  if (href === null || !editable.value) return
  if (!href) editor.value.chain().focus().extendMarkRange('link').unsetLink().run()
  else editor.value.chain().focus().extendMarkRange('link').setLink({ href }).run()
}
function chooseImage() { if (editable.value) imageInput.value?.click() }
async function uploadImage(event) {
  const file = event.target.files?.[0]
  event.target.value = ''
  if (!file || !editable.value || !selected.value) return
  if (!['image/jpeg', 'image/png', 'image/webp'].includes(file.type)) { actionError.value = '仅支持 JPG、PNG、WebP 图片'; return }
  const alt = await promptForEntry({ title: '添加图片', message: '请填写图片说明，便于无法查看图片的用户理解内容。', inputLabel: '图片说明', confirmText: '上传图片' })
  if (alt === null || !editable.value) return
  const requestId = ++operationId
  const entry = selected.value
  const userId = identity.value
  const ownsResult = () => mounted && requestId === operationId && userId === identity.value && entry === selected.value
  uploading.value = true
  imageUploadStage.value = 'optimizing'
  actionError.value = ''
  try {
    const optimized = await prepareImageUpload(file, IMAGE_UPLOAD_PROFILES.CHANGELOG)
    if (!ownsResult()) return
    imageUploadStage.value = 'uploading'
    const media = await uploadMedia(optimized.file)
    if (!ownsResult()) return
    if (!media?.id || !media?.url) throw new Error('图片上传响应无效')
    editor.value.chain().focus().setImage({ src: media.url, alt: alt.trim(), title: null, media_id: media.id }).run()
  } catch (error) {
    if (!ownsResult()) return
    actionError.value = error?.message || '图片上传失败'
  } finally {
    if (ownsResult()) {
      imageUploadStage.value = ''
      uploading.value = false
    }
  }
}
async function editImageAlt() {
  if (!editable.value) return
  const alt = await promptForEntry({ title: '编辑图片说明', inputLabel: '图片说明', value: editor.value.getAttributes('image').alt || '' })
  if (alt !== null && editable.value) editor.value.chain().focus().updateAttributes('image', { alt }).run()
}

watch(identity, function () {
  loadRequestId += 1
  operationId += 1
  entries.value = []
  total.value = 0
  mobileDetail.value = false
  previousEntryId = ''
  hasNext.value = false
  page.value = 1
  busy.value = false
  uploading.value = false
  switching.value = false
  imageUploadStage.value = ''
  loadError.value = ''
  loading.value = false
  applyEntry(null)
  if (mounted && identity.value) load(1)
}, { flush: 'sync' })
onMounted(() => {
  // 首屏路由挂载完成后再注册离开守卫，避免被 RouterView 初始化清空。
  guardReady.value = true
  mounted = true
  document.addEventListener('pointerdown', closeMenuOnOutside)
  load(1)
})
onBeforeUnmount(() => {
  mounted = false
  loadRequestId += 1
  operationId += 1
  document.removeEventListener('pointerdown', closeMenuOnOutside)
})
</script>


<style scoped src="./changelogAdminDesktop.css"></style>
<style scoped src="./changelogAdminMobile.css"></style>
