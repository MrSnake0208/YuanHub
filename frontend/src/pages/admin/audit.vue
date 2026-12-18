<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-main adm-main-workspace" :class="{ 'adm-show-detail': mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="审计记录">
          <template v-if="!error && (!loading || logs.length)" #context>共 <b>{{ total }}</b> 条</template>
          <template #actions>
            <button class="adm-icon touch-target" type="button" aria-label="刷新审计记录" title="刷新审计记录" :disabled="loading" @click="load(page)">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
          </template>
        </AdminPageHeader>

        <div class="adm-split adm-audit-split">
          <section class="adm-pane adm-pane-list" aria-label="审计记录列表">
            <div ref="listBody" class="adm-pane-body" :aria-busy="loading">
              <p v-if="loading" class="adm-sr-only" role="status">正在加载审计记录…</p>
              <div v-if="error" class="adm-empty" role="alert">
                <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ error }}</strong>
                <button class="adm-btn adm-btn-sm" type="button" @click="load(page)">重试</button>
              </div>
              <div v-else-if="!loading && !logs.length" class="adm-empty"><History :size="28" aria-hidden="true" /><strong>暂无审计记录</strong></div>
              <table v-else class="adm-table adm-audit-table" role="table">
                <thead role="rowgroup"><tr role="row">
                  <th scope="col">发生时间</th><th scope="col">动作</th><th scope="col">操作者</th><th scope="col">目标</th><th scope="col">请求 ID</th>
                </tr></thead>
                <tbody v-if="loading && !logs.length" aria-hidden="true">
                  <tr v-for="n in 9" :key="n"><td v-for="col in 5" :key="col"><i class="adm-audit-skeleton skeleton-fill skeleton-line" /></td></tr>
                </tbody>
                <tbody v-else role="rowgroup">
                  <tr v-for="log in logs" :key="log.id" role="row" :class="{ 'adm-audit-selected': selectedId === log.id }" @click="openDetail(log, $event)">
                    <td role="cell"><time :datetime="log.occurredAt || undefined">{{ formatTime(log.occurredAt) }}</time></td>
                    <td role="cell">
                      <button type="button" class="adm-audit-open" :aria-pressed="selectedId === log.id" @click.stop="openDetail(log, $event)">{{ actionLabel(log.action) }}</button>
                    </td>
                    <td role="cell"><span class="adm-audit-mobile-label">操作者</span><code class="adm-mono" :title="log.actorUserId">{{ shortId(log.actorUserId) }}</code></td>
                    <td role="cell"><span class="adm-audit-mobile-label">目标</span><code class="adm-mono" :title="targetOf(log)">{{ shortId(targetOf(log)) }}</code></td>
                    <td role="cell"><span class="adm-audit-mobile-label">请求 ID</span><code class="adm-mono" :title="log.requestId">{{ shortId(log.requestId) }}</code></td>
                  </tr>
                </tbody>
              </table>
            </div>

            <footer class="adm-audit-pager" aria-label="审计记录分页">
              <button class="adm-btn adm-btn-sm" type="button" :disabled="loading || page <= 1" @click="load(page - 1)"><ChevronLeft :size="16" aria-hidden="true" />上一页</button>
              <span class="adm-mono" aria-live="polite">第 {{ page }} / {{ totalPages }} 页</span>
              <button class="adm-btn adm-btn-sm" type="button" :disabled="loading || !hasNext" @click="load(page + 1)">下一页<ChevronRight :size="16" aria-hidden="true" /></button>
            </footer>
          </section>

          <section class="adm-pane adm-pane-detail" aria-label="审计详情">
            <div v-if="loading && !selectedLog" class="adm-audit-detail-skeleton" aria-hidden="true">
              <i class="skeleton-fill skeleton-title" /><i v-for="n in 4" :key="n" class="skeleton-fill skeleton-line" />
            </div>
            <template v-else-if="selectedLog && !error">
              <button ref="backTrigger" class="adm-back" type="button" @click="returnToList"><ArrowLeft :size="18" aria-hidden="true" />返回列表</button>
              <div class="adm-pane-head">
                <div>
                  <h2>{{ actionLabel(selectedLog.action) }}</h2>
                  <p class="adm-pane-sub">{{ formatTime(selectedLog.occurredAt) }}</p>
                </div>
              </div>
              <div ref="detailBody" class="adm-pane-body adm-audit-detail">
                <dl class="adm-audit-meta">
                  <dt>操作者</dt><dd><code>{{ selectedLog.actorUserId || '无' }}</code></dd>
                  <dt>目标</dt><dd><code>{{ targetOf(selectedLog) }}</code></dd>
                  <dt>请求 ID</dt><dd><code>{{ selectedLog.requestId || '无' }}</code></dd>
                </dl>
                <div class="adm-audit-snapshots">
                  <section v-for="snapshot in snapshots" :key="snapshot.label" class="adm-audit-snapshot">
                    <h3>{{ snapshot.label }}</h3>
                    <ul><li v-for="(part, index) in snapshot.parts" :key="index">{{ part }}</li></ul>
                  </section>
                </div>
              </div>
            </template>
          </section>
        </div>
      </div>
    </main>
  </div>
</template>

<script setup>
import { betaAuditSnapshotParts } from '../../utils/betaAccess.js'
import { computed, nextTick, onMounted, ref } from 'vue'
import { ArrowLeft, ChevronLeft, ChevronRight, History, RefreshCw, TriangleAlert } from '@lucide/vue'
import { useRouter } from 'vue-router'
import IslandSidebar from '../../components/IslandSidebar.vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import '@/styles/skeleton.css'
import { listAdminAuditLogs } from '../../api/admin.js'

const PAGE_SIZE = 20
const AREA_LABELS = { INVENTORY: '库存', OPERATOR: '密探', LEDGER: '账房', PLAZA: '作业广场', ACCOUNT: '账号', UI: '界面', OTHER: '其他' }
const ACTION_LABELS = {
  LEDGER_CATALOG_UPDATED: '账房公共数据变更',
  BETA_UPDATED: '内测配置变更',
  ROLE_GRANTED: '授予角色', ROLE_REVOKED: '回收角色', ROLE_REPLACED: '替换角色',
  FEEDBACK_ACCESS_UPDATED: '更新反馈授权', FEEDBACK_ACCESS_DELETED: '删除反馈授权',
  FEEDBACK_MEMBER_ACCESS_UPDATED: '负责人更新成员授权',
  FEEDBACK_SPACE_UPDATED: '配置反馈专区',
  FEEDBACK_CATEGORY_CREATED: '新增反馈板块', FEEDBACK_CATEGORY_RENAMED: '重命名反馈板块',
  FEEDBACK_CATEGORY_VISIBILITY_UPDATED: '修改反馈板块显示状态',
  FEEDBACK_CATEGORY_REORDERED: '调整反馈板块顺序',
  RECRUITMENT_ACCESS_MODE_UPDATED: '切换招募档案开放模式', RECRUITMENT_ACCESS_GRANTED: '开通招募档案访问', RECRUITMENT_ACCESS_REVOKED: '移除招募档案访问',
  CHANGELOG_PUBLISHED: '发布更新日志', CHANGELOG_REJECTED: '退回更新日志', CHANGELOG_WITHDRAWN: '撤回更新日志',
  HELP_ARTICLE_CREATED: '新建帮助文章', HELP_ARTICLE_SAVED: '保存帮助草稿',
  HELP_ARTICLE_PUBLISHED: '发布帮助文章', HELP_ARTICLE_WITHDRAWN: '撤下帮助文章',
  HELP_ARTICLE_DELETED: '移到已删除', HELP_ARTICLE_RESTORED: '恢复已删除文章',
  HELP_ARTICLE_HISTORY_RESTORED: '恢复帮助历史版本', HELP_ARTICLE_CATEGORY_REMOVED: '帮助文章移到未分类',
  HELP_CATEGORY_CREATED: '新建帮助分类', HELP_CATEGORY_RENAMED: '重命名帮助分类',
  HELP_CATEGORY_REORDERED: '调整帮助分类顺序', HELP_CATEGORY_DELETED: '删除帮助分类',
  HELP_IMAGE_UPLOADED: '上传帮助截图',
  OPERATOR_GROWTH_QUERY: '查询成长预测',
  OPERATOR_GROWTH_EXPORT: '导出成长规则'
}
const router = useRouter()
const logs = ref([])
const selectedId = ref('')
const mobileDetail = ref(false)
const listBody = ref(null)
const detailBody = ref(null)
const backTrigger = ref(null)
let listScrollY = 0
let rowTrigger = null
const selectedLog = computed(() => logs.value.find(log => log.id === selectedId.value))
const snapshots = computed(() => selectedLog.value ? [
  { label: '变更前', parts: snapshotParts(selectedLog.value.before) },
  { label: '变更后', parts: snapshotParts(selectedLog.value.after) }
] : [])
const loading = ref(true)
const error = ref('')
const page = ref(1)
const total = ref(0)
const hasNext = ref(false)
const totalPages = computed(function () { return Math.max(1, Math.ceil(total.value / PAGE_SIZE)) })

async function load(nextPage) {
  loading.value = true
  error.value = ''
  try {
    const result = await listAdminAuditLogs({ page: nextPage, size: PAGE_SIZE })
    const changedPage = result.page !== page.value
    logs.value = result.data
    if (changedPage || !selectedLog.value) selectedId.value = logs.value[0]?.id || ''
    if (changedPage) {
      listBody.value?.scrollTo({ top: 0, behavior: 'instant' })
      if (isPhone()) window.scrollTo({ top: 0, behavior: 'instant' })
    }
    page.value = result.page
    total.value = result.total
    hasNext.value = result.hasNext
  } catch (err) {
    if (err && err.status === 403) {
      await router.replace({ path: '/forbidden', query: { from: '/admin/audit' } })
      return
    }
    error.value = err && err.message ? err.message : '审计记录加载失败'
  } finally {
    loading.value = false
  }
}

function isPhone() {
  return window.matchMedia('(max-width: 767px)').matches
}

async function openDetail(log, event) {
  const phone = isPhone()
  if (phone) {
    rowTrigger = event.currentTarget.closest('tr')?.querySelector('button')
    listScrollY = window.scrollY
  }
  mobileDetail.value = phone
  selectedId.value = log.id
  await nextTick()
  detailBody.value?.scrollTo({ top: 0, behavior: 'instant' })
  if (phone) {
    window.scrollTo({ top: 0, behavior: 'instant' })
    backTrigger.value?.focus({ preventScroll: true })
  }
}

async function returnToList() {
  mobileDetail.value = false
  await nextTick()
  window.scrollTo({ top: listScrollY, behavior: 'instant' })
  rowTrigger?.focus({ preventScroll: true })
}

function targetOf(log) { return log.targetUserId || log.targetResource || '无' }
function shortId(id) { return !id ? '无' : id.length > 12 ? id.slice(0, 6) + '…' + id.slice(-4) : id }
function actionLabel(action) { return ACTION_LABELS[action] || action || '未知动作' }
function roleLabel(role) {
  return {
    SUPER_ADMIN: '超级管理员',
    MAAYUAN_DIAGNOSTICS_READER: 'MaaYuan 诊断只读',
    PLATFORM_ADMIN: '平台管理员',
    ACHIEVEMENT_CATALOG_EDITOR: '成就目录编辑员',
    BOND_CATALOG_EDITOR: '羁绊目录编辑员',
    LEDGER_CATALOG_EDITOR: '广陵账房编辑员',
    OPERATOR_CATALOG_EDITOR: '密探图鉴编辑员',
    RECRUITMENT_CATALOG_EDITOR: '招募卡池编辑员',
    LEVEL_CATALOG_EDITOR: '关卡目录编辑员',
    CHANGELOG_EDITOR: '更新日志编辑员',
    HELP_CENTER_EDITOR: '帮助中心编辑员',
    CHANGELOG_REVIEWER: '更新日志审核员'
  }[role] || role
}
function areaLabel(area) { return AREA_LABELS[area] || area }
function snapshotParts(snapshot) {
  if (!snapshot) return ['无']
  const parts = []
  parts.push(...betaAuditSnapshotParts(snapshot.beta))
  if (snapshot.ledger?.value) parts.push(snapshot.ledger.value)
  if (snapshot.roles.length) parts.push('角色：' + snapshot.roles.map(roleLabel).join('、'))
  if (snapshot.receiveAreas.length) parts.push('接收：' + snapshot.receiveAreas.map(areaLabel).join('、'))
  if (snapshot.ownerAreas?.length) parts.push('负责分类：' + snapshot.ownerAreas.map(areaLabel).join('、'))
  if (snapshot.operatorAreas?.length) parts.push('处理分类：' + snapshot.operatorAreas.map(areaLabel).join('、'))
  if (snapshot.manageAreas.length) parts.push('管理：' + snapshot.manageAreas.map(areaLabel).join('、'))
  if (snapshot.feedbackSpaceLabel) parts.push('专区名称：' + snapshot.feedbackSpaceLabel)
  if (snapshot.feedbackSpaceActive != null) parts.push('开放新反馈：' + (snapshot.feedbackSpaceActive ? '是' : '否'))
  if (snapshot.feedbackCategoryLabel) parts.push('板块名称：' + snapshot.feedbackCategoryLabel)
  if (snapshot.feedbackCategoryHidden != null) parts.push('板块显示：' + (snapshot.feedbackCategoryHidden ? '已隐藏' : '显示中'))
  if (snapshot.feedbackCategoryOrder?.length) parts.push('板块顺序：' + snapshot.feedbackCategoryOrder.join(' → '))
  if (snapshot.recruitmentAccess?.access_mode) parts.push('招募档案：' + (snapshot.recruitmentAccess.access_mode === 'PUBLIC' ? '公开访问' : '有限访问'))
  if (snapshot.recruitmentAccess?.granted != null) parts.push('招募权限：' + (snapshot.recruitmentAccess.granted === 'true' ? '已授权' : '已移除'))
  if (snapshot.helpArticleId) parts.push('文章：' + snapshot.helpArticleId)
  if (snapshot.helpVersion != null) parts.push('版本：v' + snapshot.helpVersion)
  if (snapshot.helpSourceVersion != null) parts.push('恢复来源：v' + snapshot.helpSourceVersion)
  if (snapshot.helpCategoryName) parts.push('分类：' + snapshot.helpCategoryName)
  if (snapshot.helpCategoryOrder?.length) parts.push('分类顺序：' + snapshot.helpCategoryOrder.join(' → '))
  if (snapshot.helpMediaId) parts.push('截图：' + snapshot.helpMediaId)
  return parts.length ? parts : ['无']
}
function formatTime(value) {
  if (!value) return '无'
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString('zh-CN', { hour12: false })
}

onMounted(function () { load(1) })
</script>

<style scoped src="./adminAuditDesktop.css"></style>
<style scoped src="./adminAuditMobile.css"></style>
