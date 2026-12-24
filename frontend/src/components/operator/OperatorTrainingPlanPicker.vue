<template>
  <div v-if="activePlan || !externalActions" class="plan-heading" :class="{ 'external-actions': externalActions }">
    <div class="plan-identity">
      <div v-if="activePlan" ref="planSwitcher" class="plan-switcher" @focusout="onSwitcherFocusout">
        <h2 class="plan-title"><button ref="switcherTrigger" type="button" class="plan-title-trigger" :title="activePlan.name" :disabled="disabled" aria-haspopup="menu" :aria-expanded="switcherOpen" aria-controls="plan-switcher-menu" @click="toggleSwitcher" @contextmenu.prevent="openSwitcher()" @keydown.down.prevent="openSwitcher(true)" @keydown.esc.prevent="closeSwitcher"><span>{{ activePlan.name }}</span><ChevronDown :size="18" :class="{ open: switcherOpen }" aria-hidden="true" /></button></h2>
        <div v-if="switcherOpen" id="plan-switcher-menu" ref="switcherMenu" class="plan-switcher-menu" role="menu" aria-label="养成清单" @keydown="onSwitcherKeydown">
          <button v-for="plan in plans" :key="plan.id" type="button" role="menuitemradio" :aria-checked="plan.id === activePlan.id" :class="{ active: plan.id === activePlan.id }" @pointerdown.prevent @click="selectPlan(plan.id)"><span class="plan-switcher-check"><Check v-if="plan.id === activePlan.id" :size="14" aria-hidden="true" /></span><span class="plan-switcher-name">{{ plan.name }}</span><PlannerPlanStatus class="plan-switcher-status" :plan="plan" :has-members="Boolean(trainingPlanMemberIds(plan, favoriteIds).size)" /></button>
          <template v-if="externalActions">
            <div class="plan-switcher-divider" role="separator"></div>
            <button type="button" role="menuitem" class="plan-switcher-action" :disabled="disabled" aria-haspopup="dialog" @pointerdown.prevent @click="openEditorFromHeading(true)"><span class="plan-switcher-check"><Plus :size="15" aria-hidden="true" /></span><span>新建清单</span></button>
            <button type="button" role="menuitem" class="plan-switcher-action" :disabled="disabled" aria-haspopup="dialog" @pointerdown.prevent @click="openEditorFromHeading(false)"><span class="plan-switcher-check"><Pencil :size="15" aria-hidden="true" /></span><span>管理当前清单</span></button>
          </template>
        </div>
      </div>
      <h2 v-else-if="!externalActions" class="plan-title plan-title-empty">还没有养成清单</h2>
      <div v-if="!externalActions" class="plan-heading-actions plan-management-actions">
        <button type="button" class="plan-text-action" :disabled="disabled" aria-haspopup="dialog" @click="openEditor(true)"><Plus :size="16" aria-hidden="true" />新建清单</button>
        <button v-if="activePlan" type="button" class="plan-text-action" :disabled="disabled" aria-label="管理清单" aria-haspopup="dialog" @click="openEditor(false)"><Pencil :size="15" aria-hidden="true" />管理清单</button>
      </div>
    </div>
    <div v-if="!externalActions" class="plan-heading-actions">
      <button v-if="activePlan" type="button" class="plan-member-add touch-target" :disabled="disabled" aria-haspopup="dialog" @click="openMemberPicker"><Users :size="16" aria-hidden="true" />添加密探</button>
      <slot name="actions" />
    </div>
  </div>
  <dialog ref="dialog" class="plan-dialog plan-editor" :class="{ 'is-start-only': editingStartOnly, 'is-split': !addingMembers && !editingStartOnly }" aria-labelledby="plan-editor-title" @close="resetTransientState" @cancel.prevent="requestEditorClose" v-on="backdropClose">
    <form class="plan-dialog-shell" :class="{ 'is-adding': addingMembers }" @submit.prevent="save">
      <header class="plan-dialog-head">
        <div class="plan-dialog-identity">
          <span class="plan-dialog-mark" aria-hidden="true"><Users :size="17" /></span>
          <div><h3 id="plan-editor-title">{{ editingStartOnly ? '改开始日期' : addingMembers ? '添加密探' : creating ? '新建养成清单' : '管理养成清单' }}</h3></div>
        </div>
        <div class="plan-dialog-head-actions"><button type="button" class="plan-dialog-close" aria-label="关闭" title="关闭" @click="requestEditorClose"><X :size="19" aria-hidden="true" /></button></div>
      </header>

      <div class="plan-dialog-body">
        <div v-if="!addingMembers" class="plan-settings-fields">
        <fieldset v-if="favoriteSourceOffered || (!creating && !addingMembers && !editingStartOnly && editingFavorites)" class="plan-field plan-source-choice">
          <legend class="plan-field-title">清单来源</legend>
          <div v-if="favoriteSourceOffered" class="plan-source-options">
            <label :class="{ selected: planSourceMode === 'custom' }"><input ref="sourceFirstInput" v-model="planSourceMode" name="plan-source" type="radio" value="custom" aria-describedby="plan-source-help" @change="applyPlanSourceMode" />空白清单</label>
            <label :class="{ selected: planSourceMode === 'favorites' }"><input v-model="planSourceMode" name="plan-source" type="radio" value="favorites" aria-describedby="plan-source-help" @change="applyPlanSourceMode" />跟随特别关注</label>
          </div>
          <small v-if="favoriteSourceOffered" id="plan-source-help" class="plan-source-help">{{ planSourceMode === 'custom' ? '自行命名并挑选成员' : `预选 ${validFavoriteIds.length} 位，以后随关注名单更新` }}</small>
          <p v-else class="plan-source-fixed"><b>根据特别关注</b><small>动态跟随特别关注名单</small></p>
        </fieldset>

        <label v-if="!addingMembers && !editingStartOnly" class="plan-field plan-name-field" for="plan-name-input">
          <span class="plan-field-title">清单名称</span>
          <span class="plan-name-control"><PenLine :size="15" aria-hidden="true" /><input id="plan-name-input" ref="nameInput" v-model="name" maxlength="40" required placeholder="例如：主队培养" :aria-describedby="!name.trim() ? 'plan-name-hint' : undefined" :readonly="editingFavorites" /></span>
        </label>

        <fieldset v-if="canSetStart" ref="startFields" class="plan-field plan-start">
          <legend class="plan-field-title">开始方式</legend>
          <div class="plan-start-options">
            <label><input v-model="startMode" name="plan-start" type="radio" value="active" />立即开始</label>
            <label><input v-model="startMode" name="plan-start" type="radio" value="scheduled" />暂不开始</label>
            <label><input v-model="startMode" name="plan-start" type="radio" value="dated" />指定日期</label>
            <div v-if="startMode === 'dated'" class="plan-start-date">
              <span :class="{ 'is-placeholder': !startDate }" aria-hidden="true">{{ startDate || '选择日期' }}</span>
              <input v-model="startDate" type="date" max="9999-12-31" aria-label="计划开始日期" :min="minStartDate" required />
            </div>
          </div>
        </fieldset>
        <p v-if="editingStartOnly && error" class="plan-picker-error" role="alert">{{ error }}</p>
        </div>

        <div v-if="!editingStartOnly" class="plan-people">
        <p v-if="reserveDemand" class="plan-picker-help">带入目标 Lv{{ reserveDemand.target.level }} · 修为 {{ reserveDemand.target.elite }}，请选 {{ reserveDemand.attribute }}属性 · {{ reserveDemand.profession }}密探。<small v-if="creating && activePlan?.source === 'favorites'">特别关注使用全局养成目标；创建自定义清单可保留这组单独的目标。</small></p>
        <p v-if="addingMembers" class="plan-picker-help">添加到「{{ name }}」<small>不会改变特别关注或养成状态</small></p>
        <div class="plan-toolbar">
          <label class="plan-search" for="plan-search-input"><Search :size="16" aria-hidden="true" /><span class="sr-only">搜索密探名称、拼音或首字母</span><input id="plan-search-input" ref="searchInput" v-model="search" type="search" autocomplete="off" placeholder="搜索名称 / 拼音" /></label>
          <button type="button" class="plan-filter-toggle" :class="{ on: filtersOpen }" :aria-expanded="filtersOpen" aria-controls="plan-advanced-filters" @click="filtersOpen = !filtersOpen"><SlidersHorizontal :size="15" aria-hidden="true" />筛选<span v-if="advancedFilterCount">{{ advancedFilterCount }}</span></button>
        </div>

        <div class="plan-selection-tabs" role="group" aria-label="按成员与养成状态筛选">
          <button v-for="option in selectionOptions" :key="option.value" type="button" :class="{ on: selectionFilter === option.value }" :aria-pressed="selectionFilter === option.value" @click="setSelectionFilter(option.value)">{{ option.label }}<span>{{ selectionCount(option.value) }}</span></button>
        </div>

        <section v-if="filtersOpen" id="plan-advanced-filters" class="plan-filters" aria-label="品质、属性与职业筛选">
          <div class="plan-filter-head"><span>精细筛选</span><button v-if="hasAdvancedFilters" type="button" class="plan-filter-reset" @click="resetAdvancedFilters">清除</button></div>
          <div class="plan-filter-row"><span class="plan-filter-label">品质</span><div class="plan-filter-options" role="group" aria-label="按品质筛选"><button v-for="option in rarityOptions" :key="option.value" type="button" class="rarity-option" :class="[option.value === 'all' ? '' : 'rarity-r' + option.value, { on: rarityFilter === option.value }]" :aria-pressed="rarityFilter === option.value" @click="rarityFilter = option.value">{{ option.label }}</button></div></div>
          <div class="plan-filter-row"><span class="plan-filter-label">属性</span><div class="plan-filter-options" role="group" aria-label="按属性筛选"><button v-for="option in profOptions" :key="option" type="button" :class="{ on: profFilter === option }" :aria-pressed="profFilter === option" @click="profFilter = option">{{ option === 'all' ? '全部' : option }}</button></div></div>
          <div class="plan-filter-row"><span class="plan-filter-label">职业</span><div class="plan-filter-options" role="group" aria-label="按职业筛选"><button v-for="option in subProfOptions" :key="option" type="button" :class="{ on: subProfFilter === option }" :aria-pressed="subProfFilter === option" @click="subProfFilter = option">{{ option === 'all' ? '全部' : option }}</button></div></div>
        </section>

        <div class="plan-roster-meta">
          <p v-if="invalidSelectedCount" class="plan-picker-invalid">保存时将清理 {{ invalidSelectedCount }} 位已失效密探</p>
        </div>

        <div class="plan-candidates">
          <label v-for="entry in filteredEntries" :key="entry.id" class="plan-candidate" :class="{ selected: selected.has(entry.id), 'is-unpicked': selectionFilter === 'selected' && !selected.has(entry.id) }">
            <input type="checkbox" :checked="selected.has(entry.id)" :disabled="addingMembers && memberIds.has(entry.id)" :aria-label="addingMembers && memberIds.has(entry.id) ? (entry.name || entry.id) + '，已在清单中' : undefined" @change="toggle(entry.id)" />
            <span class="plan-candidate-avatar">
              <OperatorAvatar batch :operator-id="entry.id" :avatar="entry.avatar || ''" :name="entry.name || entry.id" :rarity="Number(entry.rarity) || 3" />
              <img v-if="profIcon(entry.prof)" class="plan-candidate-prof" :src="profIcon(entry.prof)" alt="" aria-hidden="true" />
            </span>
            <span class="plan-candidate-copy">
              <span class="plan-candidate-name" :class="{ 'is-three-plus': candidateNameLength(entry) >= 3 }">
                <span v-if="ownedIds.has(entry.id) || favoriteIds.has(entry.id)" class="plan-candidate-status-mark" :class="['is-' + (ownedIds.has(entry.id) ? growthStatus(entry) : 'unowned'), { 'is-favorite': favoriteIds.has(entry.id) }]" role="img" :aria-label="candidateStatusLabel(entry)" :title="candidateStatusLabel(entry)"><Star v-if="favoriteIds.has(entry.id)" :size="10" fill="currentColor" aria-hidden="true" /></span>
                <b>{{ entry.name || entry.id }}</b>
                <span v-if="favoriteIds.has(entry.id)" class="plan-candidate-favorite" role="img" aria-label="特别关注" title="特别关注"><Star :size="11" fill="currentColor" aria-hidden="true" /></span>
              </span>
              <span class="plan-candidate-labels">
                <span class="plan-candidate-label profession">{{ professionLabel(entry) }}</span>
                <span v-if="ownedIds.has(entry.id)" class="plan-candidate-label status" :class="'is-' + growthStatus(entry)">{{ growthStatusLabel(entry) }}</span>
                <small v-if="unreleasedIds.has(entry.id)" class="plan-candidate-release">{{ game }}未上线</small>
              </span>
            </span>
            <Check v-if="selected.has(entry.id)" class="plan-selected-check" :size="12" aria-hidden="true" />
          </label>
          <p v-if="!filteredEntries.length">{{ selectionFilter === 'growing' ? '当前筛选下没有已拥有的养成中密探。' : '当前筛选下没有密探' }}</p>
        </div>
        <p v-if="error" class="plan-picker-error" role="alert">{{ error }}</p>
        </div>
      </div>

      <footer class="plan-dialog-actions" :class="{ 'is-managing': !editingStartOnly && !creating && !addingMembers }">
        <button v-if="!editingStartOnly && !creating && !addingMembers && activePlan" type="button" class="plan-inline-delete" :disabled="disabled" @click="openDelete"><Trash2 :size="15" aria-hidden="true" />删除清单</button>
        <p v-if="!editingStartOnly" aria-live="polite"><strong>{{ addingMembers ? addedMemberCount : validSelectedCount }}</strong> {{ addingMembers ? '位新增' : '位已选' }}<span v-if="!addingMembers && !name.trim()" id="plan-name-hint" class="plan-name-hint">请填写清单名称</span><span v-if="editingFavorites && !addingMembers">· 移出不会取消特别关注</span></p>
        <div><button type="button" class="plan-cancel" @click="requestEditorClose">取消</button><button type="submit" :disabled="disabled || invalidStartDate || (!editingStartOnly && (!name.trim() || (addingMembers && !addedMemberCount)))">{{ editingStartOnly ? '保存' : addingMembers ? `添加 ${addedMemberCount} 位密探` : creating ? '创建清单' : '保存更改' }}</button></div>
      </footer>
    </form>
  </dialog>
  <dialog ref="deleteDialog" class="plan-dialog plan-discard-dialog plan-delete-dialog" :aria-labelledby="deleteTitleId" @cancel.prevent="deleteDialog.close()">
    <h3 :id="deleteTitleId">删除「{{ activePlan?.name }}」？</h3>
    <p>{{ activePlan?.source === 'favorites' ? '删除养成清单不会取消特别关注。' : '养成清单及其单独保存的目标将被删除。' }}删除后可在页面提示中撤销。</p>
    <p v-if="error" class="plan-picker-error" role="alert">{{ error }}</p>
    <div class="plan-discard-actions">
      <button type="button" class="plan-cancel" autofocus @click="deleteDialog.close()">取消</button>
      <button type="button" class="plan-delete-danger" :disabled="disabled" @click="confirmDelete">删除清单</button>
    </div>
  </dialog>
  <dialog ref="discardDialog" class="plan-dialog plan-discard-dialog" :aria-labelledby="discardTitleId">
    <h3 :id="discardTitleId">放弃未保存修改？</h3>
    <p>关闭后，本次未保存的修改将丢失。</p>
    <div class="plan-discard-actions">
      <button type="button" class="plan-cancel" autofocus @click="discardDialog.close()">继续编辑</button>
      <button type="button" class="plan-discard-confirm" @click="discardDialog.close('discard')">放弃修改</button>
    </div>
  </dialog>
</template>

<script setup>
import { isMovieOperator, matchesOperatorQuality } from "../../utils/operatorForms.js";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { Check, ChevronDown, Pencil, PenLine, Plus, Search, SlidersHorizontal, Star, Trash2, Users, X } from '@lucide/vue'
import OperatorAvatar from './OperatorAvatar.vue'
import PlannerPlanStatus from './PlannerPlanStatus.vue'
import { trainingPlanMemberIds } from '../../data/operatorTrainingPlans.js'
import { AGENT_PROFS } from '../../data/inventory/catalog.js'
import { OPERATOR_RARITY_OPTIONS, subProfList, subProfOptions as deriveSubProfOptions, matchesOperatorSearch, matchesProfSubFilter, isOperatorOwned, tokens } from '../../utils/operatorFilters.js'
import { operatorAnnotationStatus, operatorAnnotationStatusLabel } from '../../utils/operatorAnnotations.js'
import { compareOperatorIdDesc } from '../../utils/operatorAdmin.js'
import { addCalendarDays } from '../../utils/businessDay.js'
const props = defineProps({ externalActions: { type: Boolean, default: false }, plans: { type: Array, default: () => [] }, activePlan: { type: Object, default: null }, memberIds: { type: Object, default: () => new Set() }, favoriteIds: { type: Object, default: () => new Set() }, catalogEntries: { type: Array, default: () => [] }, currentEntries: { type: Array, default: () => [] }, growthStates: { type: Object, default: () => ({}) }, accountId: String, game: String, disabled: Boolean, error: String, canEditStart: Boolean, today: String })
const emit = defineEmits(['select', 'save', 'save-start', 'remove'])
const dialog = ref(null)
const startFields = ref(null)
const editingStartOnly = ref(false)
const planSwitcher = ref(null)
const switcherTrigger = ref(null)
const switcherMenu = ref(null)
const nameInput = ref(null)
const searchInput = ref(null)
const sourceFirstInput = ref(null)
const deleteDialog = ref(null)
const deleteTitleId = useId()
const creating = ref(false)
const addingMembers = ref(false)
const reserveDemand = ref(null)
const name = ref('')
const search = ref('')
const rarityFilter = ref('all')
const profFilter = ref('all')
const subProfFilter = ref('all')
const selectionFilter = ref('all')
const selected = ref(new Set())
const selectionSnapshot = ref(new Set())
const planSourceMode = ref('custom')
const startMode = ref('active')
const startDate = ref('')
const canSetStart = computed(() => !addingMembers.value && (creating.value || props.canEditStart))
const minStartDate = computed(() => !creating.value && startDate.value === props.activePlan?.startDate
  ? startDate.value : addCalendarDays(props.today, 1))
const invalidStartDate = computed(() => canSetStart.value && startMode.value === 'dated' &&
  (!startDate.value || startDate.value < minStartDate.value))
const favoriteSourceOffered = ref(false)
const filtersOpen = ref(false)
const discardDialog = ref(null)
const discardTitleId = useId()
let editorSession = 0
const draftFields = () => JSON.stringify([name.value, planSourceMode.value, startMode.value, startDate.value, [...selected.value].sort()])
let initialDraft = ''
const backdropClose = useBackdropClose(() => dialog.value.close(), {
  dirty: () => draftFields() !== initialDraft,
  busy: () => !dialog.value?.open || props.disabled || deleteDialog.value?.open,
  confirmDiscard: confirmPlanDiscard,
})
const switcherOpen = ref(false)
const selectionOptions = [{ value: 'all', label: '全部' }, { value: 'growing', label: '养成中' }, { value: 'selected', label: '已选' }, { value: 'unselected', label: '未选' }]
const PROF_ICON_FILES = Object.freeze({ 阳: 'yang.webp', 阴: 'yin.webp', 火: 'fire.webp', 风: 'wind.webp', 水: 'water.webp', 地: 'earth.webp', 混沌: 'chaos.webp' })
const catalogIds = computed(() => new Set(props.catalogEntries.map(entry => entry.id).filter(Boolean)))
const candidateEntries = computed(() => props.catalogEntries.filter(entry =>
  !isMovieOperator(entry) || (!creating.value && (props.memberIds.has(entry.id) || selected.value.has(entry.id)))
))
const candidateIds = computed(() => new Set(candidateEntries.value.map(entry => entry.id).filter(Boolean)))
const unreleasedIds = computed(() => new Set(props.game
  ? candidateEntries.value.filter(entry => entry.games?.length && !entry.games.includes(props.game)).map(entry => entry.id)
  : []))
const validFavoriteIds = computed(() => [...props.favoriteIds].filter(id => candidateIds.value.has(id)))
const ownedEntries = computed(() => props.currentEntries.filter(isOperatorOwned))
const ownedIds = computed(() => new Set(ownedEntries.value.map(entry => entry.id)))
const growingIds = computed(() => new Set(ownedEntries.value.filter(entry => candidateIds.value.has(entry.id) && growthStatus(entry) === 'growing').map(entry => entry.id)))
const validSelectedCount = computed(() => [...selected.value].filter(id => catalogIds.value.has(id)).length)
const addedMemberCount = computed(() => [...selected.value].filter(id => catalogIds.value.has(id) && !props.memberIds.has(id)).length)
const invalidSelectedCount = computed(() => selected.value.size - validSelectedCount.value)
const editingFavorites = computed(() => (!creating.value && props.activePlan?.source === 'favorites') || (favoriteSourceOffered.value && planSourceMode.value === 'favorites'))
const hasAdvancedFilters = computed(() => rarityFilter.value !== 'all' || profFilter.value !== 'all' || subProfFilter.value !== 'all')
const advancedFilterCount = computed(() => Number(rarityFilter.value !== 'all') + Number(profFilter.value !== 'all') + Number(subProfFilter.value !== 'all'))
const rarityOptions = computed(() => candidateEntries.value.some(isMovieOperator)
  ? OPERATOR_RARITY_OPTIONS : OPERATOR_RARITY_OPTIONS.filter(option => option.value !== 'movie'))
const profOptions = computed(() => {
  const present = new Set(candidateEntries.value.flatMap(entry => tokens(entry.prof)))
  return ['all', ...AGENT_PROFS, ...[...present].filter(prof => !AGENT_PROFS.includes(prof))]
})
const subProfOptions = computed(() => ['all', ...deriveSubProfOptions(candidateEntries.value)])
function selectionCount(value) {
  if (value === 'growing') return growingIds.value.size
  if (value === 'selected') return validSelectedCount.value
  if (value === 'unselected') return Math.max(0, candidateEntries.value.length - validSelectedCount.value)
  return candidateEntries.value.length
}
async function openSwitcher(focusMenu = false) {
  if (props.disabled) return
  switcherOpen.value = true
  if (!focusMenu) return
  await nextTick()
  const items = [...(switcherMenu.value?.querySelectorAll('[role^="menuitem"]') || [])]
  ;(items.find(item => item.getAttribute('aria-checked') === 'true') || items[0])?.focus()
}
function closeSwitcher(restoreFocus = false) {
  switcherOpen.value = false
  if (restoreFocus) nextTick(() => switcherTrigger.value?.focus())
}
function toggleSwitcher() { switcherOpen.value ? closeSwitcher() : openSwitcher(false) }
function selectPlan(id) {
  if (id !== props.activePlan?.id) emit('select', id)
  closeSwitcher(true)
}
function onSwitcherKeydown(event) {
  const items = [...(switcherMenu.value?.querySelectorAll('[role^="menuitem"]') || [])]
  const current = items.indexOf(document.activeElement)
  if (event.key === 'Escape') { event.preventDefault(); closeSwitcher(true); return }
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key) || !items.length) return
  event.preventDefault()
  const index = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1 : event.key === 'ArrowDown' ? (current + 1 + items.length) % items.length : (current - 1 + items.length) % items.length
  items[index]?.focus()
}
function onSwitcherFocusout() { nextTick(() => { if (!planSwitcher.value?.contains(document.activeElement)) closeSwitcher() }) }
function onDocumentPointerDown(event) { if (switcherOpen.value && !planSwitcher.value?.contains(event.target)) closeSwitcher() }
function profIcon(value) {
  const prof = tokens(Array.isArray(value) ? value[0] : String(value || '').split(/[\/／+＋]/)[0])[0]
  const file = PROF_ICON_FILES[prof]
  return file ? (import.meta.env.BASE_URL || '/') + 'assets/prof-icons/' + file : ''
}
function professionLabel(entry) {
  const values = subProfList(entry)
  return values.length ? values.join('、') : '职业待补'
}
function candidateNameLength(entry) {
  return Array.from(String(entry?.name || entry?.id || '')).length
}
function growthStatus(entry) {
  const growth = entry?.growth && typeof entry.growth === 'object' ? entry.growth : {}
  const raw = props.growthStates?.[entry?.id] || growth.growth_state || growth.growthState || entry?.growth_state || entry?.growthState || 'growing'
  return operatorAnnotationStatus(raw)
}
function growthStatusLabel(entry) {
  return operatorAnnotationStatusLabel(growthStatus(entry))
}
function candidateStatusLabel(entry) {
  return [
    ownedIds.value.has(entry.id) ? '养成状态：' + growthStatusLabel(entry) : '',
    props.favoriteIds.has(entry.id) ? '特别关注' : '',
  ].filter(Boolean).join(' · ')
}
const filteredEntries = computed(() => {
  return candidateEntries.value.filter(entry => {
    if (!matchesOperatorSearch(entry, search.value)) return false
    if (!matchesOperatorQuality(entry, rarityFilter.value)) return false
    if (!matchesProfSubFilter(entry, profFilter.value, subProfFilter.value)) return false
    if (selectionFilter.value === 'growing' && !growingIds.value.has(entry.id)) return false
    if (selectionFilter.value === 'selected' && !selectionSnapshot.value.has(entry.id)) return false
    if (selectionFilter.value === 'unselected' && selectionSnapshot.value.has(entry.id)) return false
    return true
  }).sort((a, b) => {
    if (props.game === '如鸢') {
      const releaseOrder = Number(unreleasedIds.value.has(a.id)) - Number(unreleasedIds.value.has(b.id))
      if (releaseOrder) return releaseOrder
    }
    return compareOperatorIdDesc(a, b)
  })
})
function openEditorFromHeading(isNew) {
  closeSwitcher()
  switcherTrigger.value?.focus({ preventScroll: true })
  return openEditor(isNew)
}
async function openEditor(isNew, { selectNewMembers = false, startOnly = false, demand = null } = {}) {
  if (props.disabled) return
  const openingAccountId = props.accountId
  editingStartOnly.value = startOnly
  creating.value = isNew
  addingMembers.value = selectNewMembers
  reserveDemand.value = demand
  favoriteSourceOffered.value = isNew && !demand && !props.plans.some(plan => plan.source === 'favorites') && validFavoriteIds.value.length > 0
  planSourceMode.value = 'custom'
  name.value = isNew ? '' : props.activePlan?.name || ''
  startDate.value = isNew ? '' : props.activePlan?.startDate || ''
  startMode.value = !isNew && props.activePlan?.status === 'scheduled' ? startDate.value ? 'dated' : 'scheduled' : 'active'
  resetFilters()
  selected.value = isNew ? new Set() : new Set(props.memberIds)
  setSelectionFilter(selectNewMembers ? 'unselected' : 'all')
  filtersOpen.value = Boolean(demand)
  if (demand) {
    profFilter.value = demand.attribute
    subProfFilter.value = demand.profession
  }
  await nextTick()
  if (!dialog.value || props.accountId !== openingAccountId || props.disabled) return
  editorSession++
  initialDraft = draftFields()
  dialog.value.showModal()
  if (startOnly) startFields.value?.querySelector('input:checked')?.focus()
  else if (selectNewMembers || demand) dialog.value.focus({ preventScroll: true })
  else if (favoriteSourceOffered.value) sourceFirstInput.value?.focus()
  else if (editingFavorites.value) searchInput.value?.focus()
  else nameInput.value?.focus()
}
function openMemberPicker() {
  if (!props.activePlan) return
  return openEditor(false, { selectNewMembers: true })
}
function openStartEditor() {
  if (props.canEditStart && props.activePlan?.status === 'scheduled') return openEditor(false, { startOnly: true })
}
function openReservePicker(demand) {
  if (props.activePlan?.source === 'custom') return openEditor(false, { selectNewMembers: true, demand })
  return openEditor(true, { demand })
}
function openDelete() {
  if (!props.disabled && props.activePlan) deleteDialog.value?.showModal()
}
defineExpose({ openEditor, openMemberPicker, openStartEditor, openReservePicker })
function setSelectionFilter(value) {
  selectionFilter.value = value
  selectionSnapshot.value = new Set(selected.value)
}
function toggle(id) { const next = new Set(selected.value); if (next.has(id)) next.delete(id); else next.add(id); selected.value = next }
function resetFilters() { search.value = ''; resetAdvancedFilters() }
function resetAdvancedFilters() { rarityFilter.value = 'all'; profFilter.value = 'all'; subProfFilter.value = 'all' }
function applyPlanSourceMode() {
  const favorites = planSourceMode.value === 'favorites'
  name.value = favorites ? '特别关注' : ''
  selected.value = new Set(favorites ? validFavoriteIds.value : [])
  setSelectionFilter(selectionFilter.value)
}
function save() {
  if (addingMembers.value && !addedMemberCount.value) return
  const id = creating.value ? null : props.activePlan?.id
  if (!creating.value && !id) return
  if (props.disabled || invalidStartDate.value) return
  const start = canSetStart.value ? { status: startMode.value === 'active' ? 'active' : 'scheduled', startDate: startMode.value === 'dated' ? startDate.value : '' } : {}
  if (editingStartOnly.value) {
    if (props.canEditStart) emit('save-start', { id, ...start }, () => dialog.value.close())
    return
  }
  emit('save', { id, name: name.value.trim(), source: editingFavorites.value ? 'favorites' : 'custom', operatorIds: [...selected.value],
    ...(reserveDemand.value ? { reserveTarget: { ...reserveDemand.value.target } } : {}),
    ...start
  }, () => dialog.value.close())
}
function confirmDelete() {
  if (!props.disabled) emit('remove', () => { deleteDialog.value.close(); dialog.value.close() })
}
async function requestEditorClose() {
  if (discardDialog.value?.open) return
  if (draftFields() === initialDraft || await confirmPlanDiscard()) dialog.value?.close()
}
function confirmPlanDiscard() {
  // The confirmation also needs to be in the native dialog top layer.
  const confirmation = discardDialog.value, session = editorSession, account = props.accountId
  confirmation.returnValue = ''
  confirmation.showModal()
  return new Promise(resolve => {
    confirmation.addEventListener('close', () => {
      resolve(confirmation.returnValue === 'discard' && session === editorSession && account === props.accountId)
    }, { once: true })
  })
}
function resetTransientState() { discardDialog.value?.close(); deleteDialog.value?.close(); filtersOpen.value = false }
watch(() => props.accountId, () => { closeSwitcher(); discardDialog.value?.close(); deleteDialog.value?.close(); dialog.value?.close() })
onMounted(() => document.addEventListener('pointerdown', onDocumentPointerDown))
onBeforeUnmount(() => {
  if (discardDialog.value?.open) discardDialog.value.close()
  document.removeEventListener('pointerdown', onDocumentPointerDown)
})
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.plan-title { color: var(--ink); }
.plan-title-trigger { border: 0; border-radius: 8px; background: transparent; color: inherit; }
.plan-title-trigger:hover:not(:disabled) { background: color-mix(in srgb, var(--paper) 62%, transparent); color: var(--ink); }
.plan-title-trigger > svg { color: var(--ink-60); transition: transform 160ms ease; }
.plan-switcher-menu { border: 1px solid var(--line); border-radius: 12px; background: var(--surface); box-shadow: 0 16px 38px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.2); }
.plan-switcher-menu button { border: 0; border-radius: 8px; background: transparent; color: var(--ink-60); }
.plan-switcher-menu button:hover, .plan-switcher-menu button:focus-visible { background: var(--cream); color: var(--ink); }
.plan-switcher-menu button.active { background: color-mix(in srgb, var(--yellow) 24%, var(--surface)); color: var(--theme-strong-text, var(--tea)); }
.plan-switcher-check { color: var(--theme-accent-text, var(--accent-strong)); }
.plan-switcher-divider { height: 1px; margin: 4px 2px; background: var(--line); }
.plan-switcher-action .plan-switcher-check { color: inherit; }
.plan-switcher-name { min-width: 0; overflow-wrap: anywhere; white-space: normal; }
.plan-switcher-status { margin-inline-start: auto; }
.plan-field { display: block; min-width: 0; margin: 0 0 12px; padding: 0; border: 0; }
.plan-field-title { display: block; margin-bottom: 5px; padding: 0; font-size: 13px; font-weight: 800; }
.is-start-only .plan-start { margin-bottom: 0; }
.plan-start-options, .plan-start label { display: flex; align-items: center; gap: 5px; }
.plan-start-options { flex-wrap: wrap; gap: 4px 10px; }
.plan-start label { min-height: var(--control-h-sm); font-size: 13px; white-space: nowrap; }
.plan-start input[type="radio"] { flex: none; margin: 0; }
.plan-start-date { position: relative; width: min(100%, 174px); }
.plan-start-date span { position: absolute; z-index: 1; inset: 0 auto 0 9px; display: flex; align-items: center; color: var(--ink); font: 700 14px var(--font-d); pointer-events: none; }
.plan-start-date span.is-placeholder { color: var(--ink-60); font: 400 14px var(--font-b); }
.plan-start input[type="date"] { box-sizing: border-box; width: 100%; min-width: 0; min-height: var(--control-h); padding: 0 8px; }
.plan-start .plan-start-date:not(:focus-within) input[type="date"] { color: transparent; }
.plan-start-date:not(:focus-within) input::-webkit-datetime-edit { color: transparent; }
.plan-start-date:focus-within span { visibility: hidden; }
.plan-title-empty { color: var(--ink-60); }
.plan-picker-help { color: var(--ink-60); }
.plan-member-add { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.plan-member-add:hover:not(:disabled) { border-color: var(--ink); background: var(--theme-control-bg, var(--ink)); color: var(--on-strong); }
.plan-text-action { border-color: transparent; background: transparent; color: var(--ink-60); }
.plan-text-action:hover:not(:disabled) { background: var(--paper); color: var(--theme-strong-text, var(--tea)); }
button, select, input { color: var(--ink); }
button { border: 1px solid var(--line); border-radius: 9px; background: var(--cream); }
button { cursor: pointer; }
button:hover:not(:disabled) { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
:is(button, summary):focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
:disabled { opacity: .55; cursor: not-allowed; }

.plan-dialog { box-sizing: border-box; border: 1px solid var(--line); border-radius: 18px; background: var(--surface); color: var(--ink); box-shadow: 0 24px 70px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.28); }
.plan-dialog.plan-editor { height: min(720px, calc(100dvh - 32px)); overflow: auto; }
.plan-editor .plan-dialog-shell { height: 100%; }
.plan-dialog::backdrop { background: var(--theme-wash-strong, rgba(73,59,44,.38)); }
.plan-dialog.plan-discard-dialog { width: min(380px, calc(100vw - 32px)); padding: 16px; }
.plan-discard-dialog h3 { margin: 0; font: 900 19px/1.25 var(--font-s); }
.plan-discard-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; }
.plan-discard-actions button { min-height: var(--control-h-lg); padding: 0 12px; border-radius: 8px; cursor: pointer; }
.plan-discard-actions .plan-cancel { border: 1px solid var(--tea); background: var(--theme-control-bg, var(--tea)); color: var(--on-strong); }
.plan-discard-confirm { border: 1px solid var(--line); background: var(--surface); color: var(--theme-danger-text, var(--rouge)); }
.plan-dialog-head { border-bottom: 1px solid var(--line); background: linear-gradient(105deg, color-mix(in srgb, var(--yellow) 18%, var(--surface)), var(--surface) 58%); border-radius: 18px 18px 0 0; }
.plan-dialog-mark { border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--line)); border-radius: 10px; background: var(--cream); color: var(--theme-accent-text, var(--accent-strong)); }
.plan-dialog-kicker { color: var(--ink-60); }
.plan-dialog-close { border: 0; border-radius: 10px; background: transparent; color: var(--ink-60); cursor: pointer; }
.plan-dialog-close:hover { background: var(--theme-wash, rgba(73,59,44,.07)); color: var(--ink); }
.plan-delete-dialog .plan-discard-actions .plan-cancel { border-color: var(--line); background: var(--surface); color: var(--ink); }
.plan-delete-dialog .plan-delete-danger { border-color: var(--rouge); background: var(--rouge); color: var(--on-strong); }

.plan-source-fixed { margin: 0; padding: 8px 9px; border-radius: 9px; background: var(--cream); }
.plan-source-options { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 3px; padding: 3px; border: 1px solid var(--line); border-radius: 9px; background: var(--cream); }
.plan-source-choice label { position: relative; display: flex; justify-content: center; align-items: center; min-width: 0; min-height: var(--control-h-sm); padding: 4px 6px; border: 1px solid transparent; border-radius: 6px; font-size: 13px; font-weight: 700; text-align: center; cursor: pointer; }
.plan-source-choice label.selected { border-color: var(--accent); background: color-mix(in srgb, var(--yellow) 26%, var(--surface)); }
.plan-source-choice label:has(input:focus-visible) { outline: 2px solid var(--theme-focus); }
.plan-source-choice input { position: absolute; opacity: 0; }
.plan-source-choice small { display: block; margin-top: 4px; color: var(--ink-60); font-size: 12px; }

.plan-name-control > svg { color: var(--theme-strong-text, var(--tea)); pointer-events: none; }
.plan-name-control input { border: 1.5px solid color-mix(in srgb, var(--tea) 48%, var(--line)); border-radius: 9px; background: var(--surface); box-shadow: inset 0 1px 2px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.06); }
.plan-name-control input:hover:not([readonly]) { border-color: var(--tea); }
.plan-name-control input[readonly] { border-color: var(--line); background: color-mix(in srgb, var(--paper) 70%, var(--surface)); color: var(--theme-strong-text, var(--tea)); }
.plan-name-control input::placeholder { font-weight: 400; }
.plan-inline-delete { border-color: transparent; background: transparent; color: var(--theme-danger-text, var(--rouge)); white-space: nowrap; }
.plan-inline-delete:hover:not(:disabled) { border-color: var(--rouge); background: color-mix(in srgb, var(--rouge) 6%, var(--surface)); color: var(--theme-danger-text, var(--rouge)); }
.plan-search > svg { color: var(--ink-60); pointer-events: none; }
.plan-picker-help small { color: var(--ink-60); }
.plan-filter-toggle { background: var(--surface); color: var(--ink-60); white-space: nowrap; min-width: max-content; }
.plan-filter-toggle svg, .plan-filter-toggle > span { flex: none; }
.plan-search input::-webkit-search-cancel-button { display: none; }
.plan-dialog:focus { outline: none; }
.plan-dialog.is-start-only { width: min(476px, calc(100vw - 32px)); height: fit-content; }
.plan-dialog.is-start-only .plan-dialog-shell { height: auto; }
.plan-dialog.is-start-only .plan-dialog-actions { justify-content: flex-end; }
.plan-dialog-actions.is-managing > p { margin-inline-end: auto; }
@media (max-width: 767px) {
  .plan-start-date input { font-size: 16px; }
  .plan-filter-toggle { width: auto; }
  .plan-filters { max-height: min(158px, 24dvh); overflow-y: auto; overscroll-behavior: contain; }
  .plan-filter-row:nth-of-type(3) .plan-filter-options { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .plan-filter-row:nth-of-type(3) .plan-filter-options button { padding-inline: 3px; white-space: nowrap; }
  .plan-dialog-actions.is-managing { flex-wrap: wrap; gap: 4px 8px; }
  .plan-dialog-actions.is-managing > p { order: -1; flex-basis: 100%; }
}
.plan-filter-toggle.on { border-color: var(--accent); color: var(--ink); }
.plan-filter-toggle > span { border-radius: 999px; background: var(--yellow); color: var(--ink); }

.plan-selection-tabs { border: 1px solid color-mix(in srgb, var(--line) 75%, transparent); border-radius: 10px; background: color-mix(in srgb, var(--paper) 54%, var(--surface)); }
.plan-selection-tabs button { border: 0; background: transparent; color: var(--ink-60); }
.plan-selection-tabs button.on { background: var(--surface); color: var(--theme-strong-text, var(--tea)); box-shadow: 0 1px 4px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.09); }
.plan-selection-tabs button span { color: var(--theme-accent-text, var(--accent-strong)); }

.plan-filters { border: 1px solid var(--line); border-radius: 11px; background: color-mix(in srgb, var(--cream) 65%, var(--surface)); }
.plan-filter-head { color: var(--theme-strong-text, var(--tea)); }
.plan-filter-reset { border: 0; background: transparent; color: var(--ink-60); }
.plan-filter-label { color: var(--theme-strong-text, var(--tea)); }
.plan-filter-options button { border: 0; border-radius: 999px; background: var(--theme-wash, rgba(73,59,44,.06)); color: var(--ink-60); }
.plan-filter-options button.on { background: var(--yellow); color: var(--ink); }
.plan-filter-options .rarity-option.rarity-r3.on { background: color-mix(in srgb, var(--theme-info-bg, #99b5cf) 34%, var(--surface)); color: var(--theme-info-text, #47647d); }
.plan-filter-options .rarity-option.rarity-r4.on { background: color-mix(in srgb, var(--theme-purple-bg, #8672b2) 25%, var(--surface)); color: var(--theme-purple-text, #62508b); }
.plan-filter-options .rarity-option.rarity-r5.on { background: color-mix(in srgb, var(--yellow) 62%, var(--surface)); color: var(--theme-accent-text, var(--accent-strong)); }

.plan-roster-meta { color: var(--ink-60); }
.plan-roster-meta strong { color: var(--theme-accent-text, var(--accent-strong)); }
.plan-picker-invalid { color: var(--theme-danger-text, var(--rouge)); }
.plan-picker-error { border-radius: 8px; background: color-mix(in srgb, var(--rouge) 7%, var(--surface)); color: var(--theme-danger-text, var(--rouge)); }
.plan-candidates > p { color: var(--ink-60); }
.plan-candidate { border: 1px solid var(--line); border-radius: 10px; background: var(--surface); cursor: pointer; }
.plan-candidate:hover { border-color: color-mix(in srgb, var(--accent) 60%, var(--line)); background: var(--cream); }
.plan-candidate:focus-within { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
.plan-candidate.selected { border-color: color-mix(in srgb, var(--accent) 58%, var(--line)); background: color-mix(in srgb, var(--yellow) 16%, var(--surface)); }
.plan-candidate.is-unpicked .plan-candidate-avatar,
.plan-candidate.is-unpicked .plan-candidate-copy { opacity: .5; }
.plan-candidate-prof { filter: drop-shadow(0 1px 1px rgba(73,59,44,.22)); }
.plan-candidate-favorite { color: var(--theme-accent-text, var(--accent)); }
.plan-candidate-label { border: 1px solid var(--line); border-radius: 999px; color: var(--ink-60); }
.plan-candidate-release { color: var(--ink-60); font-size: 11px; font-weight: 400; line-height: 1.2; white-space: nowrap; }
.plan-candidate-label.profession { background: var(--paper); }
.plan-candidate-label.status.is-growing { border-color: var(--theme-success-line, rgba(111,159,118,.45)); background: var(--theme-success-bg, #bfdcc0); color: var(--theme-success-text, #315f38); }
.plan-candidate-label.status.is-graduated { border-color: color-mix(in srgb, var(--accent) 35%, var(--line)); background: color-mix(in srgb, var(--yellow) 35%, var(--surface)); color: var(--theme-accent-text, var(--accent-strong)); }
.plan-candidate-label.status.is-inactive { background: color-mix(in srgb, var(--paper) 62%, var(--surface)); color: var(--ink-60); }
:deep(.plan-candidate .operator-avatar) { border-radius: 8px; }
:deep(.plan-candidate .operator-avatar img) { border-radius: 6px; }

.plan-dialog-actions { border-top: 1px solid var(--line); background: var(--surface); border-radius: 0 0 18px 18px; }
.plan-dialog-actions > p { color: var(--ink-60); }
.plan-dialog-actions > p strong { color: var(--theme-accent-text, var(--accent-strong)); }
.plan-dialog-actions .plan-cancel { border-color: transparent; background: transparent; color: var(--ink-60); }
.plan-dialog-actions button[type=submit] { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
@media (max-width: 560px) {
  .plan-dialog { border-radius: 15px; }
  .plan-dialog-head { border-radius: 15px 15px 0 0; }
  .plan-candidate { border-color: transparent; background: transparent; }
  .plan-candidate:hover { background: color-mix(in srgb, var(--cream) 72%, transparent); }
  .plan-candidate.selected { border-color: color-mix(in srgb, var(--accent) 48%, var(--line)); background: color-mix(in srgb, var(--yellow) 18%, var(--surface)); }
  .plan-candidate-status-mark:not(.is-favorite)::before { border-radius: 50%; content: ''; }
  .plan-candidate-status-mark.is-growing:not(.is-favorite)::before { border: 1px solid var(--theme-success-line, #56805d); background: var(--theme-success-bg, #6f9f76); }
  .plan-candidate-status-mark.is-graduated:not(.is-favorite)::before { border: 1px solid var(--accent-strong); background: var(--accent); }
  .plan-candidate-status-mark.is-inactive:not(.is-favorite)::before { border: 1px solid var(--ink-60); background: var(--ink-35); }
  .plan-candidate-status-mark.is-favorite.is-growing { color: var(--theme-success-text, #56805d); }
  .plan-candidate-status-mark.is-favorite.is-graduated { color: var(--theme-accent-text, var(--accent)); }
  .plan-candidate-status-mark.is-favorite.is-inactive { color: var(--ink-60); }
  .plan-selected-check { border-radius: 50%; background: var(--tea); color: var(--on-strong); }
  .plan-dialog-actions { border-radius: 0 0 15px 15px; }
}
</style>
<style scoped src="./operatorTrainingPlanPickerDesktop.css"></style>
<style scoped src="./operatorTrainingPlanPickerMobile.css"></style>
