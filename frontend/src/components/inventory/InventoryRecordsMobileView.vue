<template>
  <section class="records-timeline" aria-labelledby="inventory-timeline-title">
    <h2 id="inventory-timeline-title"><Leaf :size="20" aria-hidden="true" />库存变更记录</h2>
    <ul class="record-list records-mobile" aria-label="库存操作历史">
      <li v-for="r in recordsList" :key="r.record_id" class="record" :class="'record-' + r.record_type" :data-record-id="r.record_id" tabindex="-1">
        <span class="record-marker" aria-hidden="true"><Gift v-if="r.record_type === 'reward_delta'" :size="16" /><Minus v-else-if="r.record_type === 'consumption_delta'" :size="16" /><RefreshCw v-else :size="16" /></span>
        <div class="record-copy">
          <div class="record-head">
            <div class="record-top">
              <strong>{{ recordTypeLabel(r.record_type) }}</strong>
              <span class="record-entity">
                {{ entityTypeLabel(r.entity_type) }}
                <template v-if="r.entries?.length > 1">
                  <span class="record-separator"> · </span>
                  <span class="record-count" :class="{ 'is-cost': r.record_type === 'consumption_delta' }"><b>{{ r.entries.length }}</b> {{ r.record_type === 'consumption_delta' ? '项消耗' : '项' }}</span>
                </template>
                <span class="record-separator"> · </span>
                <span :class="r.stock_effect === 'applied' ? 'record-effect-applied' : ['rtag', 'effect', 'eff-' + r.stock_effect]">{{ stockEffectLabel(r.stock_effect) }}</span>
              </span>
            </div>
            <div class="record-actions">
              <OperatorUpgradeUndo v-if="r.record_type === 'consumption_delta' && r.transaction_id" :account-id="accountId" :transaction-id="r.transaction_id" :already-undone="undoneUpgrades.has(r.transaction_id)" :disabled="disabled" @undone="$emit('upgrade-undone')" />
              <button type="button" class="record-detail-toggle" data-record-action="details" aria-label="显示详情" title="显示详情" :aria-expanded="expandedIds.includes(r.record_id)" :aria-controls="'inventory-record-details-' + encodeURIComponent(r.record_id)" @click="$emit('toggle-details', r.record_id, !expandedIds.includes(r.record_id))"><Eye :size="16" aria-hidden="true" /></button>
              <button v-if="r.record_type !== 'consumption_delta' && !r.transaction_id?.startsWith('reset_') && !r.transaction_id?.startsWith('upgrade_')" type="button" class="record-del" data-record-action="delete" aria-label="删除记录" title="删除记录" :disabled="disabled || !r.record_id" @click="$emit('delete-record', r)"><Trash2 :size="16" aria-hidden="true" /></button>
            </div>
          </div>
          <div class="record-entries">
            <template v-if="r.entries?.length">
              <span v-for="({ entry, name, sign, qty }, index) in visibleEntries(r)" :key="index" class="record-entry">
                <img class="xinzhi-icon" :data-rarity="xinzhiRarity(entry.id, agentRarityById.get(entry.id))" v-if="entry.id && ['item', 'agent'].includes(r.entity_type)" :src="iconSrc({ ...entry, entity_type: r.entity_type })" alt="" width="22" height="22" loading="lazy" @load="onXinzhiLoad" @error="fallbackItemIcon($event) || fallbackXinzhiIcon($event) || ($event.currentTarget.hidden = true)" />
                <span class="nm">{{ name }}</span><span v-if="qty" class="qty" :class="{ 'is-gain': sign === '+', 'is-cost': sign === '−' }">{{ sign }}{{ qty }}</span>
              </span>
              <button v-if="r.record_type === 'stock_snapshot' && r.entries.length > snapshotPreviewCount" type="button" class="record-entries-toggle" :aria-expanded="openSnapshots.has(r.record_id)" @click="toggleSnapshot(r.record_id)">
                <ChevronDown :size="14" aria-hidden="true" />
                {{ openSnapshots.has(r.record_id) ? '收起' : `展开全部 ${r.entries.length} 项（余 ${r.entries.length - snapshotPreviewCount} 项）` }}
              </button>
            </template>
            <template v-else>暂无项目明细</template>
          </div>
          <div class="record-source">
            <span>来源：{{ r.acquisition_channel || '未标注来源' }}</span>
            <span class="record-separator">·</span>
            <time class="record-time" :datetime="r.effective_at || undefined"><Clock3 :size="11" aria-hidden="true" />{{ fmtTime(r.effective_at) || '时间未提供' }}</time>
          </div>
          <div v-show="expandedIds.includes(r.record_id)" :id="'inventory-record-details-' + encodeURIComponent(r.record_id)" class="record-details">
            <div class="record-detail-body">
              <div v-if="staminaCostOf(r) !== undefined" class="record-stamina">消耗体力 {{ staminaCostOf(r) }}</div>
              <div class="record-id">记录 ID：{{ r.record_id || '未提供' }}</div>
              <p v-if="r.record_type === 'consumption_delta' && !r.transaction_id" class="record-delete-note">缺少升级交易记录，无法撤销。</p>
              <p v-if="r.transaction_id?.startsWith('reset_')" class="record-delete-note">密探重置记录，请在该密探的「鞭子重置 / 记录」中整笔撤销。</p>
            </div>
          </div>
        </div>
      </li>
    </ul>
  </section>
</template>

<script setup>
import { ref } from 'vue'
import OperatorUpgradeUndo from '../operator/OperatorUpgradeUndo.vue'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'
import { onXinzhiLoad, fallbackXinzhiIcon } from '../../api/request.js'
import { fallbackItemIcon } from '../../store/itemCatalog.js'
import { ChevronDown, Clock3, Eye, Gift, Leaf, Minus, RefreshCw, Trash2 } from '@lucide/vue'
import { recordsViewProps, recordTypeLabel, entityTypeLabel, splitEntrySummary } from './inventoryRecordsView.js'

const props = defineProps({ ...recordsViewProps, undoneUpgrades: { type: Set, required: true }, expandedIds: { type: Array, required: true } })
defineEmits(['delete-record', 'toggle-details', 'upgrade-undone'])

const snapshotPreviewCount = 6
const openSnapshots = ref(new Set())

function visibleEntries(r) {
  const entries = r.record_type === 'stock_snapshot' && !openSnapshots.value.has(r.record_id)
    ? r.entries.slice(0, snapshotPreviewCount)
    : r.entries
  return entries.map(entry => ({
    entry,
    ...splitEntrySummary(props.entrySummary([entry], r.record_type, r.entity_type)),
  }))
}

function toggleSnapshot(id) {
  if (openSnapshots.value.has(id)) openSnapshots.value.delete(id)
  else openSnapshots.value.add(id)
}
</script>

<style scoped src="./inventoryRecordsView.css"></style>
<style scoped src="./inventoryRecordsMobileView.css"></style>
