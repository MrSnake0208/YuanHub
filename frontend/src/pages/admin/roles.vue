<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-main">
      <div class="adm-wrap">
        <AdminPageHeader title="角色管理">
          <template v-if="!loading && !error" #context>
            绑定 <b>{{ users.length }}</b> 人<span class="adm-context-sep">·</span>超级管理员 <b>{{ superAdminCount }}</b><span class="adm-context-sep">·</span>未激活 <b>{{ inactiveCount }}</b>
          </template>
          <template #actions>
            <button class="adm-icon touch-target" type="button" aria-label="刷新角色列表" title="刷新角色列表" :disabled="loading" @click="load">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <button class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新增角色绑定" :disabled="loading || !!error" @click="openNew">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新增角色绑定</span>
            </button>
          </template>
        </AdminPageHeader>

        <section class="adm-roles-content" aria-label="角色绑定列表">
          <div class="adm-toolbar">
            <label class="adm-search"><Search :size="16" aria-hidden="true" /><input v-model.trim="filter" type="search" placeholder="筛选用户名或用户 ID" aria-label="筛选角色绑定" /></label>
            <span class="adm-count" aria-live="polite"><b>{{ loading || error ? '—' : displayedUsers.length }}</b> 人</span>
          </div>
          <div class="adm-pane">
            <p v-if="loading" class="adm-sr-only" role="status">正在加载角色绑定…</p>
            <div v-if="error" class="adm-empty" role="alert">
              <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ error }}</strong>
              <button type="button" class="adm-btn adm-btn-sm" @click="load">重试</button>
            </div>
            <div v-else-if="!loading && !displayedUsers.length" class="adm-empty">
              <SearchX :size="28" aria-hidden="true" /><strong>{{ filter ? '没有匹配的用户' : '暂无角色绑定' }}</strong>
              <span>这里只列出已有角色的用户；给新用户授权请用「新增角色绑定」。</span>
            </div>
            <table v-else class="adm-table adm-roles-table" role="table">
              <thead role="rowgroup"><tr role="row">
                <th scope="col">用户</th><th scope="col">当前角色</th>
                <th scope="col" class="adm-roles-granted">首次授予</th><th scope="col" class="adm-roles-updated">最近修改</th>
                <th scope="col" class="adm-roles-op"><span class="adm-sr-only">操作</span></th>
              </tr></thead>
              <tbody v-if="loading" aria-hidden="true">
                <tr v-for="n in 9" :key="n">
                  <td><i class="adm-roles-skeleton skeleton-fill skeleton-line" /><i class="adm-roles-skeleton skeleton-fill skeleton-line" /></td>
                  <td><i class="adm-roles-skeleton skeleton-fill skeleton-line" /></td>
                  <td class="adm-roles-granted"><i class="adm-roles-skeleton skeleton-fill skeleton-line" /></td>
                  <td class="adm-roles-updated"><i class="adm-roles-skeleton skeleton-fill skeleton-line" /></td>
                  <td class="adm-roles-op" />
                </tr>
              </tbody>
              <tbody v-else role="rowgroup">
                <tr v-for="{ user, roles } in displayedUsers" :key="user.userId" role="row" :class="{ 'adm-roles-selected': editor?.userId === user.userId }">
                  <td class="adm-roles-user" role="cell">
                    <span class="adm-roles-name"><strong>{{ user.userName || '未知用户' }}</strong><span v-if="!user.activated" class="adm-badge adm-badge-danger">未激活</span></span>
                    <button class="adm-roles-id" type="button" :aria-label="'复制用户 ID：' + user.userId" :title="user.userId" @click="copyId(user.userId)">
                      <span class="adm-mono">{{ shortId(user.userId) }}</span><Copy :size="12" aria-hidden="true" />
                    </button>
                  </td>
                  <td role="cell">
                    <span class="adm-roles-chips">
                      <span v-for="role in roles.slice(0, 4)" :key="role" class="adm-badge" :class="{ 'adm-badge-warn': role === 'SUPER_ADMIN' }">{{ roleLabel(role) }}</span>
                      <span v-if="roles.length > 4" class="adm-badge adm-badge-line" :title="roles.slice(4).map(roleLabel).join('、')">+{{ roles.length - 4 }}</span>
                      <span v-if="!roles.length">—</span>
                    </span>
                  </td>
                  <td class="adm-roles-granted" role="cell"><time :datetime="user.grantedAt || undefined" :title="user.grantedAt">{{ formatTime(user.grantedAt) }}</time><small :title="user.grantedBy">{{ actorName(user.grantedBy) }}</small></td>
                  <td class="adm-roles-updated" role="cell">
                    <span class="adm-roles-mobile-label">最近修改</span>
                    <time :datetime="user.updatedAt || undefined" :title="user.updatedAt">{{ formatTime(user.updatedAt) }}</time><small :title="user.updatedBy">{{ actorName(user.updatedBy) }}</small>
                  </td>
                  <td class="adm-roles-op" role="cell">
                    <button class="adm-btn adm-btn-sm touch-target" type="button" :aria-label="'编辑 ' + (user.userName || user.userId) + ' 的角色'" @click="openEdit(user)">
                      <Pencil :size="14" aria-hidden="true" />编辑
                    </button>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      </div>

      <Teleport to="body">
        <div v-if="editor" class="adm-mask adm-roles-mask" :class="{ 'adm-mask-short': shortViewport }" :style="viewportStyle">
          <section ref="editorPanel" class="adm-dialog adm-roles-dialog" role="dialog" aria-modal="true" aria-labelledby="adm-roles-title" tabindex="-1" @focusin="revealFocusedControl">
            <header class="adm-dialog-head">
              <div>
                <h2 id="adm-roles-title">{{ editor.isNew ? '新增角色绑定' : '编辑管理员角色' }}</h2>
                <p v-if="editor.userId" class="adm-roles-who">
                  <b>{{ editor.userName || '未知用户' }}</b><span class="adm-mono">{{ editor.userId }}</span>
                  <span class="adm-badge" :class="{ 'adm-badge-danger': !editor.activated }">{{ editor.activated ? '已激活' : '未激活，只能清空现有角色' }}</span>
                </p>
              </div>
              <button class="adm-icon adm-icon-lg adm-btn-quiet touch-target" type="button" aria-label="关闭" :disabled="saving" @click="closeEditor"><X :size="18" aria-hidden="true" /></button>
            </header>

            <div ref="editorBody" class="adm-dialog-body">
              <div v-if="!editor.userId" class="adm-roles-picker">
                <label for="adm-roles-user-search">搜索已激活用户</label>
                <span class="adm-search">
                  <Search :size="16" aria-hidden="true" />
                  <input id="adm-roles-user-search" ref="candidateInput" v-model="candidateQuery" type="search" autocomplete="off" placeholder="用户名或完整邮箱" />
                </span>
                <p v-if="candidateLoading" role="status">正在搜索…</p>
                <p v-else-if="candidateQuery.trim() && !candidates.length && !editorError" role="status">没有找到已激活用户</p>
                <button v-for="candidate in candidates" :key="candidate.id" class="adm-roles-candidate" type="button" @click="selectCandidate(candidate)">
                  <span><strong>{{ candidate.userName }}</strong><small>{{ candidate.email }}</small></span>
                  <code class="adm-mono" :title="candidate.id">{{ shortId(candidate.id) }}</code>
                </button>
              </div>
              <form v-else id="adm-roles-form" class="adm-roles-options" :class="{ 'adm-form-busy': saving }" @submit.prevent="saveRoles">
                <fieldset v-for="group in roleGroups" :key="group.label" class="adm-roles-group" :class="{ 'adm-roles-legacy': group.legacy }" :disabled="saving">
                  <legend>{{ group.label }}</legend>
                  <div class="adm-roles-grid">
                    <label v-for="role in group.roles" :key="role" class="adm-roles-option">
                      <input v-model="editor.roles" type="checkbox" :value="role" :disabled="!editor.activated && !editor.roles.includes(role)" />
                      <span><b>{{ roleLabel(role) }}</b><small>{{ roleDescription(role) }}</small></span>
                    </label>
                  </div>
                </fieldset>
              </form>
              <p v-if="editorError" class="adm-alert adm-roles-error" role="alert">{{ editorError }}</p>
            </div>

            <footer class="adm-dialog-foot adm-save-wrap-mobile">
              <span v-if="editor.userId" class="adm-save-state adm-save-state-full" :class="{ 'adm-save-state-dirty': dirty && !saving }" role="status">
                {{ saving ? '正在保存…' : dirty ? '保存会替换该用户的全部角色' : `已选 ${editor.roles.length} 个角色` }}
              </span>
              <button class="adm-btn touch-target" type="button" :disabled="saving" @click="closeEditor">取消</button>
              <button
                v-if="editor.userId" form="adm-roles-form" class="adm-btn touch-target" type="submit"
                :class="clearing ? 'adm-btn-danger' : 'adm-btn-primary'" :disabled="saving || !dirty || (editor.isNew && !editor.roles.length)" :aria-label="saving ? '正在保存' : undefined"
              >
                <LoaderCircle v-if="saving" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                <span :class="{ 'adm-btn-saving-label': saving }">{{ clearing ? '移除全部角色' : editor.isNew ? '添加绑定' : '保存角色' }}</span>
              </button>
            </footer>
          </section>
        </div>
      </Teleport>
      <p v-if="copyNotice" class="adm-notice" role="status">{{ copyNotice }}</p>
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Copy, LoaderCircle, Pencil, Plus, RefreshCw, Search, SearchX, TriangleAlert, X } from '@lucide/vue'
import { useRouter } from 'vue-router'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import { listAdminRoleUsers, replaceAdminRoles } from '../../api/admin.js'
import { searchFeedbackAccessUsers } from '../../api/user.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, ADMIN_ROLES, hasPermission } from '../../utils/authPermissions.js'
import { copyText } from '@/utils/copyText.js'
import { dialog } from '../../utils/dialog.js'

const roleGroups = [
  { label: '平台', roles: ['SUPER_ADMIN', 'PLATFORM_ADMIN'] },
  { label: '内容编辑', roles: ADMIN_ROLES.filter(role => role.endsWith('_EDITOR') || role === 'CHANGELOG_REVIEWER') },
  { label: '诊断', roles: ['MAAYUAN_DIAGNOSTICS_READER'] },
  { label: '历史角色', roles: ['ARCHIVE_USER', 'OPERATOR_PANEL_USER'], legacy: true }
]
const roleOrder = roleGroups.flatMap(group => group.legacy ? [] : group.roles)
const router = useRouter()
const users = ref([])
const loading = ref(true)
const error = ref('')
const filter = ref('')
const editor = ref(null)
const editorError = ref('')
const saving = ref(false)
const editorPanel = ref(null)
const editorBody = ref(null)
const candidateInput = ref(null)
const candidateQuery = ref('')
const candidates = ref([])
const candidateLoading = ref(false)
const copyNotice = ref('')
let copyTimer
let candidateTimer
let candidateSequence = 0
let confirming = false

const displayedUsers = computed(() => {
  const query = filter.value.toLowerCase()
  return users.value
    .filter(user => !query || user.userName.toLowerCase().includes(query) || user.userId.toLowerCase().includes(query))
    .map(user => ({ user, roles: roleOrder.filter(role => user.roles.includes(role)) }))
})
const superAdminCount = computed(() => users.value.filter(user => user.roles.includes('SUPER_ADMIN')).length)
const inactiveCount = computed(() => users.value.filter(user => !user.activated).length)
const currentUserId = computed(function () {
  const user = auth.userInfo || {}
  return user.id || user.user_id || user.userId || ''
})
const dirty = computed(() => {
  const value = editor.value
  return !!value && (value.roles.length !== value.originalRoles.length || value.roles.some(role => !value.originalRoles.includes(role)))
})
const clearing = computed(() => dirty.value && !editor.value.isNew && !editor.value.roles.length)
const editorVisible = computed(() => !!editor.value)
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(editorVisible, editorBody, editorPanel)
useBodyScrollLock(editorVisible)
useModalFocus(() => editorVisible.value, editorPanel, {
  initialFocus: () => candidateInput.value,
  onEscape: closeEditor,
  preventScroll: true,
  preventRestoreScroll: true
})

watch(candidateQuery, value => {
  clearTimeout(candidateTimer)
  const sequence = ++candidateSequence
  const query = value.trim()
  candidates.value = []
  editorError.value = ''
  candidateLoading.value = Boolean(query)
  if (query) candidateTimer = setTimeout(() => searchCandidates(query, sequence), 250)
}, { flush: 'sync' })

async function load() {
  loading.value = true
  error.value = ''
  try {
    users.value = await listAdminRoleUsers()
  } catch (err) {
    if (err && err.status === 403) return leaveAfterPermissionChange()
    error.value = humanError(err, '角色绑定加载失败')
  } finally {
    loading.value = false
  }
}

function openNew() {
  candidateQuery.value = ''
  editorError.value = ''
  editor.value = { isNew: true, userId: '', userName: '', activated: true, roles: [], originalRoles: [] }
}

function openEdit(user) {
  editor.value = { ...user, isNew: false, roles: user.roles.slice(), originalRoles: user.roles.slice() }
  editorError.value = ''
}

async function closeEditor() {
  if (saving.value || confirming) return
  if (dirty.value) {
    confirming = true
    const confirmed = await dialog.confirm({ title: '放弃角色修改？', message: '未保存的角色修改将丢弃。', confirmText: '放弃修改' })
    confirming = false
    if (!confirmed) return
  }
  editor.value = null
  candidateQuery.value = ''
  editorError.value = ''
}

async function selectCandidate(candidate) {
  if (!candidate.activated) return
  const bound = users.value.find(user => user.userId === candidate.id)
  if (bound) openEdit(bound)
  else editor.value = { isNew: true, userId: candidate.id, userName: candidate.userName, activated: candidate.activated, roles: [], originalRoles: [] }
  candidateQuery.value = ''
  await nextTick()
  editorPanel.value?.querySelector('input[type="checkbox"]:not(:disabled)')?.focus()
}

async function searchCandidates(query, sequence) {
  try {
    const result = await searchFeedbackAccessUsers({ q: query, page: 1, size: 10 })
    if (sequence === candidateSequence) candidates.value = result.filter(candidate => candidate.activated)
  } catch (err) {
    if (sequence !== candidateSequence) return
    if (err && err.status === 403) return leaveAfterPermissionChange()
    editorError.value = humanError(err, '用户搜索失败')
  } finally {
    if (sequence === candidateSequence) candidateLoading.value = false
  }
}

async function saveRoles() {
  const value = editor.value
  if (!value?.userId || !dirty.value || saving.value || confirming || (value.isNew && !value.roles.length)) return
  if (!value.activated && value.roles.length) {
    editorError.value = '未激活用户不能保留或新增管理员角色'
    return
  }
  const reasons = []
  if (value.roles.length === 0) reasons.push('清空该用户的全部平台角色')
  if (value.originalRoles.includes('SUPER_ADMIN') && !value.roles.includes('SUPER_ADMIN')) reasons.push('回收超级管理员角色')
  if (value.userId === currentUserId.value) reasons.push('修改当前登录用户自己的角色')
  if (reasons.length) {
    confirming = true
    const confirmed = await dialog.confirm({
      title: '确认角色变更',
      message: reasons.join('；') + '。保存后权限会立即生效。',
      confirmText: clearing.value ? '移除全部角色' : '确认保存',
      cancelText: '取消',
      type: 'danger'
    })
    confirming = false
    if (!confirmed) return
  }

  saving.value = true
  editorError.value = ''
  try {
    await replaceAdminRoles(value.userId, value.roles)
    const editedSelf = value.userId === currentUserId.value
    await load()
    if (editedSelf) {
      await auth.refreshAdminAccess({ suppressErrors: true })
      if (!hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ROLE_MANAGE)) return leaveAfterPermissionChange()
    }
    editor.value = null
    editorError.value = ''
  } catch (err) {
    if (err && err.status === 403) return leaveAfterPermissionChange()
    if (err && err.status === 404) {
      editor.value = null
      editorError.value = ''
      await load()
      return
    }
    editorError.value = humanError(err, err && err.status === 409 ? '必须保留至少一名可用的超级管理员' : '角色保存失败')
    if (err && err.status === 409) await load()
  } finally {
    saving.value = false
  }
}

async function leaveAfterPermissionChange() {
  await router.replace({ path: '/forbidden', query: { from: '/admin/roles' } })
}

const namesById = computed(() => new Map(users.value.map(user => [user.userId, user.userName])))
function shortId(id) { return id.length > 12 ? id.slice(0, 8) + '…' + id.slice(-4) : id }
function actorName(id) {
  if (!id) return '无'
  if (id.startsWith('manual:')) return '系统初始化'
  return namesById.value.get(id) || shortId(id)
}

async function copyId(id) {
  clearTimeout(copyTimer)
  try {
    await copyText(id)
    copyNotice.value = '已复制完整用户 ID'
  } catch (_) {
    copyNotice.value = '复制失败，可在编辑弹窗中手动复制完整 ID'
  }
  copyTimer = setTimeout(() => { copyNotice.value = '' }, 2500)
}

function roleLabel(role) {
  return {
    SUPER_ADMIN: '超级管理员',
    MAAYUAN_DIAGNOSTICS_READER: 'MaaYuan 诊断只读',
    ARCHIVE_USER: '成就与羁绊访问（历史）',
    OPERATOR_PANEL_USER: '自动计算使用',
    PLATFORM_ADMIN: '平台管理员',
    CHANGELOG_EDITOR: '更新日志编辑员',
    HELP_CENTER_EDITOR: '帮助中心编辑员',
    ACTIVITY_CALENDAR_EDITOR: '活动日历编辑员',
    ACTIVITY_REWARD_EDITOR: '活动奖励编辑员',
    ACHIEVEMENT_CATALOG_EDITOR: '成就目录编辑员',
    BOND_CATALOG_EDITOR: '羁绊目录编辑员',
    LEDGER_CATALOG_EDITOR: '广陵账房编辑员',
    OPERATOR_CATALOG_EDITOR: '密探图鉴编辑员',
    RECRUITMENT_CATALOG_EDITOR: '招募卡池编辑员',
    LEVEL_CATALOG_EDITOR: '关卡目录编辑员',
    CHANGELOG_REVIEWER: '更新日志审核员'
  }[role] || role
}
function roleDescription(role) {
  return {
    SUPER_ADMIN: '继承全部平台能力，并管理角色、反馈授权与审计',
    MAAYUAN_DIAGNOSTICS_READER: '允许通过 AI 读取所有玩家上报的 MaaYuan 诊断问题、事件摘要及截图。原始日志、反馈工单和问题处理需要另行授权。',
    ARCHIVE_USER: '历史角色，当前不授予任何权限；管理目录请使用对应编辑员角色',
    OPERATOR_PANEL_USER: '密探面板自动计算已对所有登录玩家开放，此角色仅为历史保留',
    PLATFORM_ADMIN: '维护全部内容目录和帮助中心，并管理内测与招募资格',
    CHANGELOG_EDITOR: '编写更新日志并提交审核',
    HELP_CENTER_EDITOR: '编辑、预览、发布和撤下帮助文章',
    ACTIVITY_CALENDAR_EDITOR: '维护手工活动日历及奖励清单；招募卡池由目录派生',
    ACTIVITY_REWARD_EDITOR: '可录入和编辑活动奖励清单，不能修改活动资料',
    ACHIEVEMENT_CATALOG_EDITOR: '仅维护成就目录并审核成就投稿',
    BOND_CATALOG_EDITOR: '仅维护羁绊目录',
    LEDGER_CATALOG_EDITOR: '仅维护广陵账房目录',
    OPERATOR_CATALOG_EDITOR: '仅维护公共密探图鉴及头像',
    RECRUITMENT_CATALOG_EDITOR: '仅维护招募卡池目录，不管理招募资格',
    LEVEL_CATALOG_EDITOR: '仅维护关卡目录',
    CHANGELOG_REVIEWER: '审核、发布和撤回更新日志'
  }[role] || ''
}
function formatTime(value) {
  if (!value) return '无'
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString('zh-CN', {
    year: 'numeric', month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hour12: false
  })
}
function humanError(err, fallback) { return err && err.message ? err.message : fallback }

onMounted(load)
onBeforeUnmount(() => {
  candidateSequence++
  clearTimeout(candidateTimer)
  clearTimeout(copyTimer)
})
</script>

<style scoped>
.adm-roles-content { max-width: 1240px; padding-bottom: 40px; }
.adm-roles-table { table-layout: fixed; }
.adm-roles-table td { padding-block: 12px; }
.adm-roles-table th:first-child { width: 22%; }
.adm-roles-name { display: flex; align-items: center; flex-wrap: wrap; gap: 4px 6px; }
.adm-roles-id {
  display: inline-flex; align-items: center; gap: 4px; min-height: 24px; padding: 0;
  border: 0; background: transparent; color: var(--ink-35); cursor: pointer;
}
.adm-roles-chips { display: flex; flex-wrap: wrap; gap: 4px; }
.adm-roles-chips .adm-badge { max-width: 100%; white-space: normal; }
.adm-roles-table :is(.adm-roles-granted, .adm-roles-updated) { width: 150px; }
.adm-roles-table time { font: 13px var(--font-d); }
.adm-roles-table small { display: block; font-size: 12px; color: var(--ink-60); }
.adm-roles-table .adm-roles-op { width: 88px; text-align: right; }
.adm-roles-selected td { background: color-mix(in srgb, var(--yellow) 26%, var(--surface)); }
.adm-roles-mobile-label { display: none; }
.adm-roles-skeleton { display: block; width: 56%; }
.adm-roles-skeleton + .adm-roles-skeleton { width: 40%; margin-top: 6px; }

.adm-roles-dialog { width: min(760px, 100%); }
.adm-roles-who { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 10px; margin-top: 4px; font-size: 14px; overflow-wrap: anywhere; }
.adm-roles-options { display: grid; gap: 14px; }
.adm-roles-group { border: 0; min-width: 0; }
.adm-roles-group legend { margin-bottom: 6px; font-size: 12px; font-weight: 700; color: var(--ink-60); }
.adm-roles-legacy { opacity: .75; }
.adm-roles-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }
.adm-roles-option {
  display: grid; grid-template-columns: 18px minmax(0, 1fr); align-items: start; gap: 10px;
  padding: 9px 10px; border: 1px solid var(--line); border-radius: 8px; cursor: pointer;
}
.adm-roles-option:has(:checked), .adm-roles-candidate:focus-visible {
  border-color: var(--theme-accent-text, var(--accent-strong)); background: color-mix(in srgb, var(--yellow) 22%, var(--surface));
}
.adm-roles-option:has(:disabled):not(:has(:checked)) { cursor: default; opacity: .65; }
.adm-roles-option input { width: 16px; height: 16px; margin-top: 3px; accent-color: var(--theme-accent-text, var(--tea)); }
.adm-roles-option b { display: block; font-size: 14px; }
.adm-roles-option small, .adm-roles-candidate small { display: block; font-size: 12px; line-height: 1.5; color: var(--ink-60); }
.adm-roles-picker { display: grid; gap: 6px; font-size: 13px; color: var(--ink-60); }
.adm-roles-picker .adm-search { max-width: none; }
.adm-roles-candidate {
  display: flex; align-items: center; justify-content: space-between; gap: 10px; min-height: var(--control-h);
  padding: 8px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink);
  text-align: left; font: inherit; cursor: pointer; overflow-wrap: anywhere;
}
.adm-roles-error { margin-top: 12px; }
</style>
<style scoped src="./adminRolesDesktop.css"></style>
<style scoped src="./adminRolesMobile.css"></style>
