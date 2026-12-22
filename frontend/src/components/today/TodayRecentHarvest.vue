<template>
  <section class="today-recent-harvest" aria-labelledby="recent-harvest-title" :aria-busy="loading">
    <header class="harvest-heading">
      <h2 id="recent-harvest-title"><ChartNoAxesColumnIncreasing :size="19" aria-hidden="true" /> 近 7 天收获</h2>
      <router-link :to="{ name: 'inventory', query: { tab: 'acquired', book: 'base', range: '7d' } }">
        查看完整统计<ArrowRight :size="14" aria-hidden="true" />
      </router-link>
    </header>
    <TodayCardLoading :loading="loading" :has-snapshot="!!summary" :rows="0" label="正在读取近 7 天的收获…" />
    <p v-if="loading && !summary && !error" class="skeleton-fill" aria-hidden="true">&nbsp;</p>
    <div v-if="error" class="harvest-error" :class="{ 'today-card-feedback': summary }" role="alert">
      <p>{{ error }}</p>
      <button type="button" :disabled="loading" @click="reload">重试读取</button>
    </div>
    <p v-if="summary && !summary.whiteCoin && !summary.heartPaperCount" role="status">近 7 天没有白金币、茱萸或心纸收获。</p>
    <template v-else-if="summary">
      <dl class="harvest-totals">
        <div>
          <dt>白金币总价值</dt>
          <dd>{{ formatCount(summary.whiteCoin) }}</dd>
          <dd v-if="summary.snapshotCoin" class="harvest-extra">含盘点新增 {{ formatCount(summary.snapshotCoin) }}</dd>
        </div>
        <div>
          <dt>心纸总数</dt>
          <dd>{{ formatCount(summary.heartPaperCount) }}<small> 张</small></dd>
          <dd v-if="summary.snapshotPaper" class="harvest-extra">含盘点新增 {{ formatCount(summary.snapshotPaper) }} 张</dd>
        </div>
      </dl>
      <template v-if="summary.top.length">
        <h3>心纸获得量前三</h3>
        <ol class="harvest-ranking">
          <li v-for="agent in summary.top" :key="agent.id">
            <span>{{ agent.name }}</span><b>{{ formatCount(agent.count) }} 张</b>
          </li>
        </ol>
      </template>
    </template>
  </section>
</template>

<script setup>
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { ArrowRight, ChartNoAxesColumnIncreasing } from '@lucide/vue'
import { listRecords } from '../../api/inventory.js'
import { rankAcquiredAgents } from '../../data/inventory/acquiredStats.js'
import { operatorName, readOperatorCatalog } from '../../store/operatorCatalog.js'
import { addCalendarDays, businessDate, businessDayStartIso, nextBusinessDayStartIso } from '../../utils/businessDay.js'
import { settleRecentHarvest } from '../inventory/inventorySettlement.js'
import TodayCardLoading from './TodayCardLoading.vue'

const props = defineProps({
  accountId: { type: String, required: true },
  userId: { type: String, required: true }
})
const loading = ref(true), error = ref(''), summary = ref(null)
const formatCount = count => count.toLocaleString('zh-CN')
let sequence = 0

async function readRecords(params, options, entityType, ticket) {
  const records = [], seen = new Set()
  let cursor
  do {
    // Item filters would omit full snapshots where both currencies are zero.
    const page = await listRecords({ ...params, entityType, cursor, limit: 100 }, options)
    if (ticket !== sequence) return
    for (const record of page.items) {
      if (record.account_id !== params.accountId || record.entity_type !== entityType ||
          record.entries.some(({ count }) => !Number.isSafeInteger(count) || (count < 0 && record.record_type !== 'resource_delta'))) {
        throw new Error('收获统计响应格式不正确')
      }
      records.push(record)
    }
    cursor = page.next_cursor
    if (seen.has(cursor)) throw new Error('记录分页游标重复')
    seen.add(cursor)
  } while (cursor)
  return records
}

async function reload() {
  const ticket = ++sequence
  const today = businessDate()
  const params = {
    accountId: props.accountId,
    from: businessDayStartIso(addCalendarDays(today, -7)),
    to: nextBusinessDayStartIso(today)
  }
  const options = { fresh: true, expectedUserId: props.userId }
  loading.value = true
  try {
    const [items, papers] = await Promise.all([
      readRecords(params, options, 'item', ticket),
      readRecords(params, options, 'agent', ticket),
      readOperatorCatalog().catch(() => null)
    ])
    if (ticket !== sequence) return
    const { agents, whiteCoin, snapshotCoin, snapshotPaper } = settleRecentHarvest(items.concat(papers), addCalendarDays(today, -6))
    const ranking = rankAcquiredAgents(agents, id => operatorName(id))
    summary.value = {
      whiteCoin, snapshotCoin, snapshotPaper,
      heartPaperCount: ranking.reduce((total, agent) => total + agent.count, 0),
      top: ranking.slice(0, 3)
    }
    error.value = ''
  } catch (err) {
    if (ticket !== sequence) return
    if ([401, 403, 404].includes(err?.status) || err?.code === 'account_not_found') summary.value = null
    error.value = '收获统计暂时无法读取，请重试。'
  } finally {
    if (ticket === sequence) loading.value = false
  }
}

onMounted(reload)
onBeforeUnmount(() => { sequence++ })
defineExpose({ reload })
</script>

<style scoped>
.today-recent-harvest { position: relative; color: var(--ink); border: 1px solid var(--line); background: var(--surface); }
.harvest-heading h2 { color: var(--theme-strong-text, var(--tea)); font-family: var(--font-s); }
.harvest-heading a { color: var(--theme-accent-text, var(--accent-strong)); }
.harvest-heading a, .harvest-error button { font-size: 13px; font-weight: 700; }
.harvest-heading a:focus-visible, .harvest-error button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.harvest-totals { background: var(--cream); border-radius: 8px; }
.harvest-totals dt, p { color: var(--muted); font-size: 13px; line-height: 1.6; }
.harvest-totals dd { font: 800 24px/1.3 var(--font-d); overflow-wrap: anywhere; }
.harvest-totals .harvest-extra { color: var(--muted); font: 400 13px/1.6 var(--font-b); }
.harvest-totals small { font: 600 13px var(--font-b); }
h3 { font-size: 13px; }
.harvest-ranking { font-size: 13px; }
.harvest-ranking b { font-variant-numeric: tabular-nums; white-space: nowrap; }
.harvest-error p { color: var(--theme-danger-text, var(--rouge)); }
.harvest-error button { color: var(--theme-strong-text, var(--tea)); background: var(--cream); border: 1px solid var(--line); border-radius: 6px; cursor: pointer; }
</style>
<style scoped src="./todayRecentHarvestDesktop.css"></style>
<style scoped src="./todayRecentHarvestMobile.css"></style>
