<template>
  <div>
    <IslandSidebar />
    <DraftGuard v-if="guardReady" ref="draftGuard" :dirty="dirty" />
    <main id="main-content" class="adm-catalog adm-main adm-main-workspace recruitment-admin" :class="{ 'adm-show-detail': mobileDetail && form }">
      <div class="adm-wrap">
        <AdminPageHeader title="招募卡池管理">
          <template v-if="permitted && !loading && !listError" #context>共 <b>{{ pools.length }}</b> 个卡池</template>
          <template v-if="permitted" #actions>
            <button class="adm-icon touch-target" type="button" aria-label="刷新目录" title="刷新目录" :disabled="busy" @click="load()">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <div ref="menuAnchor" class="adm-pop-anchor" @focusout="onMenuFocusOut" @keydown.esc.stop.prevent="closeMenu(true)">
              <button ref="menuTrigger" class="adm-icon touch-target" type="button" aria-label="高级维护" title="高级维护" :aria-expanded="showMenu" aria-controls="recruitment-admin-menu" :disabled="busy" @click="toggleMenu">
                <Ellipsis :size="16" aria-hidden="true" />
              </button>
              <div v-show="showMenu" id="recruitment-admin-menu" class="adm-pop">
                <button type="button" :disabled="busy" @click="openImportDialog"><FileUp :size="16" aria-hidden="true" />批量导入 JSON</button>
              </div>
            </div>
            <button ref="newButton" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新建卡池" :disabled="busy" @click="openPool()">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新建卡池</span>
            </button>
          </template>
        </AdminPageHeader>
        <p v-if="!permitted" class="adm-alert" role="alert">需要招募卡池管理权限。</p>

        <template v-else>
          <div class="adm-toolbar" aria-label="卡池筛选">
            <label class="adm-search"><Search :size="16" aria-hidden="true" /><input v-model.trim="search" type="search" aria-label="搜索卡池" placeholder="搜索卡池名称或 ID" /></label>
            <select v-model="filterGame" class="adm-select" aria-label="按游戏筛选">
              <option value="">全部游戏</option>
              <option>代号鸢</option>
              <option>如鸢</option>
            </select>
            <div class="adm-seg" role="group" aria-label="按状态筛选">
              <button v-for="(label, value) in statusFilters" :key="value" type="button" :aria-pressed="filterStatus === value" @click="filterStatus = value">{{ label }}</button>
            </div>
            <span class="adm-count" aria-live="polite">显示 <b>{{ loading || listError ? '—' : filteredPools.length }}</b> / 共 {{ loading || listError ? '—' : pools.length }}</span>
          </div>

          <div class="adm-split">
            <section class="adm-pane adm-pane-list" aria-label="卡池目录列表">
              <div ref="listRegion" class="adm-pane-body" tabindex="-1">
                <div v-if="listError" ref="listErrorSummary" class="adm-alert recruitment-error" role="alert" tabindex="-1">
                  <TriangleAlert :size="16" aria-hidden="true" /><span>{{ listError }}</span>
                  <button class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="load()">重试</button>
                </div>
                <template v-if="loading && !pools.length">
                  <p class="adm-sr-only" role="status">正在读取公共卡池和密探图鉴…</p>
                  <ul class="adm-catalog-list" aria-hidden="true">
                    <li v-for="n in 10" :key="n" class="adm-catalog-row recruitment-pool-row adm-return-target adm-catalog-skeleton"><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /></li>
                  </ul>
                </template>
                <div v-else-if="!filteredPools.length && !listError" class="adm-empty">
                  <SearchX :size="28" aria-hidden="true" /><strong>{{ hasFilters ? '没有符合条件的卡池' : '目录中暂无卡池' }}</strong>
                  <button v-if="hasFilters" class="adm-btn adm-btn-sm" type="button" @click="clearFilters">清除筛选</button>
                </div>
                <ul v-else-if="filteredPools.length" class="adm-catalog-list">
                  <li v-for="{ pool, slots, names } in filteredPoolRows" :key="pool.pool_id">
                    <button :ref="element => rememberPoolRow(pool.pool_id, element)" class="adm-catalog-row recruitment-pool-row adm-return-target" type="button"
                      :aria-pressed="selectedPoolId === pool.pool_id" :disabled="busy" @click="openPool(pool)">
                      <span class="adm-catalog-title">
                        <strong class="adm-trunc" :title="pool.name">{{ pool.name }}</strong>
                        <span v-if="pool.hidden" class="adm-badge">已隐藏</span>
                        <span v-else-if="!pool.enabled" class="adm-badge adm-badge-info">已停用</span>
                        <span v-if="selectedPoolId === pool.pool_id && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                      </span>
                      <span class="adm-catalog-meta adm-catalog-path">
                        <span class="adm-catalog-game">{{ pool.game }}</span>
                        <span class="adm-trunc" :title="poolSummary(pool)">{{ poolSummary(pool) }}</span>
                      </span>
                      <span class="recruitment-up-summary" :title="names ? '当前 UP：' + names : '没有启用中的 UP 名额'">
                        <template v-for="slot in slots" :key="slot.id">
                          <img v-if="slot.avatar" class="recruitment-up-avatar" :src="slot.avatar" alt="" loading="lazy" />
                          <span v-else class="recruitment-up-avatar" aria-hidden="true">{{ Array.from(slot.name)[0] }}</span>
                        </template>
                        <span v-if="names" class="adm-trunc"><span class="adm-sr-only">当前 UP：</span>{{ names }}</span>
                        <span v-else>无当前 UP</span>
                      </span>
                    </button>
                  </li>
                </ul>
              </div>
            </section>

            <section v-if="form" ref="editor" class="adm-pane adm-pane-detail recruitment-editor adm-return-target" aria-labelledby="catalog-editor-title" tabindex="-1">
              <button class="adm-back" type="button" :disabled="busy" @click="requestCloseEditor"><ArrowLeft :size="18" aria-hidden="true" />返回列表</button>
              <header class="adm-pane-head">
                <div class="recruitment-editor-title">
                  <h2 id="catalog-editor-title">
                    <span class="adm-trunc" :title="form.name">{{ isNew ? '新建卡池' : form.name || '未命名卡池' }}</span>
                    <span v-if="!isNew" class="adm-badge" :class="{ 'adm-badge-info': form.enabled && !form.hidden }">{{ statusLabel(form) }}</span>
                  </h2>
                  <p v-if="!isNew" class="adm-pane-sub">{{ form.game }} · {{ poolSummary(form) }}</p>
                </div>
              </header>

              <div :key="form.pool_id" class="adm-pane-body">
                <div v-if="error || conflict" ref="errorSummary" class="adm-alert recruitment-error" role="alert" tabindex="-1">
                  <TriangleAlert :size="16" aria-hidden="true" />
                  <span>{{ error }}<template v-if="conflict"> 草稿基于 r{{ form.revision }}<template v-if="latestPool">，服务器为 r{{ latestPool.revision }}</template>。</template></span>
                  <button v-if="conflict" class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="readLatest">读取最新</button>
                </div>
                <section v-if="conflict && latestPool" class="recruitment-conflict-review" aria-label="最新版本核对">
                  <p>{{ statusLabel(latestPool) }} · {{ latestPool.name }} · {{ latestPool.pool_type || '类型未填' }} · {{ recruitmentPoolDateLabel(latestPool) }}</p>
                  <p>UP：{{ latestPool.up_agents.map(slot => slot.name + (slot.active ? '' : '（已退役）')).join('、') || '无' }}</p>
                  <p class="hint">核对后可复制需保留的草稿，再放弃修改、刷新目录并重新打开卡池。</p>
                </section>
                <form id="catalog-editor-form" class="adm-form" :class="{ 'adm-form-busy': saving }" @submit.prevent="save">
                  <section class="adm-fieldset" aria-labelledby="pool-basic-title">
                    <div class="section-head"><h3 id="pool-basic-title">基础信息</h3></div>
                    <div class="fields recruitment-basics">
                      <label>卡池名称
                        <input v-model.trim="form.name" required maxlength="128" :disabled="saving">
                      </label>
                      <label>游戏
                        <select v-model="form.game" :disabled="!isNew || saving || form.up_agents.length > 0">
                          <option>代号鸢</option>
                          <option>如鸢</option>
                        </select>
                        <small v-if="isNew && form.up_agents.length">已有 UP 名额时不能切换游戏；先移除这些名额再切换。</small>
                      </label>
                      <label>卡池类型
                        <input v-model.trim="form.pool_type" maxlength="64" placeholder="如：限定 / 常驻" :disabled="saving">
                      </label>
                    </div>
                    <div class="fields">
                      <label>开始日期
                        <input v-model="form.start_date" type="date" :disabled="saving">
                      </label>
                      <label>结束日期
                        <input v-model="form.end_date" type="date" :min="form.start_date" :disabled="saving">
                      </label>
                    </div>
                    <p v-if="!isNew" class="hint identity-hint">卡池 ID：{{ form.pool_id }}。游戏和 ID 不可修改；录错请先隐藏原卡池，再新建正确卡池。</p>
                    <div class="fields">
                      <label class="wish-mode"><span><input v-model="form.allow_custom_up" type="checkbox" :disabled="saving"> 允许自选心愿 UP</span>
                        <small>用户可从本游戏全部绝密密探中选2位，各账号独立保存；开启后个人心愿替代下方固定 UP。</small>
                      </label>
                      <label class="wish-mode"><span><input v-model="form.allow_cumulative_choice" type="checkbox" :disabled="saving"> 允许累抽自选（每 300 抽一次，最多 3 次）</span>
                        <small>用户可按 300/600/900 档标记本游戏绝密密探，允许重复选择，各账号独立保存，不计入抽卡统计。</small>
                      </label>
                    </div>
                  </section>

                  <section class="adm-fieldset" aria-labelledby="pool-up-title">
                    <div class="section-head">
                      <div>
                        <h3 id="pool-up-title">当前 UP</h3>
                        <p class="hint">已关联密探的名称随图鉴更新。</p>
                      </div>
                      <button class="adm-btn adm-btn-sm touch-target" type="button" :disabled="saving || activeSlots.length >= 120" @click="addSlot"><Plus :size="16" aria-hidden="true" /> 添加 UP 名额</button>
                    </div>

                    <p v-if="!activeSlots.length" class="empty-inline">这个卡池目前没有 UP。</p>

                    <div class="slot-list">
                      <article v-for="(slot, index) in activeSlots" :key="slot.id" class="up-slot-card">
                        <div class="slot-head">
                          <div class="slot-identity">
                            <OperatorAvatar class="slot-avatar" :avatar="operatorAvatar(operatorById(slot.operator_id))" :name="slotLabel(slot)" :rarity="Number(operatorById(slot.operator_id)?.rarity) || 5" />
                            <div>
                              <span class="slot-index">UP 名额 {{ index + 1 }}</span>
                              <strong>{{ slotLabel(slot) }}</strong>
                              <small>{{ slot.operator_id ? '已对应图鉴，沿用固定历史身份' : '占位密探，可先开放记录后再补图鉴映射' }}</small>
                            </div>
                          </div>
                          <button class="adm-btn adm-btn-sm adm-btn-quiet recruitment-slot-danger touch-target" type="button" :disabled="saving" @click="removeOrRetireSlot(slot)">{{ isUnsavedSlot(slot) ? '移除' : '退役' }}</button>
                        </div>

                        <div class="slot-fields">
                          <label>对应图鉴密探（4星/5星/照影SP）
                            <select v-model="slot.operator_id" :disabled="saving || !!operatorError || originalBoundSlotIds.has(slot.id)" @change="selectOperator(slot)">
                              <option value="">暂未进入图鉴，使用占位名称</option>
                              <option v-for="operator in eligibleOperators" :key="operator.id" :value="operator.id">{{ operator.name }}</option>
                              <option v-if="slot.operator_id && !eligibleOperators.some(operator => operator.id === slot.operator_id)" :value="slot.operator_id">{{ slot.name }}（当前图鉴不可用）</option>
                            </select>
                          </label>

                          <label v-if="!slot.operator_id">占位名称
                            <input v-model.trim="slot.name" maxlength="128" :disabled="saving || !isUnsavedSlot(slot)" placeholder="例如：尚未实装密探">
                            <small>已保存名称保留历史身份；首次绑定图鉴沿用原名额，错配请退役再新增。</small>
                          </label>
                          <div v-else class="bound-name">
                            <span>展示名称</span>
                            <strong>{{ operatorById(slot.operator_id)?.name || slot.name }}</strong>
                            <small>{{ operatorById(slot.operator_id) ? '名称由图鉴映射提供。' : '当前图鉴不可用，暂时保留已有名称与绑定。' }}</small>
                          </div>
                        </div>

                        <p v-if="attemptedSave && slotIssue(slot)" class="slot-error" role="alert">{{ slotIssue(slot) }}</p>
                      </article>
                    </div>

                    <p v-if="operatorError" class="inline-warning" role="status">{{ operatorError }}。已有绑定会保留；新的名额可以先使用占位名称。</p>

                    <details v-if="retiredSlots.length" class="history-section">
                      <summary>历史名额（{{ retiredSlots.length }}）</summary>
                      <p class="hint">退役名额不会出现在用户的新录入选项中，但既有记录仍引用它们。已绑定图鉴的历史身份不可换绑；错配请保留旧名额，添加正确的新名额。</p>
                      <article v-for="slot in retiredSlots" :key="slot.id" class="history-slot">
                        <div class="slot-head">
                          <div class="slot-identity recruitment-slot-compact">
                            <OperatorAvatar class="slot-avatar" :avatar="operatorAvatar(operatorById(slot.operator_id))" :name="slotLabel(slot)" :rarity="Number(operatorById(slot.operator_id)?.rarity) || 5" />
                            <div>
                              <span class="slot-index">已退役</span>
                              <strong>{{ slotLabel(slot) }}</strong>
                              <small>{{ slot.operator_id ? '保留图鉴映射与历史身份' : '历史占位名额' }}</small>
                            </div>
                          </div>
                          <div class="history-actions">
                            <button v-if="canUndoRetire(slot)" class="adm-btn adm-btn-sm touch-target" type="button" :disabled="saving" @click="undoRetire(slot)">撤销本次退役</button>
                            <button v-else class="adm-btn adm-btn-sm touch-target" type="button" :disabled="saving" @click="toggleHistoricalEdit(slot)">{{ editingHistoricalSlotId === slot.id ? '完成修正' : '修正历史映射' }}</button>
                          </div>
                        </div>

                        <div v-if="editingHistoricalSlotId === slot.id" class="slot-fields history-fields">
                          <label>对应图鉴密探（4星/5星/照影SP）
                            <select v-model="slot.operator_id" :disabled="saving || !!operatorError || originalBoundSlotIds.has(slot.id)" @change="selectOperator(slot)">
                              <option value="">保持为历史占位</option>
                              <option v-for="operator in eligibleOperators" :key="operator.id" :value="operator.id">{{ operator.name }}</option>
                              <option v-if="slot.operator_id && !eligibleOperators.some(operator => operator.id === slot.operator_id)" :value="slot.operator_id">{{ slot.name }}（当前图鉴不可用）</option>
                            </select>
                          </label>
                          <label v-if="!slot.operator_id">历史显示名称
                            <input v-model.trim="slot.name" maxlength="128" :disabled="saving || !isUnsavedSlot(slot)">
                          </label>
                        </div>
                        <p v-if="attemptedSave && slotIssue(slot)" class="slot-error" role="alert">{{ slotIssue(slot) }}</p>
                      </article>
                    </details>
                  </section>

                  <section class="adm-fieldset" aria-labelledby="pool-status-title">
                    <div class="section-head">
                      <div>
                        <h3 id="pool-status-title">卡池状态</h3>
                        <p class="hint">停用仍显示；隐藏移出公共列表。两者都不删除已有历史。</p>
                      </div>
                    </div>
                    <fieldset class="status-options">
                      <legend class="adm-sr-only">选择卡池状态</legend>
                      <label v-for="option in statusOptions" :key="option.value" class="status-option" :class="{ selected: poolState === option.value }">
                        <input v-model="poolState" type="radio" :value="option.value" :disabled="saving">
                        <span><strong>{{ option.label }}</strong><small>{{ option.description }}</small></span>
                      </label>
                    </fieldset>
                    <p v-if="form.hidden" class="inline-warning">保存后从普通用户公共列表移除；已有个人池、记录和进度保留，可维护和导出，但不能新增出货。</p>
                    <p v-else-if="!form.enabled" class="inline-warning">保存后卡池仍显示，但不能新增出货；已有历史可以继续维护。</p>
                  </section>
                </form>
              </div>

              <footer class="adm-pane-foot" aria-label="卡池编辑操作">
                <span class="adm-save-state" :class="{ 'adm-save-state-dirty': dirty && !saving }" role="status">
                  <span>{{ form.revision > 0 ? `r${form.revision} · ` : '' }}{{ saving ? '正在保存…' : isNew ? '尚未创建' : dirty ? '有未保存修改' : '已保存' }}</span>
                </span>
                <button v-if="isNew || dirty || conflict" class="adm-btn touch-target" type="button" :disabled="busy" @click="requestCloseEditor">放弃修改</button>
                <button class="adm-btn adm-btn-primary touch-target" type="submit" form="catalog-editor-form" :disabled="busy || conflict || !dirty" :aria-label="saving ? '正在保存' : undefined">
                  <LoaderCircle v-if="saving" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                  <span :class="{ 'adm-btn-saving-label': saving }">{{ isNew ? '创建卡池' : '保存' }}</span>
                </button>
              </footer>
            </section>
            <section v-else class="adm-pane adm-pane-detail" aria-label="卡池编辑">
              <div v-if="loading" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
                <i class="skeleton-fill skeleton-title" /><i v-for="n in 6" :key="n" class="skeleton-fill skeleton-control" />
              </div>
              <div v-else class="adm-empty"><MousePointerClick :size="28" aria-hidden="true" /><strong>选择左侧卡池进行编辑，或新建卡池</strong></div>
            </section>
          </div>
        </template>
      </div>

      <Teleport to="body">
        <div v-if="showImport" class="adm-mask" :class="{ 'adm-mask-short': shortViewport }" :style="viewportStyle">
          <section ref="importPanel" class="adm-dialog" role="dialog" aria-modal="true" aria-labelledby="recruitment-import-title" tabindex="-1" @focusin="revealFocusedControl">
            <header class="adm-dialog-head">
              <h2 id="recruitment-import-title">批量导入卡池 JSON</h2>
              <button class="adm-icon adm-icon-lg adm-btn-quiet touch-target" type="button" aria-label="关闭" @click="showImport = false"><X :size="18" aria-hidden="true" /></button>
            </header>
            <div ref="importBody" class="adm-dialog-body">
              <p id="recruitment-import-hint">选择文件后立即开始导入。只新增数据库中不存在的 pool_id，不覆盖已有卡池；兼容旧目录 JSON 与带 up_agents 的目录 JSON。</p>
              <input ref="importInput" class="recruitment-file-input" type="file" accept="application/json,.json" @change="importFile" />
            </div>
            <footer class="adm-dialog-foot">
              <button class="adm-btn touch-target" type="button" @click="showImport = false">取消</button>
              <button class="adm-btn adm-btn-primary touch-target" type="button" :disabled="busy" aria-describedby="recruitment-import-hint" @click="openImport">选择 JSON 文件</button>
            </footer>
          </section>
        </div>
      </Teleport>
      <p v-if="notice || importing" class="adm-notice" role="status">{{ importing ? '正在导入卡池…' : notice }}</p>
    </main>
  </div>
</template>

<script setup>
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { createRecruitmentId } from './createRecruitmentId.js'
import { ArrowLeft, Ellipsis, FileUp, LoaderCircle, MousePointerClick, Plus, RefreshCw, Search, SearchX, TriangleAlert, X } from '@lucide/vue'
import { isRecruitmentOperator } from '../../utils/operatorForms.js'

import { computed, defineComponent, nextTick, onMounted, onScopeDispose, ref, toRef, watch } from 'vue'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { useRouter } from 'vue-router'
import IslandSidebar from '../../components/IslandSidebar.vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import OperatorAvatar from '../../components/operator/OperatorAvatar.vue'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'
import { isPermanentRecruitmentPool, recruitmentPoolDateLabel, recruitmentPoolType } from '../../data/recruitmentPoolTypes.js'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '../../utils/authPermissions.js'
import { dialog } from '../../utils/dialog.js'
import { useUnsavedChanges } from '../../utils/useUnsavedChanges.js'
import { avatarUrl } from '../../api/request.js'
import { getOperatorCatalog } from '../../api/operator.js'
import { createAdminRecruitmentPool, importAdminRecruitmentCatalog, listAdminRecruitmentCatalog, updateAdminRecruitmentPool } from '../../api/recruitment.js'
import { operatorCatalogEntries } from './rules.js'

const router = useRouter()
const pools = ref([])
const operators = ref([])
const loading = ref(false)
const saving = ref(false)
const importing = ref(false)
const busy = computed(() => loading.value || saving.value || importing.value)
const error = ref('')
const listError = ref('')
const operatorError = ref('')
const notice = ref('')
const filterGame = ref('')
const filterStatus = ref('')
const search = ref('')
const form = ref(null)
const isNew = ref(false)
const selectedPoolId = computed(() => isNew.value ? '' : form.value?.pool_id)
const { isPhone } = useViewportTier()
const mobileDetail = ref(false)
const editor = ref(null)
const errorSummary = ref(null)
const listErrorSummary = ref(null)
const listRegion = ref(null)
const newButton = ref(null)
const importInput = ref(null)
const menuAnchor = ref(null)
const menuTrigger = ref(null)
const showMenu = ref(false)
const showImport = ref(false)
const importPanel = ref(null)
const importBody = ref(null)
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(showImport, importBody, importPanel)
useBodyScrollLock(showImport)
useModalFocus(() => showImport.value, importPanel, {
  initialFocus: () => importPanel.value?.querySelector('.adm-dialog-head button'),
  onEscape: () => { showImport.value = false },
})
const formBaseline = ref('')
const originalSlotIds = ref(new Set())
const originalBoundSlotIds = ref(new Set())
const originalActiveSlotIds = ref(new Set())
const originalEnabled = ref(true)
const originalHidden = ref(false)
const conflict = ref(false)
const latestPool = ref(null)
const statusFilters = { '': '全部', enabled: '正常', disabled: '已停用', hidden: '已隐藏' }
const statusOptions = [
  { value: 'enabled', label: '正常显示', description: '公共时间线显示，允许新增招募记录。' },
  { value: 'disabled', label: '停用但显示', description: '仍在时间线显示，仅维护已有历史，不新增出货。' },
  { value: 'hidden', label: '隐藏', description: '无个人历史的用户不再看到；已有历史保留，仅可维护。' },
]
const stateOf = pool => pool.hidden ? 'hidden' : pool.enabled ? 'enabled' : 'disabled'
const statusLabel = pool => statusOptions.find(option => option.value === stateOf(pool)).label
const poolState = computed({
  get: () => stateOf(form.value),
  set: value => {
    form.value.hidden = value === 'hidden'
    if (value !== 'hidden') form.value.enabled = value === 'enabled'
  },
})
const editingHistoricalSlotId = ref('')
const attemptedSave = ref(false)

const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
const permitted = computed(() => !!identity.value && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.RECRUITMENT_CATALOG_WRITE))
const hasFilters = computed(() => !!(filterGame.value || filterStatus.value || search.value))
const filteredPools = computed(() => pools.value.filter(pool => {
  if (filterGame.value && pool.game !== filterGame.value) return false
  if (filterStatus.value && stateOf(pool) !== filterStatus.value) return false
  const query = search.value.toLowerCase()
  return !query || [pool.name, pool.pool_id].some(value => String(value || '').toLowerCase().includes(query))
}).sort((a, b) => Number(isPermanentRecruitmentPool(b)) - Number(isPermanentRecruitmentPool(a))))
const eligibleOperators = computed(() => operators.value.filter(operator => isRecruitmentOperator(operator, form.value?.game)))
const activeSlots = computed(() => form.value?.up_agents.filter(slot => slot.active) || [])
const retiredSlots = computed(() => form.value?.up_agents.filter(slot => !slot.active) || [])
const dirty = computed(() => {
  if (!form.value) return false
  if (isNew.value) return true
  return JSON.stringify(comparableForm(form.value)) !== formBaseline.value
})

const guardReady = ref(false)
const draftGuard = ref(null)
const DraftGuard = defineComponent({
  props: { dirty: Boolean },
  setup(props, { expose }) {
    expose({ confirm: useUnsavedChanges(toRef(props, 'dirty'), '卡池修改') })
    return () => null
  },
})
const confirmEditorDiscard = () => draftGuard.value?.confirm() ?? !dirty.value
const operatorById = id => operators.value.find(operator => operator.id === id)
const operatorAvatar = operator => operator?.avatar || operator?.avatar_url || resolveOperatorPortrait(operator?.id, operator)
const poolSummary = pool => `${recruitmentPoolType(pool.pool_type).label} · ${recruitmentPoolDateLabel(pool).replace('常驻 · ', '')}`
const filteredPoolRows = computed(() => filteredPools.value.map(pool => {
  const active = pool.up_agents.filter(slot => slot.active)
  return {
    pool,
    slots: active.slice(0, 4).map(slot => {
      const avatar = operatorAvatar(operatorById(slot.operator_id))
      return { id: slot.id, name: slotLabel(slot), avatar: avatar ? avatarUrl(avatar) : '' }
    }),
    names: active.map(slotLabel).join('、'),
  }
}))
let generation = 0
let alive = true
let returnPoolId = ''
let listScrollY = 0
let listScrollTop = 0
const poolRows = new Map()

function rememberPoolRow(id, element) {
  if (element) poolRows.set(id, element)
  else poolRows.delete(id)
}

const current = token => alive && permitted.value && token.generation === generation && token.identity === identity.value
const capture = () => ({ generation, identity: identity.value })

function comparableForm(value) {
  if (!value) return null
  return {
    pool_id: value.pool_id,
    game: value.game,
    name: value.name,
    pool_type: value.pool_type || '',
    start_date: value.start_date || '',
    end_date: value.end_date || '',
    enabled: !!value.enabled,
    hidden: !!value.hidden,
    allow_custom_up: !!value.allow_custom_up,
    allow_cumulative_choice: !!value.allow_cumulative_choice,
    up_agents: value.up_agents.map(slot => ({
      id: slot.id,
      name: slot.name,
      operator_id: slot.operator_id || '',
      active: !!slot.active,
    })),
  }
}

function resetEditorTracking(pool) {
  const slots = pool?.up_agents || []
  formBaseline.value = JSON.stringify(comparableForm(pool))
  originalSlotIds.value = new Set(slots.map(slot => slot.id))
  originalBoundSlotIds.value = new Set(slots.filter(slot => slot.operator_id).map(slot => slot.id))
  originalActiveSlotIds.value = new Set(slots.filter(slot => slot.active).map(slot => slot.id))
  originalEnabled.value = pool?.enabled !== false
  originalHidden.value = !!pool?.hidden
  conflict.value = false
  latestPool.value = null
  editingHistoricalSlotId.value = ''
  attemptedSave.value = false
}

function resetEditor() {
  returnPoolId = ''
  mobileDetail.value = false
  form.value = null
  isNew.value = false
  resetEditorTracking(null)
  error.value = ''
}

async function closeEditor() {
  const poolId = returnPoolId
  const token = capture()
  resetEditor()
  await nextTick()
  if (!current(token) || form.value) return
  const row = poolRows.get(poolId)
  if (isPhone.value) {
    if (listRegion.value) listRegion.value.scrollTop = listScrollTop
    window.scrollTo({ top: listScrollY, behavior: 'instant' })
    row?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
  }
  const target = poolId ? row : newButton.value
  const focusTarget = target && !target.disabled ? target : listRegion.value
  focusTarget?.focus({ preventScroll: true })
}

async function requestCloseEditor() {
  if (busy.value) return
  const token = capture()
  const draft = form.value
  if (await confirmEditorDiscard() && current(token) && !busy.value && form.value === draft) await closeEditor()
}

function clearFilters() {
  filterGame.value = ''
  filterStatus.value = ''
  search.value = ''
}

async function toggleMenu() {
  if (showMenu.value) return closeMenu()
  showMenu.value = true
  await nextTick()
  menuAnchor.value?.querySelector('.adm-pop button:not(:disabled)')?.focus()
}

function closeMenu(restore = false) {
  if (!showMenu.value) return
  showMenu.value = false
  if (restore) menuTrigger.value?.focus()
}

function onMenuFocusOut(event) {
  if (!menuAnchor.value?.contains(event.relatedTarget)) closeMenu()
}

function onOutsidePointer(event) {
  if (!menuAnchor.value?.contains(event.target)) closeMenu()
}

function openImportDialog() {
  closeMenu(true)
  showImport.value = true
}

function openImport() {
  if (permitted.value && !busy.value) importInput.value?.click()
}

async function importFile(event) {
  const file = event.target.files?.[0]
  event.target.value = ''
  if (!file || !permitted.value || loading.value || saving.value || importing.value) return
  const token = capture()
  showImport.value = false
  importing.value = true
  listError.value = ''
  notice.value = ''
  try {
    const document = JSON.parse(await file.text())
    if (!current(token)) return
    const result = await importAdminRecruitmentCatalog(document)
    if (!current(token)) return
    importing.value = false
    notice.value = `导入完成：新增 ${result.created_count ?? 0} 个，跳过已存在 ${result.skipped_count ?? 0} 个。`
    await load()
  } catch (err) {
    if (!current(token)) return
    importing.value = false
    await showListError(err instanceof SyntaxError ? 'JSON 文件格式不正确，请检查后重新选择文件。' : err.message || '卡池导入失败，请检查文件后重试', token)
  } finally {
    if (current(token)) importing.value = false
  }
}

async function showError(message) {
  error.value = message
  await nextTick()
  errorSummary.value?.focus()
}

async function showListError(message, token) {
  listError.value = message
  await nextTick()
  if (current(token) && !(isPhone.value && mobileDetail.value) && !saving.value) listErrorSummary.value?.focus()
}

const beginOperators = useCatalogUpdates('operator', data => {
  operators.value = operatorCatalogEntries(data)
  operatorError.value = ''
})
async function load() {
  if (!permitted.value || loading.value) return
  const token = capture()
  const read = ++generation
  token.generation = read
  const acceptOperators = beginOperators(() => permitted.value)
  loading.value = true
  listError.value = ''
  operatorError.value = ''
  try {
    const [catalog, operatorResult] = await Promise.all([
      listAdminRecruitmentCatalog(),
      getOperatorCatalog().catch(err => ({ error: err.message })),
    ])
    if (!current(token)) return
    if (!Array.isArray(catalog?.pools)) throw new Error('公共卡池目录响应无效')
    pools.value = catalog.pools
    try {
      if (operatorResult?.error) throw new Error(operatorResult.error)
      acceptOperators(operatorResult)
    } catch (err) {
      operators.value = []
      operatorError.value = err.message
    }
    if (!isPhone.value && !form.value && filteredPools.value.length) setEditorPool(filteredPools.value[0])
    return catalog.pools
  } catch (err) {
    if (!current(token)) return
    if (err.status === 403) {
      resetEditor()
      pools.value = []
      await router.replace({ path: '/forbidden', query: { from: '/recruitment/admin' } })
      return
    }
    await showListError(err.message || '目录读取失败，请重试', token)
  } finally {
    if (current(token)) loading.value = false
  }
}

async function openPool(pool) {
  if (!permitted.value || saving.value || loading.value || importing.value) return
  const token = capture()
  const draft = form.value
  if (!pool || pool.pool_id !== selectedPoolId.value) {
    if (!await confirmEditorDiscard() || !current(token) || form.value !== draft || saving.value || loading.value || importing.value) return
    if (pool) setEditorPool(pool)
    else setNewPool()
    notice.value = ''
  }
  if (!mobileDetail.value && isPhone.value) {
    listScrollY = window.scrollY
    listScrollTop = listRegion.value?.scrollTop || 0
  }
  mobileDetail.value = true
  const opened = form.value
  await nextTick()
  if (!current(token) || form.value !== opened) return
  if (isPhone.value) editor.value?.scrollIntoView({ block: 'start', behavior: 'instant' })
  editor.value?.focus({ preventScroll: true })
}

function setNewPool() {
  returnPoolId = ''
  isNew.value = true
  form.value = {
    pool_id: 'pool_' + createRecruitmentId(),
    game: filterGame.value || '代号鸢',
    name: '',
    pool_type: '',
    start_date: '',
    end_date: '',
    enabled: true,
    hidden: false,
    allow_custom_up: false,
    allow_cumulative_choice: false,
    revision: 0,
    up_agents: [],
  }
  resetEditorTracking(form.value)
  error.value = ''
}

function setEditorPool(pool) {
  returnPoolId = pool.pool_id
  isNew.value = false
  form.value = {
    ...pool,
    hidden: !!pool.hidden,
    allow_custom_up: !!pool.allow_custom_up,
    allow_cumulative_choice: !!pool.allow_cumulative_choice,
    pool_type: pool.pool_type || '',
    start_date: pool.start_date || '',
    end_date: pool.end_date || '',
    up_agents: pool.up_agents.map(slot => ({ ...slot, name: slot.name || '', operator_id: slot.operator_id || '' })),
  }
  resetEditorTracking(form.value)
  error.value = ''
}

function addSlot() {
  if (!form.value || saving.value) return
  if (activeSlots.value.length >= 120) {
    showError('单个卡池最多保留 120 个启用中的 UP 名额')
    return
  }
  form.value.up_agents.push({
    id: form.value.pool_id + ':up:' + createRecruitmentId(),
    name: '',
    operator_id: '',
    active: true,
  })
  attemptedSave.value = false
}

function isUnsavedSlot(slot) {
  return !originalSlotIds.value.has(slot.id)
}

function canUndoRetire(slot) {
  return originalActiveSlotIds.value.has(slot.id)
}

async function removeOrRetireSlot(slot) {
  if (!form.value || saving.value) return
  if (isUnsavedSlot(slot)) {
    form.value.up_agents = form.value.up_agents.filter(item => item.id !== slot.id)
    return
  }
  const draft = form.value
  const confirmed = await dialog.confirm({
    title: '退役这个 UP 名额？',
    message: `「${slotLabel(slot)}」退役后将不再提供给新的招募记录选择，但既有记录仍会保留并继续引用这个名额。`,
    type: 'danger',
    confirmText: '确认退役',
    cancelText: '继续保留',
  })
  if (!confirmed || form.value !== draft || saving.value) return
  slot.active = false
  editingHistoricalSlotId.value = ''
}

function undoRetire(slot) {
  if (saving.value || !canUndoRetire(slot)) return
  slot.active = true
  editingHistoricalSlotId.value = ''
}

function toggleHistoricalEdit(slot) {
  editingHistoricalSlotId.value = editingHistoricalSlotId.value === slot.id ? '' : slot.id
}

function selectOperator(slot) {
  if (!slot.operator_id) return
  const operator = operatorById(slot.operator_id)
  if (operator) slot.name = operator.name
}

function slotLabel(slot) {
  return operatorById(slot.operator_id)?.name || slot.name || '未命名 UP'
}

function slotIssue(slot) {
  if (!String(slot.name || '').trim()) return '请选择图鉴密探，或填写占位名称。'
  if (slot.active && slot.operator_id) {
    const duplicates = activeSlots.value.filter(item => item.operator_id === slot.operator_id)
    if (duplicates.length > 1) return '同一个启用中的密探不能重复出现在这个卡池。'
  }
  return ''
}

function validateForm() {
  if (!String(form.value?.name || '').trim()) return '请填写卡池名称'
  if (form.value.start_date && form.value.end_date && form.value.end_date < form.value.start_date) return '结束日期不能早于开始日期'
  if (form.value.up_agents.some(slot => slotIssue(slot))) return '请补全或修正标记出的 UP 名额'
  return ''
}

async function save() {
  if (!permitted.value || saving.value || loading.value || importing.value || conflict.value || !dirty.value) return
  attemptedSave.value = true
  const validationError = validateForm()
  if (validationError) {
    await showError(validationError)
    return
  }

  let token = capture()
  const draft = form.value
  saving.value = true
  try {
    if (!originalHidden.value && form.value.hidden) {
      const confirmed = await dialog.confirm({
        title: '隐藏这个卡池？',
        message: '普通用户公共列表将移除此池，无个人历史的用户不可再录入。已有个人池、出货与保底进度不会删除，仍可维护、统计、导出和备份，但不能新增出货。',
        type: 'danger', confirmText: '确认隐藏', cancelText: '继续编辑',
      })
      if (!confirmed || !current(token) || form.value !== draft) return
    } else if (!isNew.value && originalEnabled.value && !form.value.enabled && !form.value.hidden) {
      const confirmed = await dialog.confirm({
        title: '停用这个卡池？',
        message: '卡池仍在普通用户时间线显示，但不能新增出货；已有历史档案不会删除。',
        type: 'danger', confirmText: '确认停用', cancelText: '继续编辑',
      })
      if (!confirmed || !current(token) || form.value !== draft) return
    }
    const body = {
      pool_id: form.value.pool_id,
      game: form.value.game,
      name: form.value.name.trim(),
      pool_type: form.value.pool_type.trim() || null,
      start_date: form.value.start_date || null,
      end_date: form.value.end_date || null,
      enabled: form.value.enabled,
      hidden: form.value.hidden,
      allow_custom_up: form.value.allow_custom_up,
      allow_cumulative_choice: form.value.allow_cumulative_choice,
      expected_revision: form.value.revision,
      up_agents: form.value.up_agents.map(slot => ({
        id: slot.id,
        name: slot.name.trim(),
        operator_id: slot.operator_id || null,
        active: slot.active,
      })),
    }
    error.value = ''
    notice.value = ''
    const result = isNew.value
      ? await createAdminRecruitmentPool(body)
      : await updateAdminRecruitmentPool(body.pool_id, body)
    if (!current(token)) return

    const poolId = draft.pool_id
    const index = pools.value.findIndex(pool => pool.pool_id === poolId)
    if (index >= 0) pools.value.splice(index, 1, result)
    else pools.value.unshift(result)
    isNew.value = false
    formBaseline.value = JSON.stringify(comparableForm(draft))
    const refresh = load()
    token = capture()
    const refreshed = await refresh
    if (!current(token) || form.value !== draft) return

    const message = '卡池已保存；已有记录继续沿用原来的固定身份。'
    if (isPhone.value && mobileDetail.value) {
      returnPoolId = poolId
      saving.value = false
      notice.value = message
      await closeEditor()
    } else {
      setEditorPool(refreshed?.find(pool => pool.pool_id === poolId) || result)
      notice.value = message
    }
  } catch (err) {
    if (!current(token)) return
    conflict.value = err.status === 409
    await showError(conflict.value ? '目录已被其他管理员更新。草稿仍保留，请读取最新版本核对；不会覆盖他人修改。' : err.message || '保存失败，草稿已保留')
  } finally {
    if (current(token)) saving.value = false
  }
}

async function readLatest() {
  if (saving.value || loading.value || importing.value) return
  const token = capture()
  const poolId = form.value?.pool_id
  loading.value = true
  try {
    const catalog = await listAdminRecruitmentCatalog()
    if (!current(token) || form.value?.pool_id !== poolId) return
    latestPool.value = catalog.pools.find(pool => pool.pool_id === poolId) || null
  } catch (err) {
    if (current(token)) await showError(err.message || '最新目录读取失败，草稿仍保留')
  } finally {
    if (current(token)) loading.value = false
  }
}

watch([identity, permitted], () => {
  generation++
  resetEditor()
  listScrollY = 0
  listScrollTop = 0
  closeMenu()
  showImport.value = false
  pools.value = []
  operators.value = []
  loading.value = false
  saving.value = false
  importing.value = false
  listError.value = ''
  operatorError.value = ''
  notice.value = ''
  if (permitted.value) load()
}, { immediate: true, flush: 'sync' })

watch(isPhone, phone => {
  if (phone && dirty.value) mobileDetail.value = true
  if (!phone && !loading.value && !form.value && filteredPools.value.length) setEditorPool(filteredPools.value[0])
})
watch(notice, (message, _previous, onCleanup) => {
  if (message) {
    const timer = setTimeout(() => { notice.value = '' }, 5500)
    onCleanup(() => clearTimeout(timer))
  }
})
onMounted(() => {
  // Register the guard after RouterView has finished mounting the startup route.
  guardReady.value = true
  document.addEventListener('pointerdown', onOutsidePointer, true)
})
onScopeDispose(() => {
  alive = false
  generation++
  document.removeEventListener('pointerdown', onOutsidePointer, true)
})
</script>

<style scoped>
.recruitment-pool-row { padding-block: 7px; }
.recruitment-editor:focus-visible { outline-offset: -3px; }
.adm-catalog-title { min-height: 22px; }
.adm-catalog-title strong { line-height: 20px; }
.adm-catalog-path { line-height: 16px; }
.adm-catalog-game { line-height: 14px; }
.recruitment-up-summary {
  display: flex; align-items: center; gap: 4px; min-width: 0; min-height: 18px;
  color: var(--ink-60); font-size: 12px; line-height: 16px;
}
.recruitment-up-avatar {
  display: grid; place-items: center; flex: none; width: 18px; height: 18px; border-radius: 50%;
  background: var(--cream); object-fit: cover; font-size: 10px; font-weight: 700;
}
.recruitment-editor-title { min-width: 0; }
.recruitment-editor-title h2 { display: flex; align-items: center; gap: 8px; }
.recruitment-error { margin: 12px 16px; }
.recruitment-conflict-review {
  display: grid; gap: 4px; margin: 12px 16px 0; padding: 10px 12px; overflow-wrap: anywhere;
  border: 1px solid var(--line); border-radius: 8px; font-size: 13px;
}
.recruitment-file-input { display: none; }
.recruitment-admin .adm-notice { bottom: calc(90px + env(safe-area-inset-bottom)); }

.section-head, .slot-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
.section-head h3 { font-size: 13px; font-weight: 700; }
.section-head > div, .slot-identity > div { min-width: 0; }
.section-head .hint { margin-top: 4px; }
.hint, label small, .slot-identity small, .bound-name small, .empty-inline {
  color: var(--ink-60); font-size: 13px; font-weight: 400; line-height: 1.6;
}
.identity-hint { overflow-wrap: anywhere; }
.fields, .slot-fields { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.fields > label, .slot-fields > label { display: flex; flex-direction: column; gap: 6px; min-width: 0; color: var(--ink-60); font-size: 13px; font-weight: 600; }
.fields :is(input:not([type="checkbox"]), select), .slot-fields :is(input, select) {
  width: 100%; min-width: 0; min-height: var(--control-h); padding: 0 10px;
  border: 1px solid var(--line); border-radius: 8px; background: var(--cream); color: var(--ink); font: 14px var(--font-b);
}
.wish-mode > span { display: flex; align-items: flex-start; gap: 8px; }
.wish-mode input { flex: none; margin-top: 2px; }
.slot-list { display: grid; gap: 12px; }
.up-slot-card, .history-slot { padding: 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--cream); }
.slot-head { align-items: center; }
.slot-identity { display: flex; align-items: center; gap: 12px; min-width: 0; overflow-wrap: anywhere; }
.slot-identity strong, .slot-identity small, .slot-index { display: block; }
.slot-index { font-size: 12px; font-weight: 700; color: var(--theme-accent-text, var(--accent-strong)); }
.slot-identity :deep(.slot-avatar) { width: 56px; height: 56px; flex: none; overflow: hidden; border-radius: 8px; background: var(--surface); }
.slot-identity :deep(.slot-avatar img) { display: block; width: 100%; height: 100%; max-width: none; object-fit: cover; }
.slot-fields { margin-top: 12px; }
.bound-name { display: flex; flex-direction: column; justify-content: center; gap: 4px; padding: 8px 10px; border: 1px dashed var(--line); border-radius: 8px; background: var(--surface); overflow-wrap: anywhere; }
.bound-name > span { font-size: 13px; font-weight: 600; }
.recruitment-slot-danger, .slot-error { color: var(--theme-danger-text, var(--rouge)); }
.slot-error { margin-top: 8px; font-size: 13px; }
.inline-warning { padding: 8px 10px; border-left: 3px solid var(--accent); background: var(--theme-wash, var(--cream)); font-size: 13px; line-height: 1.6; }
.history-section { padding-top: 8px; border-top: 1px solid var(--line); }
.history-section summary { display: list-item; align-content: center; min-height: var(--control-h-sm); font-weight: 700; cursor: pointer; }
.history-slot { margin-top: 8px; background: var(--surface); }
.recruitment-slot-compact :deep(.slot-avatar) { width: 44px; height: 44px; }
.history-actions { flex: none; }
.status-options { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 175px), 1fr)); gap: 8px; min-width: 0; border: 0; margin: 0; padding: 0; }
.status-option {
  display: flex; align-items: flex-start; gap: 8px; padding: 10px; cursor: pointer;
  border: 1px solid var(--line); border-radius: 8px; background: var(--cream);
}
.status-option.selected { border-color: var(--theme-accent-text, var(--accent-strong)); }
.status-option input { flex: none; margin-top: 3px; }
.status-option strong, .status-option small { display: block; }
</style>
<style scoped src="./recruitmentAdminDesktop.css"></style>
<style scoped src="./recruitmentAdminMobile.css"></style>
