<template>
  <div>
    <!-- 单行筛选条：对象 × 搜索 + 跳到历史并筛好（只保留按来源汇总） -->
    <div class="sh-acq-bar">
      <div class="sh-seg" role="group" aria-label="对象筛选">
        <button
          v-for="opt in OBJECTS"
          :key="opt.id"
          type="button"
          class="sh-seg-btn"
          :class="{ 'is-active': objectFilter === opt.id }"
          @click="objectFilter = opt.id"
        >
          {{ opt.label }}
        </button>
      </div>

      <div class="sh-acq-right">
        <div class="sh-search-box sh-acq-search">
          <Search :size="13" class="sh-muted" />
          <input v-model.trim="searchText" type="search" placeholder="搜道具或密探…" aria-label="搜索道具或密探" />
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
      <section class="sh-card">
        <div class="sh-card-head">
          <h3 class="sh-card-title">来源分布</h3>
          <span class="sh-num sh-muted" style="font-size: 11.5px;">{{ bySource.length }} 个来源</span>
        </div>
        <div class="sh-card-body" style="padding: 8px;">
          <div class="sh-bar-list">
            <button
              type="button"
              class="sh-source-item"
              :class="{ 'is-selected': selectedSource === null }"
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
              :class="{ 'is-selected': selectedSource === s.channel }"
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

      <section class="sh-card">
        <div class="sh-card-head">
          <h3 class="sh-card-title">
            {{ selectedSource == null ? '本期获得物品与心纸合计' : sourceLabel(selectedSource) }}
          </h3>
          <span class="sh-num sh-muted" style="font-size: 12px;">
            共 {{ aggregatedItems.length }} 种
          </span>
        </div>
        <div class="sh-card-body">
          <div v-if="aggregatedItems.length" class="sh-item-grid">
            <div
              v-for="item in aggregatedItems"
              :key="item.key"
              class="sh-item-tile"
            >
              <span
                v-if="item.isAgent && AGENT_MAP[item.itemId]"
                class="sh-ava is-sm"
                :data-q="AGENT_MAP[item.itemId].q"
              >
                <img :src="portrait(AGENT_MAP[item.itemId])" :alt="item.itemName" />
              </span>
              <img
                v-else
                :src="icon(item.itemId)"
                :alt="item.itemName"
                class="sh-item-icon"
              />
              <div style="min-width: 0; flex: 1;">
                <div style="font-weight: 800; font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;">
                  {{ item.itemName }}
                </div>
                <div class="sh-muted sh-segments" style="font-size: 11px;">
                  <span>{{ item.sources.size }} 个来源</span><span>{{ item.times }} 次</span>
                </div>
              </div>
              <strong class="sh-num sh-pos" style="font-size: 14px;">+{{ fmt(item.total) }}</strong>
            </div>
          </div>
          <div v-else class="sh-muted" style="padding: 24px; text-align: center;">
            当前筛选条件下暂无获得记录
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { ArrowUpRight, Search } from '@lucide/vue'
import { AGENT_MAP, fmt, icon, portrait, sourceLabel } from './inventoryLedger.js'

const props = defineProps({
  entries: { type: Array, required: true }
})

const emit = defineEmits(['jump-history'])

const OBJECTS = [{ id: '', label: '全部' }, { id: 'item', label: '道具' }, { id: 'agent', label: '心纸' }]
const objectFilter = ref('')
const selectedSource = ref(null)
const searchText = ref('')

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
  return [...map.values()].sort((a, b) => b.total - a.total)
})

function jumpToHistory() {
  emit('jump-history', {
    entityType: objectFilter.value,
    kind: 'gain',
    query: searchText.value || undefined,
    source: selectedSource.value
  })
}
</script>
