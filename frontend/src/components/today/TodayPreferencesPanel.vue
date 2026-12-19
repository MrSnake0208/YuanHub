<template>
  <Teleport to="body">
    <div v-if="open" class="modal-mask today-preferences-mask" v-on="backdropClose">
      <section ref="panel" class="today-preferences" role="dialog" aria-modal="true" aria-labelledby="today-preferences-title" :aria-describedby="preferences.owner.value ? 'today-preferences-note' : undefined" tabindex="-1">
        <header class="preferences-heading">
          <h2 id="today-preferences-title">自定义今日一览</h2>
          <button type="button" class="touch-target" aria-label="关闭首页设置" :disabled="preferences.anySaving.value || confirming" @click="close"><X :size="20" aria-hidden="true" /></button>
        </header>
        <p v-if="preferences.owner.value" id="today-preferences-note">可拖动或用按钮调整顺序。隐藏不会删除数据，其他模块的两端设置分别保存。</p>
        <div v-if="preferences.owner.value" class="preferences-modes" role="group" aria-label="编辑哪一端的首页设置">
          <button v-for="mode in modes" :key="mode.id" type="button" :aria-pressed="selected === mode.id" :disabled="dragging" @click="selected = mode.id">{{ mode.label }}<span v-if="preferences.dirty(mode.id)" class="preferences-draft"> · 未保存</span></button>
        </div>
        <div class="preferences-body">
          <TodayCardLoading :loading="state.loading" :has-snapshot="!!state.snapshot" :rows="state.error ? 0 : 4" :label="`正在读取${TODAY_LAYOUT_LABELS[selected]}的设置…`" />
          <div v-if="state.error" class="preferences-error" role="alert">
            <p>{{ state.error }}</p>
            <button type="button" :disabled="state.loading || state.saving" @click="preferences.load(selected)">重试读取</button>
          </div>
          <fieldset class="preferences-modules">
            <legend class="sr-only">首页模块显示与顺序</legend>
            <div class="preferences-groups">
              <div v-for="{ label, ids, column } in groups" v-show="column == null || state.snapshot" :key="label" class="preferences-group" :class="{ 'is-fixed': column == null }">
                <h3>{{ label }}</h3>
                <ul class="preferences-list" :data-column="column">
                  <li v-for="(id, index) in ids" v-show="id === gettingStartedId || state.snapshot" :key="id" class="preferences-module" :data-module-id="id"
                    :class="{ 'is-hidden': !draftShown(id), 'is-blocked': moduleBlocked(id) }">
                    <span v-if="column != null" class="preferences-handle touch-target" aria-hidden="true"><GripVertical :size="18" /></span>
                    <label class="preferences-module-label">
                      <component :is="icons[id]" :size="21" aria-hidden="true" />
                      <span class="preferences-module-copy"><strong>{{ modules[id].label }}</strong><small>{{ modules[id].description }}</small></span>
                      <input type="checkbox" role="switch" :aria-label="'显示' + modules[id].label" :checked="draftShown(id)"
                        :disabled="moduleBlocked(id) || dragging" @change="setShown(id, $event.target.checked)" />
                    </label>
                    <div v-if="column != null" class="preferences-actions">
                      <button type="button" class="touch-target" data-move="up" :title="'上移' + modules[id].label" :aria-label="'上移' + modules[id].label"
                        :disabled="blocked || index === 0 || dragging" @click="moveWithButton(column, index, column, index - 1, $event)"><ArrowUp :size="16" aria-hidden="true" /></button>
                      <button type="button" class="touch-target" data-move="down" :title="'下移' + modules[id].label" :aria-label="'下移' + modules[id].label"
                        :disabled="blocked || index === ids.length - 1 || dragging" @click="moveWithButton(column, index, column, index + 1, $event)"><ArrowDown :size="16" aria-hidden="true" /></button>
                      <button v-if="selected === 'desktop'" type="button" class="touch-target" data-move="across" :aria-label="'将' + modules[id].label + '移到' + columnLabels[1 - column]"
                        :disabled="blocked || dragging" @click="moveWithButton(column, index, 1 - column, state.draftColumns[1 - column].length, $event)">移到{{ columnLabels[1 - column] }}</button>
                    </div>
                  </li>
                </ul>
              </div>
            </div>
          </fieldset>
        </div>
        <p class="sr-only" aria-live="polite">{{ orderNotice }}</p>
        <footer v-if="preferences.owner.value" class="preferences-footer">
          <button type="button" :disabled="blocked || dragging" @click="reset">恢复默认</button>
          <button type="button" class="preferences-save" :class="{ 'is-busy': state.saving }" :aria-label="saveLabel" :aria-busy="state.saving" :disabled="blocked || dragging || !preferences.dirty(selected)" @click="preferences.save(selected)">
            <span class="btn-label">{{ saveLabel }}</span><Loader2 v-if="state.saving" class="btn-spinner" :size="16" aria-hidden="true" />
          </button>
          <div v-if="state.saveError" class="preferences-error today-card-feedback preferences-feedback" role="alert">
            <p>{{ state.saveError }}</p>
            <button type="button" :disabled="state.loading || state.saving || confirming" @click="reloadLatest">读取最新设置</button>
          </div>
          <p :class="state.notice ? 'today-card-feedback preferences-feedback' : 'sr-only'" role="status">{{ state.saving ? '正在保存并同步设置…' : state.notice }}</p>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { computed, inject, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { matchedRouteKey, onBeforeRouteLeave } from 'vue-router'
import { ArrowDown, ArrowUp, BellRing, CalendarDays, ChartNoAxesColumnIncreasing, Coins, Gift, GripVertical, ListChecks, ListStart, Loader2, NotebookPen, Ticket, UsersRound, X } from '@lucide/vue'
import Sortable from 'sortablejs'
import { TODAY_FIXED_MODULES, TODAY_LAYOUT_LABELS, TODAY_MODULES } from '../../composables/useTodayPreferences.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { dialog } from '../../utils/dialog.js'
import TodayCardLoading from './TodayCardLoading.vue'

const props = defineProps({ open: Boolean, preferences: { type: Object, required: true } })
const emit = defineEmits(['update:open'])
const gettingStartedId = 'getting_started'
const modules = Object.fromEntries(TODAY_MODULES.map(item => [item.id, item]))
modules[gettingStartedId] = { label: '开始使用', description: '仅在此浏览器生效，无需保存' }
const columnLabels = ['左列', '右列']
const modes = Object.entries(TODAY_LAYOUT_LABELS).map(([id, label]) => ({ id, label }))
const icons = { [gettingStartedId]: ListStart, daily_rewards: Gift, highlights: BellRing, key_resources: Coins, checklist: ListChecks, activities: CalendarDays, redeem_codes: Ticket, training: UsersRound, recent_harvest: ChartNoAxesColumnIncreasing, private_items: NotebookPen }
const panel = ref(null), selected = ref(props.preferences.layoutMode.value), confirming = ref(false)
const orderNotice = ref(''), dragging = ref(false)
let panelGeneration = 0
const state = computed(() => props.preferences.states[selected.value])
const saveLabel = computed(() => state.value.saveError && !state.value.conflict ? '重试保存' : '保存设置')
const groups = computed(() => [
  { label: '固定在顶部', ids: [gettingStartedId, ...TODAY_FIXED_MODULES] },
  ...state.value.draftColumns.map((ids, column) => ({
    ids, column, label: selected.value === 'desktop' ? columnLabels[column] : '模块顺序'
  }))
])
const blocked = computed(() => !props.open || !state.value.snapshot || state.value.loading || state.value.saving || confirming.value || !!state.value.error || state.value.conflict)
const moduleBlocked = id => id === gettingStartedId ? confirming.value : blocked.value
const draftShown = id => id === gettingStartedId ? props.preferences.gettingStartedShown.value : props.preferences.draftShown(selected.value, id)
function setShown(id, shown) {
  if (id === gettingStartedId) props.preferences.setGettingStartedShown(shown)
  else props.preferences.setShown(selected.value, id, shown)
}
let sortables = [], dragOrigin = null

function moveModule(from, index, to, position) {
  const columns = state.value.draftColumns.map(column => [...column])
  const [id] = columns[from].splice(index, 1)
  columns[to].splice(position, 0, id)
  props.preferences.setColumns(selected.value, columns)
  orderNotice.value = `${modules[id].label}已移到${selected.value === 'desktop' ? columnLabels[to] : ''}第 ${position + 1} 位`
  return id
}

async function moveWithButton(from, index, to, position, event) {
  const action = event.currentTarget.dataset.move
  const id = moveModule(from, index, to, position)
  await nextTick()
  const row = panel.value?.querySelector(`[data-module-id="${id}"]`)
  const button = row?.querySelector(`[data-move="${action}"]:not(:disabled)`) || row?.querySelector('button:not(:disabled)') || row?.querySelector('input:not(:disabled)')
  button?.focus()
}

function finishDrag(event) {
  const origin = dragOrigin
  dragOrigin = null
  dragging.value = false
  if (!origin) return
  // 让 Sortable 先还原 DOM，再由 Vue 按新顺序增删和移动节点。
  event.from.insertBefore(event.item, origin.next)
  if (blocked.value || event.originalEvent?.type.endsWith('cancel')) return
  const from = Number(event.from.dataset.column), to = Number(event.to.dataset.column)
  if (from !== to || event.oldDraggableIndex !== event.newDraggableIndex) {
    moveModule(from, event.oldDraggableIndex, to, event.newDraggableIndex)
  }
}

function cancelDrag() {
  const item = Sortable.dragged
  if (item && panel.value?.contains(item)) item.ownerDocument.dispatchEvent(new Event('touchcancel', { bubbles: true }))
}

watch([panel, selected], ([element, mode], _, onCleanup) => {
  if (!element) return
  sortables = Array.from(element.querySelectorAll('.preferences-list[data-column]'), list => new Sortable(list, {
    group: mode === 'desktop' ? 'today-preferences-columns' : undefined,
    draggable: '[data-module-id]', handle: '.preferences-handle', direction: 'vertical',
    disabled: blocked.value, forceFallback: true, supportPointer: false, fallbackOnBody: true,
    fallbackTolerance: 4, ghostClass: 'preferences-drag-gap', fallbackClass: 'preferences-drag-preview', scroll: true,
    onStart(event) {
      dragOrigin = { next: event.item.nextSibling }
      dragging.value = true
    },
    onEnd: finishDrag
  }))
  onCleanup(() => {
    sortables.forEach(sortable => sortable.destroy())
    sortables = []
  })
}, { flush: 'post' })
watch(blocked, value => {
  if (value) cancelDrag()
  sortables.forEach(sortable => sortable.option('disabled', value))
}, { flush: 'sync' })
onBeforeUnmount(cancelDrag)

watch(() => props.open, open => {
  panelGeneration++
  orderNotice.value = ''
  if (open) {
    const mode = props.preferences.layoutMode.value
    if (selected.value !== mode) selected.value = mode
    else void props.preferences.load(mode, { ifStale: true })
  }
}, { immediate: true, flush: 'sync' })
watch(selected, mode => {
  cancelDrag()
  orderNotice.value = ''
  if (props.open) void props.preferences.load(mode, { ifStale: true })
}, { flush: 'sync' })
watch(() => props.preferences.owner.value, () => { panelGeneration++; emit('update:open', false); confirming.value = false }, { flush: 'sync' })
useModalFocus(() => props.open, panel, {
  initialFocus: () => panel.value?.querySelector(props.preferences.owner.value
    ? '.preferences-modes button[aria-pressed="true"]'
    : `[data-module-id="${gettingStartedId}"] input`),
  onEscape: close,
  preventRestoreScroll: true
})
useBodyScrollLock(() => props.open)
if (inject(matchedRouteKey, null)) onBeforeRouteLeave(() => !props.open || close())

async function close() {
  if (props.preferences.anySaving.value || confirming.value) return false
  cancelDrag()
  const owner = props.preferences.owner.value, generation = panelGeneration
  if (props.preferences.anyDirty.value) {
    confirming.value = true
    const discard = await dialog.confirm({ title: '尚有未保存设置', message: '关闭会放弃两端尚未保存的修改，已保存的设置不受影响。', confirmText: '放弃修改并关闭', cancelText: '继续编辑' })
    if (owner !== props.preferences.owner.value || generation !== panelGeneration || !props.open) return false
    confirming.value = false
    if (!discard) return false
  }
  props.preferences.discardDrafts()
  emit('update:open', false)
  return true
}
async function reloadLatest() {
  const mode = selected.value, owner = props.preferences.owner.value, generation = panelGeneration
  confirming.value = true
  const discard = await dialog.confirm({ title: '读取最新设置', message: '将用服务器最新设置替换这一端的草稿。请核对后重新修改并保存，另一端草稿会保留。', confirmText: '读取并替换草稿', cancelText: '保留草稿' })
  if (owner !== props.preferences.owner.value || generation !== panelGeneration || !props.open) return false
  confirming.value = false
  if (discard) {
    orderNotice.value = ''
    await props.preferences.load(mode, { replaceDraft: true })
  }
}
function reset() {
  props.preferences.reset(selected.value)
  orderNotice.value = '模块顺序已恢复默认'
}
const backdropClose = useBackdropClose(close, { busy: () => props.preferences.anySaving.value || confirming.value })
</script>

<style scoped>
.sr-only { position: absolute; width: 1px; height: 1px; margin: -1px; padding: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.today-preferences { display: flex; flex-direction: column; color: var(--ink); background: var(--surface); border: 1px solid var(--line); box-shadow: 0 16px 48px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.18); }
.today-preferences > :not(.preferences-body) { flex-shrink: 0; }
.preferences-heading { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.preferences-heading h2 { margin: 0; font: 800 22px/1.5 var(--font-s); color: var(--theme-strong-text, var(--tea)); }
.preferences-heading button { display: grid; place-items: center; width: var(--control-h-lg); height: var(--control-h-lg); flex: none; border: 0; background: transparent; }
p { margin: 0; font-size: 13px; line-height: 1.7; }
#today-preferences-note { color: var(--muted); }
button { color: var(--theme-strong-text, var(--tea)); background: var(--cream); border: 1px solid var(--line); border-radius: 8px; cursor: pointer; font: inherit; }
button:hover:not(:disabled) { border-color: var(--tea); }
button:disabled { opacity: .55; cursor: default; }
button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
.preferences-modes, .preferences-footer { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 4px; }
.preferences-footer { position: relative; gap: 12px; }
.preferences-modes { border: 1px solid var(--line); background: var(--cream); border-radius: 8px; }
.preferences-modes button { border: 0; background: transparent; }
.preferences-modes button[aria-pressed="true"], .preferences-save { color: var(--on-strong); background: var(--tea); }
.preferences-draft { font-size: 11px; }
.preferences-body { position: relative; min-height: 0; overflow-y: auto; overscroll-behavior: contain; padding: 4px; margin: -4px; }
.preferences-body > :not(:last-child) { margin-bottom: 8px; }
.preferences-modules { position: relative; min-width: 0; border: 0; margin: 0; padding: 0; }
.preferences-modules > legend.sr-only { top: 0; left: 0; margin: 0; border: 0; }
.preferences-groups { display: grid; align-items: start; gap: 12px; }
.preferences-group { min-width: 0; }
.preferences-group h3 { margin: 0 0 6px; font: 700 13px/1.5 var(--font-b); color: var(--theme-strong-text, var(--tea)); }
.preferences-list { list-style: none; border: 1px solid var(--line); border-radius: 10px; margin: 0; padding: 0; }
.preferences-list[data-column] { min-height: 48px; }
.preferences-module { display: grid; grid-template-columns: 32px minmax(0, 1fr); align-items: center; column-gap: 8px; padding: 8px 12px; }
.is-fixed .preferences-module { display: block; }
.preferences-module + .preferences-module { border-top: 1px solid var(--line); }
.preferences-module-label { display: flex; align-items: center; gap: 8px; min-height: 44px; cursor: pointer; }
.preferences-module-label > svg { flex: none; }
.preferences-module-copy { display: grid; gap: 2px; flex: 1; min-width: 0; }
.preferences-module strong { font-size: 14px; }
.preferences-module small { font-size: 12px; line-height: 1.6; color: var(--muted); }
.preferences-module input { flex: none; width: 18px; height: 18px; margin: 0 2px; cursor: pointer; }
.preferences-module.is-hidden .preferences-module-label { color: var(--muted); }
.preferences-handle { display: grid; place-items: center; width: 32px; height: 32px; cursor: grab; touch-action: none; color: var(--muted); }
.preferences-drag-gap { opacity: .35; }
.preferences-drag-preview { background: var(--surface); border-radius: 8px; }
.preferences-actions { grid-column: 2; display: flex; align-items: center; gap: 6px; }
.preferences-actions button { display: grid; place-items: center; min-width: 32px; min-height: var(--control-h-sm); padding: 0 8px; font-size: 12px; white-space: nowrap; }
.preferences-module.is-blocked { opacity: .6; }
.preferences-module.is-blocked .preferences-handle { cursor: default; }
.preferences-error { display: grid; justify-items: start; gap: 6px; color: var(--theme-danger-text, var(--rouge)); }
.preferences-error button { padding: 6px 10px; }
.preferences-feedback[role] { inset: auto 0 calc(100% + 8px); max-block-size: min(12rem, 30dvh); overflow-y: auto; }

@media (hover: none), (pointer: coarse) {
  .preferences-actions { gap: 12px; padding-block: 6px; }
}
</style>
<style scoped src="./todayPreferencesDesktop.css"></style>
<style scoped src="./todayPreferencesMobile.css"></style>
