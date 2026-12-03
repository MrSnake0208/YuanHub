<template>
  <header class="page-header page-header--mobile-context page-header--keep-title">
    <div class="wrap">
      <button type="button" class="page-header-back help-link-btn" @click="emit('back')"><ArrowLeft :size="16" aria-hidden="true" />返回文章编辑</button>
      <h1 ref="heading" class="page-header-title" tabindex="-1">历史版本 · {{ article.working.title }}</h1>
      <p class="page-header-description">选择两个版本对比。恢复旧版本会写回草稿，核对后可手动发布。</p>
    </div>
  </header>
  <div class="wrap help-content history-workspace">
    <section class="help-panel history-list-panel" aria-labelledby="help-history-list">
      <header class="panel-header"><h2 id="help-history-list">版本记录 <small class="panel-count">{{ total }}</small></h2></header>
      <p v-if="listError" class="help-error" role="alert">{{ listError }}</p>
      <p v-if="listBusy" role="status">正在读取版本…</p>
      <p v-else-if="!listError && !versions.length">暂无历史记录。下次修改时会记录当前内容和新的快照。</p>
      <ul class="history-list">
        <li v-for="item in versions" :key="item.version" class="history-row" :class="{ 'is-base': item.version === base, 'is-target': item.version === target }">
          <div class="history-row-top">
            <strong class="history-ver">v{{ item.version }}</strong>
            <span class="help-badge" :class="item.action === 'PUBLISHED' ? 'help-badge--success' : 'help-badge--info'">{{ labels[item.action] }}</span>
            <span v-if="item.version === article.published?.history_version" class="history-flag history-flag--pub">当前公开</span>
            <span v-else-if="item.version === article.version" class="history-flag">最新记录</span>
          </div>
          <div class="history-row-meta">{{ item.actor || '未记录修改人' }} <time v-if="item.created_at" :datetime="item.created_at">{{ formatTime(item.created_at) }}</time></div>
          <div class="history-row-actions">
            <button class="history-pick-btn touch-target" type="button" :class="{ 'is-picked': base === item.version }" @click="base = item.version">{{ base === item.version ? '已选为基准' : '设为基准' }}</button>
            <button class="history-pick-btn touch-target" type="button" :class="{ 'is-picked': target === item.version }" @click="target = item.version">{{ target === item.version ? '已选为对比' : '设为对比' }}</button>
          </div>
        </li>
      </ul>
      <button v-if="hasNext || listError" class="help-button help-button--sm" type="button" :disabled="listBusy" @click="loadMore">{{ listError ? '重试' : '加载更早的版本' }}</button>
    </section>
    <section class="help-panel history-diff-panel" aria-label="版本差异对比" :aria-busy="loading">
      <div v-if="versions.length" class="history-diff-head">
        <div class="history-diff-selectors">
          <label class="history-select-field">基准版本
            <select v-model.number="base"><option v-for="item in versions" :key="item.version" :value="item.version">v{{ item.version }} · {{ labels[item.action] }}</option></select>
          </label>
          <span class="history-vs" aria-hidden="true">→</span>
          <label class="history-select-field">对比版本
            <select v-model.number="target"><option v-for="item in versions" :key="item.version" :value="item.version">v{{ item.version }} · {{ labels[item.action] }}</option></select>
          </label>
        </div>
        <div class="history-diff-toolbar">
          <div v-if="diff" class="history-diff-stats" aria-live="polite"><span class="diff-stat--add">+{{ diff.added }} 行</span><span class="diff-stat--del">-{{ diff.removed }} 行</span></div>
          <div class="seg-control" role="group" aria-label="差异显示方式">
            <button type="button" :aria-pressed="!changesOnly" @click="changesOnly = false">全部行</button>
            <button type="button" :aria-pressed="changesOnly" @click="changesOnly = true">仅变化</button>
          </div>
          <button class="help-button help-button--primary help-button--sm" type="button"
            :disabled="locked || loading || !pair || article.status === 'DELETED'" @click="emit('restore', target)"><RotateCcw :size="14" aria-hidden="true" />恢复对比版到草稿</button>
        </div>
      </div>
      <p v-if="actionError" class="help-error" role="alert">{{ actionError }}</p>
      <p v-if="loading" role="status">正在读取版本内容…</p>
      <div v-else-if="error" role="alert"><p class="help-error">{{ error }}</p><button class="help-button" type="button" @click="compare">重试</button></div>
      <template v-else-if="pair">
        <div v-if="metadata.length" class="history-meta-diff">
          <div v-for="field in metadata" :key="field.label" class="history-meta-diff-row">
            <strong class="history-meta-diff-label">{{ field.label }}</strong>
            <span class="history-meta-old">{{ field.before }}</span><span aria-hidden="true">→</span><span class="history-meta-new">{{ field.after }}</span>
          </div>
        </div>
        <p v-if="!rows.length" class="history-empty-diff">正文没有变化。</p>
        <div v-else class="diff-view" role="region" tabindex="0" aria-label="Markdown 正文差异">
          <div v-for="(line, index) in rows.slice(0, visibleRows)" :key="index" class="diff-line" :class="'diff-line--' + line.type">
            <span class="diff-ln">{{ line.oldLine }}</span><span class="diff-ln">{{ line.newLine }}</span>
            <span class="diff-sign">{{ { add: '+', remove: '−' }[line.type] }}</span><span class="diff-text">{{ line.text }}</span>
          </div>
        </div>
        <button v-if="visibleRows < rows.length" class="help-button help-button--sm" type="button" @click="visibleRows += 400">显示更多行</button>
      </template>
    </section>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ArrowLeft, RotateCcw } from '@lucide/vue'
import { getHelpRevision, listHelpRevisions } from '@/api/helpArticles.js'
import { helpLineDiff } from './helpLineDiff.js'

const props = defineProps({ article: Object, actor: String, categories: Array, pages: Array, locked: Boolean, actionError: String })
const emit = defineEmits(['back', 'restore'])
const labels = {
  BASELINE: '原有版本', CREATED: '新建文章', SAVED: '保存草稿', PUBLISHED: '发布', WITHDRAWN: '撤下',
  DELETED: '移到已删除', RESTORED: '恢复为草稿', HISTORY_RESTORED: '恢复历史', CATEGORY_REMOVED: '移到未分类'
}
const heading = ref(null)
const total = ref(0)
const versions = ref([])
const page = ref(0)
const hasNext = ref(false)
const listBusy = ref(false)
const listError = ref('')
const base = ref(null)
const target = ref(null)
const pair = ref(null)
const error = ref('')
const loading = ref(false)
const changesOnly = ref(false)
const visibleRows = ref(400)
let sequence = 0
let alive = true

const diff = computed(() => pair.value ? helpLineDiff(pair.value[0].content.markdown, pair.value[1].content.markdown) : null)
const rows = computed(() => (changesOnly.value ? diff.value?.rows.filter(line => line.type !== 'same') : diff.value?.rows) || [])
const formatTime = value => new Date(value).toLocaleString('zh-CN', { hour12: false })

const metadata = computed(() => {
  if (!pair.value) return []
  const [before, after] = pair.value.map(revision => revision.content)
  const category = id => props.categories.find(category => category.id === id)?.name || (id ? '已删除分类 · ' + id : '未分类')
  const pages = keys => keys?.map(key => props.pages.find(page => page.key === key)?.name || key).join('、') || '—'
  const fields = [
    ['标题', before.title, after.title],
    ['常用问法', before.aliases?.join('、'), after.aliases?.join('、')],
    ['分类', category(before.category_id), category(after.category_id)],
    ['关联页面', pages(before.page_keys), pages(after.page_keys)],
    ['排序', before.sort_order ?? 0, after.sort_order ?? 0]
  ]
  return fields.filter(([, oldValue, newValue]) => oldValue !== newValue)
    .map(([label, oldValue, newValue]) => ({ label, before: oldValue === '' ? '—' : oldValue ?? '—', after: newValue === '' ? '—' : newValue ?? '—' }))
})

async function loadMore() {
  if (listBusy.value) return
  listBusy.value = true
  listError.value = ''
  try {
    const result = await listHelpRevisions(props.actor, props.article.id, page.value + 1)
    if (!alive) return
    const existing = new Set(versions.value.map(item => item.version))
    versions.value = [...versions.value, ...result.data.filter(item => !existing.has(item.version))]
    page.value = result.page
    total.value = result.total
    hasNext.value = result.has_next
    if (target.value === null && versions.value.length) {
      target.value = versions.value[0].version
      base.value = (versions.value[1] || versions.value[0]).version
    }
  } catch (cause) {
    if (alive) listError.value = cause.message || '无法读取历史记录'
  } finally {
    listBusy.value = false
  }
}

async function compare() {
  if (base.value === null || target.value === null) return
  const request = ++sequence
  pair.value = null
  error.value = ''
  loading.value = true
  visibleRows.value = 400
  try {
    const first = getHelpRevision(props.actor, props.article.id, base.value)
    const second = base.value === target.value ? first : getHelpRevision(props.actor, props.article.id, target.value)
    const result = await Promise.all([first, second])
    if (request === sequence) pair.value = result
  } catch (cause) {
    if (request === sequence) error.value = cause.message || '无法读取选中的版本'
  } finally {
    if (request === sequence) loading.value = false
  }
}

watch([base, target], compare)
watch(changesOnly, () => { visibleRows.value = 400 })
onMounted(() => { heading.value?.focus(); void loadMore() })
onBeforeUnmount(() => { alive = false; sequence += 1 })
</script>
