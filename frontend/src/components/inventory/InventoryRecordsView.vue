<template>
  <div ref="host" class="inventory-records-view" role="group" aria-label="库存操作历史列表" tabindex="-1" :aria-busy="disabled">
    <component :is="layout === 'cards' ? InventoryRecordsMobileView : InventoryRecordsDesktopView"
      :class="{ 'is-compact-row': layout === 'compact' }"
      v-bind="viewProps" :undone-upgrades="undoneUpgrades" :expanded-ids="expandedIds" @toggle-details="toggleDetails" @delete-record="requestDelete" @upgrade-undone="$emit('upgrade-undone')" />
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import InventoryRecordsDesktopView from './InventoryRecordsDesktopView.vue'
import InventoryRecordsMobileView from './InventoryRecordsMobileView.vue'
import { recordsViewProps } from './inventoryRecordsView.js'
import { useViewportTier } from '../../composables/useViewportTier.js'

const props = defineProps({
  ...recordsViewProps,
  deleteRecord: { type: Function, required: true },
})
defineEmits(['upgrade-undone'])
const host = ref(null)
const expandedIds = ref([])
const undoneUpgrades = computed(() => new Set(props.recordsList
  .filter(row => row.record_type === 'resource_delta' && row.transaction_id?.startsWith('upgrade_'))
  .map(row => row.transaction_id)))
const viewProps = computed(() => Object.fromEntries(Object.keys(recordsViewProps).map(key => [key, props[key]])))
const { isPhone, isTablet } = useViewportTier()
const availableWidth = ref(Infinity)
const layout = computed(() => {
  if (isPhone.value && availableWidth.value <= 608) return 'cards'
  if (isPhone.value || (isTablet.value && availableWidth.value <= 836)) return 'compact'
  return 'wide'
})
let resizeObserver
let measured = false
let layoutSeq = 0
let disposed = false

function toggleDetails(id, open) {
  expandedIds.value = open ? [...new Set([...expandedIds.value, id])] : expandedIds.value.filter(value => value !== id)
}

function recordNode(id) {
  return [...(host.value?.querySelectorAll('[data-record-id]') || [])].find(node => node.dataset.recordId === id)
}

function focusRecord(id, action) {
  const node = recordNode(id)
  const control = node?.querySelector(`[data-record-action="${action}"]`) || node?.querySelector('[data-record-action]')
  const target = control && !control.disabled ? control : node || host.value
  target?.focus({ preventScroll: true })
  return target
}

function revealFocus(target) {
  const rect = target?.getBoundingClientRect()
  const top = Math.max(0, document.querySelector('.mobile-shell')?.getBoundingClientRect().bottom || 0)
  if (rect && (rect.top < top || rect.bottom > window.innerHeight)) target.scrollIntoView({ block: 'center', behavior: 'instant' })
}

async function syncLayout() {
  const seq = ++layoutSeq
  const active = document.activeElement
  const focused = host.value?.contains(active) ? active.closest('[data-record-id]') : null
  const action = active?.dataset.recordAction
  const anchor = [...(host.value?.querySelectorAll('[data-record-id]') || [])].find(node => {
    const rect = node.getBoundingClientRect()
    return rect.bottom > 0 && rect.top < window.innerHeight
  })
  const top = anchor?.getBoundingClientRect().top
  // 同步监听先采集旧 DOM，等组件更新入队后再等待新 DOM。
  await Promise.resolve()
  await nextTick()
  if (disposed || seq !== layoutSeq) return
  // 只恢复被替换列表中的焦点；不抢正在打开的共享确认框或编辑器焦点。
  const focusTarget = focused && (document.activeElement === active || document.activeElement === document.body)
    ? focusRecord(focused.dataset.recordId, action) : null
  const nextAnchor = anchor && recordNode(anchor.dataset.recordId)
  const delta = nextAnchor ? nextAnchor.getBoundingClientRect().top - top : 0
  if (delta) window.scrollBy({ top: delta, behavior: 'instant' })
  revealFocus(focusTarget)
}

async function requestDelete(record) {
  const account = props.accountId
  await props.deleteRecord(record)
  await nextTick()
  if (disposed || account !== props.accountId) return
  // 共享确认框的旧 opener 可能因旋转被卸载；关闭后恢复到同记录的新入口。
  const active = document.activeElement
  if (active === document.body || active?.matches('main') || host.value?.contains(active)) revealFocus(focusRecord(record.record_id, 'delete'))
}

watch(layout, () => { if (measured) void syncLayout() }, { flush: 'sync' })
onMounted(() => {
  const measure = width => {
    if (width <= 0) return
    availableWidth.value = width
    measured = true
  }
  measure(host.value.clientWidth)
  resizeObserver = new ResizeObserver(([entry]) => measure(entry.contentRect.width))
  resizeObserver.observe(host.value)
})
onBeforeUnmount(() => {
  disposed = true
  resizeObserver?.disconnect()
})
</script>

<style scoped>
.inventory-records-view { min-width: 0; }
</style>
