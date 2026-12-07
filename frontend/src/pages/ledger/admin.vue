<template>
  <div>
    <IslandSidebar />
    <DraftGuard v-if="guardReady" ref="draftGuard" :dirty="dirty || saving" :busy="saving" />
    <main id="main-content" class="adm-catalog adm-main ledger-admin" :class="{ 'adm-main-workspace': isCatalog, 'adm-show-detail': isCatalog && mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="广陵账房管理">
          <template v-if="permitted && data && isCatalog" #context>共 <b>{{ catalogEntries.length }}</b> 条</template>
          <template v-if="permitted" #actions>
            <RouterLink to="/cart" target="_blank" rel="noopener" class="ledger-public-preview touch-target" aria-label="打开公开账房预览（新标签页）" title="公开账房预览">
              <span>公开账房预览</span><ArrowUpRight :size="16" aria-hidden="true" />
            </RouterLink>
            <button type="button" class="adm-icon touch-target" aria-label="刷新" title="刷新" :disabled="loading || saving" @click="load()">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <button v-if="isCatalog" ref="newButton" class="adm-btn adm-btn-primary touch-target" type="button"
              :aria-label="newLabel" :disabled="loading || saving || !data" @click="open()">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">{{ newLabel }}</span>
            </button>
          </template>
        </AdminPageHeader>

        <div v-if="!permitted" class="adm-empty" role="alert">
          <strong>需要广陵账房公共数据维护权限。</strong>
          <RouterLink class="adm-btn" to="/user/profile">返回个人中心</RouterLink>
        </div>
        <template v-else>
          <div class="adm-toolbar">
            <nav class="adm-seg ledger-views" aria-label="账房管理工作区">
              <button v-for="item in workspaces" :key="item.key" type="button" :aria-pressed="workspace === item.key"
                :disabled="saving" @click="switchWorkspace(item.key)">{{ item.label }}</button>
            </nav>
            <template v-if="isCatalog">
              <label class="adm-search ledger-search"><Search :size="16" aria-hidden="true" />
                <input v-model.trim="filters.search" type="search" placeholder="搜索名称 / ID" aria-label="搜索名称或ID">
              </label>
              <select v-model="filters.game" class="adm-select" aria-label="按游戏筛选">
                <option value="">全部游戏</option><option value="daihao">代号鸢 · USD</option><option value="ru">如鸢 · CNY</option>
              </select>
              <select v-model="filters.status" class="adm-select" aria-label="按状态筛选">
                <option value="">全部状态</option>
                <template v-if="workspace === 'packages'"><option value="enabled">已启用</option><option value="disabled">已停用</option></template>
                <template v-else><option value="draft">草稿</option><option value="published">已发布</option><option value="disabled">已停用</option></template>
              </select>
              <select v-if="workspace === 'packages'" v-model="filters.category" class="adm-select ledger-category" aria-label="按分类筛选">
                <option value="">全部分类</option><option v-for="category in categories" :key="category">{{ category }}</option>
              </select>
              <span class="adm-count" aria-live="polite">显示 <b>{{ data ? entries.length : '—' }}</b> / 共 {{ data ? catalogEntries.length : '—' }}</span>
            </template>
          </div>

          <div :class="isCatalog ? 'adm-split' : 'ledger-settings'">
            <section v-if="isCatalog" ref="listRegion" class="adm-pane adm-pane-list"
              :aria-label="workspace === 'packages' ? '礼包目录列表' : '累充活动列表'" tabindex="-1">
              <div ref="listBody" class="adm-pane-body">
                <template v-if="loading && !data">
                  <p class="adm-sr-only" role="status">正在读取公共数据…</p>
                  <ul class="adm-catalog-list" aria-hidden="true">
                    <li v-for="n in 8" :key="n" class="adm-catalog-row adm-return-target adm-catalog-skeleton adm-catalog-skeleton-compact"><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /></li>
                  </ul>
                </template>
                <div v-else-if="loadError && !data" class="adm-empty" role="alert">
                  <TriangleAlert :size="28" aria-hidden="true" /><strong>{{ loadError }}</strong>
                  <button class="adm-btn adm-btn-sm" type="button" @click="load()">重试</button>
                </div>
                <div v-else-if="!entries.length" class="adm-empty">
                  <SearchX :size="28" aria-hidden="true" /><strong>{{ hasFilters ? '没有符合条件的数据' : workspace === 'packages' ? '目录中暂无礼包' : '暂无累充活动' }}</strong>
                  <button v-if="hasFilters" class="adm-btn adm-btn-sm" type="button" @click="clearFilters">清除筛选</button>
                  <button v-else class="adm-btn adm-btn-sm" type="button" :disabled="loading || saving || !data" @click="open()">{{ newLabel }}</button>
                </div>
                <ul v-else class="adm-catalog-list">
                  <li v-for="entry in entries" :key="entry.id">
                    <button type="button" class="adm-catalog-row adm-return-target" :data-ledger-id="entry.id" :aria-pressed="form?.id === entry.id"
                      :disabled="loading || saving" @click="open(entry)">
                      <span class="adm-catalog-title">
                        <strong class="adm-trunc" :title="entry.name">{{ entry.name }}</strong>
                        <span v-if="workspace === 'packages' ? !entry.enabled : entry.status !== 'published'" class="adm-badge"
                          :class="entry.status === 'draft' ? 'adm-badge-info' : 'adm-badge-danger'">{{ entry.status === 'draft' ? '草稿' : '已停用' }}</span>
                        <span v-if="form?.id === entry.id && dirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                      </span>
                      <span class="adm-catalog-meta adm-catalog-path">
                        <span class="adm-catalog-game">{{ gameLabel(entry.game) }}</span>
                        <template v-if="workspace === 'packages'">
                          <span class="adm-trunc" :title="entry.category">{{ entry.category }}</span>
                          <span v-if="entry.sort_id" class="adm-catalog-order ledger-order" title="排序值">#{{ entry.sort_id }}</span>
                        </template>
                        <span v-else class="adm-trunc" :title="progress(entry).label">{{ entry.tiers.length }} 个档位 · {{ progress(entry).label }}</span>
                      </span>
                      <span v-if="workspace === 'packages'" class="adm-mono adm-catalog-meta adm-trunc" :title="'ID ' + (entry.content_id ?? entry.id) + ' · 限购 ' + entry.limit">
                        ID {{ entry.content_id ?? entry.id }} · {{ entry.game === 'daihao' ? '$' + entry.price_usd : '¥' + entry.price_cny }} · {{ entry.draws }} 抽 · {{ entry.points }} 分
                      </span>
                      <span v-else class="adm-mono adm-catalog-meta adm-trunc" :title="campaignPeriod(entry)">{{ campaignPeriod(entry, true) }}</span>
                    </button>
                  </li>
                </ul>
              </div>
            </section>
            <section v-else-if="!form" class="adm-pane" aria-labelledby="ledger-settings-title">
              <div class="adm-pane-head"><h2 id="ledger-settings-title">默认参考汇率</h2></div>
              <div v-if="data" class="adm-form">
                <p>1 USD = <b>{{ data.settings.exchange_rate }}</b> CNY</p>
                <p class="ledger-hint">{{ exchangeRateHint }}</p>
                <div><button ref="settingsButton" type="button" class="adm-btn" :disabled="loading" @click="open(data.settings)">修改默认汇率</button></div>
              </div>
              <div v-else-if="loadError" class="adm-empty" role="alert">
                <strong>{{ loadError }}</strong><button class="adm-btn adm-btn-sm" type="button" @click="load()">重试</button>
              </div>
              <p v-else class="adm-empty" role="status">正在读取公共数据…</p>
            </section>

            <section v-if="isCatalog || form" class="adm-pane" :class="{ 'adm-pane-detail': isCatalog }" :aria-label="isCatalog ? '账房目录编辑' : '编辑默认参考汇率'">
              <div v-if="loading && !data" class="adm-pane-body adm-editor-skeleton" aria-hidden="true">
                <i class="skeleton-fill skeleton-title" /><i v-for="n in 6" :key="n" class="skeleton-fill skeleton-control" />
              </div>
              <div v-else-if="!form" class="adm-empty">
                <MousePointerClick :size="28" aria-hidden="true" /><strong>{{ workspace === 'packages' ? '从左侧选择一个礼包' : '从左侧选择一项活动' }}</strong>
              </div>
              <template v-else>
                <button v-if="isCatalog" ref="backTrigger" class="adm-back" type="button" :disabled="saving" @click="close()">
                  <ArrowLeft :size="18" aria-hidden="true" />返回列表
                </button>
                <div class="adm-pane-head">
                  <div class="ledger-heading">
                    <h2 ref="editor" tabindex="-1">{{ isCatalog ? (form.id ? form.name || '未命名' : newLabel) : '编辑默认参考汇率' }}</h2>
                    <p v-if="isCatalog && form.id" class="adm-pane-sub">
                      {{ gameLabel(form.game) }} · ID {{ form.content_id ?? form.id }}
                      <template v-if="workspace === 'packages'"> · {{ form.category }} · 限购 {{ form.limit }} · 排序 {{ form.sort_id }}</template>
                    </p>
                    <p v-else-if="!isCatalog" class="adm-pane-sub">{{ exchangeRateHint }}</p>
                  </div>
                  <span v-if="isCatalog && form.id && (workspace === 'packages' ? !form.enabled : form.status !== 'published')" class="adm-badge"
                    :class="form.status === 'draft' ? 'adm-badge-info' : 'adm-badge-danger'">{{ form.status === 'draft' ? '草稿' : '已停用' }}</span>
                  <div v-if="workspace === 'campaigns' && form.id" class="adm-pane-tools">
                    <button class="adm-btn adm-btn-sm touch-target" type="button" :disabled="loading || saving" @click="copyCampaign">复制为新一期</button>
                  </div>
                </div>
                <div ref="editorBody" class="adm-pane-body">
                  <div v-if="error" ref="errorSummary" class="adm-alert ledger-error" role="alert" tabindex="-1">
                    <TriangleAlert :size="16" aria-hidden="true" />
                    <span>
                      {{ error }}
                      <template v-if="conflict && form.version != null"> 本地版本 r{{ form.version }}，服务器版本 {{ latestVersion != null && latestVersion !== form.version ? 'r' + latestVersion : '未读取' }}。</template>
                      <ul v-if="Object.keys(fieldErrors).length"><li v-for="(message, key) in fieldErrors" :key="key"><a :href="'#ledger-' + key" @click.prevent="focusField(key)">{{ message }}</a></li></ul>
                    </span>
                    <button v-if="conflict" type="button" class="adm-btn adm-btn-sm" :disabled="saving || loading" @click="close(true)">放弃修改并刷新</button>
                  </div>
                  <form id="ledger-admin-form" class="adm-form" :class="{ 'adm-form-busy': saving }" novalidate @submit.prevent="save">
                    <fieldset class="adm-fieldset" :disabled="saving || loading">
                      <legend v-if="isCatalog">编辑信息</legend>
                      <div v-if="workspace !== 'settings'" class="adm-grid-2 ledger-fields">
                        <label class="adm-field"><span>游戏 / 币种</span><select id="ledger-game" v-model="form.game" :disabled="!!form.id"><option value="daihao">代号鸢 · USD</option><option value="ru">如鸢 · CNY</option></select></label>
                        <label class="adm-field"><span>名称</span><input id="ledger-name" v-model="form.name" maxlength="120" :aria-invalid="!!fieldErrors.name" :aria-describedby="fieldErrors.name ? 'ledger-error-name' : undefined"><small class="field-error" v-if="fieldErrors.name" id="ledger-error-name">{{ fieldErrors.name }}</small></label>
                      </div>
                      <div v-if="workspace === 'packages'" class="adm-grid-2 ledger-fields">
                        <label v-for="field in packageFields" :key="field.key" class="adm-field"><span>{{ field.label === 'price' ? '价格（' + (form.game === 'daihao' ? 'USD' : 'CNY') + '）' : field.label }}</span><input :id="'ledger-' + field.key" v-model="form[field.key]" :type="field.type" :step="field.step" :min="field.min" :max="field.max" :maxlength="field.maxlength" :aria-invalid="!!fieldErrors[field.key]" :aria-describedby="fieldErrors[field.key] ? 'ledger-error-' + field.key : undefined"><small class="field-error" v-if="fieldErrors[field.key]" :id="'ledger-error-' + field.key">{{ fieldErrors[field.key] }}</small></label>
                        <label class="adm-field">
                          <span>限购批次</span>
                          <input id="ledger-quota_batch" v-model.trim="form.quota_batch" maxlength="120" aria-describedby="ledger-quota-batch-hint">
                          <small id="ledger-quota-batch-hint" class="field-help">仅在确认当前销售批次后填写；限购重置时换用新值。留空则已购记录不参与扣减。</small>
                        </label>
                        <label class="ledger-check"><input v-model="form.enabled" type="checkbox">启用（保存后立即作为公共商品显示）</label>
                      </div>
                      <template v-if="workspace === 'campaigns'">
                        <p v-if="copiedFromId" class="ledger-hint">已带入原活动的档位和奖励，请按本期内容核对。</p>
                        <p class="ledger-hint">时间必须含时区偏移，例如 2026-10-11T12:00:00+08:00。按下面的 IANA 时区展示。新活动必须填写开始和结束；不延长历史活动。</p>
                        <p v-if="form.source_note" class="ledger-hint">{{ form.source_note }}</p>
                        <div class="adm-grid-2 ledger-fields">
                          <label v-for="field in campaignFields" :key="field.key" class="adm-field"><span>{{ field.label }}</span><input :id="'ledger-' + field.key" v-model="form[field.key]" :placeholder="field.placeholder" :aria-invalid="!!fieldErrors[field.key]" :aria-describedby="fieldErrors[field.key] ? 'ledger-error-' + field.key : undefined"><small class="field-error" v-if="fieldErrors[field.key]" :id="'ledger-error-' + field.key">{{ fieldErrors[field.key] }}</small></label>
                          <label class="adm-field"><span>状态</span><select id="ledger-status" v-model="form.status"><option value="draft">草稿</option><option value="published">发布</option><option value="disabled">停用</option></select></label>
                        </div>
                        <h3>奖励档位</h3>
                        <small class="field-error" v-if="fieldErrors.tiers" id="ledger-tiers" role="alert" tabindex="-1">{{ fieldErrors.tiers }}</small>
                        <article v-for="(tier, index) in form.tiers" :key="index" class="ledger-tier">
                          <div class="adm-grid-2 ledger-fields">
                            <label class="adm-field"><span>第 {{ index + 1 }} 档 · 积分门槛</span><input v-model.number="tier.points" type="number" min="1" max="10000000" step="1" :aria-label="'第' + (index + 1) + '档积分门槛'"></label>
                            <label class="adm-field"><span>顺序</span><input v-model.number="tier.sort_id" type="number" min="0" max="1000000" step="1" :aria-label="'第' + (index + 1) + '档顺序'"></label>
                            <label class="ledger-check"><input v-model="tier.enabled" type="checkbox" :aria-label="'启用第' + (index + 1) + '档'">启用档位（取消以停用）</label>
                          </div>
                          <div v-for="(reward, ri) in tier.rewards" :key="ri" class="ledger-fields ledger-reward">
                            <label class="adm-field"><span>奖励名称</span><input v-model="reward.name" maxlength="120" :aria-label="'第' + (index + 1) + '档奖励' + (ri + 1) + '名称'"></label>
                            <label class="adm-field"><span>数量</span><input v-model.number="reward.count" type="number" min="1" max="10000000" step="1" :aria-label="'第' + (index + 1) + '档奖励' + (ri + 1) + '数量'"></label>
                            <button class="adm-btn adm-btn-sm" type="button" :aria-label="'移除第' + (index + 1) + '档奖励' + (ri + 1)" @click="tier.rewards.splice(ri, 1)">移除奖励</button>
                          </div>
                          <button class="adm-btn adm-btn-sm" type="button" @click="tier.rewards.push({ name: '', count: 1 })">添加奖励</button>
                          <button v-if="!form.id" class="adm-btn adm-btn-sm" type="button" @click="form.tiers.splice(index, 1)">移除未保存档位</button>
                        </article>
                        <button class="adm-btn adm-btn-sm" type="button" @click="form.tiers.push(newTier(form.tiers.length))">添加档位</button>
                      </template>
                      <label v-if="workspace === 'settings'" class="adm-field"><span>USD→CNY 默认参考汇率</span><input id="ledger-exchange_rate" v-model="form.exchange_rate" type="number" min="0.0001" max="10000" step="any" :aria-invalid="!!fieldErrors.exchange_rate" :aria-describedby="fieldErrors.exchange_rate ? 'ledger-error-exchange_rate' : undefined"><small class="field-error" v-if="fieldErrors.exchange_rate" id="ledger-error-exchange_rate">{{ fieldErrors.exchange_rate }}</small></label>
                    </fieldset>
                    <section class="ledger-preview" aria-label="发布数据预览">
                      <h3>公开数据预览</h3>
                      <template v-if="workspace === 'packages'"><p>{{ gameLabel(form.game) }} · {{ form.name || '未命名礼包' }} · {{ form.game === 'daihao' ? 'USD' : 'CNY' }} {{ form.price }} · {{ form.draws }} 抽 · {{ form.points }} 分</p><p>{{ form.enabled ? '保存后立即公开' : '已停用，不再作为新商品展示' }}<template v-if="form.extra"> · {{ form.extra }}</template></p></template>
                      <template v-else-if="workspace === 'campaigns'"><p>{{ gameLabel(form.game) }} · {{ form.name }} · {{ progress(form).label }}</p><p>{{ formatLedgerTime(form.starts_at, form.time_zone) }} — {{ formatLedgerTime(form.ends_at, form.time_zone) }} · {{ form.time_zone }}</p><p v-for="(tier, i) in form.tiers" :key="i">{{ tier.enabled ? '' : '已停用 · ' }}{{ tier.points }} 分：{{ tier.rewards.map(r => r.name + ' ×' + r.count).join('、') }}</p><p class="ledger-hint">未开始、结束、停用活动仅供预算或历史参考，不表示当前可领取。</p></template>
                      <p v-else>新预算默认：1 USD = {{ form.exchange_rate }} CNY；用户自选和历史汇率优先。</p>
                    </section>
                  </form>
                </div>
                <footer class="adm-pane-foot adm-save-wrap-mobile">
                  <span class="adm-save-state adm-save-state-fluid" :class="{ 'adm-save-state-dirty': dirty && !saving }" role="status">
                    {{ form.version > 0 ? 'r' + form.version + ' · ' : '' }}{{ saving ? '正在保存…' : dirty ? '有未保存修改' : isNew ? '尚未创建' : '已保存' }}
                  </span>
                  <button v-if="isNew || dirty || conflict" type="button" class="adm-btn touch-target" :disabled="saving || loading" @click="close()">放弃修改</button>
                  <button class="adm-btn adm-btn-primary touch-target" type="submit" form="ledger-admin-form"
                    :disabled="!canSave" :aria-label="saving ? '正在保存' : undefined">
                    <LoaderCircle v-if="saving" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" />
                    <span :class="{ 'adm-btn-saving-label': saving }">确认预览并保存</span>
                  </button>
                </footer>
              </template>
            </section>
          </div>
        </template>
      </div>
      <p v-if="loadError && data" class="adm-notice" role="alert">{{ loadError }}</p>
      <p v-else-if="notice" class="adm-notice" role="status">{{ notice }}</p>
    </main>
  </div>
</template>

<script setup>
import { ArrowLeft, ArrowUpRight, LoaderCircle, MousePointerClick, Plus, RefreshCw, Search, SearchX, TriangleAlert } from '@lucide/vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import { computed, defineComponent, nextTick, onBeforeUnmount, onMounted, reactive, ref, toRef, watch } from 'vue'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { onBeforeRouteLeave, onBeforeRouteUpdate } from 'vue-router'
import IslandSidebar from '@/components/IslandSidebar.vue'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'
import { dialog } from '@/utils/dialog.js'
import { ledgerCampaignProgress, formatLedgerTime } from '@/utils/ledgerCatalog.js'
import { getAdminLedgerCatalog, saveLedgerPackage, saveLedgerCampaign, saveLedgerSettings, previewLedgerCampaign } from '@/api/ledgerCatalog.js'

const workspaces = [{ key: 'packages', label: '礼包目录' }, { key: 'campaigns', label: '累充活动' }, { key: 'settings', label: '默认设置' }]
const statusLabels = { draft: '草稿', published: '已发布', disabled: '已停用' }
const gameLabel = game => game === 'daihao' ? '代号鸢 · USD' : '如鸢 · CNY'
const identity = computed(() => String(auth.userInfo?.id || ''))
const permitted = computed(() => !!auth.accessToken && !!identity.value && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.LEDGER_CATALOG_WRITE))
const workspace = ref('packages'), data = ref(null), form = ref(null), baseline = ref('')
const loading = ref(false), saving = ref(false), error = ref(''), notice = ref(''), fieldErrors = ref({}), conflict = ref(false)
const loadError = ref('')
const isCatalog = computed(() => workspace.value !== 'settings')
const { isPhone } = useViewportTier()
const mobileDetail = ref(false)
const copiedFromId = ref(null)
const newLabel = computed(() => workspace.value === 'packages' ? '新增礼包' : '新增活动')
const exchangeRateHint = '仅用于用户尚未修改汇率的新预算。如鸢直接按人民币计价；已保存方案的汇率保持原值。'
const errorSummary = ref(null), editor = ref(null), editorBody = ref(null)
const listRegion = ref(null), listBody = ref(null), newButton = ref(null), settingsButton = ref(null), backTrigger = ref(null)
let listScrollY = 0, listScrollTop = 0
const filters = reactive({ game: '', category: '', status: '', search: '' })
const categories = computed(() => [...new Set((data.value?.packages || []).map(p => p.category))])
const hasFilters = computed(() => !!(filters.game || filters.category || filters.status || filters.search))
const catalogEntries = computed(() => isCatalog.value ? data.value?.[workspace.value] || [] : [])
const entries = computed(() => catalogEntries.value.filter(entry =>
  (!filters.game || entry.game === filters.game) && (!filters.search || `${entry.name} ${entry.content_id ?? entry.id}`.toLowerCase().includes(filters.search.toLowerCase())) &&
  (!filters.status || (workspace.value === 'packages' ? (entry.enabled ? 'enabled' : 'disabled') : entry.status) === filters.status) &&
  (workspace.value !== 'packages' || !filters.category || entry.category === filters.category)))
const dirty = computed(() => !!form.value && JSON.stringify(form.value) !== baseline.value)
const isNew = computed(() => isCatalog.value && !!form.value && !form.value.id)
const canSave = computed(() => permitted.value && !!form.value && !loading.value && !saving.value && !conflict.value && (isNew.value || dirty.value))
const latestVersion = computed(() => (isCatalog.value
  ? catalogEntries.value.find(entry => entry.id === form.value?.id)
  : data.value?.settings)?.version)
const guardReady = ref(false), draftGuard = ref(null)
const DraftGuard = defineComponent({
  props: { dirty: Boolean, busy: Boolean },
  setup(props, { expose }) {
    onBeforeRouteLeave(() => !props.busy)
    onBeforeRouteUpdate(() => !props.busy)
    expose({ confirm: useUnsavedChanges(toRef(props, 'dirty'), '账房公共数据') })
    return () => null
  }
})
// Register after the startup router callback has finished mounting the app.
onMounted(() => { guardReady.value = true })
const discard = () => draftGuard.value.confirm()
let generation = 0, alive = true
const current = token => alive && permitted.value && token === generation
const packageFields = [
  { key: 'price', label: 'price', type: 'number', step: 'any', min: 0, max: 10000000 },
  { key: 'points', label: '积分', type: 'number', step: 1, min: 0, max: 10000000 },
  { key: 'draws', label: '抽数（支持小数）', type: 'number', step: 'any', min: 0, max: 1000000 },
  { key: 'limit', label: '限购数量', type: 'number', step: 1, min: 1, max: 9999 },
  { key: 'category', label: '分类', type: 'text', maxlength: 40 },
  { key: 'sort_id', label: '排序（越小越靠前）', type: 'number', step: 1, min: 0, max: 1000000 },
  { key: 'extra', label: '补充说明', type: 'text', maxlength: 1000 },
]
const campaignFields = [{ key: 'starts_at', label: '开始时间（含偏移）', placeholder: '2026-10-11T12:00:00+08:00' }, { key: 'ends_at', label: '结束时间（含偏移）', placeholder: '2026-10-18T23:59:59+08:00' }, { key: 'time_zone', label: '展示时区（IANA）', placeholder: 'Asia/Shanghai' }]
const newTier = index => ({ points: 100, sort_id: index, enabled: true, rewards: [{ name: '', count: 1 }] })
function progress(entry) { return ledgerCampaignProgress([{ ...entry, tiers: entry.tiers || [] }], entry.game, 0, Date.now())[0] }
function campaignPeriod(entry, compact = false) {
  const time = value => {
    const formatted = formatLedgerTime(value, entry.time_zone)
    return compact && value ? formatted.slice(0, 16).replaceAll('/', '-') : formatted
  }
  return time(entry.starts_at) + ' — ' + time(entry.ends_at) + (compact ? '' : ' · ' + entry.time_zone)
}
function clearFilters() { Object.assign(filters, { game: '', category: '', status: '', search: '' }) }
function focusField(key) { document.getElementById('ledger-' + key)?.focus() }
async function fail(message, token = generation) {
  error.value = message
  await nextTick()
  if (current(token)) errorSummary.value?.focus()
}
async function load({ keepDraft = false } = {}) {
  if (!permitted.value || loading.value) return
  const token = generation
  loading.value = true; loadError.value = ''
  try {
    const result = await getAdminLedgerCatalog()
    if (!current(token)) return
    data.value = result
    if (!keepDraft && !dirty.value && !conflict.value) {
      if (isCatalog.value && (!form.value || form.value.id)) {
        selectEntry(catalogEntries.value.find(entry => entry.id === form.value?.id) || entries.value[0])
      } else if (!isCatalog.value && form.value) selectEntry(result.settings)
    }
    return result
  } catch (err) {
    if (current(token)) loadError.value = err.message || '读取失败，请重试'
  } finally { if (current(token)) loading.value = false }
}
function resetEditor() {
  form.value = null
  baseline.value = ''
  copiedFromId.value = null
  error.value = ''
  fieldErrors.value = {}
  conflict.value = false
}
function setForm(entry) {
  if (workspace.value === 'packages') form.value = entry ? { ...entry, quota_batch: entry.quota_batch ?? '', price: entry.game === 'daihao' ? entry.price_usd : entry.price_cny } : { game: 'daihao', name: '', price: 0, points: 0, draws: 0, limit: 1, category: '', sort_id: 0, extra: '', quota_batch: '', enabled: true }
  else if (workspace.value === 'campaigns') form.value = entry ? JSON.parse(JSON.stringify(entry)) : { game: 'daihao', name: '', starts_at: '', ends_at: '', time_zone: 'Asia/Shanghai', status: 'draft', tiers: [newTier(0)] }
  else form.value = { ...entry }
  baseline.value = JSON.stringify(form.value)
}
function selectEntry(entry) {
  resetEditor()
  if (entry) setForm(entry)
  if (editorBody.value) editorBody.value.scrollTop = 0
}

function copyCampaign() {
  const { id, game, time_zone, tiers } = JSON.parse(baseline.value)
  return open({ game, name: '', starts_at: '', ends_at: '', time_zone, status: 'draft', tiers }, id)
}

async function open(entry, sourceId = null) {
  if (!permitted.value || loading.value || saving.value) return
  const token = generation, kind = workspace.value, draft = form.value
  if (!entry?.id || entry.id !== draft?.id) {
    if (draft && !await discard()) return
    if (!current(token) || workspace.value !== kind || form.value !== draft || saving.value || loading.value) return
    resetEditor()
    setForm(entry)
    copiedFromId.value = sourceId
    notice.value = ''
    if (editorBody.value) editorBody.value.scrollTop = 0
  }
  if (isCatalog.value) {
    if (!sourceId || !mobileDetail.value) {
      listScrollY = window.scrollY
      listScrollTop = listBody.value?.scrollTop || 0
    }
    mobileDetail.value = true
  }
  await nextTick()
  if (!current(token) || !form.value || workspace.value !== kind) return
  if (isCatalog.value && isPhone.value) {
    window.scrollTo({ top: 0, behavior: 'instant' })
    backTrigger.value?.focus({ preventScroll: true })
  } else editor.value?.focus({ preventScroll: true })
}

async function restoreList(id, token, kind) {
  mobileDetail.value = false
  await nextTick()
  if (!current(token) || workspace.value !== kind) return
  if (!isCatalog.value) {
    settingsButton.value?.focus({ preventScroll: true })
    return
  }
  if (isPhone.value && listBody.value) listBody.value.scrollTop = listScrollTop
  const row = id && listRegion.value?.querySelector(`[data-ledger-id="${CSS.escape(id)}"]`)
  const target = row || (id ? listRegion.value : newButton.value)
  if (isPhone.value) {
    window.scrollTo({ top: listScrollY, behavior: 'instant' })
    row?.scrollIntoView?.({ block: 'nearest', behavior: 'instant' })
  }
  const focusTarget = target && !target.disabled ? target : listRegion.value
  focusTarget?.focus({ preventScroll: true })
}

async function close(refresh = false) {
  if (saving.value || !form.value || loading.value) return
  const token = generation, kind = workspace.value, draft = form.value
  if (!await discard() || !current(token) || draft !== form.value || saving.value || loading.value) return
  if (refresh && !await load({ keepDraft: true })) return
  if (!current(token) || draft !== form.value || workspace.value !== kind) return
  const returnId = draft.id || copiedFromId.value
  selectEntry(isCatalog.value ? catalogEntries.value.find(entry => entry.id === returnId) || entries.value[0] : null)
  await restoreList(returnId, token, kind)
}

async function switchWorkspace(key) {
  if (saving.value || workspace.value === key) return
  const token = generation, kind = workspace.value, draft = form.value
  if (draft && !await discard()) return
  if (!current(token) || workspace.value !== kind || form.value !== draft || saving.value) return
  workspace.value = key; filters.status = ''; filters.category = ''; notice.value = ''
  mobileDetail.value = false; listScrollY = 0; listScrollTop = 0
  if (listBody.value) listBody.value.scrollTop = 0
  selectEntry(entries.value[0])
}

function payload() {
  const f = form.value, errors = {}
  const number = (key, min, max, integer = false) => {
    const value = f[key] === '' ? NaN : Number(f[key])
    const label = key === 'price' ? '价格' : packageFields.find(field => field.key === key)?.label || '默认汇率'
    if (!Number.isFinite(value) || value < min || value > max || (integer && !Number.isInteger(value))) errors[key] = `${label}请输入${min}至${max}的${integer ? '整数' : '数值'}`
    return value
  }
  let body
  if (workspace.value !== 'settings' && (!f.name.trim() || f.name.length > 120)) errors.name = '名称必填且最多120字'
  if (workspace.value === 'packages') {
    body = { game: f.game, name: f.name, points: number('points', 0, 10000000, true), draws: number('draws', 0, 1000000), limit: number('limit', 1, 9999, true), category: f.category, sort_id: number('sort_id', 0, 1000000, true), extra: f.extra || '', enabled: f.enabled,
      price_usd: f.game === 'daihao' ? number('price', 0, 10000000) : null, price_cny: f.game === 'ru' ? number('price', 0, 10000000) : null,
      quota_batch: f.quota_batch || null }
    if (!f.category.trim() || f.category.length > 40) errors.category = '分类必填且最多40字'
  } else if (workspace.value === 'campaigns') {
    for (const key of ['starts_at', 'ends_at']) {
      if (key === 'starts_at' && f.source_note && !f[key]) continue
      if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})$/.test(f[key]) || !Number.isFinite(Date.parse(f[key]))) errors[key] = '请填写带时区偏移的完整日期时间'
    }
    if (f.starts_at && Date.parse(f.starts_at) >= Date.parse(f.ends_at)) errors.ends_at = '结束时间必须晚于开始时间'
    try { new Intl.DateTimeFormat('zh-CN', { timeZone: f.time_zone }).format() } catch { errors.time_zone = '请输入有效IANA时区' }
    if (!f.tiers.length || f.tiers.length > 100 || new Set(f.tiers.map(t => t.points)).size !== f.tiers.length || f.tiers.some(t => !Number.isInteger(t.points) || t.points < 1 || t.points > 10000000 || !Number.isInteger(t.sort_id) || t.sort_id < 0 || t.sort_id > 1000000 || !t.rewards.length || t.rewards.length > 30 || t.rewards.some(r => !r.name.trim() || r.name.length > 120 || !Number.isInteger(r.count) || r.count < 1 || r.count > 10000000))) errors.tiers = '档位门槛须为不同正整数；奖励名称必填，数量须为正整数'
    body = { game: f.game, name: f.name, starts_at: f.starts_at || null, ends_at: f.ends_at, time_zone: f.time_zone, status: f.status, tiers: f.tiers }
  } else body = { exchange_rate: number('exchange_rate', 0.0001, 10000) }
  if (f.id) body.expected_version = f.version
  fieldErrors.value = errors
  return Object.keys(errors).length ? null : body
}
async function save() {
  if (!canSave.value) return
  const body = payload()
  if (!body) return fail('请修正以下字段后重试；编辑内容已保留。')
  const token = generation, id = form.value.id, kind = workspace.value
  const original = JSON.parse(baseline.value)
  let savedId
  saving.value = true; error.value = ''
  try {
    if (kind === 'campaigns' && body.starts_at) await previewLedgerCampaign(body)
    if (!current(token)) return
    const needsConfirm = (kind === 'campaigns' && body.status === 'published') || (kind === 'campaigns' && body.status === 'disabled' && original.status !== 'disabled') || (kind === 'packages' && (!id || original.enabled !== body.enabled))
    if (needsConfirm && !await dialog.confirm({ title: '确认公共数据变更', message: kind === 'campaigns' ? `确认${statusLabels[body.status]}「${body.name}」？请核对游戏、时间、时区和预览档位。` : `确认${body.enabled ? '公开' : '停用'}「${body.name}」？用户刷新账房后生效。`, confirmText: '确认保存', type: body.status === 'disabled' || body.enabled === false ? 'danger' : 'info' })) return
    if (!current(token)) return
    let result
    if (kind === 'packages') result = await saveLedgerPackage(id, body)
    else if (kind === 'campaigns') result = await saveLedgerCampaign(id, body)
    else await saveLedgerSettings(body)
    if (!current(token)) return
    savedId = id ?? result?.id
    baseline.value = JSON.stringify(form.value)
    const refreshed = await load({ keepDraft: true })
    if (!current(token)) return
    if (kind === 'settings') resetEditor()
    else {
      const refreshedEntry = refreshed?.[kind]?.find(entry => entry.id === savedId)
      const savedEntry = refreshedEntry ?? (!refreshed && result?.id === savedId ? result : null)
      selectEntry(savedEntry || entries.value[0])
    }
    notice.value = kind === 'campaigns' && body.status === 'draft'
      ? '草稿已保存，发布后才会在广陵账房展示。'
      : '已保存公共数据；用户刷新账房后生效，私人快照保留原值。'
  } catch (err) {
    if (current(token)) { conflict.value = err.status === 409; await fail(err.message || '保存失败，编辑内容已保留', token) }
    return
  } finally { if (current(token)) saving.value = false }
  if (isPhone.value || !form.value) await restoreList(savedId, token, kind)
}
watch([identity, permitted], () => {
  generation++; data.value = null; loading.value = false; saving.value = false; loadError.value = ''; notice.value = ''; listScrollY = 0; listScrollTop = 0; mobileDetail.value = false
  resetEditor()
  if (permitted.value) load()
}, { immediate: true, flush: 'sync' })
watch(filters, () => {
  if (!data.value || !isCatalog.value || loading.value || saving.value || dirty.value || conflict.value || (form.value && !form.value.id)) return
  if (!entries.value.some(entry => entry.id === form.value?.id)) {
    selectEntry(entries.value[0])
    if (!form.value) mobileDetail.value = false
  }
})
onBeforeUnmount(() => {
  alive = false
  generation++
})
</script>

<style scoped src="./ledgerAdminDesktop.css"></style>
<style scoped src="./ledgerAdminMobile.css"></style>
