<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-main">
      <div class="adm-wrap">
        <AdminPageHeader :title="memberMode ? '成员授权' : '反馈授权'">
          <template v-if="!loading && !error" #context>
            <b>{{ grants.length }}</b> 人已授权<span class="adm-context-sep">·</span><b>{{ areas.length }}</b> 个可选板块
          </template>
          <template #actions>
            <RouterLink v-if="memberMode" class="adm-btn adm-btn-sm adm-btn-quiet" to="/feedback/manage">返回工作台</RouterLink>
            <button class="adm-icon touch-target" type="button" aria-label="刷新反馈授权" title="刷新反馈授权" :disabled="loading || categorySaving || removing" @click="load">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <button v-if="view === 'grants'" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新增授权" :disabled="loading || !!error || removing" @click="openCreate">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新增授权</span>
            </button>
          </template>
        </AdminPageHeader>

        <section class="adm-feedback-content" :class="{ 'adm-feedback-content-categories': view === 'categories' }" :aria-label="view === 'grants' ? '用户授权列表' : '反馈板块列表'">
          <div class="adm-toolbar adm-feedback-toolbar">
            <div v-if="!memberMode" class="adm-seg" role="group" aria-label="反馈授权视图">
              <button type="button" :aria-pressed="view === 'grants'" @click="preferredView = 'grants'">用户授权</button>
              <button type="button" :aria-pressed="view === 'categories'" @click="preferredView = 'categories'">反馈板块</button>
            </div>
            <template v-if="view === 'grants'">
              <label class="adm-search">
                <Search :size="16" aria-hidden="true" />
                <input v-model.trim="filter" name="feedback-access-filter" type="search" placeholder="筛选用户名或用户 ID" aria-label="搜索反馈授权用户" />
              </label>
              <span class="adm-count" aria-live="polite">显示 <b>{{ loading || error ? '—' : filteredGrants.length }}</b> / 共 {{ loading || error ? '—' : grants.length }} 人</span>
            </template>
            <form v-else id="feedback-category-create" class="adm-feedback-category-form" @submit.prevent="addCategory">
              <label class="adm-field">
                <input id="new-feedback-category" v-model="newCategoryLabel" maxlength="24" required :disabled="categorySaving || loading || !!error" aria-label="新增板块名称" placeholder="板块名称" />
              </label>
              <button class="adm-btn adm-btn-primary" type="submit" :disabled="categorySaving || loading || !!error || !newCategoryLabel.trim()"><Plus :size="16" aria-hidden="true" />新增板块</button>
            </form>
          </div>

          <p v-if="operationError && view === 'grants'" class="adm-alert adm-feedback-alert" role="alert">{{ operationError }}</p>
          <p v-if="categoryError && view === 'categories'" class="adm-alert adm-feedback-alert" role="alert">{{ categoryError }}</p>
          <p v-if="loading" class="adm-sr-only" role="status">正在加载反馈授权…</p>
          <div v-if="error" class="adm-pane adm-empty" role="alert">
            <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ error }}</strong>
            <button class="adm-btn adm-btn-sm" type="button" @click="load">重试</button>
          </div>

          <div v-else-if="view === 'grants'" class="adm-pane adm-feedback-pane" :aria-busy="loading">
            <div v-if="!loading && !filteredGrants.length" class="adm-empty">
              <SearchX :size="28" aria-hidden="true" /><strong>{{ filter ? '没有匹配的用户' : '暂无授权记录' }}</strong>
              <button v-if="filter" class="adm-btn adm-btn-sm" type="button" @click="filter = ''">清除筛选</button>
            </div>
            <table v-else class="adm-table adm-feedback-table" role="table">
              <thead role="rowgroup"><tr role="row">
                <th scope="col">用户</th><th scope="col">反馈岗位</th><th scope="col">运营板块</th>
                <th scope="col">通知 / 兼容授权</th><th v-if="!memberMode" scope="col">最近更新</th>
                <th scope="col" class="adm-feedback-ops"><span class="adm-sr-only">操作</span></th>
              </tr></thead>
              <tbody v-if="loading && !grants.length" aria-hidden="true">
                <tr v-for="n in 5" :key="n"><td v-for="col in (memberMode ? 5 : 6)" :key="col"><i class="adm-feedback-skeleton skeleton-fill skeleton-line" /></td></tr>
              </tbody>
              <tbody v-else role="rowgroup">
                <tr v-for="grant in filteredGrants" :key="grant.userId" role="row" :class="{ 'adm-feedback-selected': editing && grant.userId === form.userId }">
                  <td class="adm-feedback-user" role="cell">
                    <strong>{{ grant.userName }}</strong>
                    <button class="adm-feedback-id" type="button" :aria-label="'复制用户 ID：' + grant.userId" :title="grant.userId" @click="copyId(grant.userId)">
                      <span class="adm-mono">{{ shortId(grant.userId) }}</span><Copy :size="12" aria-hidden="true" />
                    </button>
                  </td>
                  <td role="cell">
                    <span class="adm-feedback-mobile-label">反馈岗位</span>
                    <span class="adm-feedback-chips">
                      <span v-for="role in grant.feedbackRoles" :key="role" class="adm-badge">{{ roleLabel(role) }}</span>
                      <small v-if="grant.ownerAreas.length">负责人：{{ grant.ownerAreas.map(areaLabel).join('、') }}</small>
                      <small v-if="!grant.feedbackRoles.length && !grant.ownerAreas.length">未设置</small>
                    </span>
                  </td>
                  <td role="cell">
                    <span class="adm-feedback-mobile-label">运营板块</span>
                    <span class="adm-feedback-chips">
                      <span v-for="area in grant.operatorAreas.slice(0, 4)" :key="area" class="adm-badge adm-badge-info">{{ areaLabel(area) }}</span>
                      <span v-if="grant.operatorAreas.length > 4" class="adm-badge adm-badge-line" :title="grant.operatorAreas.slice(4).map(areaLabel).join('、')">+{{ grant.operatorAreas.length - 4 }}</span>
                      <small v-if="!grant.operatorAreas.length">未配置</small>
                    </span>
                  </td>
                  <td role="cell">
                    <small>通知：{{ grant.receiveAreas.map(areaLabel).join('、') || '无' }}</small>
                    <small>兼容：{{ grant.manageAreas.map(areaLabel).join('、') || '无' }}</small>
                  </td>
                  <td v-if="!memberMode" role="cell">
                    <span class="adm-feedback-mobile-label">最近更新</span>
                    <time :datetime="grant.updatedAt || undefined">{{ formatDate(grant.updatedAt) }}</time>
                    <small :title="grant.updatedBy">{{ actorName(grant.updatedBy) }}</small>
                  </td>
                  <td class="adm-feedback-ops" role="cell">
                    <div class="adm-feedback-row-actions">
                      <small v-if="!grant.editable">只读</small>
                      <button v-else class="adm-btn adm-btn-sm touch-target" type="button" :disabled="loading || removing" :aria-label="'编辑 ' + grant.userName + ' 的反馈授权'" @click="openEdit(grant)"><Pencil :size="14" aria-hidden="true" />编辑</button>
                      <button v-if="!memberMode" class="adm-icon adm-btn-quiet adm-feedback-danger touch-target" type="button" :disabled="loading || removing" title="删除反馈授权" :aria-label="'删除 ' + grant.userName + ' 的反馈授权'" @click="removeGrant(grant)"><Trash2 :size="16" aria-hidden="true" /></button>
                    </div>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>

          <template v-else>
            <p class="adm-feedback-help">隐藏后不可选择，已有反馈与授权保留；改名不改归属，顺序自动保存，刷新反馈表单和筛选项后生效。</p>
            <p v-if="categorySaving" class="adm-sr-only" role="status">正在保存板块…</p>
            <div class="adm-pane adm-feedback-pane" :aria-busy="loading || categorySaving">
              <table class="adm-table adm-feedback-categories">
                <thead><tr><th scope="col">板块</th><th scope="col">顺序</th><th scope="col">操作</th></tr></thead>
                <tbody v-if="loading && !categoryCatalog.length" aria-hidden="true">
                  <tr v-for="n in 5" :key="n"><td><i class="adm-feedback-skeleton skeleton-fill skeleton-line" /></td><td /><td /></tr>
                </tbody>
                <tbody v-else>
                  <tr v-for="(area, index) in categoryCatalog" :key="area.key">
                    <td>
                      <label v-if="editingCategoryKey === area.key" class="adm-field">
                        <input v-model="editingCategoryLabel" maxlength="24" :aria-label="'修改 ' + area.label + ' 名称'" :disabled="categorySaving" @keydown.enter.prevent="saveCategory" @keydown.esc="cancelCategoryEdit()" />
                      </label>
                      <template v-else>
                        <strong>{{ feedbackCategoryLabel(area) }}</strong>
                        <span v-if="area.hidden" class="adm-badge">已隐藏</span>
                      </template>
                    </td>
                    <td>
                      <div class="adm-feedback-row-actions">
                        <button class="adm-icon adm-btn-quiet" type="button" :aria-label="'上移 ' + area.label" title="上移并保存顺序" :disabled="index === 0 || categorySaving || loading || !!editingCategoryKey" @click="moveCategory(index, -1)"><ArrowUp :size="16" aria-hidden="true" /></button>
                        <button class="adm-icon adm-btn-quiet" type="button" :aria-label="'下移 ' + area.label" title="下移并保存顺序" :disabled="index === categoryCatalog.length - 1 || categorySaving || loading || !!editingCategoryKey" @click="moveCategory(index, 1)"><ArrowDown :size="16" aria-hidden="true" /></button>
                      </div>
                    </td>
                    <td>
                      <div class="adm-feedback-row-actions">
                        <template v-if="editingCategoryKey === area.key">
                          <button class="adm-icon adm-btn-primary" type="button" aria-label="保存板块名称" title="保存板块名称" :disabled="categorySaving || !editingCategoryLabel.trim()" @click="saveCategory"><Check :size="16" aria-hidden="true" /></button>
                          <button class="adm-icon adm-btn-quiet" type="button" aria-label="取消改名" title="取消改名" :disabled="categorySaving" @click="cancelCategoryEdit()"><X :size="16" aria-hidden="true" /></button>
                        </template>
                        <template v-else>
                          <button class="adm-icon adm-btn-quiet adm-feedback-rename" type="button" :aria-label="'重命名 ' + area.label" title="改名，不改变已有归属" :disabled="categorySaving || loading" @click="startCategoryEdit(area, $event)"><Pencil :size="16" aria-hidden="true" /></button>
                          <button class="adm-icon adm-btn-quiet" type="button" :aria-label="(area.hidden ? '恢复显示 ' : '隐藏 ') + area.label" :title="area.hidden ? '恢复显示' : '隐藏板块'" :disabled="categorySaving || loading" @click="toggleCategoryHidden(area)">
                            <component :is="area.hidden ? Eye : EyeOff" :size="16" aria-hidden="true" />
                          </button>
                        </template>
                      </div>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </template>
        </section>
      </div>
      <p v-if="copyNotice" class="adm-notice" role="status">{{ copyNotice }}</p>
    </main>

    <Teleport to="body">
      <div v-if="editing" class="adm-mask adm-feedback-mask" :class="{ 'adm-mask-short': shortViewport }" :style="viewportStyle">
        <section ref="editorPanel" class="adm-dialog adm-feedback-dialog" role="dialog" aria-modal="true" aria-labelledby="access-editor-title" tabindex="-1" @focusin="revealFocusedControl">
          <header class="adm-dialog-head">
            <div>
              <h2 id="access-editor-title">{{ creating ? '新增反馈授权' : '编辑反馈授权' }}</h2>
              <p v-if="form.userId" class="adm-feedback-who">
                <b>{{ form.userName }}</b><code class="adm-mono">{{ form.userId }}</code>
                <span class="adm-badge">{{ creating ? '已激活' : '已授权' }}</span>
                <small v-if="selectedUser?.email && !memberMode">{{ selectedUser.email }}</small>
              </p>
            </div>
            <button class="adm-icon adm-icon-lg adm-btn-quiet touch-target" type="button" aria-label="关闭" :disabled="saving" @click="closeEditor"><X :size="18" aria-hidden="true" /></button>
          </header>

          <div ref="editorBody" class="adm-dialog-body">
            <div v-if="!form.userId" class="adm-feedback-picker">
              <label for="adm-feedback-user-search">搜索已激活用户</label>
              <span class="adm-search">
                <Search :size="16" aria-hidden="true" />
                <input id="adm-feedback-user-search" ref="userInput" v-model.trim="userQuery" name="feedback-access-user" type="search" autocomplete="off" :placeholder="memberMode ? '输入完整邮箱或用户 ID' : '输入用户名或邮箱'" @input="scheduleUserSearch" />
              </span>
              <p v-if="searchingUsers" role="status">正在搜索…</p>
              <p v-else-if="userQuery.trim() && !userResults.length && !editorError" role="status">没有找到已激活用户</p>
              <button v-for="user in userResults" :key="user.id" class="adm-feedback-candidate" type="button" @click="selectUser(user)">
                <span><strong>{{ user.userName || user.id }}</strong><small v-if="user.email && !memberMode">{{ user.email }}</small></span>
                <code class="adm-mono" :title="user.id">{{ shortId(user.id) }}</code>
              </button>
            </div>

            <form v-else id="adm-feedback-grant-form" class="adm-feedback-options" :class="{ 'adm-form-busy': saving }" @submit.prevent="saveGrant">
              <fieldset v-if="!memberMode" class="adm-feedback-group" :disabled="saving">
                <legend>反馈岗位</legend>
                <div class="adm-grid-2 adm-feedback-grid">
                  <label class="adm-feedback-option">
                    <input ref="operatorInput" v-model="form.feedbackRoles" type="checkbox" value="OPERATOR" />
                    <span><b>运营岗</b><small>处理负责板块的反馈</small></span>
                  </label>
                </div>
              </fieldset>

              <fieldset class="adm-feedback-group" :disabled="saving || (!memberMode && !form.feedbackRoles.includes('OPERATOR'))">
                <legend>可处理反馈的板块</legend>
                <p v-if="memberMode && form.ownerAreas.length" class="adm-feedback-help">此人还负责{{ form.ownerAreas.map(areaLabel).join('、') }}，取消勾选不会移除负责人自带的处理权限。</p>
                <div class="adm-grid-2 adm-feedback-grid">
                  <label v-for="area in (memberMode ? optionsFor('operatorAreas') : areas)" :key="area.key" class="adm-feedback-option">
                    <input v-model="form.operatorAreas" type="checkbox" :value="area.key" />
                    <span>{{ feedbackCategoryLabel(area) }}{{ area.hidden ? '（已隐藏）' : '' }}</span>
                  </label>
                  <small v-if="!(memberMode ? optionsFor('operatorAreas') : areas).length">暂无可选板块</small>
                </div>
              </fieldset>

              <fieldset v-if="!memberMode" class="adm-feedback-group" :disabled="saving">
                <legend>担任负责人</legend>
                <p class="adm-feedback-help">可处理勾选板块的反馈，并为其他成员配置处理和通知权限。</p>
                <div class="adm-grid-2 adm-feedback-grid">
                  <label v-for="area in optionsFor('ownerAreas')" :key="area.key" class="adm-feedback-option">
                    <input v-model="form.ownerAreas" type="checkbox" :value="area.key" />
                    <span>{{ feedbackCategoryLabel(area) }}{{ area.hidden ? '（已隐藏）' : '' }}</span>
                  </label>
                </div>
              </fieldset>
              <fieldset v-if="memberMode" class="adm-feedback-group" :disabled="saving">
                <legend>接收新反馈通知</legend>
                <div class="adm-grid-2 adm-feedback-grid">
                  <label v-for="area in optionsFor('receiveAreas')" :key="area.key" class="adm-feedback-option">
                    <input v-model="form.receiveAreas" type="checkbox" :value="area.key" />
                    <span>{{ feedbackCategoryLabel(area) }}{{ area.hidden ? '（已隐藏）' : '' }}</span>
                  </label>
                </div>
              </fieldset>
              <details v-else class="adm-feedback-legacy">
                <summary>通知与兼容授权</summary>
                <p class="adm-feedback-help">两项单独生效，不会授予运营岗，也不会覆盖负责板块。</p>
                <fieldset v-for="group in legacyGroups" :key="group.key" class="adm-feedback-group" :disabled="saving">
                  <legend>{{ group.label }}</legend>
                  <div class="adm-grid-2 adm-feedback-grid">
                    <label v-for="area in areas" :key="area.key" class="adm-feedback-option">
                      <input v-model="form[group.key]" type="checkbox" :value="area.key" />
                      <span>{{ feedbackCategoryLabel(area) }}</span>
                    </label>
                    <small v-if="!areas.length">暂无可选板块</small>
                  </div>
                </fieldset>
              </details>
              <p v-if="!memberMode" class="adm-feedback-help">
                运营：{{ form.feedbackRoles.includes('OPERATOR') ? form.operatorAreas.map(areaLabel).join('、') || '无' : '无' }}；
                通知：{{ form.receiveAreas.map(areaLabel).join('、') || '无' }}；
                兼容：{{ form.manageAreas.map(areaLabel).join('、') || '无' }}。
              </p>
            </form>

            <p v-if="editorError" class="adm-alert adm-feedback-alert" role="alert">{{ editorError }}</p>
          </div>

          <footer class="adm-dialog-foot adm-feedback-foot">
            <span v-if="form.userId" class="adm-save-state" :class="{ 'adm-save-state-dirty': dirty && !saving }" role="status">
              {{ saving ? '正在保存…' : dirty ? '有未保存修改' : '已保存' }}
            </span>
            <button v-if="!form.userId || dirty" class="adm-btn touch-target" type="button" :disabled="saving" @click="closeEditor">{{ dirty ? '放弃修改' : '取消' }}</button>
            <button form="adm-feedback-grant-form" class="adm-btn touch-target" type="submit" :class="clearing ? 'adm-btn-danger' : 'adm-btn-primary'" :disabled="saving || !form.userId || !dirty" :aria-label="saving ? '正在保存' : undefined">
              <LoaderCircle v-if="saving" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
              <span :class="{ 'adm-btn-saving-label': saving }">{{ clearing ? '清空授权' : '保存授权' }}</span>
            </button>
          </footer>
        </section>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { ArrowDown, ArrowUp, Check, Copy, Eye, EyeOff, LoaderCircle, Pencil, Plus, RefreshCw, Search, SearchX, Trash2, TriangleAlert, X } from '@lucide/vue'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import { copyText } from '@/utils/copyText.js'
import { useRouter } from 'vue-router'
import { usePersistedTab } from '@/utils/persistedTab.js'
import IslandSidebar from '@/components/IslandSidebar.vue'
import { feedbackCategoryLabel } from '@/utils/feedbackCategories.js'
import {
  createFeedbackCategory,
  deleteFeedbackAccessGrant,
  getFeedbackAccess,
  listFeedbackAccessGrants,
  renameFeedbackCategory,
  reorderFeedbackCategories,
  setFeedbackCategoryHidden,
  updateFeedbackAccessGrant
} from '@/api/feedback.js'
import { searchFeedbackAccessUsers } from '@/api/user.js'
import { dialog } from '@/utils/dialog.js'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'
import '@/styles/skeleton.css'

const legacyGroups = [
  { key: 'receiveAreas', label: '接收新反馈通知' },
  { key: 'manageAreas', label: '兼容管理授权（旧接口）' }
]
const preferredView = usePersistedTab('feedback-admin-view', 'grants', ['grants', 'categories'])
const grants = ref([])
const categoryCatalog = ref([])
const memberMode = ref(!hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.FEEDBACK_ACCESS_MANAGE))
const view = computed(() => memberMode.value ? 'grants' : preferredView.value)
const owned = ref([])
const scopedCatalog = computed(() => categoryCatalog.value.filter(area => !memberMode.value || owned.value.includes(area.key)))
const areas = computed(() => scopedCatalog.value.filter(area => !area.hidden))
function optionsFor(field) {
  const original = grants.value.find(grant => grant.userId === form.userId)
  return scopedCatalog.value.filter(area => !area.hidden || original?.[field]?.includes(area.key))
}
const newCategoryLabel = ref('')
const editingCategoryKey = ref('')
const editingCategoryLabel = ref('')
const categorySaving = ref(false)
const categoryError = ref('')
const loading = ref(true)
const error = ref('')
const filter = ref('')
const editing = ref(false)
const creating = ref(false)
const removing = ref(false)
const operationError = ref('')
const copyNotice = ref('')
let copyTimer
let confirmingClose = false
const userInput = ref(null)
const operatorInput = ref(null)
const editorBody = ref(null)
const editorPanel = ref(null)
const saving = ref(false)
const editorError = ref('')
const userQuery = ref('')
const userResults = ref([])
const searchingUsers = ref(false)
const selectedUser = ref(null)
let searchTimer = null
let searchRequestId = 0
let loadRequestId = 0
let isMounted = false
const form = reactive({ userId: '', userName: '', receiveAreas: [], manageAreas: [], feedbackRoles: [], operatorAreas: [], ownerAreas: [], expectedRevision: 'absent' })
const initialGrant = ref('')
const dirty = computed(() => editing.value && JSON.stringify(form) !== initialGrant.value)
const clearing = computed(() => !creating.value && dirty.value && !form.receiveAreas.length &&
  (memberMode.value ? !form.operatorAreas.length : !form.feedbackRoles.length && !form.manageAreas.length && !form.ownerAreas.length))
const router = useRouter()
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(editing, editorBody, editorPanel)
useBodyScrollLock(editing)
useModalFocus(() => editing.value, editorPanel, {
  initialFocus: () => userInput.value || operatorInput.value,
  onEscape: closeEditor,
  preventScroll: true,
  preventRestoreScroll: true
})

function roleLabel(role) {
  return { OPERATOR: '运营岗' }[role] || role
}

const currentUserId = computed(() => {
  const user = auth.userInfo || {}
  return user.id || user.user_id || user.userId || ''
})
const filteredGrants = computed(() => {
  const keyword = filter.value.toLowerCase()
  if (!keyword) return grants.value
  return grants.value.filter(grant => (grant.userName + ' ' + grant.userId).toLowerCase().includes(keyword))
})

function normalizeGrant(grant) {
  return {
    userId: grant.userId || grant.user_id,
    userName: grant.userName || grant.user_name || '未知用户',
    receiveAreas: grant.notificationAreas || grant.notification_areas || grant.receiveCategories || grant.receive_categories || grant.receiveAreas || grant.receive_areas || [],
    manageAreas: grant.manageCategories || grant.manage_categories || grant.manageAreas || grant.manage_areas || [],
    feedbackRoles: grant.feedbackRoles || grant.feedback_roles || [],
    operatorAreas: grant.operatorAreas || grant.operator_areas || [],
    ownerAreas: grant.ownerAreas || grant.owner_areas || [],
    editable: grant.editable !== false,
    revision: grant.revision || 'legacy',
    updatedBy: grant.updatedBy || grant.updated_by || '',
    updatedAt: grant.updatedAt || grant.updated_at || null
  }
}

function areaLabel(key) {
  const area = categoryCatalog.value.find(area => area.key === key)
  return area ? feedbackCategoryLabel(area) : key
}

function formatDate(value) {
  return value ? new Date(value).toLocaleString('zh-CN') : ''
}

function shortId(id) {
  return id.length > 12 ? id.slice(0, 8) + '…' + id.slice(-4) : id
}

const namesById = computed(() => new Map(grants.value.map(grant => [grant.userId, grant.userName])))
function actorName(id) {
  if (!id) return '未知用户'
  const currentName = id === currentUserId.value && (auth.userInfo?.userName || auth.userInfo?.user_name)
  return namesById.value.get(id) || currentName || shortId(id)
}

async function copyId(id) {
  clearTimeout(copyTimer)
  try {
    await copyText(id)
    copyNotice.value = '已复制完整用户 ID'
  } catch {
    copyNotice.value = '复制失败，可在编辑弹窗中手动复制完整 ID'
  }
  copyTimer = setTimeout(() => { copyNotice.value = '' }, 2500)
}

let renameRow = null
async function startCategoryEdit(area, event) {
  renameRow = event.currentTarget.closest('tr')
  editingCategoryKey.value = area.key
  editingCategoryLabel.value = area.label
  categoryError.value = ''
  await nextTick()
  const input = renameRow?.querySelector('input')
  input?.focus()
  input?.select()
}

async function cancelCategoryEdit(restoreFocus = true) {
  editingCategoryKey.value = ''
  editingCategoryLabel.value = ''
  await nextTick()
  if (restoreFocus) renameRow?.querySelector('.adm-feedback-rename')?.focus()
  renameRow = null
}

async function addCategory() {
  const label = newCategoryLabel.value.trim()
  if (!label || categorySaving.value) return
  categorySaving.value = true
  categoryError.value = ''
  try {
    await createFeedbackCategory(label)
    newCategoryLabel.value = ''
    await load()
  } catch (e) {
    if (!await handleForbidden(e)) categoryError.value = e.message || '新增板块失败'
  } finally {
    categorySaving.value = false
  }
}

async function saveCategory() {
  const label = editingCategoryLabel.value.trim()
  if (!label || !editingCategoryKey.value || categorySaving.value) return
  categorySaving.value = true
  categoryError.value = ''
  try {
    await renameFeedbackCategory(editingCategoryKey.value, label)
    await cancelCategoryEdit(false)
    await load()
  } catch (e) {
    if (!await handleForbidden(e)) categoryError.value = e.message || '修改板块失败'
  } finally {
    categorySaving.value = false
  }
}

async function toggleCategoryHidden(area) {
  if (categorySaving.value || loading.value || error.value) return
  const actorId = currentUserId.value
  const action = area.hidden ? '恢复显示' : '隐藏'
  categorySaving.value = true
  categoryError.value = ''
  try {
    const confirmed = await dialog.confirm({
      title: action + '「' + area.label + '」？',
      message: area.hidden ? '用户和管理员可以再次选择这个板块。' : '用户和管理员将无法再选择这个板块。已有反馈与授权保留，可随时恢复显示。',
      confirmText: action
    })
    if (!confirmed || !isMounted || currentUserId.value !== actorId) return
    await setFeedbackCategoryHidden(area.key, !area.hidden)
    if (isMounted) await load()
  } catch (e) {
    if (isMounted && !await handleForbidden(e)) categoryError.value = e.message || '修改板块显示状态失败'
  } finally {
    categorySaving.value = false
  }
}

async function moveCategory(index, offset) {
  if (categorySaving.value || loading.value || error.value || editingCategoryKey.value) return
  const actorId = currentUserId.value
  const target = index + offset
  if (target < 0 || target >= categoryCatalog.value.length) return
  const expectedKeys = categoryCatalog.value.map(area => area.key)
  const keys = [...expectedKeys]
  const movingKey = keys[index]
  keys[index] = keys[target]
  keys[target] = movingKey
  categorySaving.value = true
  categoryError.value = ''
  try {
    const reordered = await reorderFeedbackCategories(keys, expectedKeys)
    if (isMounted && actorId === currentUserId.value) {
      categoryCatalog.value = reordered
    }
  } catch (e) {
    if (isMounted && !await handleForbidden(e)) categoryError.value = e.message || '调整板块顺序失败'
  } finally {
    categorySaving.value = false
  }
}

async function load() {
  if (!isMounted) return
  const requestId = ++loadRequestId
  loading.value = true
  error.value = ''
  try {
    const [grantData, accessData] = await Promise.all([listFeedbackAccessGrants(), getFeedbackAccess()])
    if (!isMounted || requestId !== loadRequestId) return
    grants.value = Array.isArray(grantData) ? grantData.map(normalizeGrant) : []
    owned.value = accessData.ownerAreas || accessData.owner_areas || []
    memberMode.value = !(accessData.superAdmin ?? accessData.super_admin ?? hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.FEEDBACK_ACCESS_MANAGE))
    const rawAreas = accessData.availableCategories || accessData.available_categories || accessData.availableAreas || accessData.available_areas || []
    const catalog = accessData.categoryCatalog || accessData.category_catalog || rawAreas
    if (!catalog.length) throw new Error('反馈板块目录为空')
    categoryCatalog.value = catalog.map(area => ({ ...area, hidden: area.hidden === true }))
  } catch (e) {
    if (await handleForbidden(e)) return
    if (isMounted && requestId === loadRequestId) error.value = e.message || '权限配置加载失败'
  } finally {
    if (isMounted && requestId === loadRequestId) loading.value = false
  }
}

function resetForm() {
  cancelUserSearch()
  form.userId = ''
  form.userName = ''
  form.receiveAreas = []
  form.manageAreas = []
  form.feedbackRoles = []
  form.operatorAreas = []
  form.ownerAreas = []
  form.expectedRevision = 'absent'
  userQuery.value = ''
  userResults.value = []
  selectedUser.value = null
  editorError.value = ''
}

function openCreate() {
  if (saving.value || removing.value) return
  resetForm()
  creating.value = true
  initialGrant.value = JSON.stringify(form)
  editing.value = true
}
function openEdit(grant) {
  if (saving.value || removing.value) return
  resetForm()
  creating.value = false
  form.userId = grant.userId
  form.userName = grant.userName
  selectedUser.value = { id: grant.userId, userName: grant.userName, email: '' }
  form.receiveAreas = [...grant.receiveAreas]
  form.manageAreas = [...grant.manageAreas]
  form.feedbackRoles = [...grant.feedbackRoles]
  form.operatorAreas = [...grant.operatorAreas]
  form.ownerAreas = [...grant.ownerAreas]
  form.expectedRevision = grant.revision
  initialGrant.value = JSON.stringify(form)
  editing.value = true
}
async function closeEditor() {
  if (saving.value || confirmingClose) return
  if (dirty.value) {
    confirmingClose = true
    const confirmed = await dialog.confirm({
      title: '放弃授权修改？',
      message: '未保存的授权修改将丢弃。',
      confirmText: '放弃修改',
      cancelText: '继续编辑'
    })
    confirmingClose = false
    if (!confirmed) return
  }
  editing.value = false
  cancelUserSearch()
}

function cancelUserSearch() {
  searchRequestId += 1
  if (searchTimer) clearTimeout(searchTimer)
  searchTimer = null
  searchingUsers.value = false
  userResults.value = []
}

function scheduleUserSearch() {
  cancelUserSearch()
  editorError.value = ''
  const keyword = userQuery.value.trim()
  if (!keyword || saving.value) return
  const requestId = searchRequestId
  searchingUsers.value = true
  searchTimer = setTimeout(() => runUserSearch(requestId, keyword), 250)
}

async function runUserSearch(requestId, keyword) {
  if (!isMounted || !editing.value || requestId !== searchRequestId) return
  try {
    const users = await searchFeedbackAccessUsers({ q: keyword, page: 1, size: 10 })
    if (isMounted && editing.value && requestId === searchRequestId) userResults.value = users.filter(user => user.activated)
  } catch (e) {
    if (!isMounted || requestId !== searchRequestId || await handleForbidden(e)) return
    editorError.value = e.message || '用户搜索失败'
  } finally {
    if (requestId === searchRequestId) searchingUsers.value = false
  }
}

async function selectUser(user) {
  if (saving.value || !user.activated) return
  cancelUserSearch()
  const existing = grants.value.find(grant => grant.userId === user.id)
  if (existing) {
    if (existing.editable) {
      openEdit(existing)
      selectedUser.value = user
    } else editorError.value = '此账号的授权为只读'
    return
  }
  form.userId = user.id
  form.userName = user.userName || user.user_name || user.id
  selectedUser.value = { ...user, id: user.id, userName: form.userName }
  initialGrant.value = JSON.stringify(form)
  await nextTick()
  const firstOption = operatorInput.value || editorBody.value?.querySelector('input[type=checkbox]:not(:disabled)')
  firstOption?.focus()
}

async function saveGrant() {
  if (!form.userId || !dirty.value || saving.value || confirmingClose || !isMounted) return
  const actorId = currentUserId.value
  const grant = {
    ...form,
    notificationAreas: [...form.receiveAreas], manageAreas: [...form.manageAreas],
    feedbackRoles: [...form.feedbackRoles],
    ownerAreas: [...form.ownerAreas],
    scopeAreas: memberMode.value ? [...owned.value] : undefined,
    operatorAreas: memberMode.value || form.feedbackRoles.includes('OPERATOR') ? [...form.operatorAreas] : [],
  }
  saving.value = true
  editorError.value = ''
  try {
    const confirmed = await dialog.confirm({
      title: clearing.value ? '清空反馈授权？' : '确认反馈授权',
      message: [
        ...(clearing.value ? [memberMode.value ? '将撤销所选成员在负责板块的显式处理和通知权限。' : '将清空此账号的反馈授权；已有反馈和已授予其他成员的权限保留。', ''] : []),
        '授权对象',
        '用户名：' + grant.userName,
        ...(!memberMode.value && selectedUser.value?.email ? ['邮箱：' + selectedUser.value.email] : []),
        '用户 ID：' + grant.userId,
        '',
        '接收新反馈：' + (grant.notificationAreas.map(areaLabel).join('、') || '无'),
        ...(!memberMode.value ? [
          '旧管理授权：' + (grant.manageAreas.map(areaLabel).join('、') || '无'),
          '反馈岗位：' + (grant.feedbackRoles.map(roleLabel).join('、') || '无'),
          '担任负责人：' + (grant.ownerAreas.map(areaLabel).join('、') || '无')
        ] : []),
        '运营板块：' + (grant.operatorAreas.map(areaLabel).join('、') || '无'),
      ].join('\n'),
      type: clearing.value ? 'danger' : 'info',
      confirmText: clearing.value ? '清空授权' : '确认保存'
    })
    if (!confirmed || !isMounted || currentUserId.value !== actorId) return
    await updateFeedbackAccessGrant(grant.userId, grant)
    if (!isMounted || currentUserId.value !== actorId) return
    if (grant.userId === currentUserId.value) {
      await auth.refreshAdminAccess({ suppressErrors: true })
      if (!hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.FEEDBACK_ACCESS_MANAGE)) return leaveAfterPermissionChange()
    }
    await load()
    editing.value = false
  } catch (e) {
    if (!isMounted || currentUserId.value !== actorId) return
    editorError.value = e.message || '保存失败'
  } finally {
    saving.value = false
  }
}

async function removeGrant(grant) {
  if (removing.value) return
  const actorId = currentUserId.value
  removing.value = true
  operationError.value = ''
  try {
    const confirmed = await dialog.confirm({
      title: '删除「' + grant.userName + '」的反馈授权？',
      message: '该用户的负责人身份、处理和通知等授权会全部移除。已有反馈和已授予其他成员的权限保留。',
      type: 'danger',
      confirmText: '删除授权'
    })
    if (!confirmed || !isMounted || currentUserId.value !== actorId) return
    await deleteFeedbackAccessGrant(grant.userId, grant.revision)
    if (!isMounted || currentUserId.value !== actorId) return
    if (grant.userId === currentUserId.value) {
      await auth.refreshAdminAccess({ suppressErrors: true })
      if (!hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.FEEDBACK_ACCESS_MANAGE)) return leaveAfterPermissionChange()
    }
    await load()
  } catch (e) {
    if (await handleForbidden(e)) return
    if (isMounted && currentUserId.value === actorId) operationError.value = e.message || '删除失败'
  } finally {
    removing.value = false
  }
}

async function handleForbidden(errorValue) {
  if (!isMounted || !errorValue || errorValue.status !== 403) return false
  editing.value = false
  cancelUserSearch()
  await router.replace({ path: '/forbidden', query: { from: '/feedback/admin' } })
  return true
}

async function leaveAfterPermissionChange() {
  await router.replace({ path: '/forbidden', query: { from: '/feedback/admin' } })
}

onMounted(() => { isMounted = true; load() })
onBeforeUnmount(() => {
  isMounted = false
  loadRequestId += 1
  clearTimeout(copyTimer)
  cancelUserSearch()
})
</script>

<style scoped src="./feedbackAdminDesktop.css"></style>
<style scoped src="./feedbackAdminMobile.css"></style>
