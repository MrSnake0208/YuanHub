<template>
  <div class="help-page help-admin">
    <IslandSidebar />
    <main id="main-content">
      <HelpHistory v-if="historyOpen && current" :article="current" :actor="owner" :categories="categories" :pages="pages"
        :locked="locked || !!conflict" :action-error="actionError" @back="closeHistory" @restore="restoreHistory" />
      <template v-else>
        <header class="page-header page-header--mobile-context page-header--keep-title">
          <div class="wrap">
            <RouterLink class="page-header-back" to="/manage"><ArrowLeft :size="16" aria-hidden="true" />返回管理工作台</RouterLink>
            <div class="page-header-row">
              <div class="page-header-identity"><h1 class="page-header-title">帮助中心管理</h1></div>
              <div v-if="owner" class="page-header-actions">
                <button class="help-button help-button--header" type="button" :disabled="locked || !!listError" @click="categoriesOpen = true">
                  <FolderOpen :size="15" aria-hidden="true" />分类管理
                </button>
              </div>
            </div>
          </div>
        </header>

        <div v-if="!owner" class="wrap help-content">
          <p class="help-panel" role="alert">当前账号没有帮助中心管理权限。</p>
        </div>
        <div v-else class="wrap help-content help-workspace" :class="{ editing: selectedId !== null }">
          <section class="help-panel article-index" aria-labelledby="help-index-title" :aria-busy="listLoading">
            <header class="panel-header">
              <h2 id="help-index-title">文章列表 <small class="panel-count">{{ filtered.length }}</small></h2>
              <button id="help-new-article" class="help-button help-button--sm" type="button" :disabled="locked || !!listError" @click="startNew">
                <Plus :size="14" aria-hidden="true" />新建
              </button>
            </header>
            <div class="index-search">
              <Search :size="15" class="index-search-icon" aria-hidden="true" />
              <label class="sr-only" for="help-admin-search">搜索文章</label>
              <input id="help-admin-search" v-model="query" type="search" placeholder="搜索标题、问法或 ID" />
            </div>
            <div class="index-tabs" role="group" aria-label="文章列表视图">
              <button type="button" :class="{ 'is-active': !showDeleted }" :aria-pressed="!showDeleted" :disabled="locked" @click="changeList(false)">
                全部文章 <span class="index-tab-num">{{ activeCount }}</span>
              </button>
              <button type="button" :class="{ 'is-active': showDeleted }" :aria-pressed="showDeleted" :disabled="locked" @click="changeList(true)">
                已删除 <span class="index-tab-num">{{ entries.length - activeCount }}</span>
              </button>
            </div>
            <div v-if="!showDeleted" class="index-filters">
              <select v-model="categoryFilter" aria-label="按分类筛选">
                <option value="">全部分类</option>
                <option v-for="category in categories" :key="category.id" :value="category.id">{{ category.name }}</option>
              </select>
              <select v-model="statusFilter" aria-label="按状态筛选">
                <option value="">全部状态</option>
                <option v-for="(label, status) in liveStatuses" :key="status" :value="status">{{ label }}</option>
              </select>
            </div>
            <p v-if="listLoading" role="status">正在加载文章…</p>
            <div v-else-if="listError" role="alert">
              <p class="help-error">{{ listError }}</p>
              <button class="help-button" type="button" :disabled="locked" @click="loadList">重试</button>
            </div>
            <template v-else>
              <p v-if="showDeleted" class="deleted-list-note">已删除文章不会公开显示，可恢复为未发布草稿。</p>
              <div v-if="!filtered.length" class="index-empty">
                <FileText v-if="!entries.length && !showDeleted" :size="24" aria-hidden="true" />
                <p>{{ showDeleted ? (query ? '没有匹配的已删除文章' : '已删除列表为空') : (activeCount ? '没有符合筛选条件的文章' : '暂无帮助文章') }}</p>
                <button v-if="!showDeleted && !activeCount" type="button" class="help-button help-button--primary help-button--sm" @click="startNew">新建第一篇</button>
                <button v-else-if="!showDeleted" type="button" class="help-button help-button--sm" @click="resetFilters">清空筛选</button>
              </div>
              <ul v-else class="article-rows">
                <li v-for="entry in filtered" :key="entry.id" :class="{ 'deleted-row': showDeleted }">
                  <button :id="'help-edit-' + entry.id" class="article-row-btn" type="button"
                    :aria-current="selectedId === entry.id ? 'true' : undefined" :disabled="locked" @click="select(entry.id)">
                    <strong class="article-row-title">{{ entry.title }}</strong>
                    <span class="article-row-meta">
                      <span class="help-badge" :class="badgeClass(entry.status)">{{ statuses[entry.status] }}</span>
                      <span class="article-row-cat">{{ categoryName(entry.category_id) }}</span>
                      <span v-if="entry.page_keys?.length" class="article-row-pages">· {{ entry.page_keys.length }} 页</span>
                    </span>
                    <small v-if="showDeleted" class="deleted-row-audit">{{ entry.deleted_by }} 删除于 {{ formatTime(entry.deleted_at) }}</small>
                  </button>
                  <button v-if="showDeleted" class="help-button help-button--sm deleted-restore-btn" type="button" :disabled="locked" @click="restoreDeleted(entry)">
                    <RotateCcw :size="13" aria-hidden="true" />恢复
                  </button>
                </li>
              </ul>
              <p v-if="listNotice" role="status">{{ listNotice }}</p>
              <p v-if="listActionError" class="help-error" role="alert">{{ listActionError }}</p>
            </template>
          </section>

          <section class="help-panel article-editor" aria-labelledby="help-editor-title" :aria-busy="locked">
            <div v-if="selectedId === null" class="editor-empty">
              <h2 id="help-editor-title">文章编辑</h2>
              <p>从左侧选择一篇帮助文章继续维护，或新建文章。</p>
              <button class="help-button help-button--primary" type="button" :disabled="locked || !!listError" @click="startNew">
                <Plus :size="15" aria-hidden="true" />新建文章
              </button>
            </div>
            <template v-else>
              <header class="editor-topbar">
                <div class="editor-topbar-left">
                  <button class="help-button help-button--sm mobile-back-btn" type="button" :disabled="locked" @click="backToList">
                    <ArrowLeft :size="14" aria-hidden="true" />文章列表
                  </button>
                  <div class="editor-heading-group">
                    <h2 id="help-editor-title" ref="panelTitle" tabindex="-1">{{ selectedId ? '编辑文章' : '新建文章' }}</h2>
                    <span v-if="current" class="help-badge" :class="badgeClass(current.status)">{{ statuses[current.status] }}</span>
                    <span v-if="dirty" class="dirty-dot">未保存</span>
                  </div>
                </div>
                <div class="editor-topbar-right">
                  <RouterLink v-if="current?.published" class="help-link-inline touch-target" :to="{ name: 'help-article', params: { id: current.id } }">
                    查看公开版 v{{ current.published.revision }} <ExternalLink :size="13" aria-hidden="true" />
                  </RouterLink>
                  <button v-if="current" ref="historyButton" class="help-button help-button--sm" type="button" :disabled="locked" @click="historyOpen = true">
                    <History :size="14" aria-hidden="true" />历史版本
                  </button>
                  <button v-if="displayEditor" class="help-button help-button--sm" type="button" :disabled="!form.markdown.trim()" @click="copyQq">
                    <Copy :size="14" aria-hidden="true" />复制 QQ 版
                  </button>
                </div>
              </header>

              <p v-if="detailLoading" role="status">正在读取文章…</p>
              <div v-else-if="detailError" role="alert">
                <p class="help-error">{{ detailError }}</p>
                <button class="help-button" type="button" @click="select(selectedId, true)">重新加载文章</button>
              </div>

              <div v-if="conflict" class="conflict-banner" role="alert">
                <div class="conflict-banner-body">
                  <TriangleAlert :size="17" aria-hidden="true" />
                  <div><strong>检测到版本冲突 · 当前基于 v{{ current?.version }}<template v-if="conflict.version != null">，最新为 v{{ conflict.version }}</template></strong>
                    <p v-if="conflict.updated_at">{{ conflict.updated_by }} 于 {{ formatTime(conflict.updated_at) }} 更新了此文章。</p>
                    <p>本地修改已保留，可复制后再加载最新内容。</p>
                  </div>
                </div>
                <div class="conflict-banner-actions">
                  <button class="help-button help-button--sm" type="button" @click="copy(form.markdown)">复制本地正文</button>
                  <button class="help-button help-button--sm help-button--danger" type="button" :disabled="locked" @click="select(selectedId, true)">加载最新覆盖</button>
                </div>
              </div>

              <template v-if="displayEditor">
                <div v-if="!selectedId" class="template-strip" aria-label="选择文章模板" role="group">
                  <span class="template-strip-label">选择模板</span>
                  <div class="template-cards">
                    <button v-for="template in templates" :key="template.name" class="template-card" :class="{ 'is-selected': selectedTemplate === template.name }"
                      type="button" :aria-pressed="selectedTemplate === template.name" :disabled="locked" @click="applyTemplate(template)">
                      <strong>{{ template.name }}</strong><small>{{ template.summary }}</small>
                    </button>
                  </div>
                </div>

                <form class="editor-form" @submit.prevent="saveDraft">
                  <fieldset class="article-fields" :disabled="busy || detailLoading || current?.status === 'DELETED'">
                    <label class="field-full">问题标题
                      <input v-model="form.title" required maxlength="120" placeholder="例如：星石识别教程：截图要求、分类与重叠处理" />
                    </label>
                    <div class="field-row-2">
                      <div class="field-block">
                        <div class="field-label-row">
                          <label for="help-field-cat">所属分类</label>
                          <button class="help-link-inline" type="button" :disabled="locked" @click="categoriesOpen = true">管理分类</button>
                        </div>
                        <select id="help-field-cat" v-model="form.categoryId">
                          <option v-for="category in categories" :key="category.id" :value="category.id">{{ category.name }}</option>
                        </select>
                      </div>
                      <label class="field-block">文章 ID
                        <input v-if="!selectedId" v-model="form.id" required minlength="2" maxlength="48" pattern="[a-z0-9][a-z0-9\-]{0,46}[a-z0-9]"
                          autocapitalize="off" autocomplete="off" spellcheck="false" placeholder="starstone-ocr" />
                        <input v-else :value="selectedId" readonly />
                      </label>
                    </div>
                    <div class="field-block">
                      <div class="field-label-row">
                        <span class="field-label-text">关联页面（在这些页面顶部显示帮助）</span>
                        <span class="field-counter">已选 {{ form.pageKeys.length }} 个</span>
                      </div>
                      <div class="page-picker" role="group" aria-label="选择关联页面">
                        <button v-for="page in pages" :key="page.key" class="page-chip touch-target" type="button"
                          :class="{ 'is-selected': form.pageKeys.includes(page.key) }" :aria-pressed="form.pageKeys.includes(page.key)" @click="togglePage(page.key)">
                          <Check v-if="form.pageKeys.includes(page.key)" :size="13" aria-hidden="true" />{{ page.name }}
                        </button>
                      </div>
                    </div>
                    <div class="field-row-2">
                      <label class="field-block">常用问法（每行一条，用于搜索与 QQ 机器人匹配）
                        <textarea v-model="form.aliases" rows="2" placeholder="星石怎么识别&#10;星石截图怎么截" />
                      </label>
                      <label class="field-block">文章排序（数字小的在前）
                        <input v-model.number="form.sortOrder" type="number" min="-2147483648" max="2147483647" step="1" />
                      </label>
                    </div>
                  </fieldset>

                  <div class="editor-body-card">
                    <div class="editor-body-head">
                      <div class="seg-control" role="group" aria-label="切换编辑与预览">
                        <button v-for="view in views" :key="view.id" type="button" :aria-pressed="editorView === view.id"
                          :disabled="!!upload" @click="editorView = view.id">
                          <component :is="view.icon" v-if="view.icon" :size="13" aria-hidden="true" />{{ view.label }}
                        </button>
                      </div>
                      <input ref="fileInput" type="file" hidden accept="image/jpeg,image/png,image/webp" @change="pickFile" />
                      <button v-if="editorView === 'write' && current?.status !== 'DELETED'" class="help-button help-button--sm upload-btn"
                        type="button" :disabled="locked" @click="fileInput?.click()"><ImagePlus :size="14" aria-hidden="true" />上传截图</button>
                    </div>

                    <template v-if="editorView === 'write'">
                      <div class="md-toolbar" role="group" aria-label="Markdown 格式工具栏">
                        <button v-for="tool in tools" :key="tool.label" class="md-tool-btn touch-target" type="button"
                          :disabled="locked || current?.status === 'DELETED'" :title="tool.label" :aria-label="tool.label" @click="format(tool)">
                          <component :is="tool.icon" :size="15" aria-hidden="true" />
                        </button>
                      </div>
                      <div v-if="upload" class="upload-progress-bar">
                        <div class="upload-progress-head">
                          <span role="status">正在上传截图：{{ upload.name }}</span>
                          <button class="help-link-inline" type="button" @click="cancelUpload">取消</button>
                        </div>
                        <progress class="upload-track" aria-label="截图正在上传" />
                      </div>
                      <p v-if="editorError" class="action-feedback" role="alert">{{ editorError }}</p>
                    </template>
                    <div v-if="editorView !== 'web' && qqDraft.issues.length" class="syntax-warning">
                      <TriangleAlert :size="15" aria-hidden="true" />
                      <p>
                        <span role="status">有 {{ qqDraft.issues.length }} 处 QQ 不支持的写法。</span>
                        <template v-for="(issue, index) in qqDraft.issues" :key="issue.key">
                          <span v-if="index" aria-hidden="true">、</span>
                          <button class="help-link-inline" type="button" @click="jumpToLine(issue.startLine)">{{ qqIssueLines(issue) }}{{ issue.label }}</button>
                        </template>
                      </p>
                    </div>
                    <template v-if="editorView === 'write'">
                      <label class="sr-only" for="help-markdown-textarea">Markdown 正文</label>
                      <textarea id="help-markdown-textarea" ref="textarea" v-model="form.markdown" class="markdown-input editor-textarea"
                        rows="13" maxlength="50000" spellcheck="false" :readonly="locked || current?.status === 'DELETED'"
                        placeholder="输入正文，或直接粘贴截图" @paste="pasteImage" />
                      <div class="editor-drop-foot">粘贴或上传截图后会生成公开网址，并自动插入 QQ 图片尺寸。</div>
                    </template>
                    <div v-else class="preview-stage">
                      <div class="preview-binding-bar">
                        <span class="preview-binding-label">出现在这些页面的「帮助」按钮：</span>
                        <span v-for="page in boundPages" :key="page.key" class="preview-binding-pill">{{ page.name }}</span>
                        <span v-if="!boundPages.length" class="preview-binding-none">暂未关联功能页</span>
                      </div>
                      <div v-if="editorView === 'web'" class="preview-web-frame">
                        <h3 class="preview-article-title">{{ form.title || '未填写问题标题' }}</h3>
                        <HelpArticleBody v-if="form.markdown.trim()" :markdown="form.markdown" embedded zoom @open-image="imagePreview = $event" />
                        <p v-else class="preview-placeholder">填写正文后可在此查看排版与图片。</p>
                      </div>
                      <div v-else class="preview-qq-wrap">
                        <div class="qq-bubble">
                          <div class="qq-bubble-head">
                            <span class="qq-bot-avatar" aria-hidden="true">鸢</span>
                            <div class="qq-bot-meta"><strong>鸢鸢相抱 · AstrBot</strong><span class="qq-bot-tag">官方机器人</span></div>
                          </div>
                          <div class="qq-bubble-body">
                            <p class="qq-doc-title">{{ form.title || '未填写问题标题' }}</p>
                            <HelpArticleBody v-if="form.markdown.trim()" :markdown="form.markdown" :qq-draft="qqDraft" embedded zoom @open-image="imagePreview = $event" />
                            <p v-else class="preview-placeholder">填写正文后可预览 QQ 群机器人消息。</p>
                          </div>
                        </div>
                      </div>
                    </div>
                  </div>

                  <div class="article-actions-bar">
                    <div v-if="current?.status !== 'DELETED'" class="article-actions-main">
                      <button class="help-button" :class="{ 'help-button--primary': dirty || !selectedId }" type="submit"
                        :disabled="locked || !!conflict || !dirty">保存草稿</button>
                      <button v-if="current" class="help-button" :class="{ 'help-button--primary': !dirty }" type="button"
                        :disabled="locked || !!conflict || !canPublish" @click="publish">发布</button>
                      <span v-if="dirty && current && !conflict" class="actions-inline-hint">先保存草稿再发布</span>
                    </div>
                    <div v-if="current" class="article-actions-danger">
                      <button v-if="current.status === 'DELETED'" class="help-button" type="button" :disabled="locked || !!conflict" @click="restoreDeleted(current)">恢复为草稿</button>
                      <template v-else>
                        <button v-if="current.published" class="help-button help-button--ghost-danger" type="button" :disabled="locked || !!conflict" @click="withdraw">撤下</button>
                        <button class="help-button help-button--ghost-danger" type="button" :disabled="locked || !!conflict" @click="deleteArticle">
                          <Trash2 :size="14" aria-hidden="true" />移到已删除
                        </button>
                      </template>
                    </div>
                  </div>
                </form>
                <p v-if="busy" role="status">正在处理…</p>
                <p v-else-if="notice" role="status">{{ notice }}</p>
                <p v-if="actionError" class="help-error" role="alert">{{ actionError }}</p>
                <p v-if="invalidLines.length">
                  出错行：
                  <button v-for="line in invalidLines" :key="line" class="help-link-inline" type="button" @click="jumpToLine(line)">第 {{ line }} 行</button>
                </p>
              </template>
            </template>
          </section>
        </div>
      </template>
      <HelpCategoryManager v-if="owner" :open="categoriesOpen" :actor="owner" :categories="categories" :entries="entries"
        @close="categoriesOpen = false" @changed="onCategoriesChanged" />
      <ImageLightbox v-if="imagePreview" v-model:index="imagePreview.index" :images="imagePreview.images" />
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, reactive, ref, shallowRef, watch } from 'vue'
import {
  ArrowLeft, Bold, Check, Copy, ExternalLink, Eye, FileText, FolderOpen, Heading1, Heading2, History, ImagePlus,
  Italic, Link2, List, ListOrdered, MessageSquare, Minus, Plus, Quote, RotateCcw, Search, Strikethrough, Trash2, TriangleAlert
} from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import ImageLightbox from '@/components/ImageLightbox.vue'
import HelpArticleBody from '@/components/help/HelpArticleBody.vue'
import HelpCategoryManager from './HelpCategoryManager.vue'
import HelpHistory from './HelpHistory.vue'
import {
  createHelpDraft, deleteHelpArticle, getAdminHelpArticle, getHelpArticleOptions, listAdminHelpArticles,
  publishHelpArticle, restoreHelpArticle, restoreHelpRevision, saveHelpDraft, uploadHelpImage, withdrawHelpArticle
} from '@/api/helpArticles.js'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'
import { dialog } from '@/utils/dialog.js'
import { resolveHelpImage } from '@/utils/helpImageUrl.js'
import { inspectQqMarkdown, qqIssueLines } from '@/utils/helpQqMarkdown.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'
import '@/styles/page-header.css'
import './help.css'
import './helpAdmin.css'

const uncategorized = { id: 'uncategorized', name: '未分类' }
const liveStatuses = { DRAFT: '未发布', PUBLISHED: '已发布', UNPUBLISHED_CHANGES: '有未发布修改', WITHDRAWN: '已撤下' }
const statuses = { ...liveStatuses, DELETED: '已删除' }
const badgeClass = status => 'help-badge--' + ({ PUBLISHED: 'success', UNPUBLISHED_CHANGES: 'warn', WITHDRAWN: 'danger', DELETED: 'danger' }[status] || 'info')
const views = [{ id: 'write', label: '撰写' }, { id: 'web', label: '网站效果', icon: Eye }, { id: 'qq', label: 'QQ 效果', icon: MessageSquare }]
const templates = [
  { name: '空白文章', summary: '从空白开始', markdown: '' },
  { name: '操作指南', summary: '步骤、截图和注意事项', markdown: '## 开始前\n\n## 操作步骤\n\n1. \n\n## 注意事项\n' },
  { name: '故障排查', summary: '现象、原因和解决办法', markdown: '## 遇到的问题\n\n## 可能的原因\n\n## 解决办法\n' }
]
const tools = [
  { label: '一级标题', icon: Heading1, line: '# ' }, { label: '二级标题', icon: Heading2, line: '## ' },
  { label: '粗体', icon: Bold, wrap: '**', placeholder: '加粗文字' }, { label: '斜体', icon: Italic, wrap: '*', placeholder: '斜体文字' },
  { label: '删除线', icon: Strikethrough, wrap: '~~', placeholder: '删除文字' },
  { label: '无序列表', icon: List, line: '- ' }, { label: '有序列表', icon: ListOrdered, line: '1. ' },
  { label: '引用', icon: Quote, line: '> ' }, { label: '分割线', icon: Minus, block: '\n\n---\n\n' },
  { label: '链接', icon: Link2, wrap: '[', end: '](https://)', placeholder: '链接文字' }
]

const owner = computed(() => auth.accessToken && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.HELP_CENTER_WRITE) ? auth.userInfo?.id : null)
const entries = ref([])
const categories = ref([uncategorized])
const pages = ref([])
const query = ref('')
const categoryFilter = ref('')
const statusFilter = ref('')
const showDeleted = ref(false)
const selectedId = ref(null)
const current = ref(null)
const panelTitle = ref(null)
const textarea = ref(null)
const fileInput = ref(null)
const historyButton = ref(null)
const historyOpen = ref(false)
const categoriesOpen = ref(false)
const editorView = ref('write')
const selectedTemplate = ref(templates[0].name)
const upload = shallowRef(null)
const editorError = ref('')
const imagePreview = ref(null)
const listLoading = ref(false)
const detailLoading = ref(false)
const busy = ref(false)
const listError = ref('')
const listActionError = ref('')
const listNotice = ref('')
const detailError = ref('')
const actionError = ref('')
const invalidLines = ref([])
const notice = ref('')
const conflict = ref(null)
let scope = 0

function formFrom(detail) {
  const working = detail?.working
  return {
    id: detail?.id || '', title: working?.title || '', aliases: working?.aliases?.join('\n') || '',
    markdown: working?.markdown || '', categoryId: working?.category_id || uncategorized.id,
    pageKeys: [...(working?.page_keys || [])].sort(), sortOrder: working?.sort_order ?? 0
  }
}

const form = reactive(formFrom(null))
const activeCount = computed(() => entries.value.filter(entry => entry.status !== 'DELETED').length)
const filtered = computed(() => {
  const term = query.value.trim().toLowerCase()
  return entries.value.filter(entry => {
    if ((entry.status === 'DELETED') !== showDeleted.value) return false
    if (!showDeleted.value && categoryFilter.value && entry.category_id !== categoryFilter.value) return false
    if (!showDeleted.value && statusFilter.value && entry.status !== statusFilter.value) return false
    return !term || [entry.title, entry.id, ...(entry.aliases || []), entry.deleted_by].some(value => value?.toLowerCase().includes(term))
  })
})
const boundPages = computed(() => pages.value.filter(page => form.pageKeys.includes(page.key)))
const categoryName = id => categories.value.find(category => category.id === id)?.name || uncategorized.name
const formatTime = value => value ? new Date(value).toLocaleString('zh-CN', { hour12: false }) : ''
const locked = computed(() => busy.value || detailLoading.value || listLoading.value || !!upload.value)
const displayEditor = computed(() => selectedId.value === '' || !!current.value)
const dirty = computed(() => selectedId.value !== null && JSON.stringify(form) !== JSON.stringify(formFrom(current.value)))
const canPublish = computed(() => !!current.value && !['PUBLISHED', 'DELETED'].includes(current.value.status) && !dirty.value && !!form.markdown.trim())
const confirmDiscard = useUnsavedChanges(dirty, '帮助文章', { allowHashChange: true })
const qqDraft = computed(() => inspectQqMarkdown(form.markdown))
watch(() => form.markdown, () => {
  imagePreview.value = null
  if (!invalidLines.value.length) return
  invalidLines.value = []
  actionError.value = ''
})

function clearEditor(id = null) {
  imagePreview.value = null
  selectedId.value = id
  current.value = null
  historyOpen.value = false
  editorView.value = 'write'
  selectedTemplate.value = templates[0].name
  detailError.value = ''
  actionError.value = ''
  editorError.value = ''
  invalidLines.value = []
  notice.value = ''
  conflict.value = null
  Object.assign(form, formFrom(null))
}

function syncEntry(detail) {
  const { id, status, version, working, deleted_by, deleted_at } = detail
  const entry = { id, status, version, title: working.title, aliases: working.aliases, category_id: working.category_id || uncategorized.id,
    page_keys: working.page_keys, sort_order: working.sort_order, deleted_by, deleted_at }
  entries.value = [...entries.value.filter(row => row.id !== id), entry]
    .sort((a, b) => (a.sort_order || 0) - (b.sort_order || 0) || a.id.localeCompare(b.id))
}

function apply(detail, keepForm = false) {
  current.value = detail
  selectedId.value = detail.id
  if (!keepForm) Object.assign(form, formFrom(detail))
  syncEntry(detail)
}

async function loadList() {
  const generation = scope
  listLoading.value = true
  listError.value = ''
  try {
    const [result, options] = await Promise.all([listAdminHelpArticles(owner.value), getHelpArticleOptions(owner.value)])
    if (generation === scope) {
      entries.value = result
      categories.value = options.categories
      pages.value = options.pages
    }
  } catch (error) {
    if (generation === scope) listError.value = error.message || '暂时无法读取文章列表'
  } finally {
    if (generation === scope) listLoading.value = false
  }
}

async function select(id, reload = false) {
  const generation = scope
  if (locked.value || (!reload && selectedId.value === id) || !await confirmDiscard() || generation !== scope || locked.value) return false
  if (!reload) clearEditor(id)
  if (id) {
    detailLoading.value = true
    detailError.value = ''
    try {
      const detail = await getAdminHelpArticle(owner.value, id)
      if (generation !== scope) return false
      apply(detail)
      conflict.value = null
      actionError.value = ''
      editorError.value = ''
      invalidLines.value = []
      notice.value = ''
    } catch (error) {
      if (generation === scope) detailError.value = error.message || '暂时无法读取文章'
    } finally {
      if (generation === scope) detailLoading.value = false
    }
  }
  await nextTick()
  if (generation === scope) panelTitle.value?.focus()
  return generation === scope
}

async function startNew() {
  if (await select('')) showDeleted.value = false
}

async function backToList() {
  const generation = scope
  if (locked.value || !await confirmDiscard() || generation !== scope || locked.value) return
  const rowId = selectedId.value ? 'help-edit-' + selectedId.value : 'help-new-article'
  clearEditor()
  await nextTick()
  if (generation === scope) (document.getElementById(rowId) || document.getElementById('help-admin-search'))?.focus()
}

async function changeList(deleted) {
  if (showDeleted.value === deleted || locked.value) return
  const generation = scope
  if (!await confirmDiscard() || generation !== scope || locked.value) return
  clearEditor()
  listActionError.value = ''
  listNotice.value = ''
  showDeleted.value = deleted
}

function resetFilters() {
  query.value = ''
  categoryFilter.value = ''
  statusFilter.value = ''
}

async function noteConflict(actor, id, generation) {
  conflict.value = {}
  try {
    const latest = await getAdminHelpArticle(actor, id)
    if (generation === scope) conflict.value = latest
  } catch {
    // 本地草稿仍可复制，重新加载按钮可重试。
  }
}

async function write(run, message, { confirm, keepForm = false, after } = {}) {
  const generation = scope
  const actor = owner.value
  if (locked.value || conflict.value || !actor) return false
  if (confirm && !await dialog.confirm(confirm)) return false
  if (generation !== scope || locked.value) return false
  busy.value = true
  actionError.value = ''
  invalidLines.value = []
  notice.value = ''
  try {
    const result = await run(actor)
    if (generation !== scope) return false
    apply(result, keepForm)
    notice.value = message
    after?.()
    return true
  } catch (error) {
    if (generation !== scope) return false
    actionError.value = error.message || '操作未完成，请重试'
    invalidLines.value = error.payload?.error?.lines || []
    if (['version_conflict', 'help_article_deleted_state'].includes(error.code) && selectedId.value) {
      await noteConflict(actor, selectedId.value, generation)
    }
    return false
  } finally {
    if (generation === scope) busy.value = false
  }
}

function saveDraft() {
  if (!dirty.value) return
  const body = {
    title: form.title.trim(), aliases: form.aliases.split('\n').map(line => line.trim()).filter(Boolean), markdown: form.markdown,
    category_id: form.categoryId, page_keys: form.pageKeys, sort_order: Number(form.sortOrder) || 0
  }
  return write(actor => current.value
    ? saveHelpDraft(actor, current.value.id, { ...body, expected_version: current.value.version })
    : createHelpDraft(actor, { ...body, id: form.id }), '草稿已保存')
}

function publish() {
  if (!canPublish.value) return
  return write(actor => publishHelpArticle(actor, current.value.id, current.value.version), '文章已发布')
}

function withdraw() {
  return write(actor => withdrawHelpArticle(actor, current.value.id, current.value.version), '文章已撤下', {
    confirm: { title: '撤下这篇帮助文章？', message: '原链接和功能页会停止显示这篇文章。已保存草稿可再次发布。', type: 'danger', confirmText: '撤下文章' },
    keepForm: true
  })
}

function deleteArticle() {
  return write(actor => deleteHelpArticle(actor, current.value.id, current.value.version), '文章已移到已删除', {
    confirm: {
      title: '移到已删除？', message: dirty.value ? '文章会从公开页面下线，未保存修改会丢失。可从「已删除」恢复已保存草稿。' :
        '文章会从公开页面下线，可从「已删除」恢复为草稿。', type: 'danger', confirmText: '移到已删除'
    },
    after: () => { showDeleted.value = true }
  })
}

async function restoreDeleted(entry) {
  const generation = scope
  if (locked.value || !await confirmDiscard() || generation !== scope || locked.value ||
    !await dialog.confirm({ title: '恢复这篇帮助文章？', message: '文章会恢复为未发布草稿，确认内容后可重新发布。', confirmText: '恢复文章' }) ||
    generation !== scope || locked.value) return
  busy.value = true
  listActionError.value = ''
  listNotice.value = ''
  actionError.value = ''
  try {
    const detail = await restoreHelpArticle(owner.value, entry.id, entry.version)
    if (generation !== scope) return
    showDeleted.value = false
    resetFilters()
    apply(detail)
    notice.value = listNotice.value = '文章已恢复为未发布草稿'
    conflict.value = null
    await nextTick()
    panelTitle.value?.focus()
  } catch (error) {
    if (generation !== scope) return
    listActionError.value = actionError.value = error.message
    if (error.code === 'version_conflict') await loadList()
  } finally {
    if (generation === scope) busy.value = false
  }
}

async function closeHistory() {
  historyOpen.value = false
  await nextTick()
  historyButton.value?.focus()
}

async function restoreHistory(version) {
  const restored = await write(actor => restoreHelpRevision(actor, current.value.id, current.value.version, version), '历史版本已恢复到草稿', {
    confirm: { title: '把历史版本恢复到草稿？', message: '会覆盖当前草稿和本地修改。现在的公开版继续对玩家可见。', confirmText: '恢复到草稿' }
  })
  if (restored || conflict.value) await closeHistory()
}

async function onCategoriesChanged(next, removed) {
  categories.value = next
  if (!removed) return
  if (categoryFilter.value === removed) categoryFilter.value = ''
  const selected = current.value
  if (form.categoryId === removed) form.categoryId = uncategorized.id
  if (selected) {
    const generation = scope
    detailLoading.value = true
    try {
      const fresh = await getAdminHelpArticle(owner.value, selected.id)
      if (generation !== scope || current.value?.id !== selected.id) return
      if (fresh.version !== selected.version && dirty.value) conflict.value = fresh
      else apply(fresh, dirty.value)
    } catch (error) {
      if (generation === scope) detailError.value = error.message
    } finally {
      if (generation === scope) detailLoading.value = false
    }
  }
  if (owner.value) await loadList()
}

async function applyTemplate(template) {
  const generation = scope
  if (locked.value || (template.name === selectedTemplate.value && template.markdown === form.markdown)) return
  if (form.markdown && !await dialog.confirm({ title: '换用文章模板？', message: '此操作会替换当前正文。', confirmText: '换用模板' })) return
  if (generation !== scope || locked.value) return
  selectedTemplate.value = template.name
  form.markdown = template.markdown
}

function togglePage(key) {
  form.pageKeys = form.pageKeys.includes(key) ? form.pageKeys.filter(page => page !== key) : [...form.pageKeys, key].sort()
}

function selection() {
  return [textarea.value?.selectionStart ?? form.markdown.length, textarea.value?.selectionEnd ?? form.markdown.length]
}

async function insert(text, start, end, selectStart = text.length, selectEnd = selectStart) {
  const markdown = form.markdown.slice(0, start) + text + form.markdown.slice(end)
  if (markdown.length > 50000) {
    editorError.value = 'Markdown 正文最多 50000 个字符，请删减后重试。'
    return
  }
  editorError.value = ''
  form.markdown = markdown
  await nextTick()
  textarea.value?.focus()
  textarea.value?.setSelectionRange(start + selectStart, start + selectEnd)
}

function format(tool) {
  const [start, end] = selection()
  if (tool.block) return insert(tool.block, start, end)
  if (tool.line) {
    const lineStart = start === 0 ? 0 : form.markdown.lastIndexOf('\n', start - 1) + 1
    return insert(tool.line, lineStart, lineStart, start - lineStart + tool.line.length, end - lineStart + tool.line.length)
  }
  const value = form.markdown.slice(start, end) || tool.placeholder
  return insert(tool.wrap + value + (tool.end || tool.wrap), start, end, tool.wrap.length, tool.wrap.length + value.length)
}

async function jumpToLine(line) {
  editorView.value = 'write'
  await nextTick()
  const input = textarea.value
  if (!input) return
  const start = input.value.split('\n').slice(0, line - 1).reduce((offset, text) => offset + text.length + 1, 0)
  input.setSelectionRange(start, start)
  input.focus()
}

async function copy(text) {
  try {
    await navigator.clipboard.writeText(text)
    actionError.value = ''
    notice.value = '已复制到剪贴板'
  } catch {
    actionError.value = '无法访问剪贴板，请手动复制正文。'
  }
}

function copyQq() {
  return copy([form.title.trim() && '# ' + form.title.trim(), form.markdown.trim()].filter(Boolean).join('\n\n'))
}

function pickFile(event) {
  const file = event.target.files?.[0]
  event.target.value = ''
  if (file) void uploadImage(file)
}

function pasteImage(event) {
  const file = [...(event.clipboardData?.files || [])].find(item => item.type.startsWith('image/'))
  if (!file) return
  event.preventDefault()
  if (!locked.value && current.value?.status !== 'DELETED') void uploadImage(file)
}

function cancelUpload() {
  upload.value?.controller.abort()
  upload.value = null
}

async function uploadImage(file) {
  if (locked.value || !owner.value) return
  actionError.value = ''
  editorError.value = ''
  if (!['image/jpeg', 'image/png', 'image/webp'].includes(file.type) || file.size > 10 * 1024 * 1024) {
    editorError.value = '截图上传失败，请选择 10 MiB 以内的 JPG、PNG 或 WebP 图片。'
    return
  }
  const [start, end] = selection()
  const controller = new AbortController()
  const task = { controller, name: file.name || '剪贴板图片' }
  upload.value = task
  const localUrl = URL.createObjectURL(file)
  try {
    const bitmap = new Image()
    bitmap.src = localUrl
    await bitmap.decode()
    if (upload.value !== task) return
    const ratio = bitmap.naturalWidth / bitmap.naturalHeight
    const width = Math.min(bitmap.naturalWidth, ratio < 1 ? 200 : 600, Math.max(1, Math.floor(4096 * ratio)))
    const height = Math.min(4096, Math.max(1, Math.round(width / ratio)))
    const extension = { 'image/jpeg': '.jpg', 'image/png': '.png', 'image/webp': '.webp' }[file.type]
    const named = /\.(jpe?g|png|webp)$/i.test(file.name) ? file : new File([file], 'screenshot' + extension, { type: file.type })
    const response = await uploadHelpImage(owner.value, named, { articleId: current.value?.id, signal: controller.signal })
    if (upload.value !== task) return
    const imageUrl = /^https?:\/\//i.test(response?.url) ? resolveHelpImage(response.url) : null
    if (!imageUrl || imageUrl.startsWith('/')) throw new Error('媒体服务返回的网址与站点媒体配置不匹配。')
    const newline = form.markdown && start > 0 && form.markdown[start - 1] !== '\n' ? '\n' : ''
    upload.value = null
    await insert(newline + '![说明 #' + width + 'px #' + height + 'px](' + imageUrl + ')\n', start, end)
  } catch (error) {
    if (upload.value === task) editorError.value = error?.message ? '截图上传失败。' + error.message : '截图上传失败，请重试。'
  } finally {
    URL.revokeObjectURL(localUrl)
    if (upload.value === task) upload.value = null
  }
}

watch(owner, actor => {
  scope += 1
  cancelUpload()
  entries.value = []
  categories.value = [uncategorized]
  pages.value = []
  categoriesOpen.value = false
  clearEditor()
  listLoading.value = detailLoading.value = busy.value = false
  listNotice.value = listActionError.value = ''
  if (actor) void loadList()
}, { immediate: true, flush: 'sync' })
onBeforeUnmount(() => { scope += 1; cancelUpload() })
</script>
