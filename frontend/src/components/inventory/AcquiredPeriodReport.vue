<template>
  <div class="sh-acquired-report">
    <!-- 单行筛选条：对象 × 搜索 + 跳到历史并筛好（只保留按来源汇总） -->
    <div class="sh-acq-bar">
      <div class="sh-seg" role="group" aria-label="对象筛选">
        <button
          v-for="opt in OBJECTS"
          :key="opt.id"
          type="button"
          class="sh-seg-btn"
          :class="{ 'is-active': objectFilter === opt.id }" :aria-pressed="objectFilter === opt.id"
          @click="objectFilter = opt.id"
        >
          {{ opt.label }}
        </button>
      </div>

      <div class="sh-acq-right">
        <div class="sh-search-box sh-acq-search">
          <Search :size="13" class="sh-muted" />
          <input class="field-unstyled" v-model.trim="searchText" type="search" placeholder="搜道具或密探…" aria-label="搜索道具或密探" />
        </div>

        <button
          type="button"
          class="sh-btn-ghost"
          @click="jumpToHistory"
        >
          <span>跳到历史并筛好</span>
          <ArrowUpRight :size="13" />
        </button>
      </div>
    </div>

    <!-- 按来源汇总：左来源分布，右本期获得物品格子 -->
    <div class="sh-acq-grid">
      <section class="sh-card sh-report-panel">
        <div class="sh-card-head">
          <h3 class="sh-card-title">来源分布</h3>
          <span class="sh-num sh-muted" style="font-size: 11.5px;">{{ bySource.length }} 个来源</span>
        </div>
        <div class="sh-card-body sh-acq-sources sh-report-scroll"
          tabindex="0" role="region" aria-label="来源分布">
          <div class="sh-bar-list">
            <button
              type="button"
              class="sh-source-item"
              :class="{ 'is-selected': selectedSource === null }" :aria-pressed="selectedSource === null"
              @click="selectedSource = null"
            >
              <div class="sh-bar-row">
                <span>全部来源汇总</span>
                <span class="sh-num">{{ recordCount }} 笔</span>
              </div>
            </button>
            <button
              v-for="s in bySource"
              :key="s.channel"
              type="button"
              class="sh-source-item"
              :class="{ 'is-selected': selectedSource === s.channel }" :aria-pressed="selectedSource === s.channel"
              @click="selectedSource = s.channel"
            >
              <div class="sh-bar-row">
                <span style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">{{ s.source }}</span>
                <span class="sh-num sh-muted">{{ s.count }} 笔</span>
              </div>
              <div class="sh-bar-track">
                <div
                  class="sh-bar-fill"
                  :style="{ width: Math.max(8, Math.round((s.count / maxSourceCount) * 100)) + '%' }"
                />
              </div>
            </button>
          </div>
        </div>
      </section>

      <section class="sh-card sh-report-panel">
        <div class="sh-card-head">
          <h3 class="sh-card-title">
            {{ selectedSource == null ? '本期获得物品与心纸合计' : sourceLabel(selectedSource) }}
          </h3>
          <span class="sh-num sh-muted" style="font-size: 12px;">
            共 {{ aggregatedItems.length }} 种
          </span>
        </div>
        <div id="inventory-acquired-items" ref="itemsScroll" class="sh-card-body sh-report-scroll"
          tabindex="0" role="region" aria-label="本期获得物品与心纸">
          <div v-if="visibleItems.length" class="sh-item-grid">
            <component
              :is="isDesktop ? 'button' : 'div'"
              v-for="item in visibleItems"
              :key="item.key"
              class="sh-item-tile"
              :type="isDesktop ? 'button' : undefined"
              :popovertarget="isDesktop ? itemPopoverId : undefined"
              :aria-description="isDesktop ? itemDetails(item) : undefined"
              @pointerenter="isDesktop && showItemTip(item, $event)"
              @pointerleave="hoveredItem = null"
              @focus="isDesktop && $event.currentTarget.matches(':focus-visible') && showItemTip(item, $event)"
              @blur="hoveredItem = null"
              @keydown.esc="hoveredItem = null"
              @click="isDesktop && prepareItemPopover(item, $event)"
            >
              <span
                v-if="item.isAgent && AGENT_MAP[item.itemId]"
                class="sh-ava is-sm"
                :data-rarity="xinzhiRarity(item.itemId, AGENT_MAP[item.itemId].q)"
              >
                <img
                  v-if="!failedIcons.has(item.itemId)"
                  class="xinzhi-icon"
                  :src="xinzhiIcon(AGENT_MAP[item.itemId])"
                  :data-rarity="xinzhiRarity(item.itemId, AGENT_MAP[item.itemId].q)"
                  alt=""
                  @load="onXinzhiLoad"
                  @error="onXinzhiError($event, item.itemId)"
                />
                <span v-else class="sh-ava-letter">{{ AGENT_MAP[item.itemId].name.slice(0, 1) }}</span>
              </span>
              <img
                v-else
                :src="icon(item.itemId)" @load="showItemIcon" @error="hideFailedItemIcon"
                alt=""
                class="sh-item-icon"
              />
              <span class="sh-item-copy">
                <span class="sh-item-name">{{ item.itemName }}</span>
                <span v-if="!isDesktop" class="sh-muted sh-segments" style="font-size: 11px;">
                  <span>{{ item.sources.size }} 个来源</span><span>{{ item.times }} 次</span>
                </span>
              </span>
              <strong class="sh-num sh-pos sh-item-total">+{{ fmt(item.total) }}</strong>
            </component>
          </div>
          <div v-else class="sh-muted" style="padding: 24px; text-align: center;">
            当前筛选条件下暂无获得记录
          </div>
        </div>
        <button v-if="hiddenItemCount" type="button" class="sh-still-more sh-report-footer"
          :aria-expanded="itemsExpanded" aria-controls="inventory-acquired-items" @click="itemsExpanded = !itemsExpanded">
          <span>{{ itemsExpanded ? '收起明细' : `显示全部 ${aggregatedItems.length} 种（另有 ${hiddenItemCount} 种）` }}</span>
          <ChevronUp v-if="itemsExpanded" :size="14" />
          <ChevronDown v-else :size="14" />
        </button>
        <span class="sh-report-status" role="status">{{ itemsExpanded ? `已显示全部 ${aggregatedItems.length} 种` : '' }}</span>
      </section>
    </div>

    <div v-if="hoveredItem && !popoverOpen" class="sh-tip-box sh-item-float sh-item-tooltip" :style="itemFloatStyle" aria-hidden="true">
      <strong>{{ hoveredItem.itemName }}</strong> · {{ itemDetails(hoveredItem) }}
    </div>
    <div :id="itemPopoverId" ref="itemPopover" popover="auto" class="sh-tip-box sh-item-float"
      :style="itemFloatStyle" @beforetoggle="popoverOpen = $event.newState === 'open'">
      <template v-if="pickedItem">
        <strong>{{ pickedItem.itemName }}</strong>
        <p>{{ itemDetails(pickedItem) }}</p>
        <button type="button" class="sh-btn-text" autofocus @click="jumpToItem(pickedItem)">
          去历史查此项 <ArrowUpRight :size="13" />
        </button>
      </template>
    </div>
  </div>
</template>

<script setup>
import { hideFailedItemIcon, showItemIcon } from '../../store/itemCatalog.js'
import { computed, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { ArrowUpRight, ChevronDown, ChevronUp, Search } from '@lucide/vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { usePersistedTab } from '../../utils/persistedTab.js'
import { AGENT_MAP, fmt, icon, sourceLabel, useXinzhiIcon, xinzhiIcon } from './inventoryLedger.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'

const props = defineProps({
  entries: { type: Array, required: true }
})

const emit = defineEmits(['jump-history'])
const { failed: failedIcons, onXinzhiLoad, onXinzhiError } = useXinzhiIcon()

const OBJECTS = [{ id: '', label: '全部' }, { id: 'item', label: '道具' }, { id: 'agent', label: '心纸' }]
const objectFilter = usePersistedTab('yh_inventory_stats_acquired_object', '', OBJECTS.map(opt => opt.id))
const selectedSource = ref(null)
const searchText = ref('')
const itemsExpanded = ref(false)
const itemsScroll = ref(null)
const { isDesktop } = useViewportTier()
const itemPopoverId = 'inventory-acquired-item-' + useId()
const itemPopover = ref(null)
const hoveredItem = ref(null)
const pickedItem = ref(null)
const popoverOpen = ref(false)
const itemFloatStyle = ref({})

const filteredEntries = computed(() => {
  const q = searchText.value.toLowerCase()
  return props.entries.filter(e => {
    if (objectFilter.value && e.entityType !== objectFilter.value) return false
    if (q && !e.itemName.toLowerCase().includes(q) && !e.source.toLowerCase().includes(q)) {
      return false
    }
    return true
  })
})

const recordCount = computed(() => new Set(filteredEntries.value.map(e => e.recordId)).size)
const bySource = computed(() => {
  const map = new Map()
  for (const e of filteredEntries.value) {
    const cur = map.get(e.channel) || { channel: e.channel, source: e.source, ids: new Set() }
    cur.ids.add(e.recordId)
    map.set(e.channel, cur)
  }
  return [...map.values()].map(row => ({ ...row, count: row.ids.size })).sort((a, b) => b.count - a.count)
})

watch(bySource, list => {
  if (selectedSource.value != null && !list.some(s => s.channel === selectedSource.value)) {
    selectedSource.value = null
  }
})

const maxSourceCount = computed(() => Math.max(1, ...bySource.value.map(s => s.count)))

const acquiredItemPriority = new Map([['baijinbi', 2], ['zhuyu', 1]])

function displayPriority(item) {
  if (!item.isAgent) return acquiredItemPriority.get(item.itemId) ?? 0
  return Number(xinzhiRarity(item.itemId, AGENT_MAP[item.itemId]?.q)) || 0
}

const aggregatedItems = computed(() => {
  const map = new Map()
  for (const e of filteredEntries.value) {
    if (selectedSource.value != null && e.channel !== selectedSource.value) continue
    const k = `${e.entityType}-${e.itemId}`
    const cur = map.get(k) || {
      key: k,
      itemId: e.itemId,
      itemName: e.itemName,
      isAgent: e.isAgent,
      total: 0,
      times: 0,
      sources: new Set()
    }
    cur.total += e.amount
    cur.times++
    cur.sources.add(e.source)
    map.set(k, cur)
  }
  return [...map.values()].sort((a, b) =>
    Number(a.isAgent) - Number(b.isAgent)
    || displayPriority(b) - displayPriority(a)
    || b.total - a.total
  )
})

const itemLimit = computed(() => {
  const isFiltered = searchText.value || objectFilter.value || selectedSource.value != null
  return isFiltered && aggregatedItems.value.length <= 60 ? 60 : 48
})
const visibleItems = computed(() => itemsExpanded.value ? aggregatedItems.value : aggregatedItems.value.slice(0, itemLimit.value))
const hiddenItemCount = computed(() => Math.max(0, aggregatedItems.value.length - itemLimit.value))

function itemDetails(item) {
  return `共 ${item.times} 次 · 来自：${[...item.sources].join('、')}`
}

function positionItemFloat(target) {
  const box = target.getBoundingClientRect()
  const width = Math.min(270, document.documentElement.clientWidth - 16)
  const left = Math.min(Math.max(8, box.left), document.documentElement.clientWidth - width - 8)
  return box.bottom < window.innerHeight / 2
    ? { left: left + 'px', top: box.bottom + 5 + 'px' }
    : { left: left + 'px', bottom: window.innerHeight - box.top + 5 + 'px' }
}

function showItemTip(item, event) {
  if (popoverOpen.value || event.pointerType === 'touch') return
  itemFloatStyle.value = positionItemFloat(event.currentTarget)
  hoveredItem.value = item
}

function prepareItemPopover(item, event) {
  itemFloatStyle.value = positionItemFloat(event.currentTarget)
  hoveredItem.value = null
  pickedItem.value = item
}

function closeItemDetails() {
  hoveredItem.value = null
  if (popoverOpen.value) itemPopover.value?.hidePopover()
}

watch([searchText, objectFilter, selectedSource], () => {
  itemsExpanded.value = false
  closeItemDetails()
  if (itemsScroll.value) itemsScroll.value.scrollTop = 0
})

onMounted(() => {
  window.addEventListener('scroll', closeItemDetails, true)
  window.addEventListener('resize', closeItemDetails)
})
onBeforeUnmount(() => {
  window.removeEventListener('scroll', closeItemDetails, true)
  window.removeEventListener('resize', closeItemDetails)
})

function jumpToItem(item) {
  emit('jump-history', {
    entityType: item.isAgent ? 'agent' : 'item',
    kind: 'gain',
    item: item.itemId,
    query: item.itemName,
    source: selectedSource.value
  })
}

function jumpToHistory() {
  emit('jump-history', {
    entityType: objectFilter.value,
    kind: 'gain',
    query: searchText.value || undefined,
    source: selectedSource.value
  })
}
</script>
