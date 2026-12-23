<template>
  <section class="share-sheet" data-theme="light" :class="['view-' + view, { 'share-all-sheet': report }]">
    <div class="sheet-pattern" :style="{ backgroundImage: `url(${patternUrl})` }" aria-hidden="true"></div>

    <header class="sheet-head">
      <div class="sheet-title">
        <p class="sheet-kicker">招募记录</p>
        <h1>{{ report ? report.title : pool.name }}</h1>
        <p v-if="report" class="sheet-meta"><span class="sheet-type">{{ report.game }}</span><span>{{ report.range }}</span></p>
        <p v-else class="sheet-meta"><span class="sheet-type">{{ pool.type }}</span><span>{{ pool.dateLabel }}</span></p>
      </div>
      <ul v-if="!report && pool.upAgents.length" class="sheet-up" aria-label="UP 密探">
        <li v-for="agent in pool.upAgents" :key="agent.id">
          <RecruitmentShareAvatar class="sheet-up-avatar" :avatar="agent.avatar" :name="agent.name" :rarity="5" />
          <span>{{ agent.name }}</span>
        </li>
      </ul>
    </header>

    <section v-if="report" class="sheet-card sheet-stats" aria-label="招募统计">
      <div class="stat-hero">
        <div><strong>{{ report.all.pulls?.toLocaleString() ?? '—' }}</strong><small v-if="report.all.pulls != null">抽</small><span>已知总抽数</span></div>
        <div><strong>{{ report.all.golds }}</strong><small>次</small><span>绝密</span></div>
        <div><strong>{{ report.all.average ?? '—' }}</strong><small v-if="report.all.average != null">抽</small><span>平均出金</span></div>
      </div>
      <div class="stat-groups">
        <dl v-for="group in report.groups" :key="group.label">
          <div class="group-name"><dt>{{ group.label }}</dt><dd>{{ group.pulls.toLocaleString() }}<small>抽</small></dd></div>
          <div><dt>绝密</dt><dd>{{ group.golds }}</dd></div>
          <div v-if="group.missed != null"><dt>歪</dt><dd class="is-missed">{{ group.missed }}</dd></div>
          <div><dt>平均</dt><dd>{{ group.average ?? '—' }}</dd></div>
        </dl>
      </div>
    </section>
    <section v-else class="sheet-card sheet-stats" aria-label="本池统计">
      <div class="stat-hero">
        <div>
          <strong :class="{ compact: summary.known_total_pulls >= 100000 }">{{ summary.known_total_pulls?.toLocaleString() ?? '—' }}</strong>
          <small v-if="summary.known_total_pulls != null">抽</small>
          <span>已知总抽数</span>
        </div>
        <div>
          <strong :class="{ compact: summary.gold_count >= 1000 }">{{ summary.gold_count ?? '—' }}</strong>
          <small v-if="summary.gold_count != null">次</small>
          <span>绝密</span>
        </div>
      </div>
      <dl class="stat-row">
        <div><dt>平均出金</dt><dd>{{ summary.average_gold_pulls ?? '—' }}<small v-if="summary.average_gold_pulls != null">抽</small></dd></div>
        <template v-if="pool.showUp">
          <div><dt>总 UP 率</dt><dd>{{ summary.total_up_rate ?? '—' }}<small v-if="summary.total_up_rate != null">%</small></dd></div>
          <div><dt>小保底不歪</dt><dd>{{ summary.small_pity_win_rate ?? '—' }}<small v-if="summary.small_pity_win_rate != null">%</small></dd></div>
          <div><dt>大保底</dt><dd>{{ summary.guaranteed_gold_count ?? '—' }}<small v-if="summary.guaranteed_gold_count != null">次</small></dd></div>
        </template>
      </dl>
    </section>

    <p v-if="report" class="sheet-legend" aria-hidden="true">
      <span>{{ report.pools.length }} 个卡池，从新到旧</span>
      <i v-for="item in legend" :key="item.cls"><b :class="item.cls"></b>{{ item.label }}</i>
    </p>
    <section v-for="section in report ? report.pools : [{ rows }]" :key="section.id" class="sheet-card" :class="report ? 'pool' : 'sheet-records'" aria-label="出货记录">
      <header v-if="report" class="pool-head">
        <div class="pool-title">
          <h2>{{ section.name }}</h2>
          <p><span class="sheet-type">{{ section.type }}</span>{{ section.dateLabel }}</p>
        </div>
        <ul v-if="section.ups.length" class="pool-up">
          <li v-for="agent in section.ups" :key="agent.id"><RecruitmentShareAvatar class="pool-up-avatar" :avatar="agent.avatar" :name="agent.name" :rarity="5" /></li>
        </ul>
        <p class="pool-total"><b>{{ section.total?.toLocaleString() ?? '—' }}</b><small v-if="section.total != null">抽</small></p>
      </header>
      <h2 v-else class="sheet-section">
        出货记录
        <span class="sheet-count">共 {{ rows.length }} 条</span>
        <span v-if="rows.length" class="sheet-legend" aria-hidden="true">
          <i v-for="item in legend" :key="item.cls">
            <b :class="[view === 'progress' ? 'record-bar' : 'agent-pull-badge', item.cls]"></b>{{ item.label }}
          </i>
        </span>
      </h2>

      <p v-if="!section.rows.length" class="sheet-empty">暂无绝密记录</p>
      <ol v-else-if="view === 'progress'" class="sheet-feed">
        <li v-for="row in section.rows" :key="row.event_id" class="sheet-row">
          <RecruitmentShareAvatar class="sheet-row-avatar" :avatar="row.avatar" :name="row.name" :rarity="row.rarity" />
          <span class="sheet-row-track">
            <span class="meter-fill" :class="recordBarClass(row.pull_span)" :style="{ width: recordSpanWidth(row.pull_span) }"></span>
          </span>
          <span class="sheet-pull" :class="recordBarClass(row.pull_span)">
            <small v-if="isUnknown(row)">未知</small>
            <template v-else><b>{{ row.pull_span }}</b><small>抽</small></template>
          </span>
          <span v-if="!section.permanent && row.up_status === 'non_up'" class="non-up-stamp sheet-stamp">歪</span>
        </li>
      </ol>

      <ol v-else class="sheet-grid" :style="{ '--cols': columns, '--cell': columns === 5 ? '64px' : columns === 8 ? '46px' : '38px' }" :class="{ 'is-dense': columns > 5, 'is-tight': columns === 10 }">
        <li v-for="row in rows" :key="row.event_id" class="sheet-cell">
          <span class="sheet-cell-portrait">
            <RecruitmentShareAvatar class="sheet-cell-avatar" :avatar="row.avatar" :name="row.name" :rarity="row.rarity" />
            <span class="agent-order-badge sheet-order" :class="{ 'is-long': row.gold_order >= 1000 }">{{ row.gold_order }}</span>
            <span v-if="row.up_status === 'non_up'" class="non-up-stamp sheet-cell-stamp">歪</span>
          </span>
          <span class="agent-pull-badge sheet-badge" :class="recordBarClass(row.pull_span)">{{ isUnknown(row) ? '未知' : row.pull_span + '抽' }}</span>
        </li>
      </ol>
    </section>

    <p v-if="report?.empty.count" class="sheet-empty">另有 {{ report.empty.count }} 个卡池未出绝密，共 {{ report.empty.pulls }} 抽</p>
    <footer class="sheet-foot">
      <div class="sheet-brand-wrap">
        <img class="sheet-logo" :src="logoUrl" alt="YuanHub" width="34" height="34" />
        <span class="sheet-brand">
          <strong>YuanHub</strong>
          <em>招募记录</em>
        </span>
      </div>
      <span class="sheet-date">生成于 {{ generatedAt }}</span>
    </footer>
  </section>
</template>

<script setup>
import RecruitmentShareAvatar from './RecruitmentShareAvatar.vue'
import { recordBarClass, recordSpanWidth } from './recruitmentRecordPresentation.js'
import { sharePatternUrl as patternUrl } from './recruitmentShareImage.js'

defineProps({ pool: Object, summary: Object, rows: Array, view: String, generatedAt: String, columns: Number, report: Object })
const legend = [{ cls: 'bar-low', label: '≤20' }, { cls: 'bar-mid', label: '21–30' }, { cls: 'bar-high', label: '>30' }]
const logoUrl = import.meta.env.BASE_URL + 'brand/yuanhub-logo.webp'
const isUnknown = row => row.pull_span == null || row.pull_span === ''
</script>

<style scoped src="./recruitmentRecordColors.css"></style>
<style scoped>
.share-sheet {
  position: relative;
  isolation: isolate;
  overflow: hidden;
  box-sizing: border-box;
  width: 540px;
  padding: 26px 22px 20px;
  background-color: var(--paper);
  background-image: linear-gradient(135deg, var(--paper) 0%, var(--cream) 58%, var(--paper) 100%);
  color: var(--ink);
  font: 14px/1.5 var(--font-b, sans-serif);
}
.share-sheet * { box-sizing: border-box; }

.sheet-pattern { position: absolute; inset: 0; z-index: 0; pointer-events: none; background-repeat: repeat; background-position: 64px -78px; background-size: 1120px 1120px; opacity: .075; }
.share-sheet > :not(.sheet-pattern) { position: relative; z-index: 1; }

.sheet-head { display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; padding: 0 2px; }
.sheet-title { min-width: 0; overflow-wrap: anywhere; }
.sheet-kicker { margin: 0 0 3px; font: 700 12px/1.4 var(--font-b); letter-spacing: .18em; color: var(--accent-strong); }
.sheet-head h1 { margin: 0; font: 900 32px/1.18 var(--font-s, serif); letter-spacing: .02em; color: var(--ink); }
.sheet-meta { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin: 8px 0 0; font: 500 12px/1.4 var(--font-d); color: var(--ink-60); }
/* 补偿导出时偏低的文字基线，保持标签外框不变。 */
.sheet-type { padding: .5px 8px 3.5px; border: 1px solid var(--yellow-deep); border-radius: 6px; background: var(--yellow); font: 700 11px/1.4 var(--font-b); color: var(--ink); }
.sheet-up { display: flex; flex: none; max-width: 200px; flex-wrap: wrap; justify-content: flex-end; gap: 10px; margin: 0; padding: 0; list-style: none; }
.sheet-up li { display: grid; max-width: 60px; overflow-wrap: anywhere; justify-items: center; gap: 4px; font: 700 12px/1.2 var(--font-s); color: var(--ink); }
.sheet-up-avatar { width: 58px !important; height: 58px !important; }

.sheet-card { border: 1px solid var(--line); border-radius: 16px; background: var(--surface); }

.sheet-stats { margin-top: 18px; padding: 16px 18px 14px; }
.stat-hero { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
.stat-hero > div { display: flex; flex-wrap: wrap; justify-content: center; align-items: baseline; align-content: end; column-gap: 3px; text-align: center; }
.stat-hero > div + div { border-left: 1px solid var(--line); }
.stat-hero strong { font: 700 36px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.stat-hero strong.compact { font-size: 26px; }
.stat-hero > div:first-child strong.compact { font-size: 20px; }
.stat-hero small { font: 700 13px var(--font-b); color: var(--ink-60); }
.stat-hero span { flex-basis: 100%; margin-top: 6px; font: 500 12px/1.3 var(--font-b); color: var(--ink-60); white-space: nowrap; }
.stat-row { display: flex; margin: 14px 0 0; padding-top: 12px; border-top: 1px dashed var(--line); }
.stat-row > div { flex: 1; min-width: 0; text-align: center; }
.stat-row > div + div { border-left: 1px solid var(--line); }
.stat-row dt { font: 500 11px/1.3 var(--font-b); color: var(--ink-35); }
.stat-row dd { margin: 3px 0 0; font: 700 17px/1.2 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.stat-row small { margin-left: 1px; font: 700 11px var(--font-b); color: var(--ink-60); }

.sheet-records { margin-top: 12px; padding: 15px 16px 12px; }
.sheet-section { display: flex; align-items: baseline; gap: 8px; margin: 0; padding-bottom: 10px; border-bottom: 1px solid var(--line); font: 900 16px/1.3 var(--font-s); color: var(--ink); }
.sheet-empty { margin: 12px 0; font-size: 13px; color: var(--ink-60); }
.sheet-count { font: 500 12px var(--font-b); color: var(--ink-35); }
.sheet-legend { display: flex; gap: 10px; margin-left: auto; }
.sheet-legend i { display: flex; align-items: center; gap: 4px; font: 500 11px var(--font-d); font-style: normal; color: var(--ink-60); }
.sheet-legend b { display: block; width: 10px; height: 10px; padding: 0; border-radius: 2px; background-image: none; }

.view-progress { width: 432px; padding: 22px 18px 16px; --bar-low: #087F5B; }
.view-progress .sheet-pattern { background-position: 44px -60px; background-size: 920px 920px; }
.view-progress .share-avatar { font-size: 18px; line-height: 1; }
.view-progress .sheet-head { gap: 12px; }
.view-progress .sheet-title { flex: 1; }
.view-progress .sheet-kicker { font-size: 11.5px; line-height: 1.35; letter-spacing: .16em; }
.view-progress .sheet-head h1 { font-size: 30px; line-height: 1.15; }
.view-progress .sheet-meta { gap: 7px; font-size: 11.5px; line-height: 1.35; }
.view-progress .sheet-type { padding: .75px 7px 3.25px; border-radius: 5px; font-size: 10.5px; line-height: 1.35; }
.view-progress .sheet-up { max-width: 172px; gap: 8px; }
.view-progress .sheet-up li { max-width: 54px; font-size: 11.5px; }
.view-progress .sheet-up-avatar { width: 52px !important; height: 52px !important; }

.view-progress .sheet-card { border-radius: 14px; }
.view-progress .sheet-stats { margin-top: 14px; padding: 14px 12px 12px; }
.view-progress .stat-hero > div:first-child strong.compact { font-size: 26px; }
.view-progress .stat-hero small { font-size: 12.5px; line-height: 1; }
.view-progress .stat-hero span { margin-top: 5px; font-size: 11.5px; }
.view-progress .stat-row { margin-top: 12px; padding-top: 11px; }
.view-progress .stat-row dt { font-size: 10.5px; }
.view-progress .stat-row dd { font-size: 16px; }
.view-progress .stat-row small { font-size: 10.5px; line-height: 1; }

.view-progress .sheet-records { margin-top: 10px; padding: 13px 14px 10px; }
.view-progress .sheet-section { align-items: center; gap: 7px; padding-bottom: 9px; font-size: 15px; }
.view-progress .sheet-count { font-size: 11.5px; line-height: 1.3; }
.view-progress .sheet-legend { align-items: center; gap: 9px; }
.view-progress .sheet-legend i { font-size: 10.5px; line-height: 1.2; }
.view-progress .sheet-legend b { width: 12px; height: 6px; border-radius: 3px; }
.view-progress .meter-fill.bar-low, .view-progress .sheet-legend .bar-low { background-color: var(--bar-low); }
.view-progress .meter-fill.bar-mid, .view-progress .sheet-legend .bar-mid { background-color: #F3AB36; }
.view-progress .meter-fill.bar-high, .view-progress .sheet-legend .bar-high { background-color: #C6473B; }

.sheet-feed { margin: 0; padding: 2px 0 0; list-style: none; }
.sheet-row { display: grid; grid-template-columns: 34px minmax(0, 1fr) 44px 22px; align-items: center; gap: 10px; height: 44px; border-bottom: 1px solid rgba(156, 122, 77, .17); }
.sheet-row:last-child { border-bottom: 0; }
.sheet-row-avatar { width: 34px; height: 34px; border-width: 1.5px; border-radius: 8px; }
.sheet-row-track { position: relative; display: flex; align-items: center; height: 11px; border-radius: 999px; background-color: rgba(246, 237, 208, .85); }
.sheet-row-track::before { content: ''; position: absolute; left: 50%; top: 2px; bottom: 2px; width: 1px; background-color: rgba(156, 122, 77, .26); }
.meter-fill { position: relative; z-index: 1; height: 100%; min-width: 8px; border-radius: 999px; }
.meter-fill.bar-unknown { border: 1px dashed var(--ink-35); background-color: var(--cream); }
.sheet-pull { display: flex; justify-content: flex-end; align-items: baseline; gap: 1.5px; font-variant-numeric: tabular-nums; white-space: nowrap; }
.sheet-pull.bar-low { color: var(--bar-low); }
.sheet-pull.bar-mid { color: var(--accent-strong); }
.sheet-pull b { font: 700 15.5px/1 var(--font-d); }
.sheet-pull small { font: 600 10.5px/1 var(--font-b); color: var(--ink-35); }
.sheet-stamp { display: grid; width: 22px; height: 22px; padding-bottom: 2.5px; place-items: center; border-width: 1.5px; color: var(--rouge); font: 800 12px/1 var(--font-s); transform: rotate(-12deg); }

.sheet-grid { display: grid; grid-template-columns: repeat(var(--cols, 5), minmax(0, 1fr)); gap: 16px 8px; margin: 0; padding: 14px 0 4px; list-style: none; }
.sheet-cell { display: grid; justify-items: center; gap: 5px; min-width: 0; }
.sheet-cell-portrait { position: relative; }
.sheet-cell-avatar { width: var(--cell, 64px) !important; height: var(--cell, 64px) !important; }
.sheet-order { position: absolute; top: -6px; left: -6px; z-index: 2; min-width: 20px; padding: 1px 3px 3px; font: 700 11px/1.2 var(--font-d); text-align: center; }
.sheet-cell-stamp { position: absolute; top: -6px; right: -7px; z-index: 2; display: grid; width: 24px; height: 24px; padding-bottom: 2.75px; place-items: center; background: var(--surface); font: 800 13px/1 var(--font-s); transform: rotate(-12deg); }

.share-sheet .agent-pull-badge { border-color: rgba(255, 253, 246, .3); }
.sheet-badge { padding: 1.5px 6px 2.5px; font: 700 11px/1.3 var(--font-d); white-space: nowrap; }
.sheet-badge.bar-unknown { padding-block: .5px 3.5px; }

.share-sheet .agent-pull-badge.bar-unknown { background: var(--cream); border: 1px dashed var(--ink-35); color: var(--ink-60); font-family: var(--font-b); font-weight: 600; }

.sheet-grid.is-dense { gap: 12px 4px; }
.sheet-grid.is-dense .sheet-order { top: -5px; left: -5px; min-width: 16px; padding: 1px 2px; font-size: 9px; }
.sheet-grid.is-dense .sheet-cell-stamp { top: -5px; right: -5px; width: 18px; height: 18px; padding-bottom: 3.5px; font-size: 10px; border-width: 1.5px; }
.sheet-grid.is-dense .sheet-badge { padding: .25px 4px 1.75px; font-size: 9.5px; }
.sheet-grid.is-dense .sheet-badge.bar-unknown { padding-block: 0 2px; }
.sheet-grid.is-tight .sheet-order { left: -3px; }
.sheet-grid.is-tight .sheet-order.is-long { padding: 0 1px 2px; font-size: 8px; }
.sheet-grid.is-tight .sheet-cell-stamp { right: -3px; }

.sheet-foot { display: flex; justify-content: space-between; align-items: center; gap: 16px; margin-top: 14px; padding: 2px 4px 0; }
.sheet-brand-wrap { display: flex; align-items: center; gap: 10px; }
.sheet-logo { display: block; flex: none; width: 34px; height: 34px; }
.sheet-brand { display: flex; flex-direction: column; gap: 1px; }
.sheet-brand strong { font: 800 13px/1.2 var(--font-d); letter-spacing: .04em; color: var(--tea); }
.sheet-brand em { font: 500 11px/1.2 var(--font-b); font-style: normal; color: var(--ink-35); }
.sheet-date { font: 500 11px/1.4 var(--font-d); color: var(--ink-35); }

.view-progress .sheet-foot { gap: 12px; margin-top: 12px; padding: 2px 3px 0; }
.view-progress .sheet-brand-wrap { gap: 8px; }
.view-progress .sheet-logo { width: 30px; height: 30px; }
.view-progress .sheet-brand strong { font-size: 12.5px; }
.view-progress .sheet-brand em { font-size: 10.5px; }
.view-progress .sheet-date { font-size: 10.5px; line-height: 1.35; }

.share-all-sheet .share-avatar { font-size: 15px; }
.share-all-sheet .stat-hero { grid-template-columns: 1.25fr 1fr 1fr; }
.share-all-sheet .stat-hero strong { font-size: 30px; }
.share-all-sheet .stat-hero small { font-size: 12px; }
.stat-groups { margin-top: 12px; padding-top: 5px; border-top: 1px dashed var(--line); }
.stat-groups dl { display: grid; grid-template-columns: 1fr 68px 54px 74px; align-items: baseline; margin: 0; padding: 5px 6px 3px; }
.stat-groups dl > div { display: flex; align-items: baseline; justify-content: flex-end; gap: 5px; }
.stat-groups dl > div:last-child { grid-column: 4; }
.stat-groups dl > .group-name { justify-content: flex-start; gap: 8px; }
.stat-groups dt { font: 500 11px/1.3 var(--font-b); color: var(--ink-60); }
.stat-groups .group-name dt { font: 900 14px/1.3 var(--font-s); color: var(--ink); }
.stat-groups dd { margin: 0; font: 700 15px/1.2 var(--font-d); font-variant-numeric: tabular-nums; }
.stat-groups dd.is-missed { color: var(--rouge); }
.stat-groups small { margin-left: 1px; font: 700 10.5px/1 var(--font-b); color: var(--ink-60); }

.pool { padding: 10px 12px 5px; }
.pool + .pool { margin-top: 8px; }
.pool-head { display: flex; align-items: center; gap: 12px; padding-bottom: 8px; border-bottom: 1px solid var(--line); }
.pool-title { flex: 1; min-width: 0; }
.pool-title h2 { margin: 0; font: 900 17px/1.25 var(--font-s); overflow-wrap: anywhere; }
.pool-title p { display: flex; align-items: center; gap: 6px; margin: 4px 0 0; font: 500 11px/1.3 var(--font-d); color: var(--ink-60); }
.pool-title .sheet-type { padding: 0 5px 2.5px; font-size: 10px; line-height: 1.3; }
.pool-up { display: flex; flex: none; gap: 5px; margin: 0; padding: 0; list-style: none; }
.pool-up-avatar { width: 32px; height: 32px; border-width: 1.5px; border-radius: 8px; }
.pool-total { display: flex; flex: none; align-items: baseline; justify-content: flex-end; gap: 2px; min-width: 56px; margin: 0; }
.pool-total b { font: 700 21px/1 var(--font-d); font-variant-numeric: tabular-nums; }
.pool-total small { font: 700 11px/1 var(--font-b); color: var(--ink-60); }

.share-all-sheet .sheet-legend { margin: 14px 4px 7px; font: 500 11.5px/1.3 var(--font-b); color: var(--ink-60); }
.share-all-sheet .sheet-legend span { margin-right: auto; }
.pool .sheet-row { grid-template-columns: 27px minmax(0, 1fr) 42px 20px; gap: 9px; height: 32px; border: 0; }
.pool .sheet-row-avatar { width: 27px; height: 27px; border-radius: 7px; }
.pool .sheet-row-track { height: 10px; }
.pool .sheet-row-track::before { content: none; }
.pool .sheet-pull b { font-size: 15px; }
.pool .sheet-stamp { width: 20px; height: 20px; font-size: 11px; }
.share-all-sheet .sheet-empty { margin: 10px 4px 0; font: 500 11.5px/1.4 var(--font-b); text-align: center; }
</style>
