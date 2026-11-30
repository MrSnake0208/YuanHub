<template>
  <div class="pcs-picker-groups">
    <section
      v-for="group in groups"
      :key="group.key"
      class="pcx-group pcs-pick-group"
      :class="{ 'is-open': openKeys.includes(group.key) }"
    >
      <div class="pcs-pick-group-bar">
        <button
          type="button"
          class="pcx-group-head pcs-pick-group-head"
          :aria-expanded="openKeys.includes(group.key)"
          :disabled="disabled"
          @click="toggleGroup(group.key)"
        >
          <span class="pcx-group-title-row">
            <strong class="pcx-group-name">{{ group.label }}</strong>
            <span v-if="selectedInGroup(group) > 0" class="pcs-pick-badge">
              已选 {{ selectedInGroup(group) }}
            </span>
            <span v-if="mode === 'review' && group.key === targetGroupKey" class="pcs-target-group-tag">
              投稿目标组
            </span>
          </span>
          <span class="pcx-group-count">
            <template v-if="mode === 'review'">
              已确认 <b>{{ confirmedInGroup(group) }}</b>/{{ group.items.length }}
            </template>
            <template v-else>
              <b>{{ selectedInGroup(group) }}</b>/{{ group.items.length }}
            </template>
          </span>
          <ChevronDown :size="16" class="pcx-group-chev" aria-hidden="true" />
        </button>

        <button
          v-if="mode === 'config' && openKeys.includes(group.key)"
          type="button"
          class="pcx-text-btn pcs-group-bulk-btn"
          :disabled="disabled"
          @click="toggleAllInGroup(group)"
        >
          {{ allSelectablePicked(group) ? '清空本组' : '全选本组' }}
        </button>
      </div>

      <div v-if="openKeys.includes(group.key)" class="pcx-group-body">
        <ol
          class="pcx-grid"
          :class="{ 'is-wide-labels': group.key === 'current' }"
          :style="{ '--cols': group.cols }"
          :aria-label="`${group.label}，点选切换，按住 Shift 可连选`"
        >
          <li v-for="item in group.items" :key="item.id">
            <button
              type="button"
              class="pcx-cell pcs-pick-cell"
              :class="cellClass(item)"
              :disabled="disabled || isLocked(item.id)"
              :aria-pressed="isSelected(item.id)"
              :title="cellTitle(item)"
              :aria-label="cellTitle(item)"
              @click="onCellClick($event, group, item)"
            >
              <span class="pcx-cell-text">{{ item.short }}</span>
              <span v-if="isLocked(item.id)" class="pcs-cell-done-mark" aria-hidden="true">✓</span>
              <span v-else-if="item.id === targetId" class="pcs-cell-target-dot" aria-hidden="true"></span>
            </button>
          </li>
        </ol>

        <p v-if="mode === 'review'" class="pcx-grid-legend pcs-pick-legend">
          <span class="pcs-legend-picked"><i aria-hidden="true"></i>本次勾选 {{ selectedInGroup(group) }}</span>
          <span class="pcs-legend-open"><i aria-hidden="true"></i>待确认 {{ openInGroup(group) }}</span>
          <span v-if="confirmedInGroup(group) > 0" class="pcs-legend-locked"><i aria-hidden="true"></i>已确认（不可选） {{ confirmedInGroup(group) }}</span>
          <span class="pcs-legend-tip">按住 Shift 点两格可连选区间</span>
        </p>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { ChevronDown } from '@lucide/vue'

const props = defineProps({
  groups: { type: Array, required: true },
  modelValue: { type: Array, default: () => [] },
  confirmedIds: { type: Array, default: () => [] },
  suggestedIds: { type: Array, default: () => [] },
  targetId: { type: String, default: '' },
  mode: { type: String, default: 'review' }, // 'review' | 'config'
  disabled: Boolean
})

const emit = defineEmits(['update:modelValue'])

const targetGroupKey = computed(() => {
  if (!props.targetId) return props.groups.find(group => group.items.some(item => props.modelValue.includes(item.id)))?.key || ''
  return props.groups.find(g => g.items.some(it => it.id === props.targetId))?.key || props.groups[0]?.key || ''
})

const openKeys = ref(targetGroupKey.value ? [targetGroupKey.value] : [])
const lastAnchor = new Map()

const isLocked = id => props.confirmedIds.includes(id)
const isSelected = id => props.modelValue.includes(id)

function toggleGroup(key) {
  openKeys.value = openKeys.value.includes(key)
    ? openKeys.value.filter(k => k !== key)
    : [...openKeys.value, key]
}

function selectedInGroup(group) {
  return group.items.filter(it => isSelected(it.id)).length
}

function confirmedInGroup(group) {
  return group.items.filter(it => isLocked(it.id)).length
}

function openInGroup(group) {
  return group.items.filter(it => !isLocked(it.id)).length
}

function allSelectablePicked(group) {
  const selectable = group.items.filter(it => !isLocked(it.id))
  return selectable.length > 0 && selectable.every(it => isSelected(it.id))
}

function toggleAllInGroup(group) {
  const selectableIds = group.items.filter(it => !isLocked(it.id)).map(it => it.id)
  const set = new Set(props.modelValue)
  const clear = allSelectablePicked(group)
  for (const id of selectableIds) {
    if (clear) set.delete(id)
    else set.add(id)
  }
  lastAnchor.delete(group.key)
  emit('update:modelValue', [...set])
}

function onCellClick(event, group, item) {
  if (props.disabled || isLocked(item.id)) return
  const set = new Set(props.modelValue)
  const targetPicked = !set.has(item.id)
  const previousIndex = lastAnchor.get(group.key)
  const index = group.items.indexOf(item)
  const anchor = event.shiftKey && previousIndex != null ? previousIndex : index
  const start = Math.min(index, anchor)
  const end = Math.max(index, anchor)
  for (const { id } of group.items.slice(start, end + 1)) {
    if (isLocked(id)) continue
    if (targetPicked) set.add(id)
    else set.delete(id)
  }
  lastAnchor.set(group.key, index)
  emit('update:modelValue', [...set])
}

function cellClass(item) {
  const locked = isLocked(item.id)
  const picked = isSelected(item.id)
  return {
    'is-locked': locked,
    'is-picked': !locked && picked,
    'is-open': !locked && !picked,
    'is-target': item.id === props.targetId,
    'is-suggested': !locked && !picked && props.suggestedIds.includes(item.id)
  }
}

function cellTitle(item) {
  if (isLocked(item.id)) return `${item.label}（已确认，不可选）`
  const parts = [item.label]
  if (item.id === props.targetId) parts.push('投稿目标')
  if (isSelected(item.id)) parts.push('已选')
  else if (props.suggestedIds.includes(item.id)) parts.push('系统建议')
  return parts.join(' · ')
}
</script>
