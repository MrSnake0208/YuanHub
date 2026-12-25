<template>
  <section class="today-key-resources" aria-labelledby="today-key-resources-title" :aria-busy="loading">
    <TodayCardLoading :loading="loading" :has-snapshot="hasSnapshot" :rows="0" label="正在读取重要资源库存…" />
    <header class="resources-heading">
      <h2 id="today-key-resources-title"><Coins :size="19" aria-hidden="true" /> 重要资源</h2>
      <router-link class="resources-link" :to="{ name: 'inventory' }">
        库存追踪<ArrowRight :size="14" aria-hidden="true" />
      </router-link>
    </header>

    <ul v-if="loading && !hasSnapshot" class="resources-grid resources-skeleton" aria-hidden="true">
      <li v-for="slot in 3" :key="slot" class="resource-tile">
        <div class="resource-meta skeleton-fill"><span class="resource-icon"></span></div>
        <strong class="resource-value skeleton-fill">…</strong>
        <span class="resource-equiv skeleton-fill">…</span>
      </li>
    </ul>
    <template v-else-if="hasSnapshot">
      <ul class="resources-grid" aria-label="核心抽卡资源当前库存">
        <li v-for="item in resources.items" :key="item.id" class="resource-tile"
          :class="['is-' + item.id, { 'is-unknown': item.count == null }]">
          <div class="resource-meta">
            <img class="resource-icon" :src="itemIconUrl(item.id)" alt="" width="28" height="28"
              aria-hidden="true" @error="hideFailedItemIcon" @load="showItemIcon" />
            <span class="resource-name">{{ itemName(item.id) }}</span>
          </div>
          <strong class="resource-value">{{ item.count == null ? '—' : item.count.toLocaleString('zh-CN') }}</strong>
          <span class="resource-equiv">{{ item.equivalent }}</span>
        </li>
      </ul>
      <div v-if="resources.zhuyu > 0" class="resources-zhuyu">
        <span class="resource-meta">
          <img class="resource-icon" :src="itemIconUrl('zhuyu')" alt="" width="20" height="20"
            aria-hidden="true" @error="hideFailedItemIcon" @load="showItemIcon" />
          <span>茱萸 {{ resources.zhuyu.toLocaleString('zh-CN') }} 个，可换 {{ resources.zhuyuWhiteCoin.toLocaleString('zh-CN') }} 白金币</span>
        </span>
        <strong v-if="resources.totalDraws != null">合计约 {{ resources.totalDraws.toLocaleString('zh-CN') }} 抽</strong>
      </div>
      <div v-if="inventory.inventoryRecorded === false" class="resources-empty-note" role="status">
        <span>尚未记录库存，去库存追踪盘点或点右上角「记一笔」即可开始。</span>
        <router-link class="resources-empty-link" :to="{ name: 'inventory' }">去盘点</router-link>
      </div>
      <p v-else-if="resources.items.some(item => item.count == null)" class="resources-partial-note" role="status">
        部分资源尚未盘点，— 表示数量未知。
      </p>
    </template>
    <div v-if="error && !loading" class="resources-error" :class="{ 'is-inline': hasSnapshot }" role="alert">
      <p>{{ hasSnapshot ? '未能刷新最新库存，已保留上次的数量。' : '库存摘要暂时无法读取，请重试。' }}</p>
      <button type="button" @click="$emit('retry')">{{ hasSnapshot ? '重试' : '重试读取' }}</button>
    </div>
  </section>
</template>

<script setup>
import { computed } from 'vue'
import { ArrowRight, Coins } from '@lucide/vue'
import { resourceEquivalents } from '../../data/inventory/itemSections.js'
import { hideFailedItemIcon, itemIconUrl, itemName, showItemIcon } from '../../store/itemCatalog.js'
import TodayCardLoading from './TodayCardLoading.vue'

const props = defineProps({ inventory: Object, loading: Boolean, error: Boolean })
defineEmits(['retry'])

const hasSnapshot = computed(() => props.inventory?.inventoryRecorded != null)
const resources = computed(() => {
  const { inventoryRecorded, inventoryHasFullBaseline, inventoryKeyResources = {} } = props.inventory
  const { baijinbiDraws, fuchuanPity, tianjiPity, zhuyuWhiteCoin } = resourceEquivalents(inventoryKeyResources)
  function resource(id, value, unit) {
    const count = inventoryRecorded ? inventoryKeyResources[id] ?? (inventoryHasFullBaseline ? 0 : null) : null
    const amount = count == null ? '—' : value.toLocaleString('zh-CN', { maximumFractionDigits: 2 })
    return { id, count, equivalent: `约 ${amount} ${unit}` }
  }
  const coins = resource('baijinbi', baijinbiDraws, '抽')
  return {
    items: [coins, resource('fuchuan', fuchuanPity, '保底'), resource('tianjifuchuan', tianjiPity, '保底')],
    zhuyu: inventoryRecorded ? inventoryKeyResources.zhuyu : null,
    zhuyuWhiteCoin,
    totalDraws: coins.count == null ? null : Math.floor((coins.count + zhuyuWhiteCoin) / 200)
  }
})
</script>

<style scoped>
.today-key-resources {
  position: relative;
  min-width: 0;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
}

.resources-heading h2 {
  color: var(--theme-strong-text, var(--tea));
  font-family: var(--font-s);
  font-weight: 900;
  line-height: 1.4;
}

.resources-heading h2 svg,
.resources-link svg {
  flex: none;
}

.resources-link {
  position: relative;
  color: var(--theme-accent-text, var(--accent-strong));
  font-weight: 700;
  text-decoration: none;
  white-space: nowrap;
}

.resources-link:hover {
  text-decoration: underline;
  text-underline-offset: 3px;
}

.resources-link:focus-visible,
.resources-empty-link:focus-visible,
.resources-error button:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 3px;
}

.resources-grid {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
}

.resource-tile {
  position: relative;
  display: flex;
  flex-direction: column;
  min-width: 0;
  border: 1px solid var(--line);
  border-top: 2px solid var(--res-accent, var(--line));
  background: var(--cream);
}

.resource-tile.is-baijinbi { --res-accent: var(--theme-info-text, var(--slate)); }
.resource-tile.is-fuchuan { --res-accent: var(--theme-danger-text, var(--rouge)); }
.resource-tile.is-tianjifuchuan { --res-accent: var(--theme-accent-text, var(--accent-strong)); }

.resource-meta {
  display: flex;
  align-items: center;
  min-width: 0;
}

.resource-icon {
  flex: none;
  object-fit: contain;
}

.resource-name {
  min-width: 0;
  color: var(--ink-60);
  font-family: var(--font-b);
  font-weight: 600;
  line-height: 1.3;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.resource-value {
  min-width: 0;
  color: var(--theme-strong-text, var(--tea));
  font-family: var(--font-d);
  font-weight: 800;
  font-variant-numeric: tabular-nums;
  line-height: 1.25;
  letter-spacing: -0.01em;
  overflow-wrap: anywhere;
}

.resource-tile.is-unknown .resource-value {
  color: var(--ink-35);
}

.resource-equiv {
  min-width: 0;
  color: var(--ink-60);
  font-family: var(--font-b);
  font-variant-numeric: tabular-nums;
  line-height: 1.35;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.resources-zhuyu,
.resources-empty-note {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px 12px;
  color: var(--ink-60);
  font-size: 12px;
  line-height: 1.6;
}

.resources-zhuyu { font-variant-numeric: tabular-nums; }
.resources-zhuyu strong { color: var(--theme-strong-text, var(--tea)); }
.resources-empty-note { border-top: 1px solid var(--line); }

.resources-empty-link {
  position: relative;
  flex: none;
  color: var(--theme-accent-text, var(--accent-strong));
  font-weight: 700;
  text-decoration: none;
  white-space: nowrap;
}

.resources-empty-link:hover {
  text-decoration: underline;
  text-underline-offset: 3px;
}

.resources-partial-note {
  margin: 0;
  color: var(--ink-60);
  font-size: 12px;
  line-height: 1.5;
}

.resources-error {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
}

.resources-error p {
  margin: 0;
  color: var(--theme-danger-text, var(--rouge));
  font-size: 13px;
  line-height: 1.6;
}

.resources-error.is-inline {
  border-top: 1px solid var(--line);
}

.resources-error button {
  flex: none;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--cream);
  color: var(--theme-strong-text, var(--tea));
  font: 700 12px/1.4 var(--font-b);
  cursor: pointer;
}

.resources-skeleton .skeleton-fill { width: 72%; color: transparent; }
</style>
<style scoped src="./todayKeyResourcesDesktop.css"></style>
<style scoped src="./todayKeyResourcesMobile.css"></style>
