<template>
  <section class="reserve-workspace" aria-label="储备方案" :aria-busy="loading || saving">
    <p v-if="loading" role="status">正在读取储备方案…</p>
    <p v-if="error && !loaded" class="reserve-error" role="alert">{{ error }}</p>
    <button v-if="!loaded && !loading" type="button" @click="load">重新读取方案</button>
    <template v-if="loaded">
      <div class="reserve-section-title"><h3>储备方案</h3></div>
      <p v-if="workspace.read_only" role="status">这是「{{ workspace.game_snapshot }}」的旧方案，仅可查看。请新建对应游戏账号继续编辑。</p>
      <form novalidate @submit.prevent="save()">
        <div v-if="errors.length" ref="errorSummary" class="reserve-error reserve-error-summary" role="alert" tabindex="-1" aria-label="请检查储备方案">
          <strong>请检查以下内容</strong>
          <ul><li v-for="entry in errors" :key="entry.control + entry.message"><a :href="'#' + entry.control" @click.prevent="focusField(entry.control)">{{ entry.message }}</a></li></ul>
        </div>
        <div class="reserve-toolbar reserve-plan-toolbar" :class="{ 'is-empty': !activePlan }">
          <p v-if="!activePlan" class="reserve-empty">还没有储备方案。</p>
          <div v-if="workspace.plans.length" ref="planPickerRow" class="reserve-plan-picker">
            <label :for="managementOpen && activePlan ? nameId(activePlan) : prefix + '-plan'">{{ managementOpen ? '方案名称' : '当前方案' }}</label>
            <input v-if="managementOpen && activePlan" :id="nameId(activePlan)" v-model="activePlan.name" class="reserve-name-input" aria-label="方案名称"
              maxlength="40" autocomplete="off" :disabled="saving" :aria-invalid="!!fieldError(nameId(activePlan)) || undefined" />
            <PlannerSelect v-else :id="prefix + '-plan'" v-model="workspace.active_plan_id" :options="planOptions" label="当前储备方案" :disabled="saving" />
            <button v-if="activePlan" :id="prefix + '-manage'" type="button" class="reserve-rename" :aria-label="managementOpen ? '收起方案名称编辑' : '修改方案名称'" title="修改方案名称" :aria-expanded="managementOpen" :disabled="saving || workspace.read_only" @click="toggleManagement"><Pencil :size="16" aria-hidden="true" /></button>
          </div>
          <button :id="prefix + '-new'" type="button" :disabled="saving || workspace.read_only || workspace.plans.length >= 50" @click="addPlan"><Plus :size="16" aria-hidden="true" />{{ workspace.plans.length ? '新建方案' : '新建储备方案' }}</button>
          <div v-if="workspace.plans.length || dirty" class="reserve-save">
            <button type="submit" class="reserve-save-button" :class="{ 'reserve-primary': dirty }" :disabled="!dirty || saving || conflict || workspace.read_only"><Save :size="16" aria-hidden="true" />{{ saving ? '正在保存…' : '保存方案' }}</button>
            <span role="status" :class="{ 'reserve-dirty': dirty }">{{ saving ? '正在同步到云端…' : workspace.read_only ? '只读云端方案' : dirty ? '有未保存的修改' : notice }}</span>
          </div>
          <Teleport :to="planPickerRow" :disabled="!isPhone || !planPickerRow">
            <button v-if="activePlan" :id="prefix + '-delete'" type="button" class="reserve-delete" aria-label="删除方案" title="删除方案" :disabled="saving || conflict || workspace.read_only" @click="removePlan">
              <Trash2 :size="16" aria-hidden="true" /><span class="reserve-delete-label">删除方案</span>
            </button>
          </Teleport>
        </div>
        <p v-if="workspace.plans.length >= 50" class="reserve-hint">已达到 50 个方案上限，删除不需要的方案后可新建。</p>
        <p v-if="error" ref="saveError" class="reserve-error" role="alert" tabindex="-1">{{ error }}</p>
        <p v-if="dirty" class="reserve-hint">切换页签会保留草稿，切换账号或离开前请先保存。</p>
        <div v-if="conflict" class="reserve-conflict" role="alert">
          <p>云端方案已变化，当前草稿已保留。请先读回比较，再选择要保留的内容。</p>
          <button type="button" :disabled="comparing || saving" @click="compareRemote">{{ comparing ? '正在读取…' : '读回云端比较' }}</button>
          <template v-if="comparison">
            <h4>云端方案（版本 {{ comparison.revision }}）</h4>
            <p v-if="!comparison.plans.length">云端没有方案。</p>
            <div v-for="remotePlan in comparison.plans" :key="remotePlan.id" class="reserve-remote">
              <strong>{{ remotePlan.name }}{{ remotePlan.id === comparison.active_plan_id ? '（当前方案）' : '' }}</strong>
              <p v-for="remoteDemand in remotePlan.demands" :key="remoteDemand.id">{{ describeDemand(remoteDemand) }}</p>
            </div>
            <p>采用云端会替换本地草稿；重试保存会用当前草稿替换上方全部云端方案。</p>
            <div class="reserve-actions"><button type="button" :disabled="saving" @click="adoptRemote">采用云端，替换草稿</button><button type="button" :disabled="saving || comparison.read_only" @click="save(comparison.revision)">保留草稿，重试保存</button></div>
          </template>
        </div>

        <template v-if="activePlan">
            <p class="reserve-hint reserve-plan-note">各方案独立试算，不预留库存，不代表可同时完成；保存方案会同步全部方案。</p>
            <div class="reserve-body">
              <section class="reserve-targets" :aria-labelledby="prefix + '-targets'">
                <fieldset :disabled="saving || workspace.read_only">
                <header class="reserve-section-heading"><h4 :id="prefix + '-targets'"><Sparkles :size="20" aria-hidden="true" />培养目标</h4><span>共 {{ activePlan.demands.length }} 个目标</span></header>
                <p class="reserve-hint reserve-section-description">添加未来要培养的密探，设置目标等级与修为，自动计算所需材料。</p>
                <p v-if="!activePlan.demands.length" class="reserve-empty">还没有培养目标。</p>
                <article v-for="(demand, index) in activePlan.demands" :id="controlId(demand, 'legacy')" :key="demand.id" class="reserve-demand" tabindex="-1" :aria-labelledby="controlId(demand, 'heading')">
                  <header>
                    <div><h5 :id="controlId(demand, 'heading')">{{ demand.attribute && demand.profession ? demand.attribute + ' · ' + demand.profession + (demand.count === 1 ? '' : ' × ' + demand.count) : '培养目标 ' + (index + 1) }}</h5>
                    <small>目标 Lv{{ demand.target.level }} · 修为 {{ demand.target.elite }}</small></div>
                    <button type="button" class="reserve-pick-members" :disabled="!canPickMembers || !validateReserveDemand(demand).valid"
                      @click="emit('pick-members', demand)">{{ noPlans ? '建清单并加入' : '选人加入清单' }}</button>
                  </header>
                  <details class="reserve-target-editor" :open="!demand.attribute || !demand.profession || errors.some(entry => entry.control?.startsWith(controlId(demand, '')))">
                    <summary>编辑目标</summary>
                    <button type="button" class="reserve-remove" :aria-label="'移除培养目标 ' + (index + 1)" @click="removeDemand(index)"><Trash2 :size="15" aria-hidden="true" />移除</button>
                  <template v-if="isLegacy(demand)">
                    <p class="reserve-legacy-summary">{{ describeDemand(demand) }}</p>
                    <p class="reserve-hint">保留旧数据与原计算。转换后每个目标代表一位密探，并统一从零培养；原有培养进度会清零，材料需求可能增加。</p>
                    <p v-if="activePlan.demands.length - 1 + demand.count > 50" class="reserve-hint">拆分后超过 50 个目标上限，暂不能转换。原始人数、进度和计算已保留，可继续保存旧方案。</p>
                    <button v-else :id="controlId(demand, 'convert')" type="button" @click="confirmConvert = demand.id">转为从零培养目标</button>
                    <div v-if="confirmConvert === demand.id" class="reserve-confirm" role="alert">
                      <p>将此旧目标转换为 {{ demand.count }} 个独立目标，保留属性、职业与目标条件，清除原有培养进度。仅修改本地草稿，确认转换？</p>
                      <div class="reserve-actions"><button type="button" @click="convertDemand(demand)">确认转换</button><button type="button" @click="cancelConvert(demand)">保留旧目标</button></div>
                    </div>
                  </template>
                  <template v-else>
                  <p class="reserve-hint">每个目标对应 1 位密探。要估算多人，请添加多个目标。</p>
                  <div class="reserve-fields">
                    <div v-for="field in demandFields(demand)" :key="field.key" class="reserve-field">
                      <label :for="controlId(demand, field.key)">{{ field.label }}</label>
                      <PlannerSelect v-if="field.options" :id="controlId(demand, field.key)" :model-value="field.owner[field.property]" :options="field.options" :placeholder="'选择' + field.label"
                        :label="'培养目标 ' + (index + 1) + ' ' + field.label" :invalid="!!fieldError(controlId(demand, field.key))"
                        :described-by="fieldError(controlId(demand, field.key)) ? controlId(demand, field.key) + '-error' : ''"
                        @update:model-value="field.owner[field.property] = $event" />
                      <input v-else :id="controlId(demand, field.key)" type="number" inputmode="numeric" step="1" :min="field.min" :max="field.max" :value="field.owner[field.property]"
                        :aria-invalid="!!fieldError(controlId(demand, field.key)) || undefined" :aria-describedby="fieldError(controlId(demand, field.key)) ? controlId(demand, field.key) + '-error' : undefined"
                        @input="field.owner[field.property] = $event.target.value === '' ? null : Number($event.target.value)" />
                      <p v-if="fieldError(controlId(demand, field.key))" :id="controlId(demand, field.key) + '-error'" class="reserve-error">{{ fieldError(controlId(demand, field.key)) }}</p>
                    </div>
                  </div>
                  </template>
                    <p v-if="!isLegacy(demand) && (!demand.attribute || !demand.profession)" class="reserve-hint">请选择属性和职业后查看材料估算。</p>
                  </details>
                </article>
                <button :id="prefix + '-add-target'" type="button" class="reserve-add-target" :disabled="activePlan.demands.length >= 50" @click="addDemand"><Plus :size="16" aria-hidden="true" />添加培养目标</button>
                <p v-if="activePlan.demands.length >= 50" class="reserve-hint">每个方案最多 50 个培养目标，可移除不需要的目标。</p>
                </fieldset>
              </section>
              <section class="reserve-totals" :aria-labelledby="prefix + '-totals'">
                <header class="reserve-section-heading"><h4 :id="prefix + '-totals'"><Layers :size="20" aria-hidden="true" />刷取缺口</h4></header>
                <p class="reserve-hint">{{ deduct ? '按留出清单材料后的库存计算缺口。' : '按全部库存计算缺口。' }}</p>
                <OperatorTrainingRunControls v-if="canPreviewTrainingRun" :account-id="accountId" :active="active" :plan="activePlan" :revision="workspace.revision"
                  :groups="trainingPlan?.groups" :unavailable="trainingRunUnavailable" @reserve-changed="conflict = true" />
                <template v-if="calculation">
                  <ul v-if="calculation.unsupportedReasons.length" class="reserve-calculation-notes" aria-live="polite"><li v-for="(item, index) in calculation.unsupportedReasons" :key="index">{{ unsupportedMessage(item) }}</li></ul>
                  <template v-if="trainingPlan">
                    <dl v-if="trainingPlan.runs" class="reserve-stats reserve-training-summary">
                      <div><dt>历练总次数</dt><dd>{{ format(trainingPlan.runs) }} <small>次</small></dd></div>
                      <div><dt>总体力</dt><dd>{{ format(trainingPlan.stamina) }}</dd></div>
                      <div>
                        <dt>预计天数</dt>
                        <dd>{{ format(trainingPlan.days) }} <small>天</small></dd>
                        <dd class="reserve-stats-note">
                          {{ trainingPlan.staminaLimited ? '受每日体力限制' : '由' + trainingPlan.bottleneck.name + '历练决定' }}<template v-if="trainingPlan.blocked"> · 仅计可刷部分</template>
                        </dd>
                      </div>
                    </dl>
                    <div v-if="trainingPlan.groups.length || trainingPlan.blockedGroups.length">
                      <table v-if="trainingPlan.groups.length" class="reserve-compact-table reserve-training-table" role="table" aria-label="历练安排">
                        <thead role="rowgroup">
                          <tr role="row">
                            <th scope="col" role="columnheader">历练</th>
                            <th scope="col" role="columnheader">层数安排</th>
                            <th scope="col" role="columnheader" class="reserve-table-number">次数</th>
                            <th scope="col" role="columnheader" class="reserve-table-number">体力</th>
                            <th scope="col" role="columnheader" class="reserve-table-number">天数</th>
                          </tr>
                        </thead>
                        <tbody role="rowgroup">
                          <template v-for="group in trainingPlan.groups" :key="group.id">
                            <tr role="row" :class="{ 'reserve-bottleneck': group.id === trainingPlan.bottleneck.id }">
                              <th scope="row" role="rowheader">{{ group.name }}</th>
                              <td class="reserve-stage-cell" role="cell">
                                <div class="reserve-tags">
                                  <span v-for="stage in group.stages" :key="stage.level" class="reserve-tag">
                                    {{ group.id === 'experience' ? stage.name : format(stage.level) + ' 层' }} ×{{ format(stage.runs) }}
                                  </span>
                                </div>
                              </td>
                              <td class="reserve-table-number reserve-runs" role="cell">{{ format(group.runs) }}<span class="reserve-stacked-unit"> 次 · </span></td>
                              <td class="reserve-table-number reserve-stamina" role="cell">{{ format(group.stamina) }}<span class="reserve-stacked-unit"> 体力</span></td>
                              <td class="reserve-table-number reserve-days" role="cell"><span v-if="group.blockedMessage" class="reserve-partial">可刷部分 </span>{{ format(group.days) }}<span class="reserve-stacked-unit"> 天</span></td>
                            </tr>
                            <tr v-if="group.blockedMessage" class="reserve-blocked-row" role="row">
                              <td colspan="5" role="cell">{{ group.blockedMessage }}</td>
                            </tr>
                          </template>
                        </tbody>
                      </table>
                      <p v-for="group in trainingPlan.blockedGroups" :key="group.id" class="reserve-blocked-note">{{ group.name }}：{{ group.blockedMessage }}</p>
                    </div>
                    <p v-else class="reserve-hint">{{ trainingPlan.gapCount ? '当前缺口没有对应的历练掉落。' : '当前库存已满足材料与经验需求。' }}</p>
                    <section v-if="trainingPlan.otherGaps.length" class="reserve-other-sources" :aria-labelledby="prefix + '-sources'">
                      <header>
                        <h5 :id="prefix + '-sources'">其他获取途径</h5>
                        <span>{{ format(trainingPlan.otherGaps.length) }} 项</span>
                      </header>
                      <table class="reserve-compact-table reserve-sources-table" role="table" :aria-labelledby="prefix + '-sources'">
                        <thead role="rowgroup">
                          <tr role="row">
                            <th scope="col" role="columnheader">材料</th>
                            <th scope="col" role="columnheader" class="reserve-table-number">缺口</th>
                            <th scope="col" role="columnheader">据点游历</th>
                          </tr>
                        </thead>
                        <tbody role="rowgroup">
                          <tr v-for="gap in trainingPlan.otherGaps" :key="gap.id" role="row">
                            <th scope="row" role="rowheader">{{ materialName(gap.id) }}</th>
                            <td class="reserve-table-number" role="cell"><span class="reserve-stacked-unit">缺 </span>{{ format(gap.gap) }}</td>
                            <td class="reserve-city-cell" role="cell">
                              <div v-if="gap.cities.length" class="reserve-tags">
                                <span v-for="city in gap.cities" :key="city" class="reserve-tag">{{ city }}</span>
                              </div>
                              <span v-else class="reserve-source-unknown">待补充</span>
                            </td>
                          </tr>
                        </tbody>
                      </table>
                    </section>
                  </template>
                  <details v-if="calculation.items" class="reserve-details">
                    <summary>
                      材料明细 <span>{{ trainingPlan ? format(trainingPlan.gapCount) + ' 项缺口' : '缺口待库存可用' }}</span>
                      <ChevronDown :size="16" aria-hidden="true" />
                    </summary>
                    <dl v-if="calculation.money !== null" class="reserve-stats reserve-detail-stats">
                      <div><dt>总五铢钱</dt><dd>{{ format(calculation.money) }}</dd></div>
                      <div><dt>总经验</dt><dd>{{ format(calculation.experience) }}</dd></div>
                    </dl>
                    <div class="reserve-table-scroll">
                      <table><caption class="reserve-sr-only">当前方案全部材料需求与库存缺口</caption><thead><tr><th scope="col">材料</th><th scope="col">总需求</th><th scope="col">缺口</th></tr></thead>
                        <tbody><tr v-for="(amount, id) in calculation.items" :key="id"><th scope="row">{{ materialName(id) }}</th><td>{{ format(amount) }}</td><td :class="{ 'reserve-shortage': calculation.shortage?.items[id] > 0 }">{{ calculation.shortage ? format(calculation.shortage.items[id]) : '待库存可用' }}</td></tr>
                          <tr><th scope="row">经验</th><td>{{ format(calculation.experience) }}</td><td :class="{ 'reserve-shortage': calculation.shortage?.experience > 0 }">{{ calculation.shortage ? format(calculation.shortage.experience) : '待库存可用' }}</td></tr></tbody>
                      </table>
                    </div>
                  </details>
                  <p v-else class="reserve-hint">材料需求尚不能确定，请补全目标条件或查看上方提示。</p>
                  <p v-if="trainingPlan?.runs" class="reserve-training-footnote">按每日基础体力 {{ PLANNER_RULES.baseDailyStamina }} 估算，各类历练每日各 {{ dailyLimit }} 次且可同时进行，仅计必得掉落，五铢钱另计。</p>
                </template>
                <p v-else class="reserve-empty">添加培养目标后，在这里查看材料需求与库存缺口。</p>
              </section>
            </div>
        </template>
        <OperatorTrainingRunControls v-else-if="canPreviewTrainingRun" :account-id="accountId" :active="active" />

      </form>
    </template>
  </section>
</template>

<script setup>
import { computed, inject, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { matchedRouteKey, onBeforeRouteLeave } from 'vue-router'
import { dialog } from '@/utils/dialog.js'
import { ChevronDown, Layers, Pencil, Plus, Save, Sparkles, Trash2 } from '@lucide/vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import PlannerSelect from './PlannerSelect.vue'
import OperatorTrainingRunControls from './OperatorTrainingRunControls.vue'
import { getOperatorReserveWorkspace, putOperatorReserveWorkspace } from '../../api/operator.js'
import { reservePlanRequirements, reserveTrainingPlan, validateReserveDemand } from '../../data/operatorReservePlans.js'
import { PLANNER_RULES } from '../../data/cultivationPlanner.js'
import { TRAINING_DAILY_LIMIT } from '../../data/operatorTraining.js'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '../../utils/authPermissions.js'
import { getMaxEliteForLevel } from '../../utils/operatorGrowthRules.js'
import { createUuid } from '../../utils/createUuid.js'
import { itemName as materialName } from '../../store/itemCatalog.js'

const { isPhone } = useViewportTier()
const canPreviewTrainingRun = computed(() => auth.isLoggedIn && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.OPERATOR_TRAINING_RUN_USE))
const planPickerRow = ref(null)

const props = defineProps({ accountId: { type: String, required: true }, game: { type: String, required: true }, stock: { type: Object, default: null }, trainingLevels: { type: Object, default: null },
  active: Boolean, deduct: Boolean, noPlans: Boolean, canPickMembers: Boolean, stockReady: Boolean, levelsReady: Boolean, dailyLimit: { type: Number, default: TRAINING_DAILY_LIMIT } })
const emit = defineEmits(['pick-members', 'saved'])
const prefix = 'reserve-' + useId()
const workspace = ref(null), loaded = ref(false), loading = ref(false), saving = ref(false)
const error = ref(''), notice = ref(''), errors = ref([]), errorSummary = ref(null), baseline = ref('')
const saveError = ref(null)
const conflict = ref(false), comparison = ref(null), comparing = ref(false)
const managementOpen = ref(false), confirmConvert = ref('')
let session = 0
const clone = value => JSON.parse(JSON.stringify(value))
const content = () => ({ schema_version: 1, active_plan_id: workspace.value.active_plan_id, plans: workspace.value.plans })
const dirty = computed(() => loaded.value && !workspace.value.read_only && JSON.stringify(content()) !== baseline.value)
const activePlan = computed(() => workspace.value?.plans.find(plan => plan.id === workspace.value.active_plan_id))
const planOptions = computed(() => workspace.value?.plans.map(plan => ({ value: plan.id, label: plan.name || '未命名方案' })) || [])
const calculation = computed(() => activePlan.value?.demands.length ? reservePlanRequirements(activePlan.value, props.stock) : null)
const format = value => Number(value).toLocaleString('zh-CN')
const trainingPlan = computed(() => reserveTrainingPlan(calculation.value?.shortage, props.trainingLevels ?? undefined, props.dailyLimit))
const trainingRunUnavailable = computed(() => {
  if (workspace.value?.read_only) return '旧游戏方案仅可查看。'
  if (conflict.value) return '请先读回云端方案并确认版本。'
  if (saving.value || dirty.value) return '请先保存储备方案。'
  if (!props.stockReady || !calculation.value?.shortage) return '当前库存或目标需求尚未确认，暂不能交给 MaaYuan。'
  if (!props.levelsReady) return '请等历练层数读取成功后再交给 MaaYuan。'
  return ''
})
const nameId = plan => `${prefix}-${plan.id}-name`
const controlId = (demand, field) => `${prefix}-${demand.id}-${field.replaceAll('.', '-')}`
const fieldError = id => errors.value.find(entry => entry.control === id)?.message || ''
async function focusField(id) {
  const entry = errors.value.find(item => item.control === id)
  if (entry && workspace.value) {
    workspace.value.active_plan_id = entry.planId
    if (id === nameId(activePlan.value)) managementOpen.value = true
    await nextTick()
    const details = document.getElementById(id)?.closest('details')
    if (details) details.open = true
  }
  document.getElementById(id)?.focus()
}
function accept(value, account) {
  if (value?.schema_version !== 1 || value.account_id !== account || !Array.isArray(value.plans) || !Number.isSafeInteger(value.revision) || value.revision < 0) throw new Error('方案响应不匹配，请重新读取')
  return clone(value)
}
function apply(value) {
  workspace.value = value
  baseline.value = JSON.stringify(content())
  conflict.value = false; comparison.value = null; errors.value = []; confirmConvert.value = ''
}
async function load() {
  const current = ++session, account = props.accountId
  workspace.value = null; loaded.value = false; loading.value = !!account; saving.value = false
  error.value = ''; notice.value = ''; errors.value = []; conflict.value = false; comparison.value = null; comparing.value = false
  managementOpen.value = false; confirmConvert.value = ''
  if (!account) return
  try {
    const response = await getOperatorReserveWorkspace(account)
    if (current !== session || props.accountId !== account) return
    apply(accept(response, account)); loaded.value = true
  } catch (failure) {
    if (current === session) error.value = failure.message || '方案读取失败，请重试'
  } finally { if (current === session) loading.value = false }
}
function addPlan() {
  if (saving.value || workspace.value.read_only || workspace.value.plans.length >= 50) return
  const id = createUuid()
  workspace.value.plans.push({ id, name: '新储备方案', demands: [] })
  workspace.value.active_plan_id = id; notice.value = ''; managementOpen.value = false
  nextTick(() => focusField(prefix + '-add-target'))
}
async function toggleManagement() {
  managementOpen.value = !managementOpen.value
  if (managementOpen.value) { await nextTick(); focusField(nameId(activePlan.value)) }
}
async function removePlan() {
  const plan = activePlan.value, current = session
  if (!plan || saving.value || conflict.value || workspace.value.read_only) return
  const confirmed = await dialog.confirm({ title: '删除储备方案？', target: { label: plan.name || '未命名方案' },
    message: '这份方案和其中的目标将被删除，其他方案的草稿仍会保留。', type: 'danger', confirmText: '删除方案' })
  if (!confirmed || current !== session || plan.id !== activePlan.value?.id || saving.value || conflict.value) return
  function withoutPlan(value) {
    const plans = value.plans.filter(item => item.id !== plan.id)
    return { ...value, plans, active_plan_id: value.active_plan_id === plan.id ? plans[0]?.id || null : value.active_plan_id }
  }
  const saved = JSON.parse(baseline.value)
  const draft = withoutPlan(clone(content()))
  const committed = withoutPlan(saved)
  if (committed.plans.length !== saved.plans.length) {
    const response = await persist(committed, workspace.value.revision)
    if (!response || current !== session) return
    apply(response)
    if (JSON.stringify(draft) !== JSON.stringify(committed)) Object.assign(workspace.value, draft)
  } else Object.assign(workspace.value, draft)
  managementOpen.value = false; errors.value = []
  emit('saved', '储备方案已删除')
  await nextTick()
  focusField(prefix + (activePlan.value ? '-plan' : '-new'))
}
function addDemand() {
  if (saving.value || workspace.value.read_only || activePlan.value.demands.length >= 50) return
  const value = { id: createUuid(), count: 1, attribute: '', profession: '', current: { level: 0, elite: 0, breakthrough_stage: null }, target: { level: 100, elite: 17 } }
  activePlan.value.demands.push(value); notice.value = ''
  nextTick(() => focusField(controlId(value, 'attribute')))
}
function removeDemand(index) {
  activePlan.value.demands.splice(index, 1)
  confirmConvert.value = ''; notice.value = ''; errors.value = []
  nextTick(() => focusField(prefix + '-add-target'))
}
const isLegacy = value => value.count !== 1 || value.current.level !== 0 || value.current.elite !== 0 || value.current.breakthrough_stage != null
function cancelConvert(demand) { confirmConvert.value = ''; nextTick(() => focusField(controlId(demand, 'convert'))) }
function convertDemand(demand) {
  const plan = activePlan.value, index = plan.demands.indexOf(demand)
  if (saving.value || workspace.value.read_only || confirmConvert.value !== demand.id || index < 0 || !Number.isInteger(demand.count) || demand.count < 1 || plan.demands.length - 1 + demand.count > 50) return
  const targets = Array.from({ length: demand.count }, () => ({ ...clone(demand), id: createUuid(), count: 1, current: { level: 0, elite: 0, breakthrough_stage: null } }))
  plan.demands.splice(index, 1, ...targets)
  confirmConvert.value = ''; errors.value = []; notice.value = ''
  nextTick(() => focusField(controlId(targets[0], 'attribute')))
}
function demandFields(value) {
  const options = values => values.map(item => ({ value: item, label: item }))
  return [
    { key: 'attribute', owner: value, property: 'attribute', label: '属性', options: options(['风', '火', '地', '水', '阴', '阳', '混沌']) },
    { key: 'profession', owner: value, property: 'profession', label: '职业', options: options(['破军', '龙盾', '岐黄', '神纪', '诡道']) },
    { key: 'target.level', owner: value.target, property: 'level', label: '目标等级', min: 0, max: 100 },
    { key: 'target.elite', owner: value.target, property: 'elite', label: '目标修为', min: 0, max: getMaxEliteForLevel(value.target.level) }
  ]
}
function describeDemand(value) {
  const target = `${value.attribute || '待选属性'} · ${value.profession || '待选职业'} · 目标等级 ${value.target.level} · 目标修为 ${value.target.elite}`
  return isLegacy(value) ? `${value.count} 人 · ${target} · 原有等级 ${value.current.level} · 原有修为 ${value.current.elite} · 原突破${value.current.breakthrough_stage == null ? '未知' : '阶段 ' + value.current.breakthrough_stage}` : target
}
function unsupportedMessage(value) {
  const index = activePlan.value.demands.findIndex(demand => demand.id === value.demandId)
  return index >= 0 ? `培养目标 ${index + 1}：${value.message}` : value.message
}
async function validate() {
  errors.value = []
  for (const plan of workspace.value.plans) {
    if (!plan.name.trim() || plan.name.length > 40) errors.value.push({ planId: plan.id, control: nameId(plan), message: '方案名称须为 1–40 字符' })
    for (const demand of plan.demands) {
      const fields = validateReserveDemand(demand).errors[demand.id] || {}
      for (const [field, message] of Object.entries(fields)) errors.value.push({ planId: plan.id, control: controlId(demand, isLegacy(demand) ? 'legacy' : field), message })
    }
  }
  if (!errors.value.length) return true
  workspace.value.active_plan_id = errors.value[0].planId
  await nextTick(); errorSummary.value?.focus()
  return false
}
async function save(expectedRevision = workspace.value.revision) {
  if (saving.value || !loaded.value || workspace.value.read_only || (conflict.value && expectedRevision !== comparison.value?.revision)) return
  const current = session, account = props.accountId
  saving.value = true
  if (!await validate()) { if (current === session) saving.value = false; return }
  if (current !== session || account !== props.accountId) return
  const response = await persist(clone(content()), expectedRevision)
  if (response && current === session) {
    apply(response)
    emit('saved', '储备方案已保存到云端')
  }
}
async function persist(next, expectedRevision) {
  const current = session, account = props.accountId
  saving.value = true; error.value = ''; notice.value = ''
  try {
    const response = await putOperatorReserveWorkspace(account, { ...next, expected_revision: expectedRevision })
    if (current !== session || account !== props.accountId) return
    return accept(response, account)
  } catch (failure) {
    if (current !== session || account !== props.accountId) return
    if (failure.status === 409) { conflict.value = true; comparison.value = null }
    error.value = failure.status === 409 ? '保存冲突，草稿未丢失。' : (failure.message || '保存失败，草稿已保留，请重试')
    await nextTick()
    if (current === session) saveError.value?.focus()
  } finally { if (current === session) saving.value = false }
}
async function compareRemote() {
  const current = session, account = props.accountId
  comparing.value = true; error.value = ''
  try {
    const response = await getOperatorReserveWorkspace(account)
    if (current === session && account === props.accountId) comparison.value = accept(response, account)
  } catch (failure) { if (current === session) error.value = failure.message || '云端比较读取失败，草稿已保留' }
  finally { if (current === session) comparing.value = false }
}
function adoptRemote() {
  apply(comparison.value); error.value = ''; notice.value = '已采用云端方案'
  nextTick(() => focusField(prefix + (activePlan.value ? '-plan' : '-new')))
}
watch(() => [props.accountId, props.game], load, { immediate: true, flush: 'sync' })
watch(dirty, value => { if (value) notice.value = '' })
watch(() => workspace.value?.active_plan_id, () => { managementOpen.value = false; confirmConvert.value = '' }, { flush: 'sync' })
const confirmDiscard = () => !dirty.value || dialog.confirm({ title: '放弃储备方案草稿？', message: '离开后，当前修改不会保存。', type: 'danger', confirmText: '放弃草稿', cancelText: '继续编辑' })
defineExpose({ beforeAccountSwitch: () => !saving.value && confirmDiscard() })
function beforeLeave(event) {
  if (!dirty.value) return
  event.preventDefault(); event.returnValue = ''
}
window.addEventListener('beforeunload', beforeLeave)
if (inject(matchedRouteKey, null)) onBeforeRouteLeave(confirmDiscard)
onBeforeUnmount(() => { session++; window.removeEventListener('beforeunload', beforeLeave) })
</script>

<style scoped>
.reserve-workspace { --reserve-line: color-mix(in srgb, var(--planner-line, var(--line)) 70%, transparent); min-width: 0; color: var(--ink); font: 14px/1.6 var(--font-b); container: reserve-workspace / inline-size; }
.reserve-workspace p { margin: 8px 0; overflow-wrap: anywhere; }
.reserve-workspace fieldset { border: 0; padding: 0; margin: 0; min-width: 0; }
.reserve-workspace button, .reserve-workspace input { font: inherit; color: inherit; }
.reserve-workspace button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; cursor: pointer; padding: 7px 12px; border: 1px solid var(--planner-line, var(--line)); background: var(--surface); border-radius: 7px; white-space: normal; touch-action: manipulation; }
.reserve-workspace button:disabled { cursor: default; opacity: .6; }
.reserve-workspace .reserve-primary { background: var(--theme-control-bg, var(--accent-strong)); color: var(--on-strong); border-color: transparent; font-weight: 600; }
.reserve-workspace input { min-width: 0; width: 100%; box-sizing: border-box; padding: 6px 10px; }
.reserve-workspace :focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.reserve-workspace [tabindex="-1"] { scroll-margin-block: 24px; }
.reserve-toolbar, .reserve-actions, .reserve-demand header, .reserve-save, .reserve-section-heading { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
.reserve-toolbar { margin: 0 0 12px; padding: 12px; border: 1px solid var(--reserve-line); border-radius: 10px; background: var(--cream); }
.reserve-plan-picker { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 10px; flex: 1 1 100%; min-width: 0; }
.reserve-plan-picker > label { font-weight: 600; }
.reserve-plan-picker :deep(.planner-select-trigger) { min-height: 38px; padding: 6px 10px; font-size: 14px; font-weight: 400; }
.reserve-workspace .reserve-rename { padding: 8px; color: var(--ink-60); background: transparent; border-color: transparent; }
.reserve-workspace .reserve-delete { margin-inline-start: auto; color: var(--theme-danger-text, var(--rouge)); background: transparent; border-color: transparent; }
.reserve-toolbar > input { flex: 1 1 180px; max-width: 420px; }
.reserve-save { min-width: 0; gap: 8px 12px; font-size: 13px; }
.reserve-save > span, .reserve-hint, .reserve-section-heading > span { color: var(--ink-60); }
.reserve-workspace .reserve-hint { font-size: 13px; }
.reserve-save .reserve-dirty { color: var(--theme-accent-text, var(--accent-strong)); }
.reserve-plan-toolbar.is-empty { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 10px 12px; border: 1px solid var(--reserve-line); border-radius: 10px; background: var(--cream); }
.reserve-plan-toolbar.is-empty p { margin: 0; }
.reserve-workspace .reserve-name-input { min-height: var(--control-h); border: 1px solid var(--line); border-radius: 7px; background: var(--surface); color: var(--ink); }
.reserve-workspace .reserve-plan-note { margin: 0 0 12px; }
.reserve-body { display: grid; grid-template-columns: minmax(0, 1fr); align-items: start; gap: 12px; }
.reserve-targets, .reserve-totals { min-width: 0; padding: 16px; border: 1px solid var(--reserve-line); border-radius: 12px; background: var(--surface); }
.reserve-totals { display: grid; grid-template-columns: minmax(0, 1fr); gap: 20px; font-variant-numeric: tabular-nums; }
.reserve-workspace .reserve-totals > :is(p, ul, dl) { margin: 0; }
.reserve-section-heading, .reserve-demand header { justify-content: space-between; }
.reserve-section-heading h4 { display: flex; align-items: center; gap: 8px; font: 800 20px/1.4 var(--font-s); margin: 0; }
.reserve-section-heading svg { color: var(--planner-gold, var(--theme-accent-text, var(--accent-strong))); }
.reserve-section-heading > span { font-size: 13px; }
.reserve-section-title { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 10px; }
.reserve-section-title h3 { margin: 0; font: 900 20px/1.3 var(--font-s); }
.reserve-workspace .reserve-section-title button { padding: 4px; border: 0; background: transparent; color: var(--ink-60); font-size: 13px; }
.reserve-target-editor summary { color: var(--ink-60); cursor: pointer; }
.reserve-workspace .reserve-demand { background: var(--theme-surface, var(--surface)); }
.reserve-workspace :deep(.training-run > .actions > button:first-child) { background: var(--cream); border-color: var(--line); color: var(--theme-strong-text, var(--tea)); }
.reserve-workspace .reserve-pick-members { padding-inline: 8px; font-size: 13px; }
.reserve-demand header > div small { color: var(--ink-60); font-size: 13px; }
.reserve-workspace .reserve-section-description { margin: 4px 0 16px; }
.reserve-demand { container: reserve-demand / inline-size; margin: 12px 0; padding: 12px; border: 1px solid var(--reserve-line); border-radius: 10px; background: var(--cream); }
.reserve-demand header { margin-bottom: 10px; gap: 6px; }
.reserve-demand h5 { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; font: 700 17px/1.4 var(--font-s); margin: 0; }
.reserve-target-number { display: inline-flex; align-items: center; justify-content: center; width: 28px; height: 28px; border-radius: 50%; background: var(--theme-control-bg, var(--accent-strong)); color: var(--on-strong); font: 600 15px/1 var(--font-d); }
.reserve-demand h5 small { color: var(--ink-60); font: 400 13px/1.5 var(--font-b); }
.reserve-workspace .reserve-remove { padding: 5px 8px; color: var(--theme-danger-text, var(--rouge)); border-color: transparent; background: transparent; font-size: 13px; }
.reserve-fields { display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px 16px; padding: 12px; background: var(--surface); border-radius: 8px; }
.reserve-field { min-width: 0; display: grid; align-content: start; gap: 4px; }
.reserve-field label { color: var(--ink); font-size: 13px; }
.reserve-field :deep(.planner-select) { width: 100%; min-width: 0; }
.reserve-field :deep(.planner-select-trigger) { width: 100%; min-width: 0; min-height: 38px; padding: 6px 10px; font-size: 14px; font-weight: 400; }
.reserve-field input { min-height: 38px; font-size: 16px; font-variant-numeric: tabular-nums; }
.reserve-workspace .reserve-add-target { width: 100%; margin-top: 8px; padding: 9px 12px; border-style: dashed; background: var(--cream); color: var(--theme-accent-text, var(--accent-strong)); font-weight: 600; }
.reserve-workspace .reserve-empty { margin: 16px 0; color: var(--ink-60); }
.reserve-error { color: var(--theme-danger-text, var(--rouge)); }
.reserve-error a { color: inherit; }
.reserve-error-summary { margin-bottom: 16px; }
.reserve-conflict, .reserve-confirm { padding: 12px; border: 1px solid var(--planner-line, var(--line)); background: var(--cream); border-radius: 7px; margin: 12px 0; }
.reserve-remote { padding: 8px 0; }
.reserve-stats { display: grid; border-block: 1px solid var(--reserve-line); }
.reserve-training-summary { grid-template-columns: repeat(3, minmax(0, 1fr)); }
.reserve-detail-stats { grid-template-columns: repeat(2, minmax(0, 1fr)); margin: 0; }
.reserve-stats > div { min-width: 0; padding: 10px 8px; }
.reserve-stats > div + div { border-inline-start: 1px solid var(--reserve-line); }
.reserve-stats dt, .reserve-stats .reserve-stats-note { color: var(--ink-60); font: 400 12px/1.4 var(--font-b); }
.reserve-stats dd { margin: 0; font: 700 24px/1.3 var(--font-d); font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
.reserve-stats dd small { color: var(--ink-60); font: 400 13px/1.3 var(--font-b); }
.reserve-detail-stats dd { font-size: 22px; }
.reserve-calculation-notes { padding-left: 20px; }
.reserve-table-scroll { max-width: 100%; overflow-x: auto; }
.reserve-table-scroll table { width: 100%; border-collapse: collapse; }
.reserve-table-scroll th, .reserve-table-scroll td { padding: 4px 8px; border-bottom: 1px solid var(--reserve-line); line-height: 1.5; }
.reserve-table-scroll th { text-align: left; font-weight: 600; }
.reserve-table-scroll tbody th { font-weight: 400; }
.reserve-table-scroll th:not(:first-child), .reserve-table-scroll td { text-align: right; }
.reserve-table-scroll td { font-family: var(--font-d); font-variant-numeric: tabular-nums; white-space: nowrap; }
.reserve-shortage { color: var(--theme-danger-text, var(--rouge)); font-weight: 600; }
.reserve-compact-table { width: 100%; border-collapse: collapse; font-size: 13px; }
.reserve-compact-table :is(th, td) { padding: 7px 6px; text-align: start; }
.reserve-compact-table thead th { color: var(--ink-60); font-size: 12px; font-weight: 400; white-space: nowrap; }
.reserve-compact-table thead th:is(:first-child, .reserve-table-number) { width: 1%; }
.reserve-compact-table tbody :is(th, td) { border-top: 1px solid var(--reserve-line); }
.reserve-compact-table tbody th { position: relative; font-weight: 500; white-space: nowrap; }
.reserve-compact-table .reserve-table-number { text-align: end; white-space: nowrap; }
.reserve-compact-table td.reserve-table-number { font-family: var(--font-d); }
.reserve-training-table .reserve-bottleneck th::before { content: ''; position: absolute; inset-block: 4px; inset-inline-start: 0; width: 2px; background: var(--accent); }
.reserve-training-table .reserve-bottleneck .reserve-days { color: var(--theme-accent-text, var(--accent)); font-weight: 700; }
.reserve-partial, .reserve-stacked-unit { font-family: var(--font-b); font-size: 12px; }
.reserve-stacked-unit { display: none; }
.reserve-tags { display: flex; flex-wrap: wrap; gap: 4px; }
.reserve-tag { padding: 1px 5px; border-radius: 4px; background: var(--theme-wash, var(--cream)); font-size: 12px; white-space: nowrap; }
.reserve-compact-table .reserve-blocked-row td { padding-block: 0 8px; border-top: 0; }
.reserve-blocked-row td, .reserve-blocked-note, .reserve-source-unknown, .reserve-training-footnote { color: var(--ink-60); font-size: 12px; }
.reserve-workspace .reserve-blocked-note { margin: 6px 0 0; padding-inline: 6px; }
.reserve-other-sources header { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; margin-bottom: 4px; }
.reserve-other-sources h5 { margin: 0; font: inherit; font-weight: 700; }
.reserve-other-sources header span, .reserve-details summary span { color: var(--ink-60); font-size: 12px; font-weight: 400; }
.reserve-details summary { display: flex; align-items: center; gap: 8px; padding-block: 6px; list-style: none; font-weight: 700; cursor: pointer; }
.reserve-details summary::-webkit-details-marker { display: none; }
.reserve-details summary svg { flex: none; margin-inline-start: auto; color: var(--ink-60); }
.reserve-details[open] summary svg { transform: rotate(180deg); }
.reserve-details[open] > :not(summary) { margin-top: 12px; }
.reserve-sr-only { position: absolute; width: 1px; height: 1px; padding: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
/* 窄工作区的桌面目标卡两侧各有 12px 内边距和 1px 边框。 */
@container reserve-workspace (min-width: 266px) { .reserve-fields { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
@media (min-width: 768px) {
  @container reserve-demand (min-width: 600px) { .reserve-fields { grid-template-columns: repeat(4, minmax(0, 1fr)); } }
}
@container reserve-workspace (min-width: 820px) {
  .reserve-body { grid-template-columns: minmax(0, 1fr); }
  .reserve-plan-picker { flex: 0 1 380px; }
  .reserve-save { flex: 1 1 260px; }
}
@container reserve-workspace (max-width: 479px) {
  .reserve-targets, .reserve-totals { padding: 12px; }
  .reserve-plan-toolbar { column-gap: 6px; }
  .reserve-plan-toolbar > .reserve-save { display: contents; }
  .reserve-plan-toolbar .reserve-save > span { flex: 1 0 100%; order: 1; }
  .reserve-plan-toolbar .reserve-save > span:empty { position: absolute; }
  .reserve-workspace .reserve-plan-toolbar > button, .reserve-workspace .reserve-plan-toolbar .reserve-save-button { padding-inline: 8px; }
  .reserve-workspace .reserve-delete { flex: none; box-sizing: border-box; width: 44px; height: 44px; }
  .reserve-delete-label { position: absolute; width: 1px; height: 1px; padding: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .reserve-section-heading h4 { font-size: 18px; }
  .reserve-stats dd { font-size: 22px; }
  .reserve-compact-table, .reserve-compact-table tbody { display: block; }
  .reserve-compact-table thead { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .reserve-compact-table tbody tr { display: grid; gap: 4px 0; padding: 8px 6px; border-top: 1px solid var(--reserve-line); }
  .reserve-compact-table tbody tr:first-child { border-top: 0; }
  .reserve-compact-table tbody :is(th, td) { min-width: 0; padding: 0; border: 0; }
  .reserve-compact-table .reserve-stacked-unit { display: inline; }
  .reserve-training-table tbody tr { position: relative; grid-template-columns: max-content minmax(0, 1fr) auto; }
  .reserve-training-table tbody th { grid-area: 1 / 1 / 2 / 3; position: static; }
  .reserve-training-table .reserve-days { grid-area: 1 / 3; }
  .reserve-training-table .reserve-stage-cell { grid-area: 2 / 1 / 3 / -1; }
  .reserve-training-table .reserve-runs { grid-area: 3 / 1; padding-inline-end: .35em; }
  .reserve-training-table .reserve-stamina { grid-area: 3 / 2 / 4 / -1; justify-self: start; }
  .reserve-training-table tbody .reserve-blocked-row { display: block; padding-block-start: 0; border-top: 0; }
  .reserve-compact-table .reserve-blocked-row td { display: block; padding: 0; }
  .reserve-sources-table tbody tr { grid-template-columns: max-content minmax(0, 1fr) max-content; align-items: center; column-gap: 8px; }
  .reserve-sources-table .reserve-city-cell { grid-area: 1 / 2; }
  .reserve-sources-table tbody .reserve-table-number { grid-area: 1 / 3; }
}
@media (max-width: 767px) {
  @container reserve-workspace (min-width: 240px) { .reserve-fields { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .reserve-plan-toolbar {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 10px 8px;
    padding: 0;
    border: 0;
    background: transparent;
  }
  .reserve-plan-picker { grid-column: 1 / -1; display: flex; gap: 8px; }
  .reserve-plan-picker > label, .reserve-delete-label {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .reserve-plan-picker :deep(.planner-select) { flex: 1; min-width: 0; }
  .reserve-plan-picker :deep(.planner-select-trigger) { box-sizing: border-box; height: 36px; min-height: 36px; padding-block: 0; }
  .reserve-workspace .reserve-plan-picker :is(.reserve-rename, .reserve-delete) {
    flex: none;
    box-sizing: border-box;
    width: 32px;
    height: 32px;
    margin: 0;
    padding: 0;
    border: 0;
    background: transparent;
  }
  .reserve-plan-toolbar > .reserve-save { display: contents; }
  .reserve-plan-toolbar .reserve-save > span { grid-column: 1 / -1; }
  .reserve-plan-toolbar .reserve-save > span:empty { position: absolute; }
  .reserve-workspace .reserve-plan-toolbar > button, .reserve-workspace .reserve-plan-toolbar .reserve-save-button {
    box-sizing: border-box;
    height: 36px;
    min-height: 36px;
    padding: 0 12px;
    font-size: 13.5px;
    font-weight: 600;
  }
  .reserve-plan-toolbar > button { justify-self: start; }
  .reserve-workspace .reserve-plan-toolbar .reserve-save-button { justify-self: end; }

  .reserve-targets { padding: 0; border: 0; background: transparent; }
  .reserve-targets .reserve-section-heading h4 { font: 700 17px/1.4 var(--font-s); }
  .reserve-targets .reserve-section-heading h4 > svg { display: none; }
  .reserve-targets .reserve-section-heading > span { margin-inline-start: auto; }
  .reserve-workspace :is(.reserve-section-description, .reserve-plan-note, .reserve-targets .reserve-section-heading > span) {
    color: var(--ink-60);
    font-size: var(--fs-secondary);
  }
  .reserve-demand { padding: 14px; border-color: var(--line); border-radius: 12px; background: var(--surface); }
  .reserve-fields { padding: 0; background: transparent; }
  .reserve-field :deep(.planner-select-trigger), .reserve-field input { min-height: 36px; }
  .reserve-totals { --reserve-line: var(--line); padding: 14px; gap: 12px; }
  .reserve-training-summary > div { padding: 8px 4px; text-align: center; }
  .reserve-training-summary dd:not(.reserve-stats-note) { font-size: 20px; }
  .reserve-training-table .reserve-tag { padding: 0; border-radius: 0; background: transparent; }
  .reserve-training-table .reserve-tags { column-gap: 8px; }
  .reserve-workspace .reserve-add-target {
    width: auto;
    height: 36px;
    margin-top: 0;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--theme-accent-text, var(--accent-strong));
    font-size: 14px;
  }
}
@media (hover: hover) { .reserve-workspace button:hover:not(:disabled) { border-color: var(--accent); } }
</style>
