<template>
  <div class="page-admin-audit">
    <IslandSidebar />
    <main id="main-content">
      <header class="page-header page-header--mobile-context">
        <div class="wrap">
          <router-link class="page-header-back" to="/manage" aria-label="返回管理工作台"><ArrowLeft :size="16" aria-hidden="true" /> 返回管理工作台</router-link>
          <h1 class="page-header-title">审计记录</h1>
          <p class="page-header-description">查看管理员角色、授权和管理操作的变更记录。</p>
        </div>
      </header>

      <section class="wrap audit-content">
        <div class="audit-toolbar">
          <span v-if="!loading && !error" class="audit-summary">第 {{ page }} / {{ totalPages }} 页 · 共 {{ total }} 条</span>
          <button class="icon-command" type="button" title="刷新审计记录" :disabled="loading" @click="load(page)"><RefreshCw :size="17" aria-hidden="true" /></button>
        </div>

        <div v-if="loading" class="state" role="status">正在加载审计记录…</div>
        <div v-else-if="error" class="state error" role="alert">{{ error }} <button class="command secondary" type="button" @click="load(page)">重试</button></div>
        <div v-else class="audit-table-wrap" role="region" aria-label="审计记录列表" tabindex="0">
          <table class="audit-table">
            <thead><tr><th>发生时间</th><th>动作</th><th>操作者</th><th>目标</th><th>变更前</th><th>变更后</th></tr></thead>
            <tbody>
              <tr v-for="log in logs" :key="log.id">
                <td><time>{{ formatTime(log.occurredAt) }}</time><code v-if="log.requestId">{{ log.requestId }}</code></td>
                <td><span class="action-tag">{{ actionLabel(log.action) }}</span></td>
                <td><code>{{ log.actorUserId }}</code></td>
                <td><code>{{ log.targetUserId || log.targetResource || '无' }}</code></td>
                <td><span v-for="part in snapshotParts(log.before)" :key="part" class="snapshot-line">{{ part }}</span></td>
                <td><span v-for="part in snapshotParts(log.after)" :key="part" class="snapshot-line">{{ part }}</span></td>
              </tr>
              <tr v-if="logs.length === 0"><td colspan="6" class="empty-row">暂无审计记录</td></tr>
            </tbody>
          </table>
        </div>

        <footer class="pager">
          <button class="command secondary" type="button" :disabled="loading || page <= 1" @click="load(page - 1)"><ChevronLeft :size="17" aria-hidden="true" />上一页</button>
          <span>{{ page }} / {{ totalPages }}</span>
          <button class="command secondary" type="button" :disabled="loading || !hasNext" @click="load(page + 1)">下一页<ChevronRight :size="17" aria-hidden="true" /></button>
        </footer>
      </section>
    </main>
  </div>
</template>

<script setup>
import { betaAuditSnapshotParts } from '../../utils/betaAccess.js'
import { computed, onMounted, ref } from 'vue'
import { ChevronLeft, ChevronRight, RefreshCw, ArrowLeft } from '@lucide/vue'
import { useRouter } from 'vue-router'
import IslandSidebar from '../../components/IslandSidebar.vue'
import '../../styles/page-header.css'
import { listAdminAuditLogs } from '../../api/admin.js'

const PAGE_SIZE = 20
const AREA_LABELS = { INVENTORY: '库存', OPERATOR: '密探', LEDGER: '账房', PLAZA: '作业广场', ACCOUNT: '账号', UI: '界面', OTHER: '其他' }
const ACTION_LABELS = {
  LEDGER_CATALOG_UPDATED: '账房公共数据变更',
  BETA_UPDATED: '内测配置变更',
  ROLE_GRANTED: '授予角色', ROLE_REVOKED: '回收角色', ROLE_REPLACED: '替换角色',
  FEEDBACK_ACCESS_UPDATED: '更新反馈授权', FEEDBACK_ACCESS_DELETED: '删除反馈授权',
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
  HELP_IMAGE_UPLOADED: '上传帮助截图'
}
const router = useRouter()
const logs = ref([])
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
    logs.value = result.data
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

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.audit-toolbar { border-block: 1px solid var(--line); color: var(--ink-60) }
.icon-command { background: var(--surface); border: 1px solid var(--line); border-radius: 8px; color: var(--ink); cursor: pointer }
.command:focus-visible,.icon-command:focus-visible,.state button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px }
.state { color: var(--ink-60) }
.state.error { color: var(--theme-danger-text, var(--rouge)) }
.audit-table-wrap:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px }
.audit-table { border-collapse: collapse; background: var(--surface) }
.audit-table th,.audit-table td { border-bottom: 1px solid var(--line) }
.audit-table th { background: var(--tea); color: var(--on-strong) }
.audit-table code,.audit-table time { color: var(--ink-60) }
.audit-table time { color: var(--ink) }
.action-tag { background: var(--yellow); border-radius: 6px }
.snapshot-line { color: var(--ink-60) }
.empty-row { color: var(--ink-60) }
.pager span { color: var(--ink-60) }
.command { border: 1px solid var(--line); border-radius: 8px; cursor: pointer }
.command.secondary { background: var(--surface); color: var(--ink) }
.command:disabled,.icon-command:disabled { opacity: .5; cursor: default }
</style>
<style scoped src="./adminAuditDesktop.css"></style>
<style scoped src="./adminAuditMobile.css"></style>
