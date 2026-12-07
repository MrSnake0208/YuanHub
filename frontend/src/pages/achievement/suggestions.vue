<template>
  <div class="achievement-suggestions" :class="{ 'adm-suggestions-review': review }">
    <IslandSidebar />
    <main v-if="review" id="main-content" class="adm-catalog adm-main adm-main-workspace" :class="{ 'adm-show-detail': reviewMobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="审核成就投稿">
          <template v-if="list" #context>共 <b>{{ list.total }}</b> 条投稿</template>
          <template #actions>
            <button v-if="allowed" class="adm-icon touch-target" type="button" aria-label="刷新投稿列表" title="刷新投稿列表" :disabled="busy || loading" @click="loadList(list?.page || 1)">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <RouterLink class="adm-btn touch-target" to="/achievement/admin" aria-label="成就目录管理" title="成就目录管理"><ListChecks :size="16" aria-hidden="true" /><span class="adm-btn-label">成就目录</span></RouterLink>
          </template>
        </AdminPageHeader>
        <p v-if="!identity" class="adm-alert" role="alert">请先登录。</p>
        <p v-else-if="!allowed" class="adm-alert" role="alert">需要成就目录管理权限。</p>
        <template v-else>
          <form class="adm-toolbar" @submit.prevent="loadList(1)">
            <select v-model="filterGame" class="adm-select" aria-label="游戏" :disabled="busy"><option v-for="name in games" :key="name">{{ name }}</option></select>
            <select v-model="status" class="adm-select" aria-label="投稿状态" :disabled="busy"><option value="">全部状态</option><option value="PENDING">待审核</option><option value="ACCEPTED">已采纳到草稿</option><option value="REJECTED">未采纳</option></select>
            <button ref="reviewQueryButton" class="adm-btn touch-target" type="submit" :disabled="busy || loading">查询</button>
            <span class="adm-count" aria-live="polite">显示 <b>{{ list?.items.length ?? '—' }}</b> / 共 {{ list?.total ?? '—' }}</span>
          </form>
          <div v-if="error || Object.keys(errors).length" ref="errorSummary" tabindex="-1" role="alert" class="adm-alert adm-review-error">
            <TriangleAlert :size="16" aria-hidden="true" />
            <span>{{ error || '请修正以下内容后再提交。' }}
              <a v-for="(message, field) in errors" :key="field" :href="'#candidate-' + field" @click.prevent="focusField(field)">{{ message }}</a>
            </span>
          </div>
          <p v-if="notice" class="adm-notice" role="status">{{ notice }}</p>

          <div class="adm-split">
            <section class="adm-pane adm-pane-list" aria-label="投稿列表">
              <div ref="reviewListBody" class="adm-pane-body" tabindex="-1">
                <p v-if="loading" class="adm-sr-only" role="status">正在读取投稿…</p>
                <ul v-if="loading && !list" class="adm-catalog-list" aria-hidden="true">
                  <li v-for="n in 8" :key="n" class="adm-catalog-row adm-return-target adm-catalog-skeleton"><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /></li>
                </ul>
                <div v-else-if="!list?.items.length" class="adm-empty">
                  <Inbox :size="28" aria-hidden="true" />
                  <strong>{{ !list ? '投稿列表暂不可用' : reviewListStatus === 'PENDING' ? '暂无待审核投稿' : reviewListStatus ? '没有符合条件的投稿' : '当前游戏暂无投稿' }}</strong>
                  <button v-if="list && reviewListStatus" class="adm-btn adm-btn-sm" type="button" :disabled="busy || loading" @click="clearReviewStatus">清除筛选</button>
                  <button v-else-if="!list" class="adm-btn adm-btn-sm" type="button" :disabled="busy || loading" @click="loadList(1)">重试</button>
                </div>
                <ul v-else class="adm-catalog-list">
                  <li v-for="{ suggestion: row } in list.items" :key="row.id">
                    <button class="adm-catalog-row adm-return-target" type="button" :data-suggestion-id="row.id" :aria-pressed="reviewSelection === row.id" :disabled="busy" @click="openReview(row.id)">
                      <span class="adm-catalog-title">
                        <strong class="adm-trunc" :title="row.original.name">{{ row.original.name || '未命名成就' }}</strong>
                        <span v-if="row.status === 'REJECTED'" class="adm-badge">{{ suggestionStatus(row.status) }}</span>
                        <span v-if="reviewSelection === row.id && dirty" class="adm-dirty-dot" role="img" aria-label="有未提交修订" />
                      </span>
                      <span class="adm-catalog-meta adm-trunc" :title="row.submitter_id">{{ row.submitter_id }} · <time :datetime="row.created_at">{{ reviewTime(row.created_at) }}</time></span>
                      <span class="adm-mono adm-trunc adm-catalog-id" :title="row.achievement_id">{{ row.achievement_id || '未关联条目' }}</span>
                    </button>
                  </li>
                </ul>
              </div>
              <nav v-if="list && list.total > list.page_size" class="adm-pane-foot adm-pagination" aria-label="投稿分页">
                <button class="adm-btn adm-btn-sm" type="button" :disabled="busy || loading || list.page <= 1" @click="loadList(list.page - 1)">上一页</button>
                <span>第 {{ list.page }} / {{ Math.ceil(list.total / list.page_size) }} 页</span>
                <button class="adm-btn adm-btn-sm" type="button" :disabled="busy || loading || list.page * list.page_size >= list.total" @click="loadList(list.page + 1)">下一页</button>
              </nav>
            </section>
            <section class="adm-pane adm-pane-detail" aria-label="投稿审核">
              <button ref="reviewBackButton" class="adm-back" type="button" :disabled="busy" @click="returnToReviewList"><ArrowLeft :size="18" aria-hidden="true" />返回列表</button>
              <div ref="reviewDetailBody" class="adm-pane-body" tabindex="-1">
                <div v-if="detail" class="adm-form adm-review-content">
                  <AchievementSuggestionDetail class="adm-review-original" :value="detail">
                    <RouterLink v-if="detail.suggestion.achievement_id" class="adm-btn adm-btn-sm" :to="{ path: '/achievement/admin', query: { game: detail.suggestion.original.game, entry: detail.suggestion.achievement_id } }">查看目录条目</RouterLink>
                  </AchievementSuggestionDetail>
                  <form v-if="detail.suggestion.status === 'PENDING'" id="adm-suggestion-review-form" class="adm-review-form" novalidate @submit.prevent="send">
                    <h3>审核修订</h3>
                    <p class="adm-review-hint">采纳后加入草稿，仍需在成就目录中预览并发布。</p>
                    <p v-if="optionsLoading" class="adm-review-hint" role="status">正在读取分类与奖励…</p>
                    <p v-if="options?.compatibility_issues?.length" class="adm-alert" role="alert">目录含旧资料兼容问题，请先在目录管理中核对。</p>
                    <button v-if="!options && !optionsLoading" class="adm-btn adm-btn-sm adm-review-inline" type="button" :disabled="busy" @click="loadOptions">重新读取分类</button>
                    <fieldset class="adm-fieldset adm-review-fields" aria-label="管理员修订内容" :disabled="busy || !options || !!options?.compatibility_issues?.length">
                      <AchievementCandidateFields :candidate="candidate" :categories="categories" :reward-items="options?.reward_items || []" :errors="errors" />
                      <label class="adm-field"><span>审核说明（不采纳时必填）</span><textarea id="candidate-review_note" v-model="reviewNote" maxlength="1000" :aria-invalid="!!errors.review_note" :aria-describedby="errors.review_note ? 'review-error' : undefined" rows="3"></textarea><span v-if="errors.review_note" id="review-error">{{ errors.review_note }}</span></label>
                    </fieldset>
                  </form>
                </div>
                <div v-else-if="loading || busy" class="adm-editor-skeleton" aria-hidden="true">
                  <i class="skeleton-fill skeleton-title" /><i v-for="n in 6" :key="n" class="skeleton-fill skeleton-control" />
                </div>
                <div v-else class="adm-empty">
                  <FileText :size="28" aria-hidden="true" />
                  <strong>{{ list?.items.length ? '选择一条投稿以查看原稿' : '暂无投稿详情' }}</strong>
                </div>
              </div>
              <footer v-if="detail?.suggestion.status === 'PENDING'" class="adm-pane-foot adm-save-wrap">
                <button type="button" class="adm-btn adm-btn-quiet adm-review-refresh touch-target" aria-label="刷新审核与目录版本（保留修正）" title="刷新审核与目录版本（保留修正）" :disabled="busy" @click="refreshReview"><RefreshCw :size="15" aria-hidden="true" />刷新版本</button>
                <span v-if="dirty || options" class="adm-save-state adm-save-state-full adm-review-state" :class="{ 'adm-save-state-dirty': dirty }" role="status">{{ dirty ? '有未提交修订' : options?.revision > 0 ? '目录 r' + options.revision : '' }}</span>
                <button class="adm-btn touch-target" type="button" :disabled="busy" @click="reject">不采纳</button>
                <button form="adm-suggestion-review-form" class="adm-btn touch-target" type="submit" :disabled="busy || !options || !!options?.compatibility_issues?.length">{{ busy ? '处理中…' : '采纳到草稿' }}</button>
              </footer>
            </section>
          </div>
        </template>
      </div>
    </main>
    <main v-else id="main-content">
      <div class="wrap suggestions-main">
        <header class="suggestions-header">
          <router-link :to="review ? '/achievement/admin' : '/achievement'">{{ review ? '返回成就目录管理' : '返回成就档案' }}</router-link>
          <h1>{{ review ? '审核成就投稿' : '补充成就资料' }}</h1>
        </header>
        <p v-if="!identity" class="suggestion-introduction">请先登录。</p>
        <p v-else-if="!allowed" class="suggestion-introduction">需要成就目录管理权限。</p>
        <template v-else>
          <p class="suggestion-introduction">{{ review ? '采纳只追加到草稿；发布仍需在成就目录管理中预览确认。' : '提交候选新成就，管理员审核后加入目录草稿；不修改你的个人完成记录。' }}</p>
          <div v-if="error || Object.keys(errors).length" ref="errorSummary" tabindex="-1" role="alert" class="suggestion-error">
            <p>{{ error || '请修正以下内容后再提交。' }}</p>
            <p v-for="(message, field) in errors" :key="field"><a :href="'#candidate-' + field" @click.prevent="focusField(field)">{{ message }}</a></p>
          </div>
          <p class="action-feedback" v-if="notice" role="status">{{ notice }}</p>
          <nav v-if="!review" aria-label="投稿任务"><button :aria-pressed="mode === 'new'" :disabled="busy" @click="changeMode('new')">补充资料</button><button :aria-pressed="mode === 'mine'" :disabled="busy" @click="changeMode('mine')">我的投稿</button></nav>
          <template v-if="review || mode === 'mine'">
            <form class="suggestion-toolbar" @submit.prevent="loadList(1)">
              <label>状态<select v-model="status" :disabled="busy"><option value="">全部</option><option value="PENDING">待审核</option><option value="ACCEPTED">已采纳到草稿</option><option value="REJECTED">未采纳</option></select></label>
              <label v-if="review">游戏<select v-model="filterGame" :disabled="busy"><option v-for="name in games" :key="name">{{ name }}</option></select></label>
              <button :disabled="busy">查询</button>
            </form>
            <p v-if="loading" role="status">正在读取投稿…</p>
            <template v-if="list">
              <p v-if="!list.items.length">暂无符合条件的投稿。</p>
              <ul class="suggestion-list"><li v-for="row in list.items" :key="row.suggestion.id"><button :disabled="busy" @click="select(row.suggestion.id)">{{ row.suggestion.original.name }} · {{ row.suggestion.original.game }} · {{ suggestionStatus(row.suggestion.status) }}</button></li></ul>
              <nav aria-label="投稿分页"><button :disabled="busy || list.page <= 1" @click="loadList(list.page - 1)">上一页</button><span>第 {{ list.page }} 页 · 共 {{ list.total }} 条</span><button :disabled="busy || list.page * list.page_size >= list.total" @click="loadList(list.page + 1)">下一页</button></nav>
            </template>
            <AchievementSuggestionDetail :value="detail">
              <router-link v-if="review && detail?.suggestion.achievement_id" :to="{ path: '/achievement/admin', query: { game: detail.suggestion.original.game, entry: detail.suggestion.achievement_id } }">到目录查看草稿条目（尚需手动发布）</router-link>
            </AchievementSuggestionDetail>
          </template>
          <form v-if="mode === 'new' && !review || review && detail?.suggestion.status === 'PENDING'" novalidate @submit.prevent="send">
            <h2>{{ review ? '修订后采纳' : '候选新成就' }}</h2>
            <label v-if="!review">游戏<select :value="game" :disabled="busy || !!attempt" @change="switchGame($event)"><option v-for="name in games" :key="name">{{ name }}</option></select></label>
            <p v-if="optionsLoading" role="status">正在读取分类与奖励…</p>
            <p v-if="options?.compatibility_issues?.length" role="alert">目录含旧资料兼容问题，请先在目录管理中核对。</p>
            <button v-if="!options && !optionsLoading" type="button" :disabled="busy" @click="loadOptions">重新读取分类</button>
            <fieldset :disabled="busy || !options || !!attempt || !!options?.compatibility_issues?.length">
              <legend>{{ review ? '管理员修订内容' : '成就资料' }}</legend>
              <AchievementCandidateFields :candidate="candidate" :categories="categories" :reward-items="options?.reward_items || []" :errors="errors" />
              <template v-if="!review">
                <label>来源链接（必填）<input id="candidate-source_url" v-model="sourceUrl" type="url" maxlength="2048" :aria-invalid="!!errors.source_url" :aria-describedby="errors.source_url ? 'source-error' : undefined"><span v-if="errors.source_url" id="source-error">{{ errors.source_url }}</span></label>
                <label>补充说明（选填）<textarea v-model="submissionNote" maxlength="1000" rows="3"></textarea></label>
              </template>
              <label v-else>审核说明（拒绝时必填）<textarea id="candidate-review_note" v-model="reviewNote" maxlength="1000" :aria-invalid="!!errors.review_note" :aria-describedby="errors.review_note ? 'review-error' : undefined" rows="3"></textarea><span v-if="errors.review_note" id="review-error">{{ errors.review_note }}</span></label>
            </fieldset>
            <p v-if="attempt">上次提交结果尚未确定。输入已保留，请重试同一份投稿。</p>
            <button :disabled="busy || !options || !!options?.compatibility_issues?.length">{{ busy ? '正在提交…' : attempt ? '重试上次提交' : review ? '采纳到草稿' : '提交资料' }}</button>
            <template v-if="review"><button type="button" :disabled="busy" @click="reject">不采纳</button><button type="button" :disabled="busy" @click="refreshReview">刷新审核与目录版本（保留修正）</button></template>
          </form>
        </template>
      </div>
    </main>
  </div>
</template>

<script setup>
import { createUuid } from '../../utils/createUuid.js'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRoute } from 'vue-router'
import { ArrowLeft, FileText, Inbox, ListChecks, RefreshCw, TriangleAlert } from '@lucide/vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { dialog } from '@/utils/dialog.js'
import IslandSidebar from '../../components/IslandSidebar.vue'
import AchievementCandidateFields from '../../components/achievement/AchievementCandidateFields.vue'
import AchievementSuggestionDetail from '../../components/achievement/AchievementSuggestionDetail.vue'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '../../utils/authPermissions.js'
import * as api from '../../api/achievementSuggestions.js'
import { candidateErrors, newCandidate, safeSource, suggestionStatus } from './suggestionRules.js'
const props = defineProps({ review: Boolean })
const { isPhone } = useViewportTier()
const route = useRoute(), games = ['代号鸢', '如鸢']
const identity = computed(() => String(auth.userInfo?.id || ''))
const allowed = computed(() => !!identity.value && (!props.review || hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ACHIEVEMENT_CATALOG_WRITE)))
const mode = ref(route.query.mode === 'mine' ? 'mine' : 'new'), game = ref(games[0]), filterGame = ref(games[0]), status = ref(props.review ? 'PENDING' : '')
const candidate = ref(newCandidate(game.value)), sourceUrl = ref(''), submissionNote = ref(''), reviewNote = ref('')
const list = ref(null), detail = ref(null), options = ref(null), loading = ref(false), optionsLoading = ref(false), busy = ref(false)
const error = ref(''), notice = ref(''), errors = ref({}), errorSummary = ref(null), attempt = ref(null)
const reviewSelection = ref(''), reviewListStatus = ref(''), reviewMobileDetail = ref(false)
const reviewListBody = ref(null), reviewDetailBody = ref(null), reviewBackButton = ref(null), reviewQueryButton = ref(null)
let reviewScrollY = 0, reviewConfirming = false
const categories = computed(() => props.review ? options.value?.draft.categories.filter(c => c.enabled) || [] : options.value?.catalog.categories || [])
const clone = value => JSON.parse(JSON.stringify(value))
const baseline = ref(JSON.stringify(candidate.value))
const dirty = computed(() => !!attempt.value || JSON.stringify(candidate.value) !== baseline.value || !!(sourceUrl.value || submissionNote.value || reviewNote.value))
let generation = 0, listTurn = 0, detailTurn = 0, optionsTurn = 0
async function fail(e) { error.value = e.message || '读取失败，请重试。'; await nextTick(); errorSummary.value?.focus() }
function focusField(field) { document.getElementById('candidate-' + field)?.focus() }
async function canLeave() {
  if (!dirty.value) return true
  const session = generation
  return await dialog.confirm({ title: '离开当前投稿？', message: '有未提交的资料，或尚未确定的提交结果。', type: 'danger', confirmText: '离开投稿', cancelText: '继续处理' }) && session === generation
}
async function canLeaveReview() {
  if (busy.value || reviewConfirming) return false
  if (!dirty.value) return true
  reviewConfirming = true
  const session = generation
  try {
    return await dialog.confirm({ title: '放弃审核修订？', message: '当前审核有未提交的修订。继续会放弃这些修订。', confirmText: '放弃修改', cancelText: '继续审核' }) && session === generation
  } finally { reviewConfirming = false }
}
const reviewDate = new Intl.DateTimeFormat('zh-CN', { month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hour12: false })
function reviewTime(value) {
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? value : reviewDate.format(date)
}
function clearReviewStatus() {
  status.value = ''
  return loadList(1)
}
async function loadOptions() {
  const turn = ++optionsTurn, session = generation, owner = identity.value, target = game.value
  optionsLoading.value = true
  try {
    const value = await (props.review ? api.getSuggestionReviewOptions : api.getSuggestionOptions)(target, owner)
    if (turn === optionsTurn && session === generation) options.value = value
  } catch (e) { if (turn === optionsTurn && session === generation) await fail(e) }
  finally { if (turn === optionsTurn && session === generation) optionsLoading.value = false }
}
async function loadList(page = 1) {
  if (!allowed.value) return
  const turn = ++listTurn, session = generation
  loading.value = true; error.value = ''
  try {
    const params = { page, page_size: 20, status: status.value, ...(props.review ? { game: filterGame.value } : {}) }
    const value = await (props.review ? api.getAchievementSuggestionQueue : api.getMyAchievementSuggestions)(params, identity.value)
    if (turn === listTurn && session === generation) {
      const pageChanged = list.value && list.value.page !== value.page
      list.value = value
      if (props.review) {
        reviewListStatus.value = params.status
        if (reviewListBody.value) reviewListBody.value.scrollTop = 0
        if (pageChanged && isPhone.value && !reviewMobileDetail.value) window.scrollTo({ top: 0, behavior: 'instant' })
        if (!detail.value && !busy.value && !isPhone.value && value.items.length) {
          await select(value.items[0].suggestion.id)
        }
      }
    }
  } catch (e) { if (turn === listTurn && session === generation) await fail(e) }
  finally { if (turn === listTurn && session === generation) loading.value = false }
}
async function select(id) {
  if (!await (props.review ? canLeaveReview() : canLeave())) return
  const turn = ++detailTurn, session = generation
  if (props.review) reviewSelection.value = id
  busy.value = true; error.value = ''; errors.value = {}; detail.value = null; options.value = null
  try {
    const value = await api.getAchievementSuggestion(id, identity.value, props.review)
    if (turn !== detailTurn || session !== generation) return
    detail.value = value
    if (props.review) {
      candidate.value = clone(value.suggestion.original); game.value = candidate.value.game; baseline.value = JSON.stringify(candidate.value); reviewNote.value = ''
      await loadOptions()
    }
  } catch (e) { if (turn === detailTurn && session === generation) await fail(e) }
  finally { if (turn === detailTurn && session === generation) busy.value = false }
}
async function openReview(id) {
  if (busy.value) return
  if (!detail.value || detail.value.suggestion.id !== id) {
    if (reviewDetailBody.value) reviewDetailBody.value.scrollTop = 0
    await select(id)
  }
  if (!isPhone.value || reviewSelection.value !== id || reviewMobileDetail.value) return
  reviewScrollY = window.scrollY
  reviewMobileDetail.value = true
  await nextTick()
  window.scrollTo({ top: 0, behavior: 'instant' })
  reviewBackButton.value?.focus({ preventScroll: true })
}
async function returnToReviewList() {
  reviewMobileDetail.value = false
  await nextTick()
  window.scrollTo({ top: reviewScrollY, behavior: 'instant' })
  const row = reviewListBody.value?.querySelector(`[data-suggestion-id="${CSS.escape(reviewSelection.value)}"]`)
  const target = row || reviewQueryButton.value
  target?.focus({ preventScroll: true })
}
async function refreshReview() {
  const session = generation; busy.value = true
  try {
    const value = await api.getAchievementSuggestion(detail.value.suggestion.id, identity.value, true)
    if (session !== generation) return
    detail.value = value; await loadOptions()
    notice.value = '已更新审核和目录版本，保留你的修正，请核对后重试。'
  } catch (e) { if (session === generation) await fail(e) }
  finally { if (session === generation) busy.value = false }
}
async function send() {
  if (busy.value || !options.value || !allowed.value) return
  errors.value = attempt.value ? {} : candidateErrors(candidate.value, categories.value, options.value.reward_items)
  if (!props.review && !attempt.value && !safeSource(sourceUrl.value)) errors.value.source_url = '请填写http/https来源链接。'
  if (Object.keys(errors.value).length) { await nextTick(); errorSummary.value?.focus(); return }
  const session = generation, owner = identity.value
  busy.value = true; error.value = ''; notice.value = ''
  if (!props.review && !attempt.value) attempt.value = { client_request_id: createUuid(), candidate: clone(candidate.value), source_url: sourceUrl.value, submission_note: submissionNote.value }
  try {
    const value = props.review
      ? await api.reviewAchievementSuggestion(detail.value.suggestion.id, 'accept', { expected_version: detail.value.suggestion.version, expected_catalog_revision: options.value.revision, candidate: clone(candidate.value), review_note: reviewNote.value }, owner)
      : await api.submitAchievementSuggestion(clone(attempt.value), owner)
    if (session !== generation) return
    detail.value = value; attempt.value = null; sourceUrl.value = ''; submissionNote.value = ''; reviewNote.value = ''; baseline.value = JSON.stringify(candidate.value)
    notice.value = props.review ? '已采纳到草稿，尚未发布。' : '已提交，等待管理员审核。'
    mode.value = 'mine'; await loadList(1)
  } catch (e) {
    if (session !== generation) return
    if (!props.review && e.status >= 400 && e.status < 500 && ![408, 429].includes(e.status)) attempt.value = null
    await fail(e)
  } finally { if (session === generation) busy.value = false }
}
async function reject() {
  errors.value = {}
  if (!reviewNote.value.trim()) { errors.value.review_note = '请说明不采纳原因。'; await nextTick(); errorSummary.value?.focus(); return }
  const session = generation; busy.value = true; error.value = ''
  try {
    const value = await api.reviewAchievementSuggestion(detail.value.suggestion.id, 'reject', { expected_version: detail.value.suggestion.version, review_note: reviewNote.value }, identity.value)
    if (session !== generation) return
    detail.value = value; reviewNote.value = ''; baseline.value = JSON.stringify(candidate.value); notice.value = '已记录不采纳原因。'; await loadList(1)
  } catch (e) { if (session === generation) await fail(e) }
  finally { if (session === generation) busy.value = false }
}
async function changeMode(value) {
  if (mode.value === value || !await canLeave()) return
  mode.value = value; error.value = ''; errors.value = {}
  if (value === 'new') { candidate.value = newCandidate(game.value); baseline.value = JSON.stringify(candidate.value); sourceUrl.value = ''; submissionNote.value = ''; attempt.value = null; await loadOptions() }
  else await loadList(1)
}
async function switchGame(event) {
  const select = event.target
  const value = select.value
  select.value = game.value
  if (!await canLeave()) return
  game.value = value; candidate.value = newCandidate(value); baseline.value = JSON.stringify(candidate.value); options.value = null; errors.value = {}; await loadOptions()
}
watch([identity, allowed, () => props.review], () => {
  generation++; listTurn++; detailTurn++; optionsTurn++; list.value = null; detail.value = null; options.value = null; attempt.value = null
  busy.value = false; loading.value = false; optionsLoading.value = false; error.value = ''; notice.value = ''; errors.value = {}
  candidate.value = newCandidate(game.value); baseline.value = JSON.stringify(candidate.value); sourceUrl.value = ''; submissionNote.value = ''; reviewNote.value = ''
  if (props.review) { reviewSelection.value = ''; reviewListStatus.value = ''; reviewMobileDetail.value = false }
  if (allowed.value) { if (props.review || mode.value === 'mine') loadList(); else loadOptions() }
}, { immediate: true })
onBeforeRouteLeave(() => props.review ? canLeaveReview() : canLeave())
onBeforeUnmount(() => { generation++ })
</script>

<style scoped>
.suggestions-main { padding-block: 24px 64px; overflow-wrap: anywhere; }
:where(.suggestions-main) form, :where(.suggestions-main) fieldset { display: grid; gap: 14px; min-width: 0; }
:where(.suggestions-main) form { margin-block: 20px; }
:where(.suggestions-main) fieldset { border: 1px solid var(--border, #dfd0b8); padding: 16px; }
:where(.suggestions-main) label { display: grid; gap: 6px; min-width: 0; }
:where(.suggestions-main) input, :where(.suggestions-main) select, :where(.suggestions-main) textarea { min-width: 0; width: 100%; box-sizing: border-box; font: inherit; }
:where(.suggestions-main) button { font: inherit; padding: 8px 12px; white-space: normal; }
:where(.suggestions-main) nav, :where(.suggestions-main) .suggestion-toolbar { display: flex; gap: 12px; align-items: end; flex-wrap: wrap; }
.suggestion-list { padding-left: 20px; }
.suggestion-list li { margin-block: 10px; }
.suggestion-list button { text-align: left; overflow-wrap: anywhere; max-width: 100%; }
.suggestion-error { border: 1px solid currentColor; padding: 12px; }
@media (max-width: 767px) {
  .suggestions-main { padding-top: 0; padding-inline: 16px; }
  .suggestions-header { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; column-gap: 8px; padding-block: 12px 8px; }
  .suggestions-header > a { grid-column: 1; display: inline-flex; align-items: center; min-height: var(--control-h); justify-self: start; }
  .suggestions-header h1 { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .suggestion-introduction { font-size: 12px; line-height: 1.6; }
}
</style>

<style scoped src="./suggestionsReviewDesktop.css"></style>
<style scoped src="./suggestionsReviewMobile.css"></style>
