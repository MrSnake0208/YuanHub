<template>
  <div>
    <IslandSidebar />
    <DraftGuard v-if="guardReady" ref="draftGuard" :dirty="dirty" />
    <main id="main-content" class="adm-catalog adm-main adm-main-workspace help-admin" :class="{ 'adm-show-detail': mobileDetail && !historyOpen }">
      <div class="adm-wrap">
        <HelpHistory v-if="historyOpen && current" :article="current" :actor="owner" :categories="categories" :pages="pages"
          :locked="locked || !!conflict" :action-error="actionError" @back="closeHistory" @restore="restoreHistory" />
        <template v-else>
          <AdminPageHeader title="帮助中心管理">
            <template v-if="owner && !listLoading && !listError" #context>共 <b>{{ entries.length }}</b> 篇</template>
            <template v-if="owner" #actions>
              <button class="adm-icon touch-target" type="button" aria-label="刷新文章列表" title="刷新文章列表" :disabled="locked" @click="refreshList">
                <RefreshCw :size="16" :class="{ 'adm-spin': listLoading }" aria-hidden="true" />
              </button>
              <div ref="pageMenu" class="adm-pop-anchor" @focusout="closeMenuOnBlur" @keydown.esc.stop.prevent="closeMenu(true)">
                <button class="adm-icon touch-target" type="button" aria-label="更多目录操作" title="更多目录操作"
                  :aria-expanded="openMenu === 'page'" aria-controls="adm-help-page-menu" :disabled="locked || !!listError" @click="toggleMenu('page')">
                  <Ellipsis :size="16" aria-hidden="true" />
                </button>
                <div v-if="openMenu === 'page'" id="adm-help-page-menu" class="adm-pop">
                  <button type="button" @click="closeMenu(true); categoriesOpen = true"><FolderOpen :size="16" aria-hidden="true" />分类管理</button>
                </div>
              </div>
              <button id="help-new-article" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新建文章" :disabled="locked || !!listError" @click="startNew">
                <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新建文章</span>
              </button>
            </template>
          </AdminPageHeader>

          <div v-if="!owner" class="adm-empty" role="alert">
            <TriangleAlert :size="28" aria-hidden="true" /><strong>当前账号没有帮助中心管理权限。</strong>
          </div>
          <template v-else>
            <div class="adm-toolbar help-admin-toolbar">
              <div class="adm-seg" role="group" aria-label="文章列表视图">
                <button type="button" :aria-pressed="!showDeleted" :disabled="locked" @click="changeList(false)">全部文章 {{ activeCount }}</button>
                <button type="button" :aria-pressed="showDeleted" :disabled="locked" @click="changeList(true)">已删除 {{ entries.length - activeCount }}</button>
              </div>
              <label class="adm-search">
                <Search :size="16" aria-hidden="true" />
                <input id="help-admin-search" v-model="query" type="search" aria-label="搜索文章标题、问法或 ID" placeholder="搜索标题、问法或 ID" />
              </label>
              <div v-if="!showDeleted" class="help-admin-filters">
                <select v-model="categoryFilter" class="adm-select" aria-label="按分类筛选">
                  <option value="">全部分类</option>
                  <option v-for="category in categories" :key="category.id" :value="category.id">{{ category.name }}</option>
                </select>
                <select v-model="statusFilter" class="adm-select" aria-label="按状态筛选">
                  <option value="">全部状态</option>
                  <option v-for="(label, status) in liveStatuses" :key="status" :value="status">{{ label }}</option>
                </select>
              </div>
              <span class="adm-count" aria-live="polite">显示 <b>{{ listLoading || listError ? '—' : filtered.length }}</b> / 共 {{ listLoading || listError ? '—' : showDeleted ? entries.length - activeCount : activeCount }}</span>
            </div>

            <div class="adm-split">
              <section class="adm-pane adm-pane-list" aria-label="文章列表" :aria-busy="listLoading">
                <div class="adm-pane-body">
                  <p v-if="listLoading" class="adm-sr-only" role="status">正在加载文章…</p>
                  <ul v-if="listLoading && !entries.length" class="adm-catalog-list" aria-hidden="true">
                    <li v-for="n in 6" :key="n" class="adm-catalog-row adm-return-target adm-catalog-skeleton adm-catalog-skeleton-article">
                      <i v-for="line in 3" :key="line" class="skeleton-fill skeleton-line" />
                    </li>
                  </ul>
                  <div v-else-if="listError" class="adm-empty" role="alert">
                    <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ listError }}</strong>
                    <button class="adm-btn adm-btn-sm" type="button" :disabled="locked" @click="refreshList">重试</button>
                  </div>
                  <template v-else>
                    <p v-if="showDeleted" class="help-deleted-list-note">已删除文章不会公开显示，可恢复为未发布草稿。</p>
                    <div v-if="!filtered.length" class="adm-empty">
                      <component :is="query || (activeCount && !showDeleted) ? SearchX : FileText" :size="28" aria-hidden="true" />
                      <strong>{{ showDeleted ? (query ? '没有匹配的已删除文章' : '已删除列表为空') : (activeCount ? '没有符合筛选条件的文章' : '暂无帮助文章') }}</strong>
                      <button v-if="query || (!showDeleted && activeCount)" type="button" class="adm-btn adm-btn-sm" @click="resetFilters">清除筛选</button>
                    </div>
                    <ul v-else class="adm-catalog-list">
                      <li v-for="entry in filtered" :key="entry.id" :class="{ 'help-deleted-row': showDeleted }">
                        <button :id="'help-edit-' + entry.id" class="adm-catalog-row adm-return-target" type="button" :aria-pressed="selectedId === entry.id"
                          :disabled="locked" @click="openEntry(entry.id)">
                          <span class="adm-catalog-title">
                            <strong class="adm-trunc" :title="entry.title">{{ entry.title }}</strong>
                            <span v-if="entry.status !== 'PUBLISHED' && !showDeleted" class="adm-badge" :class="badgeClass(entry.status)">{{ statuses[entry.status] }}</span>
                            <span v-if="selectedId === entry.id && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                          </span>
                          <span class="adm-catalog-meta adm-trunc">
                            <template v-if="showDeleted">{{ entry.deleted_by }} 删除于 {{ formatTime(entry.deleted_at) }}</template>
                            <template v-else>{{ rowMetadata(entry) }}</template>
                          </span>
                          <span class="adm-mono adm-catalog-meta adm-trunc" :title="entry.id">{{ entry.id }}</span>
                        </button>
                        <button v-if="showDeleted" class="adm-btn adm-btn-sm touch-target" type="button" :disabled="locked" @click="restoreDeleted(entry)">
                          <RotateCcw :size="13" aria-hidden="true" />恢复
                        </button>
                      </li>
                    </ul>
                    <p v-if="listActionError" class="adm-alert help-admin-feedback" role="alert">{{ listActionError }}</p>
                  </template>
                </div>
              </section>

              <section class="adm-pane adm-pane-detail adm-detail-fill" aria-label="文章编辑" :aria-busy="locked">
                <div v-if="selectedId === null && listLoading" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
                  <i class="skeleton-fill skeleton-title" /><i v-for="n in 5" :key="n" class="skeleton-fill skeleton-control" />
                </div>
                <div v-else-if="selectedId === null" class="adm-empty">
                  <FileText :size="28" aria-hidden="true" />
                  <strong>{{ listError ? '暂时无法读取文章' : filtered.length ? '选择一篇文章进行编辑' : '没有可编辑的文章' }}</strong>
                  <span v-if="!listError && !activeCount && !showDeleted">通过「新建文章」添加第一篇。</span>
                </div>
                <template v-else>
                  <button ref="backTrigger" class="adm-back" type="button" :disabled="locked" @click="backToList">
                    <ArrowLeft :size="18" aria-hidden="true" />返回列表
                  </button>
                  <header class="adm-pane-head">
                    <div class="help-editor-heading">
                      <h2 ref="panelTitle" tabindex="-1">
                        <span class="adm-trunc" :title="form.title">{{ selectedId ? form.title || '编辑文章' : '新建文章' }}</span>
                        <span v-if="current" class="adm-badge" :class="badgeClass(current.status)">{{ statuses[current.status] }}</span>
                      </h2>
                      <p v-if="selectedId" class="adm-pane-sub adm-trunc">{{ [categoryPath(form.categoryId), selectedId].filter(Boolean).join(' · ') }}</p>
                    </div>
                    <div v-if="current" ref="articleMenu" class="adm-pane-tools adm-pop-anchor"
                      @focusout="closeMenuOnBlur" @keydown.esc.stop.prevent="closeMenu(true)">
                      <button ref="historyButton" class="adm-icon touch-target" type="button" aria-label="更多文章操作" title="更多文章操作"
                        :disabled="locked" :aria-expanded="openMenu === 'article'" aria-controls="adm-help-article-menu" @click="toggleMenu('article')">
                        <Ellipsis :size="16" aria-hidden="true" />
                      </button>
                      <div v-if="openMenu === 'article'" id="adm-help-article-menu" class="adm-pop">
                        <RouterLink v-if="current.published" class="adm-btn adm-btn-quiet adm-pop-link" @click="closeMenu(true)"
                          :to="{ name: 'help-article', params: { id: current.id } }">
                          <ExternalLink :size="15" aria-hidden="true" />查看公开版 v{{ current.published.revision }}
                        </RouterLink>
                        <button type="button" @click="openHistory"><History :size="15" aria-hidden="true" />历史版本</button>
                        <button v-if="current.status !== 'DELETED' && current.published" class="help-menu-danger" type="button"
                          :disabled="!!conflict" @click="closeMenu(true); withdraw()"><Archive :size="15" aria-hidden="true" />撤下</button>
                        <button v-if="current.status !== 'DELETED'" class="help-menu-danger" type="button" :disabled="!!conflict"
                          @click="closeMenu(true); deleteArticle()"><Trash2 :size="15" aria-hidden="true" />移到已删除</button>
                      </div>
                    </div>
                  </header>

                  <div v-if="conflict" class="adm-alert help-admin-feedback" role="alert">
                    <TriangleAlert :size="16" aria-hidden="true" />
                    <span>
                      <strong>版本冲突 · 本地基于 r{{ current?.version }}<template v-if="conflict.version != null">，服务器为 r{{ conflict.version }}</template></strong>
                      <br v-if="conflict.updated_at" /><template v-if="conflict.updated_at">{{ conflict.updated_by }} 于 {{ formatTime(conflict.updated_at) }} 更新了此文章。</template>
                      <br />本地修改已保留，可复制后再加载最新内容。
                    </span>
                    <div class="help-conflict-actions">
                      <button class="adm-btn adm-btn-sm" type="button" @click="copy(form.markdown)">复制本地正文</button>
                      <button class="adm-btn adm-btn-sm" type="button" :disabled="locked" @click="select(selectedId, true)">读取最新</button>
                    </div>
                  </div>
                  <div v-else-if="actionError" class="adm-alert help-admin-feedback" role="alert">
                    <TriangleAlert :size="16" aria-hidden="true" /><span>{{ actionError }}</span>
                    <div v-if="invalidLines.length">出错行：
                      <button v-for="line in invalidLines" :key="line" class="help-link-inline" type="button" @click="jumpToLine(line)">第 {{ line }} 行</button>
                    </div>
                  </div>

                  <div ref="editorBody" class="adm-pane-body">
                    <template v-if="detailLoading && !current">
                      <p class="adm-sr-only" role="status">正在读取文章…</p>
                      <div class="adm-editor-skeleton" aria-hidden="true"><i class="skeleton-fill skeleton-title" /><i v-for="n in 5" :key="n" class="skeleton-fill skeleton-control" /></div>
                    </template>
                    <div v-else-if="detailError" class="adm-alert help-admin-feedback" role="alert">
                      <TriangleAlert :size="16" aria-hidden="true" /><span>{{ detailError }}</span>
                      <button class="adm-btn adm-btn-sm" type="button" :disabled="locked" @click="select(selectedId, true)">重新加载文章</button>
                    </div>

                    <form v-if="displayEditor" id="adm-help-form" class="adm-form" :class="{ 'adm-form-busy': busy }" @submit.prevent="saveDraft">
                    <div v-if="!selectedId" class="help-template-strip" aria-label="选择文章模板" role="group">
                      <span class="help-template-strip-label">选择模板</span>
                      <div class="help-template-cards">
                        <button v-for="template in templates" :key="template.name" class="help-template-card" :class="{ 'is-selected': selectedTemplate === template.name }"
                          type="button" :aria-pressed="selectedTemplate === template.name" :disabled="locked" @click="applyTemplate(template)">
                          <strong>{{ template.name }}</strong><small>{{ template.summary }}</small>
                        </button>
                      </div>
                    </div>
                    <fieldset class="adm-fieldset" :disabled="locked || current?.status === 'DELETED'">
                      <legend>文章信息</legend>
                      <label class="adm-field"><span>问题标题</span>
                        <input v-model="form.title" required maxlength="120" placeholder="例如：星石识别教程：截图要求、分类与重叠处理" />
                      </label>
                      <div class="adm-grid-2 help-article-category">
                        <div class="adm-field">
                          <div class="help-field-label-row">
                            <label for="help-field-cat">所属分类</label>
                            <button class="help-link-inline" type="button" :disabled="locked" @click="categoriesOpen = true">管理分类</button>
                          </div>
                          <select id="help-field-cat" v-model="form.categoryId">
                            <option v-for="category in categories" :key="category.id" :value="category.id">{{ category.name }}</option>
                          </select>
                        </div>
                        <label class="adm-field"><span>文章 ID</span>
                          <input v-if="!selectedId" v-model="form.id" class="adm-mono" required minlength="2" maxlength="48" pattern="[a-z0-9][a-z0-9\-]{0,46}[a-z0-9]"
                            autocapitalize="off" autocomplete="off" spellcheck="false" placeholder="starstone-ocr" />
                          <input v-else :value="selectedId" class="adm-mono" readonly />
                        </label>
                      </div>
                      <div class="adm-field">
                        <div class="help-field-label-row">
                          <span class="help-field-label-text">关联页面（在这些页面顶部显示帮助）</span>
                          <span class="help-field-counter">已选 {{ form.pageKeys.length }} 个</span>
                        </div>
                        <div class="help-page-picker" role="group" aria-label="选择关联页面">
                          <button v-for="page in pages" :key="page.key" class="help-page-chip touch-target" type="button"
                            :class="{ 'is-selected': form.pageKeys.includes(page.key) }" :aria-pressed="form.pageKeys.includes(page.key)" @click="togglePage(page.key)">
                            <Check v-if="form.pageKeys.includes(page.key)" :size="13" aria-hidden="true" />{{ page.name }}
                          </button>
                        </div>
                      </div>
                      <div class="adm-grid-2">
                        <label class="adm-field"><span>常用问法 <em>每行一条，用于搜索和 QQ 匹配</em></span>
                          <textarea v-model="form.aliases" rows="2" placeholder="星石怎么识别&#10;星石截图怎么截" />
                        </label>
                        <label class="adm-field"><span>文章排序 <em>小的在前</em></span>
                          <input v-model.number="form.sortOrder" type="number" min="-2147483648" max="2147483647" step="1" />
                        </label>
                      </div>
                    </fieldset>

                    <div class="help-editor-body-card">
                      <div class="help-editor-body-head">
                        <div class="adm-seg help-editor-views" role="group" aria-label="切换编辑与预览">
                          <button v-for="view in views" :key="view.id" type="button" :aria-pressed="editorView === view.id"
                            :disabled="!!upload" @click="editorView = view.id">
                            <component :is="view.icon" v-if="view.icon" :size="13" aria-hidden="true" />{{ view.label }}
                          </button>
                        </div>
                        <input ref="fileInput" type="file" hidden accept="image/jpeg,image/png,image/webp" @change="pickFile" />
                        <div class="help-body-actions">
                          <button class="adm-btn adm-btn-sm touch-target" type="button" :disabled="!form.markdown.trim()" @click="copyQq">
                            <Copy :size="14" aria-hidden="true" />复制 QQ 版
                          </button>
                          <button v-if="editorView === 'write' && current?.status !== 'DELETED'" class="adm-btn adm-btn-sm touch-target"
                            type="button" :disabled="locked" @click="fileInput?.click()"><ImagePlus :size="14" aria-hidden="true" />上传截图</button>
                        </div>
                      </div>

                      <template v-if="editorView === 'write'">
                        <div class="help-md-toolbar" role="group" aria-label="Markdown 格式工具栏">
                          <button v-for="tool in tools" :key="tool.label" class="help-md-tool-btn touch-target" type="button"
                            :disabled="locked || current?.status === 'DELETED'" :title="tool.label" :aria-label="tool.label" @click="format(tool)">
                            <component :is="tool.icon" :size="15" aria-hidden="true" />
                          </button>
                        </div>
                        <div v-if="upload" class="help-upload-progress-bar">
                          <div class="help-upload-progress-head">
                            <span role="status">正在上传截图：{{ upload.name }}</span>
                            <button class="help-link-inline" type="button" @click="cancelUpload">取消</button>
                          </div>
                          <progress class="help-upload-track" aria-label="截图正在上传" />
                        </div>
                        <p v-if="editorError" class="action-feedback" role="alert">{{ editorError }}</p>
                      </template>
                      <div v-if="editorView !== 'web' && qqDraft.issues.length" class="help-syntax-warning">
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
                        <label class="adm-sr-only" for="help-markdown-textarea">Markdown 正文</label>
                        <textarea id="help-markdown-textarea" ref="textarea" v-model="form.markdown" class="help-editor-textarea"
                          rows="13" maxlength="50000" spellcheck="false" :readonly="locked || current?.status === 'DELETED'"
                          placeholder="输入正文，或直接粘贴截图" @paste="pasteImage" />
                        <div class="help-editor-drop-foot">粘贴或上传截图后会生成公开网址，并自动插入 QQ 图片尺寸。</div>
                      </template>
                      <div v-else class="help-preview-stage">
                        <div class="help-preview-binding-bar">
                          <span class="help-preview-binding-label">出现在这些页面的「帮助」按钮：</span>
                          <span v-for="page in boundPages" :key="page.key" class="help-preview-binding-pill">{{ page.name }}</span>
                          <span v-if="!boundPages.length" class="help-preview-binding-none">暂未关联功能页</span>
                        </div>
                        <div v-if="editorView === 'web'" class="help-preview-web-frame">
                          <h3 class="help-preview-article-title">{{ form.title || '未填写问题标题' }}</h3>
                          <HelpArticleBody v-if="form.markdown.trim()" :markdown="form.markdown" embedded zoom @open-image="imagePreview = $event" />
                          <p v-else class="help-preview-placeholder">填写正文后可在此查看排版与图片。</p>
                        </div>
                        <div v-else class="help-preview-qq-wrap">
                          <div class="help-qq-bubble">
                            <div class="help-qq-bubble-head">
                              <span class="help-qq-bot-avatar" aria-hidden="true">鸢</span>
                              <div class="help-qq-bot-meta"><strong>鸢鸢相抱 · AstrBot</strong><span class="help-qq-bot-tag">官方机器人</span></div>
                            </div>
                            <div class="help-qq-bubble-body">
                              <p class="help-qq-doc-title">{{ form.title || '未填写问题标题' }}</p>
                              <HelpArticleBody v-if="form.markdown.trim()" :markdown="form.markdown" :qq-draft="qqDraft" embedded zoom @open-image="imagePreview = $event" />
                              <p v-else class="help-preview-placeholder">填写正文后可预览 QQ 群机器人消息。</p>
                            </div>
                          </div>
                        </div>
                      </div>
                    </div>
                    </form>
                  </div>

                  <footer v-if="displayEditor" class="adm-pane-foot adm-save-wrap-mobile">
                    <span class="adm-save-state" :class="{ 'adm-save-state-dirty': dirty && !busy }" role="status">
                      {{ busy ? '正在保存…' : upload ? '正在上传截图…' : dirty ? '有未保存修改' : !selectedId ? '尚未创建' : current?.version > 0 ? 'r' + current.version + ' · 已保存' : '已保存' }}
                    </span>
                    <button v-if="!selectedId || dirty || conflict" class="adm-btn touch-target" type="button" :disabled="locked" @click="discardChanges">放弃修改</button>
                    <button v-if="current?.status === 'DELETED'" class="adm-btn adm-btn-primary touch-target" type="button" :disabled="locked || !!conflict" @click="restoreDeleted(current)">
                      <LoaderCircle v-if="busy" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                      <span :class="{ 'adm-btn-saving-label': busy }">恢复为草稿</span>
                    </button>
                    <button v-else-if="canPublish" class="adm-btn adm-btn-primary touch-target" type="button" :disabled="locked || !!conflict" @click="publish">
                      <LoaderCircle v-if="busy" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                      <span :class="{ 'adm-btn-saving-label': busy }">发布</span>
                    </button>
                    <button v-else form="adm-help-form" class="adm-btn adm-btn-primary touch-target" type="submit" :disabled="locked || !!conflict || !dirty"
                      :title="dirty && current ? '先保存草稿，再发布' : undefined" :aria-label="busy ? '正在保存' : undefined">
                      <LoaderCircle v-if="busy" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                      <span :class="{ 'adm-btn-saving-label': busy }">保存草稿</span>
                    </button>
                  </footer>
                </template>
              </section>
            </div>
            <p v-if="notice || listNotice" class="adm-notice help-admin-notice" role="status">{{ notice || listNotice }}</p>
          </template>
        </template>
      </div>
      <HelpCategoryManager v-if="owner" :open="categoriesOpen" :actor="owner" :categories="categories" :entries="entries"
        @close="categoriesOpen = false" @changed="onCategoriesChanged" />
      <ImageLightbox v-if="imagePreview" v-model:index="imagePreview.index" :images="imagePreview.images" />
    </main>
  </div>
</template>

<script setup>
import { computed, defineComponent, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef, toRef, watch } from 'vue'
import {
  Archive, ArrowLeft, Bold, Check, Copy, Ellipsis, ExternalLink, Eye, FileText, FolderOpen, Heading1, Heading2, History, ImagePlus,
  Italic, Link2, List, ListOrdered, LoaderCircle, MessageSquare, Minus, Plus, Quote, RefreshCw, RotateCcw, Search, SearchX, Strikethrough, Trash2, TriangleAlert
} from '@lucide/vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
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
import '@/styles/skeleton.css'
import './helpAdmin.css'

const uncategorized = { id: 'uncategorized', name: '未分类' }
const liveStatuses = { DRAFT: '未发布', PUBLISHED: '已发布', UNPUBLISHED_CHANGES: '有未发布修改', WITHDRAWN: '已撤下' }
const statuses = { ...liveStatuses, DELETED: '已删除' }
const badgeClass = status => 'adm-badge-' + ({ PUBLISHED: 'line', UNPUBLISHED_CHANGES: 'warn', WITHDRAWN: 'danger', DELETED: 'danger' }[status] || 'info')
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
const mobileDetail = ref(false)
const backTrigger = ref(null)
const editorBody = ref(null)
const openMenu = ref('')
const pageMenu = ref(null)
const articleMenu = ref(null)
let listScrollY = 0
let listReturnId = ''
let historyScrollTop = 0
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
const categoryPath = id => {
  const name = id && id !== uncategorized.id ? categories.value.find(category => category.id === id)?.name : ''
  return name && name !== '无' ? name : ''
}
const rowMetadata = entry => [
  categoryPath(entry.category_id),
  (entry.page_keys?.length || 0) + ' 个关联页面',
  entry.sort_order ? '#' + entry.sort_order : ''
].filter(Boolean).join(' · ')
const formatTime = value => value ? new Date(value).toLocaleString('zh-CN', { hour12: false }) : ''
const locked = computed(() => busy.value || detailLoading.value || listLoading.value || !!upload.value)
const displayEditor = computed(() => selectedId.value === '' || !!current.value)
const dirty = computed(() => selectedId.value !== null && JSON.stringify(form) !== JSON.stringify(formFrom(current.value)))
const canPublish = computed(() => !!current.value && !['PUBLISHED', 'DELETED'].includes(current.value.status) && !dirty.value && !!form.markdown.trim())
const guardReady = ref(false)
const draftGuard = ref(null)
const DraftGuard = defineComponent({
  props: { dirty: Boolean },
  setup(props, { expose }) {
    expose({ confirm: useUnsavedChanges(toRef(props, 'dirty'), '帮助文章', { allowHashChange: true }) })
    return () => null
  }
})
const confirmDiscard = () => draftGuard.value.confirm()
const qqDraft = computed(() => inspectQqMarkdown(form.markdown))
watch(() => form.markdown, () => {
  imagePreview.value = null
  if (!invalidLines.value.length) return
  invalidLines.value = []
  actionError.value = ''
})

function clearEditor(id = null) {
  imagePreview.value = null
  closeMenu()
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

function toggleMenu(menu) {
  openMenu.value = openMenu.value === menu ? '' : menu
}
function closeMenu(restore = false) {
  if (restore) (openMenu.value === 'page' ? pageMenu.value : articleMenu.value)?.querySelector('button')?.focus()
  openMenu.value = ''
}
function closeMenuOnBlur(event) {
  if (!event.currentTarget.contains(event.relatedTarget)) closeMenu()
}
function closeMenuOnOutside(event) {
  const anchor = openMenu.value === 'page' ? pageMenu.value : articleMenu.value
  if (openMenu.value && !anchor?.contains(event.target)) closeMenu()
}
function openHistory() {
  closeMenu()
  historyScrollTop = mobileDetail.value ? window.scrollY : editorBody.value?.scrollTop || 0
  historyOpen.value = true
  if (mobileDetail.value) window.scrollTo({ top: 0, behavior: 'instant' })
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
  if (editorBody.value) editorBody.value.scrollTop = 0
  return generation === scope
}

async function refreshList() {
  const generation = scope
  await loadList()
  if (generation === scope && !listError.value && selectedId.value === null && filtered.value.length) {
    await nextTick()
    if (generation === scope && selectedId.value === null) await select(filtered.value[0].id)
  }
}

async function showDetail(rowId) {
  if (!window.matchMedia('(max-width: 767px)').matches) {
    await nextTick()
    panelTitle.value?.focus({ preventScroll: true })
    return
  }
  if (!mobileDetail.value) {
    listScrollY = window.scrollY
    listReturnId = rowId
  }
  mobileDetail.value = true
  await nextTick()
  window.scrollTo({ top: 0, behavior: 'instant' })
  backTrigger.value?.focus({ preventScroll: true })
}

async function openEntry(id) {
  if (selectedId.value === id || await select(id)) await showDetail('help-edit-' + id)
}

async function startNew() {
  if (await select('')) {
    showDeleted.value = false
    await showDetail('help-new-article')
  }
}

async function showList() {
  mobileDetail.value = false
  await nextTick()
  window.scrollTo({ top: listScrollY, behavior: 'instant' })
  const row = document.getElementById(listReturnId) || document.getElementById('help-admin-search')
  row?.focus({ preventScroll: true })
}

async function backToList() {
  const generation = scope
  if (locked.value || !await confirmDiscard() || generation !== scope || locked.value) return
  if (!selectedId.value) clearEditor()
  else if (dirty.value) {
    Object.assign(form, formFrom(current.value))
    actionError.value = editorError.value = ''
    invalidLines.value = []
  }
  await showList()
}

async function discardChanges() {
  const generation = scope
  if (locked.value) return
  if (conflict.value) return select(selectedId.value, true)
  if (!selectedId.value) {
    clearEditor()
    if (mobileDetail.value) return showList()
    if (filtered.value.length) return select(filtered.value[0].id)
  } else if (await confirmDiscard() && generation === scope && !locked.value) {
    Object.assign(form, formFrom(current.value))
    actionError.value = editorError.value = ''
    invalidLines.value = []
  }
}

async function changeList(deleted) {
  if (showDeleted.value === deleted || locked.value) return
  const generation = scope
  if (!await confirmDiscard() || generation !== scope || locked.value) return
  clearEditor()
  listActionError.value = ''
  listNotice.value = ''
  showDeleted.value = deleted
  if (filtered.value.length) await select(filtered.value[0].id)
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
    await showDetail('help-edit-' + entry.id)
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
  if (mobileDetail.value) window.scrollTo({ top: historyScrollTop, behavior: 'instant' })
  else if (editorBody.value) editorBody.value.scrollTop = historyScrollTop
  historyButton.value?.focus({ preventScroll: true })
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
  mobileDetail.value = false
  clearEditor()
  listLoading.value = detailLoading.value = busy.value = false
  listNotice.value = listActionError.value = ''
  if (actor) void refreshList()
}, { immediate: true, flush: 'sync' })
onMounted(() => {
  // 首屏路由挂载完成后再注册离开守卫，避免被 RouterView 初始化清空。
  guardReady.value = true
  document.addEventListener('pointerdown', closeMenuOnOutside)
})
onBeforeUnmount(() => {
  scope += 1
  cancelUpload()
  document.removeEventListener('pointerdown', closeMenuOnOutside)
})
</script>
