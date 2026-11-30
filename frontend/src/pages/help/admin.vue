<template>
  <div class="help-page">
    <IslandSidebar />
    <main id="main-content">
      <header class="page-header page-header--mobile-context page-header--keep-title">
        <div class="wrap">
          <router-link class="page-header-back" to="/manage">返回管理工作台</router-link>
          <h1 class="page-header-title">帮助中心管理</h1>
        </div>
      </header>

      <div v-if="!owner" class="wrap help-content">
        <p class="help-panel" role="alert">当前账号没有帮助中心管理权限。</p>
      </div>
      <div v-else class="wrap help-content help-workspace" :class="{ editing: selectedId !== null }">
        <section class="help-panel article-index" aria-labelledby="help-index-title" :aria-busy="listLoading">
          <header class="panel-header">
            <h2 id="help-index-title">文章列表</h2>
            <button id="help-new-article" class="help-button" type="button" :disabled="locked" @click="select('')">新建</button>
          </header>
          <p v-if="listLoading" role="status">正在加载文章…</p>
          <div v-else-if="listError" role="alert">
            <p class="help-error">{{ listError }}</p>
            <button class="help-button" type="button" :disabled="locked" @click="loadList">重试</button>
          </div>
          <p v-else-if="!entries.length">暂无文章。</p>
          <ul v-if="entries.length" class="article-rows">
            <li v-for="entry in entries" :key="entry.id">
              <button :id="'help-edit-' + entry.id" type="button" :aria-current="selectedId === entry.id ? 'true' : undefined"
                :disabled="locked" @click="select(entry.id)">
                <strong>{{ entry.title }}</strong>
                <span>{{ statuses[entry.status] }} · {{ entry.id }}</span>
              </button>
            </li>
          </ul>
        </section>

        <section class="help-panel article-editor" aria-labelledby="help-editor-title" :aria-busy="locked">
          <template v-if="selectedId === null">
            <h2 id="help-editor-title">文章编辑</h2>
            <p>从列表选择文章，或新建一篇。</p>
          </template>
          <template v-else>
            <header class="panel-header">
              <h2 id="help-editor-title" ref="panelTitle" tabindex="-1">{{ selectedId ? '编辑文章' : '新建文章' }}</h2>
              <button class="help-button" type="button" :disabled="locked" @click="backToList">返回文章列表</button>
            </header>
            <p v-if="detailLoading" role="status">正在读取文章…</p>
            <div v-else-if="detailError" role="alert">
              <p class="help-error">{{ detailError }}</p>
              <button class="help-button" type="button" @click="select(selectedId, true)">重新加载文章</button>
            </div>
            <p v-if="current" class="article-status">
              {{ statuses[current.status] }}<span v-if="current.published"> · 公开修订 {{ current.published.revision }}</span>
              <router-link v-if="current.published" :to="'/help/' + current.id">查看公开版</router-link>
            </p>

            <form v-if="!selectedId || current" @submit.prevent="saveDraft">
              <fieldset class="article-fields" :disabled="locked">
                <label>文章 ID
                  <input v-if="!selectedId" v-model="form.id" required minlength="2" maxlength="48" pattern="[a-z0-9][a-z0-9\-]{0,46}[a-z0-9]"
                    autocapitalize="off" autocomplete="off" spellcheck="false" aria-describedby="help-id-hint" placeholder="usage" />
                  <input v-else :value="selectedId" readonly />
                  <small v-if="!selectedId" id="help-id-hint">使用 2 至 48 个小写英文字母、数字或连字符，首尾须为字母或数字。保存后固定为链接的一部分。</small>
                </label>
                <label>问题标题
                  <input v-model="form.title" required maxlength="120" />
                </label>
                <label>常用问法（可选）
                  <textarea v-model="form.aliases" rows="3" aria-describedby="help-aliases-hint" />
                  <small id="help-aliases-hint">每行一条，最多 10 条，每条最多 120 个字符。</small>
                </label>
                <label>Markdown 正文
                  <textarea v-model="form.markdown" class="markdown-input" rows="12" maxlength="50000" spellcheck="false"
                    aria-describedby="help-markdown-hint" />
                  <small id="help-markdown-hint">支持表格和链接，图片显示为替代文字。</small>
                </label>
              </fieldset>

              <div class="article-actions">
                <button class="help-button" :class="{ 'help-button--primary': !canPublish }" type="submit"
                  :disabled="locked || conflict || !dirty">保存草稿</button>
                <button v-if="current" class="help-button" :class="{ 'help-button--primary': canPublish }" type="button"
                  :disabled="locked || conflict || !canPublish" @click="publish">发布</button>
                <button v-if="current?.published" class="help-button help-button--danger" type="button"
                  :disabled="locked || conflict" @click="withdraw">撤下</button>
              </div>
              <p v-if="busy" role="status">正在处理…</p>
              <p v-else-if="notice" role="status">{{ notice }}</p>
              <p v-if="dirty && current && !conflict" class="article-hint">先保存草稿，再发布修改。</p>
              <div v-if="actionError" role="alert">
                <p class="help-error">{{ actionError }}</p>
                <p v-if="conflict">本地修改仍保留，可以复制后重新加载文章。</p>
                <button v-if="conflict && !detailError" class="help-button" type="button" :disabled="locked"
                  @click="select(selectedId, true)">重新加载文章</button>
              </div>
            </form>

            <details v-if="!selectedId || current" class="article-preview">
              <summary>实时预览</summary>
              <h3>{{ form.title || '问题标题' }}</h3>
              <HelpArticleBody v-if="form.markdown.trim()" :markdown="form.markdown" />
              <p v-else>填写正文后在这里预览。</p>
            </details>
          </template>
        </section>
      </div>
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, reactive, ref, watch } from 'vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import HelpArticleBody from '@/components/help/HelpArticleBody.vue'
import {
  createHelpDraft, getAdminHelpArticle, listAdminHelpArticles, publishHelpArticle, saveHelpDraft, withdrawHelpArticle
} from '@/api/helpArticles.js'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'
import { dialog } from '@/utils/dialog.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'
import '@/styles/page-header.css'
import './help.css'

const statuses = {
  DRAFT: '未发布',
  PUBLISHED: '已发布',
  UNPUBLISHED_CHANGES: '有未发布修改',
  WITHDRAWN: '已撤下'
}
const owner = computed(() => auth.accessToken && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.HELP_CENTER_WRITE)
  ? auth.userInfo?.id : null)
const entries = ref([])
const selectedId = ref(null)
const current = ref(null)
const panelTitle = ref(null)
const listLoading = ref(false)
const detailLoading = ref(false)
const busy = ref(false)
const listError = ref('')
const detailError = ref('')
const actionError = ref('')
const notice = ref('')
const conflict = ref(false)
const form = reactive({ id: '', title: '', aliases: '', markdown: '' })
let scope = 0

const locked = computed(() => busy.value || detailLoading.value || listLoading.value)
const dirty = computed(() => {
  if (selectedId.value === null) return false
  const saved = current.value?.working
  return form.id !== (current.value?.id ?? '') || form.title !== (saved?.title ?? '') ||
    form.aliases !== (saved?.aliases.join('\n') ?? '') || form.markdown !== (saved?.markdown ?? '')
})
const canPublish = computed(() => !!current.value && current.value.status !== 'PUBLISHED' && !dirty.value && !!form.markdown.trim())
const confirmDiscard = useUnsavedChanges(dirty, '帮助文章', { allowHashChange: true })

function clearEditor(id = null) {
  selectedId.value = id
  current.value = null
  detailError.value = ''
  actionError.value = ''
  notice.value = ''
  conflict.value = false
  Object.assign(form, { id: '', title: '', aliases: '', markdown: '' })
}

function apply(detail, keepForm = false) {
  const { id, status, working } = detail
  current.value = detail
  selectedId.value = id
  if (!keepForm) Object.assign(form, { id, title: working.title, aliases: working.aliases.join('\n'), markdown: working.markdown })
  entries.value = [...entries.value.filter(entry => entry.id !== id), { id, status, title: working.title }]
    .sort((a, b) => a.id.localeCompare(b.id))
}

async function loadList() {
  const generation = scope
  listLoading.value = true
  listError.value = ''
  try {
    const result = await listAdminHelpArticles(owner.value)
    if (generation === scope) entries.value = result
  } catch (error) {
    if (generation === scope) listError.value = error.message || '暂时无法读取文章列表'
  } finally {
    if (generation === scope) listLoading.value = false
  }
}

async function select(id, reload = false) {
  const generation = scope
  if (locked.value || (!reload && selectedId.value === id) || !await confirmDiscard() || generation !== scope) return
  if (!reload) clearEditor(id)
  if (id) {
    detailLoading.value = true
    detailError.value = ''
    try {
      const detail = await getAdminHelpArticle(owner.value, id)
      if (generation !== scope) return
      apply(detail)
      conflict.value = false
      actionError.value = ''
      notice.value = ''
    } catch (error) {
      if (generation === scope) detailError.value = error.message || '暂时无法读取文章'
    } finally {
      if (generation === scope) detailLoading.value = false
    }
  }
  await nextTick()
  if (generation === scope) panelTitle.value?.focus()
}

async function backToList() {
  const generation = scope
  if (locked.value || !await confirmDiscard() || generation !== scope) return
  const rowId = selectedId.value ? 'help-edit-' + selectedId.value : 'help-new-article'
  clearEditor()
  await nextTick()
  if (generation === scope) document.getElementById(rowId)?.focus()
}

async function write(run, message, { confirm = false, keepForm = false } = {}) {
  const generation = scope
  if (locked.value || conflict.value || !owner.value) return
  busy.value = true
  actionError.value = ''
  notice.value = ''
  try {
    if (confirm) {
      const accepted = await dialog.confirm({
        title: '撤下这篇帮助文章？',
        message: '玩家将无法通过原链接阅读。草稿会保留，可再次发布。',
        type: 'danger',
        confirmText: '撤下文章'
      })
      if (!accepted || generation !== scope) return
    }
    const result = await run(owner.value)
    if (generation !== scope) return
    apply(result, keepForm)
    notice.value = message
  } catch (error) {
    if (generation !== scope) return
    conflict.value = error.code === 'version_conflict'
    actionError.value = error.message || '操作未完成，请重试'
  } finally {
    if (generation === scope) busy.value = false
  }
}

function saveDraft() {
  if (!dirty.value) return
  const body = { title: form.title.trim(), aliases: form.aliases.split('\n').map(line => line.trim()).filter(Boolean), markdown: form.markdown }
  return write(actor => current.value
    ? saveHelpDraft(actor, current.value.id, { ...body, expected_version: current.value.version })
    : createHelpDraft(actor, { ...body, id: form.id }), '草稿已保存')
}

function publish() {
  if (!canPublish.value) return
  return write(actor => publishHelpArticle(actor, current.value.id, current.value.version), '文章已发布')
}

function withdraw() {
  return write(actor => withdrawHelpArticle(actor, current.value.id, current.value.version), '文章已撤下', { confirm: true, keepForm: true })
}

watch(owner, actor => {
  scope += 1
  entries.value = []
  clearEditor()
  listLoading.value = false
  detailLoading.value = false
  busy.value = false
  if (actor) void loadList()
}, { immediate: true, flush: 'sync' })
onBeforeUnmount(() => { scope += 1 })
</script>

<style scoped>
.help-workspace { display: grid; gap: 16px; align-items: start; }
.panel-header, .article-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.panel-header { justify-content: space-between; margin-bottom: 12px; }
.help-panel h2 { margin: 0; font: 800 18px/1.4 var(--font-b); }
.article-rows { max-height: 65vh; overflow-y: auto; margin: 0; padding: 3px; list-style: none; }
.article-rows li + li { border-top: 1px solid var(--line); }
.article-rows button {
  display: grid;
  gap: 4px;
  width: 100%;
  padding: 10px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--ink);
  font: inherit;
  text-align: left;
  overflow-wrap: anywhere;
  cursor: pointer;
}
.article-rows button:hover, .article-rows button[aria-current] { background: var(--cream); }
.article-rows button[aria-current] { box-shadow: inset 2px 0 var(--theme-focus, var(--accent)); }
.article-rows button:disabled { cursor: default; }
.article-rows span, .article-status, .article-hint, .article-fields small { color: var(--ink-60); font-size: 13px; }
.article-status a { margin-inline-start: 8px; color: var(--theme-info-text, var(--brand-blue)); }
.article-fields { display: grid; min-width: 0; gap: 14px; margin: 0; padding: 0; border: 0; }
.article-fields label { display: grid; gap: 5px; font-weight: 700; }
.article-fields small { font-weight: 400; }
.article-fields :is(input, textarea) {
  width: 100%;
  min-width: 0;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--cream);
  color: var(--ink);
  font: 400 16px/1.5 var(--font-b);
}
.article-fields input[readonly] { color: var(--ink-60); }
.article-fields textarea { resize: vertical; }
.article-fields .markdown-input { font-family: ui-monospace, monospace; }
.article-actions { margin-top: 14px; }
.article-preview { margin-top: 20px; padding-top: 12px; border-top: 1px solid var(--line); }
.article-preview summary { padding-block: 6px; cursor: pointer; font-weight: 700; }
.article-preview h3 { margin: 12px 0; font: 800 20px/1.4 var(--font-s); }
@media (min-width: 768px) {
  .help-workspace { grid-template-columns: minmax(190px, 1fr) minmax(0, 3fr); }
}
@media (max-width: 767px) {
  .help-workspace:not(.editing) .article-editor, .help-workspace.editing .article-index { display: none; }
  .article-rows { max-height: none; overflow: visible; }
}
</style>
