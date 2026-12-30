<template>
  <div>
    <!-- 顶部 4 指标单行紧凑条 -->
    <section class="sh-kpi-strip" aria-label="据点派遣核心收益">
      <div class="sh-kpi-cell">
        <span class="sh-kpi-label"><Coins :size="13" /> 白金币总价值</span>
        <strong class="sh-kpi-val sh-pos">{{ fmt(base.value) }}</strong>
        <span class="sh-kpi-sub sh-num">
          <span>洛阳 {{ fmt(base.coin) }}</span><span>茱萸 {{ base.zhuyu }}×50</span>
          <span v-if="!base.partialLuoyangHours">平均 <b>{{ perHour }}</b>/小时</span>
        </span>
      </div>
      <div class="sh-kpi-cell">
        <span class="sh-kpi-label"><Clock :size="13" /> 派遣总时长</span>
        <strong class="sh-kpi-val">{{ fmt(base.hours) }}<small>小时</small></strong>
        <span class="sh-kpi-sub sh-num">
          <span>洛阳 {{ fmt(base.luoyangHours) }} 小时</span>
          <span>寿春 {{ fmt(base.shouchunHours) }} 小时</span>
          <span v-if="base.partialHours">部分派遣缺少时长</span>
        </span>
      </div>
      <div class="sh-kpi-cell">
        <span class="sh-kpi-label"><Flame :size="13" /> 白金币最多的一天</span>
        <strong class="sh-kpi-val">{{ base.frenzyDays.length ? base.days[base.frenzyDays[0]]?.short : '—' }}</strong>
        <div class="sh-kpi-sub">
          <button
            v-for="idx in base.frenzyDays"
            :key="'f-' + idx"
            type="button"
            class="sh-mini-tag is-gold sh-hit-sm"
            @click="selectedDayIdx = idx"
          >
            查看当天
          </button>
          <span v-if="!base.frenzyDays.length">本期暂无</span>
        </div>
      </div>
      <div class="sh-kpi-cell">
        <span class="sh-kpi-label"><Sparkles :size="13" /> 幸运日</span>
        <strong class="sh-kpi-val">{{ base.luckyDays.length }}<small>天</small></strong>
        <div class="sh-kpi-sub">
          <button
            v-for="idx in base.luckyDays"
            :key="'l-' + idx"
            type="button"
            class="sh-mini-tag is-rouge sh-hit-sm"
            @click="selectedDayIdx = idx"
          >
            {{ base.days[idx]?.short }}
          </button>
          <span v-if="!base.luckyDays.length">本期暂无</span>
        </div>
      </div>
    </section>

    <!-- 主体两栏：左 关注回响 + 收获日历条，右 心纸掉落排行（桌面 3 列瘦身卡） -->
    <div class="sh-base-grid">
      <div class="sh-side-stack">
        <!-- 关注回响（桌面和手机均一行两格） -->
        <section class="sh-card sh-report-panel sh-fav-panel">
          <div class="sh-card-head">
            <h3 class="sh-card-title">
              <Star :size="15" />
              <span>关注回响</span>
            </h3>
            <span class="sh-num sh-muted sh-segments" style="font-size: 12px;">
              <span>共 <b class="sh-pos">+{{ fmt(favTotal) }}</b> 张</span><span>占 {{ favShare }}%</span>
            </span>
          </div>
          <div class="sh-card-body sh-report-scroll" tabindex="0" role="region" aria-label="关注回响">
            <div class="sh-fav-grid">
              <div
                v-for="fav in favoriteEchoes"
                :key="fav.id"
                class="sh-fav-card"
              >
                <span class="sh-ava" :data-rarity="xinzhiRarity(fav.agent.id, fav.agent.q)">
                  <img
                    v-if="!failedIcons.has(fav.agent.id)"
                    class="xinzhi-icon"
                    :src="xinzhiIcon(fav.agent)"
                    :data-rarity="xinzhiRarity(fav.agent.id, fav.agent.q)"
                    :alt="fav.agent.name"
                    @load="onXinzhiLoad"
                    @error="onXinzhiError($event, fav.agent.id)"
                  />
                  <span v-else class="sh-ava-letter">{{ fav.agent.name.slice(0, 1) }}</span>
                </span>
                <div class="sh-fav-info">
                  <strong class="sh-fav-name">{{ fav.agent.name }}</strong>
                  <b class="sh-num sh-pos sh-fav-num">+{{ fav.n }}</b>
                </div>
              </div>
            </div>
          </div>
        </section>

        <!-- 30 日白金币最多日与幸运日节奏条 -->
        <section class="sh-card sh-report-panel sh-harvest-days">
          <div class="sh-card-head">
            <h3 class="sh-card-title">收获日分布</h3>
            <div style="display: flex; align-items: center; gap: 10px; font-size: 11px; color: var(--ink-60);">
              <span style="display: inline-flex; align-items: center; gap: 4px;">
                <i class="sh-dot-frenzy" /> 白金币最多
              </span>
              <span style="display: inline-flex; align-items: center; gap: 4px;">
                <i class="sh-dot-lucky" /> 幸运日
              </span>
            </div>
          </div>
          <div class="sh-card-body sh-report-scroll" tabindex="0" role="region" aria-label="收获日分布">
            <div class="sh-frenzy-grid">
              <button
                v-for="(d, idx) in base.days"
                :key="d.date"
                type="button"
                class="sh-frenzy-day"
                :class="{
                  'is-frenzy': base.frenzyDays.includes(idx),
                  'is-lucky': base.luckyDays.includes(idx),
                  'is-selected': selectedDayIdx === idx
                }"
                @click="selectedDayIdx = idx"
              >
                <span>{{ d.short }}</span>
                <span class="sh-frenzy-dots">
                  <i v-if="base.frenzyDays.includes(idx)" class="sh-dot-frenzy" />
                  <i v-if="base.luckyDays.includes(idx)" class="sh-dot-lucky" />
                </span>
              </button>
            </div>

            <!-- 选中日摘要 -->
            <div class="sh-day-kpi" style="margin-top: 10px; margin-bottom: 0;">
              <div style="font-size: 12px;">
                <strong>{{ selectedDay.label }} {{ selectedDay.dow }}</strong>
                <span v-if="isSelectedFrenzy" class="sh-mini-tag is-gold" style="margin-left: 6px;">白金币最多</span>
                <span v-if="isSelectedLucky" class="sh-mini-tag is-rouge" style="margin-left: 4px;">幸运日</span>
                <div class="sh-muted sh-segments" style="margin-top: 3px;">
                  <span v-for="line in selectedDaySummary" :key="line">{{ line }}</span>
                  <span v-if="!selectedDaySummary.length">{{ selectedDayFallback }}</span>
                </div>
              </div>
              <button
                type="button"
                class="sh-btn-text"
                @click="$emit('jump-history', { date: selectedDay.date, label: selectedDay.label, source: '派遣-洛阳' })"
              >
                <span>查当日</span>
                <ArrowUpRight :size="13" />
              </button>
            </div>
          </div>
        </section>
      </div>

      <!-- 右侧：心纸掉落排行 -->
      <section class="sh-card sh-report-panel">
        <div class="sh-card-head">
          <div style="display: flex; align-items: center; gap: 8px;">
            <h3 class="sh-card-title">心纸掉落排行</h3>
            <span class="sh-num sh-muted sh-segments" style="font-size: 12px;">
              <span>{{ filteredRank.length }} 位</span><span>+{{ fmt(filteredTotal) }}</span>
            </span>
          </div>
          <div class="sh-rank-filters">
            <div class="sh-seg" role="group" aria-label="排行范围">
              <button
                type="button"
                class="sh-seg-btn"
                :class="{ 'is-active': rankScope === 'all' }" :aria-pressed="rankScope === 'all'"
                @click="rankScope = 'all'"
              >
                全部
              </button>
              <button
                type="button"
                class="sh-seg-btn"
                :class="{ 'is-active': rankScope === 'fav' }" :aria-pressed="rankScope === 'fav'"
                @click="rankScope = 'fav'"
              >
                特别关注
              </button>
            </div>
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': onlyGold }"
              :aria-pressed="onlyGold"
              @click="rankRarity = onlyGold ? 'all' : 'gold'"
            >
              只看金卡
            </button>
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': onlyRandom }"
              :aria-pressed="onlyRandom"
              @click="rankDrop = onlyRandom ? 'all' : 'random'"
            >
              只看随机掉落
            </button>
            <div class="sh-search-box sh-rank-search">
              <Search :size="13" class="sh-muted" />
              <input class="field-unstyled" v-model.trim="searchText" type="search" placeholder="找密探…" aria-label="搜索掉落排行密探" />
            </div>
          </div>
        </div>

        <div id="inventory-harvest-ranking" ref="rankScroll" class="sh-card-body sh-report-scroll"
          tabindex="0" role="region" aria-label="心纸掉落排行">
          <ol v-if="podiumRank.length" class="sh-podium" role="list" aria-label="心纸掉落前三名">
            <li
              v-for="(item, idx) in podiumRank"
              :key="item.id"
              :class="`sh-podium-place-${idx + 1}`"
              :aria-label="`${item.agent.name}，第 ${idx + 1} 名，+${item.n} 张`"
            >
              <span class="sh-podium-portrait">
                <img
                  v-if="!failedIcons.has(item.agent.id)"
                  class="xinzhi-icon"
                  :src="xinzhiIcon(item.agent)"
                  :data-rarity="xinzhiRarity(item.agent.id, item.agent.q)"
                  :alt="item.agent.name"
                  @load="onXinzhiLoad"
                  @error="onXinzhiError($event, item.agent.id)"
                />
                <span v-else class="sh-ava-letter" aria-hidden="true">{{ item.agent.name.slice(0, 1) }}</span>
                <b class="sh-podium-count">+{{ fmt(item.n) }}</b>
              </span>
              <strong class="sh-podium-name">
                <span class="sh-rank-name-text">{{ item.agent.name }}</span>
                <Star v-if="item.isFav" :size="11" class="sh-fav-star" />
              </strong>
              <span class="sh-podium-base" aria-hidden="true">
                <span class="sh-podium-medal"><Medal :size="20" /><b>{{ idx + 1 }}</b></span>
              </span>
            </li>
          </ol>
          <div v-if="visibleRank.length" class="sh-rank-grid">
            <div
              v-for="(item, idx) in visibleRank"
              :key="item.id"
              class="sh-rank-card"
              :class="{ 'is-fav': item.isFav }"
            >
              <span class="sh-rank-no" :class="{ 'is-top': idx + podiumRank.length < 3 }">{{ idx + podiumRank.length + 1 }}</span>
              <span class="sh-ava is-sm" :data-rarity="xinzhiRarity(item.agent.id, item.agent.q)">
                <img
                  v-if="!failedIcons.has(item.agent.id)"
                  class="xinzhi-icon"
                  :src="xinzhiIcon(item.agent)"
                  :data-rarity="xinzhiRarity(item.agent.id, item.agent.q)"
                  :alt="item.agent.name"
                  @load="onXinzhiLoad"
                  @error="onXinzhiError($event, item.agent.id)"
                />
                <span v-else class="sh-ava-letter">{{ item.agent.name.slice(0, 1) }}</span>
              </span>
              <span class="sh-rank-name">
                <span class="sh-rank-name-text">{{ item.agent.name }}</span>
                <Star v-if="item.isFav" :size="11" class="sh-fav-star" />
              </span>
              <div class="sh-rank-amount">
                <span v-if="item.random" class="sh-rnd-badge" title="随机掉落">随</span>
                <strong class="sh-num sh-pos sh-rank-val">+{{ item.n }}</strong>
              </div>
            </div>
          </div>
          <div v-if="!filteredRank.length" class="sh-muted" style="padding: 20px; text-align: center;">
            当前筛选条件下无心纸掉落记录
          </div>
        </div>
        <button v-if="hiddenRankCount" type="button" class="sh-still-more sh-report-footer"
          :aria-expanded="rankExpanded" aria-controls="inventory-harvest-ranking" @click="rankExpanded = !rankExpanded">
          <span>{{ rankExpanded ? '收起其余掉落' : `展开其余 ${hiddenRankCount} 位${rankTailRange}` }}</span>
          <ChevronUp v-if="rankExpanded" :size="14" />
          <ChevronDown v-else :size="14" />
        </button>
        <span class="sh-report-status" role="status">{{ rankExpanded ? `已显示全部 ${filteredRank.length} 位` : '' }}</span>
      </section>
    </div>
  </div>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { ArrowUpRight, ChevronDown, ChevronUp, Clock, Coins, Flame, Medal, Search, Sparkles, Star } from '@lucide/vue'
import { AGENT_MAP, fmt, useXinzhiIcon, xinzhiIcon } from './inventoryLedger.js'
import { usePersistedTab } from '../../utils/persistedTab.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'

const props = defineProps({
  base: { type: Object, required: true }
})

defineEmits(['jump-history'])

const { failed: failedIcons, onXinzhiLoad, onXinzhiError } = useXinzhiIcon()
const rankScope = usePersistedTab('yh_inventory_stats_base_scope', 'all', ['all', 'fav'])
const rankRarity = usePersistedTab('yh_inventory_stats_base_rarity', 'all', ['all', 'gold'])
const rankDrop = usePersistedTab('yh_inventory_stats_base_drop', 'all', ['all', 'random'])
const onlyGold = computed(() => rankRarity.value === 'gold')
const onlyRandom = computed(() => rankDrop.value === 'random')
const searchText = ref('')
const rankExpanded = ref(false)
const rankScroll = ref(null)
const selectedDayIdx = ref(0)

watch(
  () => props.base.frenzyDays,
  days => {
    selectedDayIdx.value = days.length ? days[0] : Math.max(0, props.base.days.length - 1)
  },
  { immediate: true }
)

const perHour = computed(() => {
  if (!props.base.luoyangHours) return '—'
  return (props.base.value / props.base.luoyangHours).toFixed(1)
})

const enrichedRank = computed(() =>
  props.base.rank
    .map(item => ({
      ...item,
      agent: AGENT_MAP[item.id] || { id: item.id, name: item.name || item.id },
      isFav: props.base.favorites.includes(item.id)
    }))
    .sort((a, b) => b.n - a.n)
)

const totalDrops = computed(() => enrichedRank.value.reduce((s, x) => s + x.n, 0))

const favoriteEchoes = computed(() =>
  props.base.favorites
    .map(id => {
      const found = props.base.rank.find(r => r.id === id)
      return {
        id,
        n: found ? found.n : 0,
        agent: AGENT_MAP[id] || { id, name: found?.name || id }
      }
    })
    .sort((a, b) => b.n - a.n)
)

const favTotal = computed(() => favoriteEchoes.value.reduce((s, x) => s + x.n, 0))
const favShare = computed(() =>
  totalDrops.value ? Math.round((favTotal.value / totalDrops.value) * 100) : 0
)

const filteredRank = computed(() => {
  const query = searchText.value.toLowerCase()
  return enrichedRank.value.filter(item => {
    if (query && !item.agent.name.toLowerCase().includes(query)) return false
    if (rankScope.value === 'fav' && !item.isFav) return false
    if (onlyGold.value && item.agent.q !== 5) return false
    if (onlyRandom.value && !item.random) return false
    return true
  }).map(item => onlyRandom.value ? { ...item, n: item.randomCount } : item)
    .sort((a, b) => b.n - a.n)
})

const podiumRank = computed(() => searchText.value ? [] : filteredRank.value.slice(0, 3))
const gridRank = computed(() => filteredRank.value.slice(podiumRank.value.length))

const rankLimit = computed(() => {
  const isFiltered = searchText.value || rankScope.value !== 'all' || onlyGold.value || onlyRandom.value
  return isFiltered && gridRank.value.length <= 36 ? 36 : 24
})
const visibleRank = computed(() => rankExpanded.value ? gridRank.value : gridRank.value.slice(0, rankLimit.value))
const hiddenRankCount = computed(() => Math.max(0, gridRank.value.length - rankLimit.value))
const rankTailRange = computed(() => {
  if (!hiddenRankCount.value) return ''
  const max = gridRank.value[rankLimit.value].n
  const min = gridRank.value.at(-1).n
  return min === max ? `（均为 +${min} 张）` : `（+${min} 至 +${max} 张）`
})

watch([searchText, rankScope, onlyGold, onlyRandom], () => {
  rankExpanded.value = false
  if (rankScroll.value) rankScroll.value.scrollTop = 0
})

const filteredTotal = computed(() => filteredRank.value.reduce((s, x) => s + x.n, 0))

const selectedDay = computed(
  () => props.base.days[selectedDayIdx.value] || props.base.days[0] || { date: '', label: '', dow: '' }
)
const isSelectedFrenzy = computed(() => props.base.frenzyDays.includes(selectedDayIdx.value))
const isSelectedLucky = computed(() => props.base.luckyDays.includes(selectedDayIdx.value))

const selectedDaySummary = computed(() => {
  const date = selectedDay.value.date
  const totals = new Map([['baijinbi', null], ['zhuyu', null]])
  for (const row of props.base.records) {
    if (row.date !== date) continue
    for (const [id, name, count] of row.lines) {
      const item = totals.get(id) ?? { name, count: 0 }
      item.count += count
      totals.set(id, item)
    }
  }
  return [...totals.values()].filter(item => item !== null).map(({ name, count }) => `${name} +${fmt(count)}`)
})
const selectedDayFallback = computed(() => {
  if (isSelectedFrenzy.value) return '本期洛阳白金币最高日'
  return '当日无洛阳派遣流水'
})
</script>
