<template>
  <div>
  <IslandSidebar />
  <main id="main-content" class="re-page">
    <div class="re-shell">
      <div class="re-top">
        <RouterLink class="re-back" :to="returnTarget">
          <ArrowLeft :size="16" aria-hidden="true" />
          <span>返回活动日历</span>
        </RouterLink>
      </div>

      <header class="re-header">
        <div class="re-title-row">
          <h1>编辑奖励清单</h1>
          <span
            class="re-state-pill"
            :class="{
            'is-dirty': dirty && !errors.length,
            'is-error': errors.length > 0,
              'is-new': !published && !dirty,
            }"
            v-if="source"
          >
            {{ headerBadgeText }}
          </span>
        </div>

        <div v-if="event" class="re-event-bar">
          <span class="re-game-tag">{{ event.game }}</span>
          <strong class="re-event-name">{{ event.title }}</strong>
          <span class="re-event-meta">{{ event.type }}</span>
          <span class="re-event-dot" aria-hidden="true">·</span>
          <span class="re-event-meta">{{ event.range }}</span>
        </div>

        <p v-if="published" class="re-meta">
          上次保存：{{ updated.by }} · {{ updated.at }}
        </p>
        <p v-else-if="source" class="re-meta">
          本期还没有奖励清单，录入并保存后玩家即可在活动详情中逐项勾选。
        </p>
      </header>

      <p v-if="!source && loading" role="status">正在读取奖励清单…</p>
      <div v-if="!source && pageError" class="re-alert re-page-error" role="alert">
        {{ pageError }} <button v-if="editorUser" type="button" class="re-btn-subtle" @click="load()">重试</button>
      </div>
      <template v-if="source">
      <!-- 手机端（≤767）：编辑 / 预览两段切换 -->
      <div class="re-tabs" role="group" aria-label="编辑或预览">
        <button
          type="button"
          :aria-pressed="tab === 'edit'"
          @click="tab = 'edit'"
        >
          编辑文本
        </button>
        <button
          type="button"
          :aria-pressed="tab === 'preview'"
          @click="tab = 'preview'"
        >
          <span>玩家预览 · {{ total }} 项</span>
          <span v-if="errors.length" class="re-tab-dot" aria-label="有格式错误"></span>
        </button>
      </div>

      <div class="re-grid">
        <!-- 左栏：奖励文本输入 -->
        <section
          class="re-pane re-input-pane"
          :class="{ 'is-hidden-mobile': tab !== 'edit' }"
          aria-labelledby="re-text-label"
        >
          <div class="re-pane-head">
            <div class="re-pane-title-wrap">
              <label id="re-text-label" for="re-textarea" class="re-pane-title">奖励文本</label>
              <span class="re-pane-count">{{ parsed.groups.length }} 组 · {{ total }} 项</span>
            </div>

            <div class="re-copy-wrap">
              <Copy :size="14" class="re-copy-icon" aria-hidden="true" />
              <label class="re-copy-label">
                <span class="sr-only">从其他活动复制</span>
                <select :value="pendingCopyId" :disabled="saving || loading || copying || !copySources.length" @change="onSelectCopy($event)">
                  <option value="" disabled>{{ copying ? '正在读取清单…' : copySources.length ? '从其他活动复制…' : '暂无可复制清单' }}</option>
                  <option v-for="source in copySources" :key="source.id" :value="source.id">
                    {{ source.label }}（{{ source.count }} 项）
                  </option>
                </select>
              </label>
            </div>
          </div>

          <!-- 非空覆盖确认条 -->
          <div v-if="pendingSource" class="re-confirm-bar" role="region" aria-label="确认覆盖当前文本">
            <p>
              将用「<strong>{{ pendingSource.label }}</strong>」的清单替换当前文本？
            </p>
            <div class="re-confirm-actions">
              <button type="button" class="re-btn-subtle" :disabled="copying" @click="pendingCopyId = ''">保留当前</button>
              <button type="button" class="re-btn-confirm" :disabled="copying || loading" @click="applySource(pendingSource)">确认覆盖</button>
            </div>
          </div>
          <p v-if="copyError" class="re-inline-err" role="alert">{{ copyError }}</p>

          <!-- 轻量语法提示 -->
          <div class="re-syntax-bar">
            <div class="re-syntax-hints">
              <code>## 分组标题</code>
              <span aria-hidden="true">·</span>
              <code>〔类型〕名称 ×数量</code>
            </div>
          </div>

          <textarea
            id="re-textarea"
            ref="textareaEl"
            v-model="text"
            class="re-textarea"
            :disabled="saving || copying || loading"
            spellcheck="false"
            rows="18"
            aria-describedby="re-format-details"
            placeholder="## 星级奖励 · 180 星&#10;〔称号〕舞傩&#10;〔头像框〕四灵涤器&#10;## 地宫商店&#10;〔自由摆放家具〕霜蟾 ×2"
          ></textarea>

          <div class="re-textarea-foot">
            <span class="re-limits">上限 {{ LIMITS.maxGroups }} 组 · {{ LIMITS.maxItems }} 项，可直接粘贴玩家笔记</span>
            <span v-if="errors.length" class="re-inline-err">
              {{ errors.length }} 处格式错误
            </span>
          </div>

          <details id="re-format-details" class="re-format-details">
            <summary>完整格式说明</summary>
            <ul>
              <li><code>## 分组标题</code> 新建分组，可用 <code>·</code> 附带条件（如 <code>## 星级奖励 · 180 星</code>），最多 {{ LIMITS.maxGroupTitle }} 字。</li>
              <li><code>〔类型〕名称 ×数量</code> 每行一项；名称最多 {{ LIMITS.maxName }} 字，类型（≤{{ LIMITS.maxType }} 字）与数量可省略，数量可带单位（如 <code>×4 话</code>）。</li>
              <li>全角/半角括号与 <code>× / x / *</code> 均可识别；首个分组之前的条目自动归入「奖励」；空行自动忽略。</li>
            </ul>
          </details>
        </section>

        <!-- 右栏：实时预览与校验 -->
        <section
          class="re-pane re-preview-pane"
          :class="{ 'is-hidden-mobile': tab !== 'preview' }"
          aria-labelledby="re-preview-title"
        >
          <div class="re-pane-head">
            <div class="re-pane-title-wrap">
              <h2 id="re-preview-title" class="re-pane-title">玩家看到的样子</h2>
              <span class="re-pane-count">{{ parsed.groups.length }} 组 · {{ total }} 项</span>
            </div>
            <span class="re-preview-tag">只读预览</span>
          </div>

          <!-- 格式错误列表 -->
          <div v-if="errors.length" class="re-alert re-alert-danger" role="alert">
            <div class="re-alert-head">
              <AlertCircle :size="15" aria-hidden="true" />
              <strong>有 {{ errors.length }} 处格式问题，修正后才可保存</strong>
            </div>
            <ul class="re-error-list">
              <li v-for="error in errors" :key="`${error.line}-${error.message}`">
                <span class="re-line-badge">第 {{ error.line }} 行</span>
                <span>{{ error.message }}</span>
              </li>
            </ul>
          </div>

          <!-- 变更对比与移除警示 -->
          <div v-if="published && comparison && (comparison.added_count || comparison.removed.length)" class="re-diff-block">
            <div class="re-diff-pills">
              <span class="re-diff-label">相对已保存版本</span>
              <span v-if="comparison.added_count" class="re-diff-pill is-added">+{{ comparison.added_count }} 新增</span>
              <span v-if="comparison.removed.length" class="re-diff-pill is-removed">-{{ comparison.removed.length }} 移除或改名</span>
            </div>

            <div v-if="comparison.removed.length" class="re-alert re-alert-warning" role="status">
              <div class="re-alert-head">
                <AlertTriangle :size="15" aria-hidden="true" />
                <span>
                  移除或改名了 <strong>{{ comparison.removed.length }}</strong> 项，已有
                  <strong>{{ comparison.affected_players }}</strong> 名玩家勾选过这些奖励，保存后他们的这些记录不再显示。
                </span>
              </div>
              <div class="re-removed-list">
                <span v-for="item in comparison.removed" :key="item.id" class="re-removed-chip">
                  {{ itemDisplayText(item) }}
                </span>
              </div>
            </div>
          </div>

          <!-- 玩家清单实时预览 -->
          <div v-if="parsed.groups.length" class="re-preview-stage">
            <CalendarRewardChecklist :preview-groups="parsed.groups" />
          </div>
          <div v-else class="re-preview-empty">
            <FileText :size="20" class="re-preview-empty-icon" aria-hidden="true" />
            <p>输入或粘贴奖励文本后，这里会实时显示玩家看到的分组清单。</p>
            <button
              v-if="copySources.length"
              type="button"
              class="re-preview-sample-btn"
              :disabled="copying || saving || loading"
              @click="chooseSource(copySources[0])"
            >
              套用「{{ copySources[0].title }}」作为起点
            </button>
          </div>
        </section>
      </div>
      </template>
    </div>

    <!-- 固定底栏：仅一个主按钮「保存」 -->
    <footer v-if="source" class="re-footer">
      <div class="re-footer-inner">
        <div v-if="pageError || previewError || saveError || conflict" class="re-status re-inline-err" role="alert">
          <span>{{ pageError || previewError || saveError || '清单已被修改，草稿仍保留。' }}</span>
          <button v-if="conflict" type="button" class="re-btn-subtle" :disabled="loading || copying || saving" @click="load({ preserveDraft: true })">读取最新版本</button>
          <button v-else-if="previewError" type="button" class="re-btn-subtle" @click="retryPreview++">重试校验</button>
        </div>
        <div v-else class="re-status" role="status" aria-live="polite">
          <span
            class="re-status-dot"
            :class="{
              'is-saving': saving,
              'is-error': errors.length > 0,
              'is-dirty': !saving && !errors.length && dirty,
            }"
            aria-hidden="true"
          ></span>
          <span>{{ footerStatusText }}</span>
        </div>
        <div class="re-footer-actions">
          <button type="button" class="re-btn-cancel" :disabled="saving" @click="router.replace(returnTarget)">取消</button>
          <button
            type="button"
            class="re-btn-save"
            :disabled="!canSave"
            @click="save"
          >
            {{ saving ? '保存中…' : '保存' }}
          </button>
        </div>
      </div>
    </footer>
  </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate, useRoute, useRouter } from 'vue-router'
import { AlertCircle, AlertTriangle, ArrowLeft, Copy, FileText } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import CalendarRewardChecklist from '@/components/calendar/CalendarRewardChecklist.vue'
import { getCalendarRewardCopyText, getCalendarRewardEditor, previewCalendarRewards, saveCalendarRewards } from '@/api/activityCalendarRewards.js'
import { calendarDateLabel, calendarRangeLabel } from '@/data/activityCalendar.js'
import { calendarDisplay } from '@/data/activityCalendarTypes.js'
import { LIMITS, countItems, itemDisplayText, parseRewardText } from '@/data/calendarRewardText.js'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'

const route = useRoute(), router = useRouter()
const eventId = computed(() => route.params.eventId)
const editorUser = computed(() => auth.isLoggedIn && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ACTIVITY_REWARD_WRITE)
  ? auth.userInfo?.id || '' : '')
const source = ref(null), text = ref(''), textareaEl = ref(null), tab = ref('edit')
const loading = ref(false), copying = ref(false), saving = ref(false), conflict = ref(false)
const pendingCopyId = ref('')
const pageError = ref(''), copyError = ref(''), previewError = ref(''), saveError = ref('')
const comparison = ref(null), checkedKey = ref(null), retryPreview = ref(0)
let generation = 0

const published = computed(() => !!source.value?.text.trim())
const parsed = computed(() => parseRewardText(text.value))
const total = computed(() => countItems(parsed.value.groups))
const dirty = computed(() => !!source.value && text.value.trim() !== source.value.text.trim())
const errors = computed(() => parsed.value.errors.length ? parsed.value.errors : comparison.value?.errors || [])
const writeBody = computed(() => ({ text: text.value, expected_version: source.value?.version ?? null }))
const previewKey = computed(() => dirty.value && !parsed.value.errors.length && !conflict.value && !loading.value
  ? JSON.stringify([writeBody.value, retryPreview.value]) : null)
const canSave = computed(() => !saving.value && !copying.value && !pendingCopyId.value && !loading.value &&
  !!previewKey.value && checkedKey.value === previewKey.value && !errors.value.length && (published.value || total.value > 0))

const event = computed(() => {
  const item = source.value?.event
  return item && { ...item, type: calendarDisplay(item).path, range: calendarRangeLabel(item) }
})
const dateLabel = new Intl.DateTimeFormat('zh-CN', { timeZone: 'Asia/Shanghai', month: 'long', day: 'numeric' })
const updated = computed(() => ({
  by: source.value?.updated_by || '维护者',
  at: source.value?.updated_at ? dateLabel.format(new Date(source.value.updated_at)) : '',
}))
const copySources = computed(() => (source.value?.copy_sources || []).map(({ event: item, count }) => ({
  id: item.id,
  title: item.title,
  count,
  label: `${item.title} · ${calendarDisplay(item).label} · ${calendarDateLabel(item.start_date, { month: 'long', day: 'numeric' })}`,
})))
const pendingSource = computed(() => copySources.value.find(item => item.id === pendingCopyId.value))
const returnTarget = computed(() => {
  const prior = window.history.state?.calendarReturn
  if (prior?.event === eventId.value) return { name: 'calendar', query: prior }
  if (!event.value) return { name: 'calendar' }
  return {
    name: 'calendar',
    query: { game: event.value.game, view: 'month', date: event.value.start_date, event: event.value.id, detail: '1' },
  }
})

onBeforeRouteLeave(() => !saving.value)
onBeforeRouteUpdate(() => !saving.value)
useUnsavedChanges(dirty, '活动奖励清单')

async function load({ preserveDraft = false } = {}) {
  const current = ++generation
  if (!editorUser.value) {
    pageError.value = '当前账号没有活动奖励编辑权限。'
    return
  }
  loading.value = true
  pageError.value = ''
  try {
    const result = await getCalendarRewardEditor(eventId.value, editorUser.value)
    if (current !== generation) return
    source.value = result
    if (!preserveDraft) text.value = result.text
    conflict.value = false
    saveError.value = preserveDraft && dirty.value ? '已读取最新版本，草稿仍保留。请核对预览中的变更。' : ''
  } catch (error) {
    if (current === generation) pageError.value = error?.message || '奖励清单读取失败。'
  } finally {
    if (current === generation) loading.value = false
  }
}
watch([eventId, editorUser], () => {
  source.value = null
  text.value = ''
  tab.value = 'edit'
  pendingCopyId.value = ''
  copying.value = saving.value = loading.value = conflict.value = false
  saveError.value = copyError.value = ''
  void load()
}, { immediate: true, flush: 'sync' })
onBeforeUnmount(() => { generation++ })

watch(previewKey, (key, _, onCleanup) => {
  comparison.value = null
  checkedKey.value = null
  previewError.value = ''
  if (!key) return

  let active = true
  const timer = setTimeout(async () => {
    try {
      const result = await previewCalendarRewards(eventId.value, writeBody.value, editorUser.value)
      if (!active) return
      comparison.value = result
      checkedKey.value = key
    } catch (error) {
      if (active) {
        if (error?.status === 409) conflict.value = true
        else previewError.value = error?.message || '奖励清单校验失败。'
      }
    }
  }, 250)
  onCleanup(() => { active = false; clearTimeout(timer) })
}, { flush: 'sync' })

const headerBadgeText = computed(() => {
  if (saving.value) return '保存中…'
  if (errors.value.length) return `${errors.value.length} 处格式错误`
  if (dirty.value) return '未保存'
  return published.value ? '已发布' : '新建清单'
})
const footerStatusText = computed(() => {
  if (saving.value) return '正在保存清单…'
  if (loading.value) return '正在读取最新版本…'
  if (conflict.value) return '清单已被修改'
  if (errors.value.length) return `有 ${errors.value.length} 处格式问题，修正后可保存`
  if (previewKey.value && previewKey.value !== checkedKey.value) return '正在校验清单…'
  if (comparison.value?.removed.length) {
    return `将移除或改名 ${comparison.value.removed.length} 项，影响 ${comparison.value.affected_players} 名玩家`
  }
  if (dirty.value) return '有未保存的修改'
  if (published.value) return '已与已发布版本同步'
  return '输入奖励后点击保存'
})

function onSelectCopy(event) {
  const item = copySources.value.find(item => item.id === event.target.value)
  if (item) chooseSource(item)
  event.target.value = pendingCopyId.value
}

function chooseSource(item) {
  if (copying.value || saving.value || loading.value) return
  tab.value = 'edit'
  copyError.value = ''
  if (text.value.trim()) pendingCopyId.value = item.id
  else void applySource(item)
}

async function applySource(item) {
  if (copying.value || saving.value || loading.value) return
  const current = generation
  copying.value = true
  copyError.value = ''
  try {
    const result = await getCalendarRewardCopyText(eventId.value, item.id, editorUser.value)
    if (current !== generation) return
    text.value = result.text
    pendingCopyId.value = ''
    copying.value = false
    await nextTick()
    if (current === generation) textareaEl.value?.focus()
  } catch (error) {
    if (current === generation) copyError.value = error?.message || '无法复制该活动的奖励清单。'
  } finally {
    if (current === generation) copying.value = false
  }
}

async function save() {
  if (!canSave.value) return
  const current = generation
  saving.value = true
  saveError.value = ''
  try {
    const result = await saveCalendarRewards(eventId.value, writeBody.value, editorUser.value)
    if (current !== generation) return
    source.value = { ...source.value, text: result.text, version: result.version, updated_at: result.updated_at }
    text.value = result.text
  } catch (error) {
    if (current === generation) {
      conflict.value = error?.status === 409
      saveError.value = conflict.value ? '清单已被修改，草稿仍保留。' : (error?.message || '保存失败，草稿仍保留。')
    }
    return
  } finally {
    if (current === generation) saving.value = false
  }
  if (current === generation) await router.replace(returnTarget.value)
}
</script>

<style scoped>
.re-page {
  display: flex;
  flex-direction: column;
  color: var(--ink);
}
.re-shell {
  flex: 1 0 auto;
  box-sizing: border-box;
  width: 100%;
  max-width: 1140px;
  margin: 0 auto;
  padding: 18px 24px 28px;
}

.re-top {
  margin-bottom: 8px;
}
.re-back {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: var(--control-h-sm);
  color: var(--ink-60);
  font-size: 13px;
  font-weight: 600;
  text-decoration: none;
}
.re-back::before {
  content: "";
  position: absolute;
  inset: -6px -4px;
}

/* ---- 页头 ---- */
.re-header {
  padding-bottom: 16px;
  border-bottom: 1px solid var(--line);
}
.re-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
}
.re-header h1 {
  margin: 0;
  color: var(--theme-strong-text, var(--tea));
  font: 800 24px/1.3 var(--font-s);
  letter-spacing: 0.02em;
}
.re-state-pill {
  display: inline-flex;
  align-items: center;
  padding: 2px 9px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-60);
  font-size: 12px;
  font-weight: 700;
}
.re-state-pill.is-dirty {
  border-color: var(--theme-accent-text, var(--yellow-deep));
  background: color-mix(in srgb, var(--yellow) 32%, var(--surface));
  color: var(--theme-accent-text, var(--accent-strong));
}
.re-state-pill.is-error {
  border-color: var(--theme-danger-line, color-mix(in srgb, var(--rouge) 40%, var(--line)));
  background: var(--theme-danger-wash, color-mix(in srgb, var(--rouge) 9%, var(--surface)));
  color: var(--theme-danger-text, var(--rouge));
}
.re-state-pill.is-new {
  border-color: var(--theme-info-line, color-mix(in srgb, var(--brand-blue) 38%, var(--line)));
  background: var(--theme-info-wash, color-mix(in srgb, var(--mist) 28%, var(--surface)));
  color: var(--theme-info-text, var(--brand-blue));
}

.re-event-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
  margin-top: 10px;
  font-size: 13.5px;
}
.re-game-tag {
  display: inline-flex;
  align-items: center;
  padding: 1px 8px;
  border: 1px solid var(--tea);
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 700;
  color: var(--theme-strong-text, var(--tea));
  background: var(--surface);
}
.re-event-name {
  overflow-wrap: anywhere;
  font-family: var(--font-s);
  font-size: 15px;
  font-weight: 700;
  color: var(--ink);
}
.re-event-meta {
  color: var(--ink-60);
  font-size: 13px;
}
.re-event-dot {
  color: var(--ink-35);
}
.re-meta {
  margin: 6px 0 0;
  color: var(--ink-60);
  font-size: 12.5px;
  line-height: 1.5;
}

.re-tabs {
  display: none;
}

/* ---- 双栏工作区 ---- */
.re-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.05fr) minmax(0, 0.95fr);
  gap: 20px;
  margin-top: 18px;
  align-items: start;
}
.re-pane {
  min-width: 0;
  padding: 16px 18px 18px;
  border: 1px solid var(--line);
  border-radius: 16px;
  background: var(--surface);
}
.re-preview-pane {
  position: sticky;
  top: calc(16px + var(--version-update-banner-height, 0px));
  max-height: calc(100dvh - 136px);
  overflow-y: auto;
}

.re-pane-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  margin-bottom: 12px;
}
.re-pane-title-wrap {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.re-pane-title {
  margin: 0;
  color: var(--theme-strong-text, var(--tea));
  font: 700 15px/1.4 var(--font-b);
}
.re-pane-count {
  font-size: 12.5px;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}
.re-preview-tag {
  padding: 2px 8px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--paper) 55%, var(--surface));
  border: 1px solid color-mix(in srgb, var(--line) 75%, transparent);
  color: var(--ink-60);
  font-size: 11.5px;
  font-weight: 600;
}

/* ---- 从其他活动复制 ---- */
.re-copy-wrap {
  position: relative;
  display: inline-flex;
  align-items: center;
  max-width: 100%;
}
.re-copy-icon {
  position: absolute;
  left: 10px;
  color: var(--ink-60);
  pointer-events: none;
}
.re-copy-label {
  display: block;
  max-width: 100%;
}
.re-copy-wrap select {
  min-height: var(--control-h-sm);
  max-width: 240px;
  padding: 5px 10px 5px 30px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--cream);
  color: var(--ink);
  font: 600 13px/1.4 var(--font-b);
  cursor: pointer;
}

.re-confirm-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  margin-bottom: 10px;
  padding: 10px 12px;
  border: 1px solid var(--theme-accent-text, var(--yellow-deep));
  border-radius: 10px;
  background: color-mix(in srgb, var(--yellow) 22%, var(--surface));
  font-size: 13px;
}
.re-confirm-bar p {
  margin: 0;
  color: var(--ink);
  overflow-wrap: anywhere;
}
.re-confirm-actions {
  display: flex;
  gap: 8px;
}
.re-btn-subtle,
.re-btn-confirm {
  min-height: var(--control-h-sm);
  padding: 4px 12px;
  border-radius: 8px;
  font: 600 12.5px/1.3 var(--font-b);
  cursor: pointer;
}
.re-btn-subtle {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink-60);
}
.re-btn-confirm {
  border: 1px solid var(--tea);
  background: var(--tea);
  color: var(--on-strong);
}

/* ---- 语法条与输入框 ---- */
.re-syntax-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px 10px;
  margin-bottom: 8px;
  padding: 6px 10px;
  border-radius: 9px;
  background: color-mix(in srgb, var(--paper) 45%, var(--surface));
  border: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
}
.re-syntax-hints {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 6px;
  font-size: 12px;
  color: var(--ink-60);
}
.re-syntax-hints code {
  font-family: var(--font-b);
  font-weight: 700;
  color: var(--theme-strong-text, var(--tea));
}

.re-textarea {
  box-sizing: border-box;
  display: block;
  width: 100%;
  min-height: 430px;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--cream);
  color: var(--ink);
  font: 14.5px/1.8 var(--font-b);
  font-variant-numeric: tabular-nums;
  resize: vertical;
  transition: border-color 0.16s ease, background-color 0.16s ease;
}
.re-textarea:focus-visible {
  outline: 2px solid var(--theme-focus, var(--tea));
  outline-offset: 1px;
  border-color: var(--theme-focus, var(--tea));
  background: var(--surface);
}
.re-textarea:disabled {
  opacity: 0.65;
  cursor: progress;
}

.re-textarea-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 4px 10px;
  margin-top: 8px;
  font-size: 12px;
}
.re-limits {
  color: var(--ink-35);
}
.re-inline-err {
  font-weight: 700;
  color: var(--theme-danger-text, var(--rouge));
}

.re-format-details {
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px dashed color-mix(in srgb, var(--line) 75%, transparent);
  font-size: 12.5px;
  color: var(--ink-60);
}
.re-format-details summary {
  min-height: var(--control-h-sm);
  padding-block: 5px;
  box-sizing: border-box;
  font-weight: 600;
  cursor: pointer;
  color: var(--theme-strong-text, var(--tea));
}
.re-format-details ul {
  margin: 4px 0 0;
  padding-left: 18px;
  line-height: 1.7;
}
.re-format-details code {
  font-family: inherit;
  font-weight: 700;
  color: var(--ink);
}

/* ---- 错误与变更警示 ---- */
.re-alert {
  margin-bottom: 12px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--theme-danger-line, color-mix(in srgb, var(--rouge) 38%, var(--line)));
  border-left: 3px solid var(--theme-danger-text, var(--rouge));
  background: var(--theme-danger-wash, color-mix(in srgb, var(--rouge) 8%, var(--surface)));
  color: var(--theme-danger-text, var(--rouge));
  font-size: 13px;
  line-height: 1.55;
}
.re-page-error { margin-top: 16px; }
.re-alert-head {
  display: flex;
  align-items: flex-start;
  gap: 7px;
}
.re-alert-head svg {
  flex: none;
  margin-top: 2px;
}
.re-error-list {
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: 5px;
}
.re-error-list li {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.re-line-badge {
  flex: none;
  padding: 1px 7px;
  border-radius: 5px;
  background: var(--surface);
  border: 1px solid var(--theme-danger-line, color-mix(in srgb, var(--rouge) 35%, var(--line)));
  font-family: var(--font-d);
  font-size: 11.5px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.re-diff-block {
  margin-bottom: 12px;
}
.re-diff-pills {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
  margin-bottom: 8px;
  font-size: 12px;
}
.re-diff-label {
  color: var(--ink-60);
}
.re-diff-pill {
  padding: 2px 8px;
  border-radius: 999px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.re-diff-pill.is-added {
  background: var(--theme-success-wash, color-mix(in srgb, var(--yellow) 34%, var(--surface)));
  border: 1px solid var(--theme-success-line, color-mix(in srgb, var(--yellow-deep) 70%, var(--line)));
  color: var(--theme-success-text, var(--accent-strong));
}
.re-diff-pill.is-removed {
  background: var(--theme-danger-wash, color-mix(in srgb, var(--rouge) 10%, var(--surface)));
  border: 1px solid var(--theme-danger-line, color-mix(in srgb, var(--rouge) 38%, var(--line)));
  color: var(--theme-danger-text, var(--rouge));
}
.re-removed-list {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
  margin-top: 8px;
  padding-left: 22px;
}
.re-removed-chip {
  max-width: 100%;
  overflow-wrap: anywhere;
  padding: 2px 8px;
  border-radius: 6px;
  background: var(--surface);
  border: 1px solid var(--theme-danger-line, color-mix(in srgb, var(--rouge) 32%, var(--line)));
  font-size: 12px;
  font-weight: 600;
}

.re-preview-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  gap: 10px;
  padding: 36px 20px;
  border: 1px dashed var(--line);
  border-radius: 14px;
  background: color-mix(in srgb, var(--paper) 38%, var(--surface));
  color: var(--ink-60);
  font-size: 13px;
  line-height: 1.6;
}
.re-preview-empty p {
  margin: 0;
  max-width: 28ch;
}
.re-preview-empty-icon {
  color: var(--ink-35);
}
.re-preview-sample-btn {
  min-height: var(--control-h);
  padding: 6px 14px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  color: var(--theme-strong-text, var(--tea));
  font: 600 13px/1.4 var(--font-b);
  cursor: pointer;
}

/* ---- 吸底操作栏（唯一主按钮：保存） ---- */
.re-footer {
  position: sticky;
  bottom: 0;
  z-index: var(--z-sticky);
  border-top: 1px solid var(--line);
  background: var(--surface);
}
.re-footer-inner {
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  max-width: 1140px;
  margin: 0 auto;
  padding: 12px 24px calc(12px + env(safe-area-inset-bottom));
}
.re-status {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-width: 0;
  font-size: 13px;
  color: var(--ink-60);
}
.re-status.re-inline-err { color: var(--theme-danger-text, var(--rouge)); }
.re-status-dot {
  flex: none;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--line);
}
.re-status-dot.is-dirty {
  background: var(--theme-accent-text, var(--accent));
}
.re-status-dot.is-saving {
  background: var(--theme-accent-text, var(--accent));
}
.re-status-dot.is-error {
  background: var(--theme-danger-text, var(--rouge));
}
.re-footer-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
}
.re-btn-cancel,
.re-btn-save {
  min-height: var(--control-h);
  min-width: 84px;
  padding: 8px 18px;
  border-radius: 11px;
  font: 700 14px/1.3 var(--font-b);
  cursor: pointer;
  transition: background-color 0.16s ease, border-color 0.16s ease, opacity 0.16s ease;
}
.re-btn-cancel {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
}
.re-btn-save {
  border: 1px solid var(--tea);
  background: var(--tea);
  color: var(--on-strong);
}
.re-btn-save:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}

@media (hover: hover) {
  .re-back:hover {
    color: var(--theme-strong-text, var(--tea));
  }
  .re-preview-sample-btn:hover,
  .re-btn-cancel:hover:not(:disabled) {
    border-color: var(--theme-strong-text, var(--tea));
    background: var(--cream);
  }
  .re-btn-save:hover:not(:disabled) {
    background: var(--tea-deep);
    border-color: var(--tea-deep);
  }
}

/* ---- 平板（768–1199）：上下堆叠 ---- */
@media not all and (min-width: 1200px) {
  .re-page {
    min-height: calc(100dvh - var(--mobile-shell-follow-top, 0px));
  }
  .re-grid {
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  .re-preview-pane {
    position: static;
    max-height: none;
    overflow: visible;
  }
  .re-textarea {
    min-height: 320px;
  }
}

/* ---- 手机（≤767）：编辑 / 预览两段切换 + 等分底栏 ---- */
@media not all and (min-width: 768px) {
  .re-shell {
    padding: 12px 16px 20px;
  }
  .re-header {
    padding-bottom: 12px;
  }
  .re-header h1 {
    font-size: 20px;
  }
  .re-tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    margin-top: 12px;
    padding: 3px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface);
  }
  .re-tabs button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: var(--control-h);
    border: 0;
    border-radius: 9px;
    background: transparent;
    color: var(--ink-60);
    font: 600 14px/1.3 var(--font-b);
    cursor: pointer;
  }
  .re-tabs button[aria-pressed="true"] {
    background: var(--tea);
    color: var(--on-strong);
    font-weight: 700;
  }
  .re-tab-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--theme-danger-text, var(--rouge));
  }
  .re-tabs button[aria-pressed="true"] .re-tab-dot {
    background: var(--yellow);
  }
  .re-grid {
    margin-top: 10px;
    gap: 0;
  }
  .is-hidden-mobile {
    display: none;
  }
  .re-pane {
    padding: 13px 12px 14px;
    border-radius: 14px;
  }
  .re-copy-wrap {
    width: 100%;
  }
  .re-copy-label,
  .re-copy-wrap select {
    width: 100%;
    max-width: none;
    min-height: var(--control-h);
    font-size: 16px;
  }
  .re-textarea {
    min-height: 46dvh;
    font-size: 16px;
    padding: 10px 12px;
  }
  .re-footer-inner {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
    padding: 10px 16px calc(10px + env(safe-area-inset-bottom));
  }
  .re-footer-actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .re-btn-cancel,
  .re-btn-save {
    min-height: var(--control-h-lg);
    width: 100%;
  }
}
</style>
