<template>
  <section class="share-sheet" data-theme="light" :class="'view-' + view">
    <img class="sheet-bamboo" :src="deco('bamboo')" alt="" aria-hidden="true" />
    <img class="sheet-mountains" :src="deco('mountains')" alt="" aria-hidden="true" />

    <header class="sheet-head">
      <div class="sheet-title">
        <p class="sheet-kicker">招募记录</p>
        <h1>{{ pool.name }}</h1>
        <p class="sheet-meta"><span class="sheet-type">{{ pool.type }}</span>{{ pool.dateLabel }}</p>
      </div>
      <ul v-if="pool.upAgents.length" class="sheet-up" aria-label="UP 密探">
        <li v-for="agent in pool.upAgents" :key="agent.id">
          <RecruitmentShareAvatar class="sheet-up-avatar" :avatar="agent.avatar" :name="agent.name" :rarity="5" />
          <span>{{ agent.name }}</span>
        </li>
      </ul>
    </header>

    <section class="sheet-stats" aria-label="本池统计">
      <div class="stat-hero">
        <div><strong :class="{ compact: summary.known_total_pulls >= 100000 }">{{ summary.known_total_pulls?.toLocaleString() ?? '—' }}</strong><small v-if="summary.known_total_pulls != null">抽</small><span>已知总抽数</span></div>
        <div><strong :class="{ compact: summary.gold_count >= 1000 }">{{ summary.gold_count ?? '—' }}</strong><small v-if="summary.gold_count != null">次</small><span>绝密</span></div>
        <div class="stat-pity">
          <strong>{{ summary.progress ?? '—' }}</strong><small v-if="summary.progress != null">抽</small>
          <span>{{ summary.progress == null ? '保底进度未知' : `当前已垫 · 距保底 ${40 - summary.progress} 抽` }}</span>
          <i class="pity-rail" aria-hidden="true"><b :style="{ width: (summary.progress ?? 0) / 40 * 100 + '%' }"></b></i>
        </div>
      </div>
      <dl class="stat-row">
        <div><dt>平均出金</dt><dd>{{ summary.average_gold_pulls ?? '—' }}<small v-if="summary.average_gold_pulls != null">抽</small></dd></div>
        <div><dt>4 星</dt><dd>{{ summary.four_star_count ?? '—' }}<small v-if="summary.four_star_count != null">次</small></dd></div>
        <template v-if="pool.showUp">
          <div><dt>总 UP 率</dt><dd>{{ summary.total_up_rate ?? '—' }}<small v-if="summary.total_up_rate != null">%</small></dd></div>
          <div><dt>小保底不歪</dt><dd>{{ summary.small_pity_win_rate ?? '—' }}<small v-if="summary.small_pity_win_rate != null">%</small></dd></div>
          <div><dt>大保底</dt><dd>{{ summary.guaranteed_gold_count ?? '—' }}<small v-if="summary.guaranteed_gold_count != null">次</small></dd></div>
        </template>
      </dl>
    </section>

    <h2 class="sheet-section">出货记录<span>共 {{ rows.length }} 条 · 新的在前</span>
      <span class="sheet-legend" aria-hidden="true"><i v-for="item in legend" :key="item.cls"><b :class="[view === 'progress' ? 'record-bar' : 'agent-pull-badge', item.cls]"></b>{{ item.label }}</i></span>
    </h2>

    <ol v-if="view === 'progress'" class="sheet-feed" :class="{ 'is-dense': columns > 1 }" :style="{ '--cols': columns }">
      <li v-for="row in rows" :key="row.event_id" class="sheet-row" :class="{ 'is-four': row.four_star }">
        <RecruitmentShareAvatar class="sheet-row-avatar" :avatar="row.avatar" :name="row.name" :rarity="row.rarity" />
        <span class="sheet-row-track">
          <span class="record-bar" :class="barClass(row)" :style="{ width: spanWidth(row) }">
            <span class="sheet-pull"><b>{{ row.four_star ? '计次' : row.pull_span === '' ? '未知' : row.pull_span }}</b><small v-if="!row.four_star">{{ row.pull_span === '' ? '抽数' : '抽' }}</small></span>
          </span>
          <span v-if="row.up_status === 'non_up'" class="non-up-stamp sheet-stamp">歪</span>
        </span>
      </li>
    </ol>

    <ol v-else class="sheet-grid" :style="{ '--cols': columns, '--cell': columns === 5 ? '68px' : columns === 8 ? '48px' : '40px' }" :class="{ 'is-dense': columns > 5, 'is-tight': columns === 10 }">
      <li v-for="row in rows" :key="row.event_id" class="sheet-cell">
        <span class="sheet-cell-portrait">
          <RecruitmentShareAvatar class="sheet-cell-avatar" :avatar="row.avatar" :name="row.name" :rarity="row.rarity" />
          <span v-if="!row.four_star" class="agent-order-badge sheet-order">{{ row.gold_order }}</span>
          <span v-if="row.up_status === 'non_up'" class="non-up-stamp sheet-cell-stamp">歪</span>
        </span>
        <span class="agent-pull-badge sheet-badge" :class="barClass(row)">{{ row.four_star ? '4星计次' : row.pull_span === '' ? '未知' : row.pull_span + '抽' }}</span>
      </li>
    </ol>

    <footer class="sheet-foot">
      <span class="sheet-brand">YuanHub<em>招募记录</em></span>
      <span>生成于 {{ generatedAt }}</span>
    </footer>
  </section>
</template>

<script setup>
import RecruitmentShareAvatar from './RecruitmentShareAvatar.vue'
import { recordBarClass, recordSpanWidth } from './recruitmentRecordPresentation.js'

defineProps({ pool: Object, summary: Object, rows: Array, view: String, generatedAt: String, columns: Number })
const legend = [{ cls: 'bar-low', label: '≤20' }, { cls: 'bar-mid', label: '21–30' }, { cls: 'bar-high', label: '>30' }]
const deco = name => import.meta.env.BASE_URL + 'assets/operator-box/' + name + '.webp'
const barClass = row => recordBarClass(row.pull_span, row.four_star)
const spanWidth = row => recordSpanWidth(row.pull_span, row.four_star)
</script>

<style scoped src="./recruitmentRecordColors.css"></style>
<style scoped>
/* 导出模板：布局宽 540，按 2 倍导出为 1080 宽 PNG；固定浅色纸本，不跟随深色模式。 */
.share-sheet { position: relative; isolation: isolate; box-sizing: border-box; width: 540px; padding: 30px 26px 22px; background: #f8f3e8; color: #3e3023; font: 14px/1.5 var(--font-b, sans-serif); }
.share-sheet * { box-sizing: border-box; }
.sheet-bamboo, .sheet-mountains { position: absolute; left: 0; width: 100%; pointer-events: none; z-index: 0; }
.sheet-bamboo { top: 0; height: 150px; opacity: .9; }
.sheet-mountains { bottom: 0; height: 90px; }
.share-sheet > :not(img) { position: relative; z-index: 1; }

.sheet-title { min-width: 0; overflow-wrap: anywhere; }
.sheet-head { display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; }
.sheet-kicker { margin: 0 0 2px; font: 700 12px/1.4 var(--font-b); letter-spacing: .2em; color: #8f5112; }
.sheet-head h1 { margin: 0; font: 900 34px/1.2 var(--font-s, serif); color: #3e3023; }
.sheet-meta { display: flex; align-items: center; gap: 8px; margin: 6px 0 0; font: 500 12px/1.4 var(--font-d); color: #695b4b; }
.sheet-type { padding: 1px 7px; border: 1px solid #c9ac79; border-radius: 4px; font: 700 11px/1.5 var(--font-b); color: #5a4633; background: #fffaf0; }
.sheet-up { display: flex; flex: none; max-width: 200px; flex-wrap: wrap; justify-content: flex-end; gap: 10px; margin: 0; padding: 0; list-style: none; }
.sheet-up li { display: grid; max-width: 60px; overflow-wrap: anywhere; justify-items: center; gap: 4px; font: 700 12px/1.2 var(--font-s); color: #493b2c; }
.sheet-up-avatar { width: 58px !important; height: 58px !important; }


.sheet-stats { margin-top: 20px; padding: 16px 18px 14px; border: 1px solid #d8bd8c; border-radius: 8px; background: #fffaf0; }
.stat-hero { display: grid; grid-template-columns: 1.15fr .8fr 1.25fr; align-items: end; }
.stat-hero > div { display: grid; grid-template-columns: auto 1fr; align-items: baseline; column-gap: 3px; min-width: 0; }
.stat-hero > div + div { padding-left: 16px; border-left: 1px solid #e4d2ad; margin-left: 4px; }
.stat-hero strong { font: 700 38px/1 var(--font-d); color: #3e3023; font-variant-numeric: tabular-nums; }
.stat-hero strong.compact { font-size: 28px; }
.stat-hero > div:first-child strong.compact { font-size: 20px; }
.stat-hero small { font: 700 13px var(--font-b); color: #695b4b; }
.stat-hero span { grid-column: 1 / -1; margin-top: 6px; font: 500 12px/1.3 var(--font-b); color: #695b4b; white-space: nowrap; }
.stat-pity strong { color: #8f5112; }
.pity-rail { grid-column: 1 / -1; display: block; height: 4px; margin-top: 6px; border-radius: 2px; background: #efe3cc; overflow: hidden; }
.pity-rail b { display: block; height: 100%; background: #d78935; }
.stat-row { display: flex; margin: 14px 0 0; padding-top: 12px; border-top: 1px dashed #e0cfae; }
.stat-row > div { flex: 1; min-width: 0; text-align: center; }
.stat-row > div + div { border-left: 1px solid #efe3cc; }
.stat-row dt { font: 500 11px/1.3 var(--font-b); color: #695b4b; }
.stat-row dd { margin: 3px 0 0; font: 700 17px/1.2 var(--font-d); color: #493b2c; }
.stat-row small { margin-left: 1px; font: 700 11px var(--font-b); color: #695b4b; }

.sheet-section { display: flex; align-items: baseline; gap: 10px; margin: 22px 0 4px; font: 900 17px/1.3 var(--font-s); color: #3e3023; }
.sheet-section span { font: 500 12px var(--font-b); color: #695b4b; }
.sheet-legend { display: flex; gap: 10px; margin-left: auto; }
.sheet-legend i { display: flex; align-items: center; gap: 4px; font: 500 11px var(--font-d); font-style: normal; color: #695b4b; }
.sheet-legend b { display: block; width: 10px; height: 10px; padding: 0; border-radius: 2px; background-image: none; }

.sheet-feed { display: grid; grid-template-columns: repeat(var(--cols, 1), minmax(0, 1fr)); column-gap: 16px; margin: 0; padding: 0; list-style: none; }
.sheet-feed.is-dense .sheet-row { grid-template-columns: 32px minmax(0, 1fr); gap: 6px; height: 36px; }
.sheet-feed.is-dense .sheet-row-avatar { width: 32px !important; height: 32px !important; border-width: 1.5px !important; border-radius: 7px !important; }
.sheet-feed.is-dense .record-bar { min-width: 50px; max-width: calc(100% - 30px); height: 22px; padding: 0 6px; }
.sheet-feed.is-dense .bar-unknown { min-width: 62px; }
.sheet-feed.is-dense .sheet-pull b { font-size: 13px; }
.sheet-feed.is-dense .sheet-pull small { font-size: 9px; }
.sheet-feed.is-dense .sheet-stamp { width: 20px; height: 20px; font-size: 11px; border-width: 1.5px; }
.sheet-row { display: grid; grid-template-columns: 40px minmax(0, 1fr); align-items: center; gap: 12px; height: 46px; border-bottom: 1px solid #efe3cc; }
.sheet-row-avatar { width: 40px !important; height: 40px !important; border-radius: 9px !important; }
.sheet-row-track { display: flex; align-items: center; gap: 8px; min-width: 0; }
.sheet-row-track .record-bar { background-image: none; display: flex; align-items: center; flex: none; min-width: 64px; max-width: calc(100% - 40px); height: 28px; padding: 0 9px; }
.sheet-row.is-four .record-bar { opacity: .72; }
.sheet-pull { display: flex; align-items: baseline; gap: 3px; white-space: nowrap; }
.sheet-pull b { font: 700 16px/1 var(--font-d); }
.sheet-pull small { font-size: 11px; font-weight: 700; }
.sheet-stamp { display: grid; flex: none; width: 26px; height: 26px; place-items: center; font: 800 14px/1 var(--font-s); transform: rotate(-12deg); }

.sheet-grid { display: grid; grid-template-columns: repeat(var(--cols, 5), minmax(0, 1fr)); gap: 16px 8px; margin: 0; padding: 12px 0 4px; list-style: none; }
.sheet-cell { display: grid; justify-items: center; gap: 4px; min-width: 0; }
.sheet-cell-portrait { position: relative; }
.sheet-cell-avatar { width: var(--cell, 68px) !important; height: var(--cell, 68px) !important; }
.sheet-grid.is-dense { gap: 12px 4px; }
.sheet-grid.is-dense .sheet-order { top: -5px; left: -5px; min-width: 16px; padding: 1px 2px; font-size: 9px; }
.sheet-grid.is-dense .sheet-cell-stamp { top: -5px; right: -5px; width: 18px; height: 18px; font-size: 10px; border-width: 1.5px; }
.sheet-grid.is-dense .sheet-badge { padding: 1px 4px; font-size: 9.5px; }
.sheet-grid.is-tight .sheet-order { left: -3px; }
.sheet-grid.is-tight .sheet-cell-stamp { right: -3px; }
.sheet-order { position: absolute; top: -6px; left: -6px; z-index: 2; min-width: 20px; padding: 2px 3px; font: 700 11px/1.2 var(--font-d); text-align: center; }
.sheet-cell-stamp { position: absolute; top: -6px; right: -7px; z-index: 2; display: grid; width: 24px; height: 24px; place-items: center; background: #fffaf0; font: 800 13px/1 var(--font-s); transform: rotate(-12deg); }
/* 半透明浅色边框叠在徽章底色上，避免画布解析 color-mix。 */
.share-sheet .agent-pull-badge { border-color: rgba(255, 253, 246, .3); }
.sheet-badge { padding: 2px 6px; font: 700 11px/1.3 var(--font-d); white-space: nowrap; }

.sheet-foot { display: flex; justify-content: space-between; align-items: baseline; gap: 16px; margin-top: 18px; padding-top: 10px; border-top: 1px solid #d8c5a3; font: 11px var(--font-b); color: #695b4b; }
.sheet-brand { font: 800 13px var(--font-d); color: #5a4633; }
.sheet-brand em { margin-left: 6px; font: 500 11px var(--font-b); font-style: normal; color: #8a7a66; }
</style>
