<template>
  <section class="account-overview" :class="{ 'is-expanded': detailsOpen }" aria-label="当前账号招募摘要">
    <header class="overview-heading">
      <h2>抽卡概览</h2>
    </header>

    <section class="summary gold-statistics account-statistics" aria-label="当前账号六项核心统计">
      <div class="gold-metrics">
        <!-- 手机端收起态仅显示这 3 项核心指标 + 右侧显式展开区；桌面端通过 display: contents 与次要 3 项合并为原 6 项网格 -->
        <div class="overview-top-row">
          <dl class="metrics-primary">
            <div class="summary-item metric-total-pulls">
              <dt>
                <span class="summary-icon" aria-hidden="true"><BookOpen :size="18" /></span>
                <span class="summary-label-full">已知累计抽数</span>
                <span class="summary-label-short" aria-hidden="true">累计抽数</span>
              </dt>
              <dd class="summary-number">
                <strong>{{ summary.known_total_pulls?.toLocaleString() ?? '—' }}</strong>
                <small v-if="summary.known_total_pulls != null" class="number-unit">抽</small>
              </dd>
            </div>

            <div class="summary-item summary-average metric-average">
              <dt :title="averageMissingPulls ? '已有绝密记录，补充出货抽数后自动计算平均出金' : undefined">
                <span class="summary-icon" aria-hidden="true"><ChartNoAxesColumn :size="18" /></span>
                <span class="summary-label-full">平均出绝密抽数</span>
                <span class="summary-label-short" aria-hidden="true">平均出金</span>
              </dt>
              <dd class="summary-number">
                <strong v-if="summary.average_gold_pulls != null">{{ summary.average_gold_pulls.toFixed(2) }}</strong>
                <strong v-else-if="averageMissingPulls" class="is-reason">未填抽数</strong>
                <strong v-else>—</strong>
                <small v-if="summary.average_gold_pulls != null" class="number-unit">抽</small>
              </dd>
            </div>

            <div class="summary-item total-up-metric metric-total-up">
              <dt>
                <span class="summary-icon" aria-hidden="true"><BadgePercent :size="18" /></span>
                <span class="summary-label-full">{{ totalUpMetric.label }}</span>
                <span class="summary-label-short" aria-hidden="true">{{ totalUpMetric.label }}</span>
              </dt>
              <dd class="summary-number">
                <strong>{{ totalUpMetric.value }}</strong>
                <small v-if="totalUpMetric.unit" class="number-unit percentage-unit">{{ totalUpMetric.unit }}</small>
                <p v-if="totalUpMetric.note && !accountSamples" class="metric-subnote">{{ totalUpMetric.note }}</p>
              </dd>
            </div>
          </dl>

          <button
            type="button"
            class="overview-expand-btn"
            :aria-expanded="detailsOpen"
            aria-controls="recruitment-overview-extra recruitment-highlights"
            :aria-label="detailsOpen ? (highlightsEmpty ? '收起其余统计' : '收起其余统计与抽卡趣闻') : (highlightsEmpty ? '查看全部 6 项统计' : '查看其余 3 项统计与 3 项抽卡趣闻')"
            @click="detailsOpen = !detailsOpen"
          >
            <template v-if="detailsOpen">
              <ChevronUp :size="15" aria-hidden="true" />
              <span class="expand-main">收起</span>
            </template>
            <template v-else>
              <span class="expand-main">{{ highlightsEmpty ? '全部 6 项' : '更多统计' }}</span>
              <span class="expand-sub">
                <span>{{ highlightsEmpty ? '统计' : '与趣闻' }}</span>
                <ChevronDown :size="13" aria-hidden="true" />
              </span>
            </template>
          </button>
        </div>

        <dl id="recruitment-overview-extra" class="metrics-secondary">
          <div class="summary-item metric-early-gold">
            <dt title="提前金：距上一金 30 抽内出金">
              <span class="summary-icon" aria-hidden="true"><Gem :size="18" /></span>
              <span class="summary-label-full">提前金 / 绝密次数</span>
              <span class="summary-label-short" aria-hidden="true">提前金/绝密</span>
            </dt>
            <dd class="summary-number">
              <strong class="summary-gold-count">
                {{ summary.early_gold_count ?? '—' }}<span class="summary-count-separator"> / </span>{{ goldCount }}
              </strong>
              <small class="number-unit">次</small>
            </dd>
          </div>

          <div class="summary-item summary-permanent metric-permanent">
            <dt>
              <span class="summary-icon" aria-hidden="true"><Layers3 :size="18" /></span>
              <span class="summary-label-full">常驻池已知抽数</span>
              <span class="summary-label-short" aria-hidden="true">常驻抽数</span>
            </dt>
            <dd class="summary-number">
              <strong>{{ summary.permanent_known_total_pulls?.toLocaleString() ?? '—' }}</strong>
              <small v-if="summary.permanent_known_total_pulls != null" class="number-unit">抽</small>
            </dd>
          </div>

          <div class="summary-item guaranteed-gold-metric metric-guaranteed">
            <dt>
              <span class="summary-icon" aria-hidden="true"><Trophy :size="18" /></span>
              <span class="summary-label-full">{{ guaranteedMetric.label }}</span>
              <span class="summary-label-short" aria-hidden="true">大保底</span>
            </dt>
            <dd class="summary-number">
              <strong>{{ guaranteedMetric.value }}</strong>
              <small v-if="guaranteedMetric.unit" class="number-unit">{{ guaranteedMetric.unit }}</small>
              <p v-if="guaranteedMetric.note" class="metric-subnote">{{ guaranteedMetric.note }}</p>
            </dd>
          </div>
        </dl>
      </div>

      <p v-if="!accountSamples && totalUpMetric.note" class="mobile-sample-note">{{ totalUpMetric.note }}</p>
      <p v-if="guaranteedMetric.note" class="mobile-pity-note">大保底：{{ guaranteedMetric.note }}</p>
    </section>

    <section
      id="recruitment-highlights"
      class="recruitment-highlights"
      :class="{ 'highlights-empty': highlightsEmpty }"
      aria-label="抽卡趣闻"
    >
      <header class="highlights-heading">
        <h3>抽卡趣闻</h3>
        <p v-if="highlightsEmpty">暂无记录，记录后查看抽卡趣闻</p>
      </header>
      <div v-if="!highlightsEmpty" class="highlight-grid">
        <div
          v-for="metric in goldAgentHighlights"
          :key="metric.key"
          class="summary-item summary-agent"
          :class="'summary-' + metric.key"
        >
          <span class="summary-icon" aria-hidden="true"><component :is="metric.icon" :size="16" /></span>
          <div class="agent-metric-body">
            <span class="agent-metric-label">{{ metric.label }}</span>
            <p v-if="metric.agents == null" class="summary-empty">—</p>
            <p v-else-if="!metric.agents.length" class="summary-empty">暂无记录</p>
            <ul v-else :id="'summary-agents-' + metric.key" class="summary-agent-list">
              <li
                v-for="agent in metric.collapsible && !expandedGoldHighlights[metric.key] ? metric.agents.slice(0, 3) : metric.agents"
                :key="agent.agent_id"
              >
                <strong>{{ resolveAgentName(agent) }}</strong>
                <small>{{ agent.count }} 次</small>
              </li>
            </ul>
            <button
              v-if="metric.collapsible && metric.agents?.length > 3"
              type="button"
              class="summary-agent-toggle"
              :aria-expanded="!!expandedGoldHighlights[metric.key]"
              :aria-controls="'summary-agents-' + metric.key"
              :aria-label="`${metric.label}：${expandedGoldHighlights[metric.key] ? '收起' : '展开全部并列密探'}`"
              @click="expandedGoldHighlights[metric.key] = !expandedGoldHighlights[metric.key]"
            >
              {{ expandedGoldHighlights[metric.key] ? '收起' : `另有 ${metric.agents.length - 3} 位并列 · 展开全部` }}
            </button>
          </div>
        </div>
      </div>
    </section>
  </section>
</template>

<script setup>
import { computed, ref } from 'vue'
import { BadgePercent, BookOpen, ChartNoAxesColumn, ChevronDown, ChevronUp, Crown, Gem, Layers3, Shuffle, Trophy } from '@lucide/vue'
import { recruitmentGoldMetrics } from './recruitmentGoldStatistics.js'

const props = defineProps({
  summary: { type: Object, required: true },
  agents: { type: Array, default: () => [] }
})

const detailsOpen = ref(false)
const expandedGoldHighlights = ref({})

const goldCount = computed(() => props.summary.event_count - (props.summary.four_star_count || 0))
const averageMissingPulls = computed(() => props.summary.average_gold_pulls == null && goldCount.value > 0)
const goldMetrics = computed(() => recruitmentGoldMetrics(props.summary, true))
const totalUpMetric = computed(() => goldMetrics.value[0])
const guaranteedMetric = computed(() => goldMetrics.value[1])

const accountSamples = computed(() => {
  const s = props.summary
  return s?.pity_status !== 'not_applicable' && [s?.up_gold_count, s?.known_up_gold_count, s?.unknown_up_gold_count].every(value => value != null)
})

const goldAgentHighlights = computed(() => [
  { key: 'most-obtained', label: '抽中最多的绝密', icon: Crown, agents: props.summary.most_obtained_gold_agents, collapsible: true },
  { key: 'most-non-up', label: '歪得最多的绝密', icon: Shuffle, agents: props.summary.most_non_up_gold_agents },
  { key: 'most-permanent', label: '常驻池抽中最多的绝密', icon: Layers3, agents: props.summary.most_permanent_gold_agents, collapsible: true }
])
const highlightsEmpty = computed(() => goldAgentHighlights.value.every(metric => Array.isArray(metric.agents) && metric.agents.length === 0))

const agentNameMap = computed(() => new Map(props.agents.map(item => [item.id, item.name])))
function resolveAgentName(agent) {
  return agentNameMap.value.get(agent.agent_id) || agent.name
}
</script>

<style scoped>
.account-overview {
  container-type: inline-size;
  margin-top: 12px;
  padding: 16px 18px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: color-mix(in srgb, var(--surface) 94%, transparent);
}

.overview-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px 14px;
  margin-bottom: 10px;
}

.overview-heading h2 {
  margin: 0;
  font: 900 22px/1.35 var(--font-s);
  color: var(--theme-strong-text, var(--tea));
}

.overview-expand-btn {
  display: none;
}

.overview-expand-btn:focus-visible,
.summary-agent-toggle:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: -2px;
}

.account-statistics {
  margin: 0;
  padding: 0;
  border: 0;
  color: var(--ink);
}

.gold-metrics {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  margin: 0;
}

.overview-top-row,
.metrics-primary,
.metrics-secondary {
  display: contents;
  margin: 0;
}

.metric-total-pulls { order: 1; }
.metric-early-gold  { order: 2; }
.metric-average     { order: 3; }
.metric-permanent   { order: 4; }
.metric-total-up    { order: 5; }
.metric-guaranteed  { order: 6; }

.gold-metrics .summary-item {
  position: relative;
  min-width: 0;
  padding: 12px 10px 10px 32px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--cream) 65%, var(--surface));
}

.gold-metrics dt {
  margin: 0;
  color: var(--ink);
  font-size: 12px;
  line-height: 1.5;
}

.summary-icon {
  position: absolute;
  left: 9px;
  top: 14px;
  color: var(--theme-accent-text, var(--accent-strong));
  display: inline-flex;
}

.summary-number {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 0 4px;
  margin: 4px 0 0;
}

.summary-number strong {
  color: var(--theme-strong-text, var(--tea));
  font: 800 24px/1.25 var(--font-d);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.summary-number strong.is-reason {
  font-family: var(--font-b);
  font-size: 15px;
  font-weight: 700;
  line-height: 30px;
  color: var(--ink-60);
}

.summary-number .summary-gold-count {
  white-space: normal;
}

.summary-count-separator {
  font-size: 12px;
  font-weight: 400;
  color: var(--ink-60);
}

.number-unit {
  color: var(--ink-60);
  font-size: 12px;
  line-height: 1.5;
  white-space: nowrap;
}

.percentage-unit {
  margin-left: -2px;
}

.metric-subnote {
  flex: 1 0 100%;
  margin: 4px 0 0;
  color: var(--ink-60);
  font-size: 11px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.summary-label-short,
.mobile-sample-note,
.mobile-pity-note {
  display: none;
}

.recruitment-highlights {
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--line);
}

.highlights-heading {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 4px 12px;
  margin-bottom: 10px;
}

.highlights-heading h3 {
  margin: 0;
  font: 900 18px/1.4 var(--font-s);
  color: var(--theme-strong-text, var(--tea));
}

.highlights-heading p {
  margin: 0;
  font-size: 12px;
  color: var(--ink-60);
}

.highlights-empty .highlights-heading {
  margin-bottom: 0;
}

.highlight-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}

.summary-agent {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 12px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--cream) 65%, var(--surface));
}

.summary-agent .summary-icon {
  position: static;
  flex: none;
  padding-top: 2px;
}

.agent-metric-body {
  flex: 1;
  min-width: 0;
}

.agent-metric-label {
  display: block;
  font-size: 12px;
  line-height: 1.5;
  color: var(--ink-60);
}

.summary-agent-list {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 14px;
  list-style: none;
  margin: 4px 0 0;
  padding: 0;
}

.summary-agent-list li {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 0 6px;
}

.summary-agent-list strong {
  font: 700 15px/1.5 var(--font-b);
  color: var(--ink);
  overflow-wrap: anywhere;
}

.summary-agent-list small {
  font-size: 12px;
  color: var(--ink-60);
  white-space: nowrap;
}

.summary-empty {
  margin: 4px 0 0;
  color: var(--ink-60);
  font-size: 13px;
}

.summary-agent-toggle {
  min-height: 0;
  margin-top: 4px;
  padding: 4px 0;
  border: 0;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  font: 600 12px/1.5 var(--font-b);
  text-align: left;
  cursor: pointer;
}

@container (min-width: 900px) {
  .gold-metrics {
    grid-template-columns: repeat(6, minmax(0, 1fr));
  }
}

@media (min-width: 768px) and (max-width: 1199px) {
  .account-overview {
    margin-top: 10px;
    padding: 14px;
  }

  @container (max-width: 520px) {
    .gold-metrics {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 0 12px;
    }

    .gold-metrics .summary-item {
      padding: 10px 0;
      border-radius: 0;
      background: transparent;
      border-bottom: 1px solid var(--line);
    }

    .summary-icon {
      position: static;
      display: inline-flex;
      vertical-align: middle;
      margin-right: 5px;
    }

    .summary-number strong {
      font-size: 22px;
    }
  }
}

@media (max-width: 767px) {
  .account-overview {
    margin-top: 0;
    padding: 0;
    border-radius: 12px;
    background: var(--cream);
    overflow: hidden;
  }

  .overview-heading,
  .summary-label-full {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .gold-metrics {
    display: block;
  }

  .overview-top-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 76px;
    align-items: stretch;
  }

  .metrics-primary {
    display: grid;
    grid-template-columns: repeat(3, minmax(max-content, 1fr));
    gap: 10px;
    padding: 10px 8px 10px 12px;
  }

  .metrics-secondary {
    display: none;
  }

  .account-overview.is-expanded .metrics-secondary {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
    padding: 10px 12px;
    border-top: 1px solid var(--line);
  }

  .gold-metrics .summary-item {
    display: flex;
    flex-direction: column;
    order: 0;
    padding: 0;
    border-radius: 0;
    background: transparent;
  }

  .summary-icon,
  .metric-subnote {
    display: none;
  }

  .summary-number {
    order: -1;
    margin: 0 0 2px;
    gap: 0 2px;
    flex-wrap: nowrap;
  }

  .summary-number strong {
    font-size: 19px;
    line-height: 1.2;
  }

  .summary-number strong.is-reason {
    font-size: 13px;
    line-height: 23px;
  }

  .number-unit {
    font-size: 11px;
  }

  .percentage-unit {
    margin-left: -1px;
  }

  .gold-metrics dt {
    font-size: 12px;
    line-height: 1.35;
    color: var(--ink);
    white-space: nowrap;
  }

  .summary-label-short {
    display: inline;
  }

  .overview-expand-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    min-height: 61px;
    padding: 6px;
    border: 0;
    border-left: 1px solid var(--line);
    border-radius: 0;
    background: var(--surface);
    color: var(--theme-strong-text, var(--tea));
    font-family: var(--font-b);
    text-align: center;
    cursor: pointer;
  }

  .overview-expand-btn:active {
    background: color-mix(in srgb, var(--surface) 88%, var(--ink) 12%);
  }

  .expand-main {
    font-size: 12px;
    font-weight: 700;
    line-height: 1.25;
    white-space: nowrap;
  }

  .expand-sub {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 1px;
    font-size: 11px;
    font-weight: 600;
    line-height: 1.25;
    color: var(--ink);
    white-space: nowrap;
  }

  .account-overview.is-expanded .mobile-sample-note,
  .account-overview.is-expanded .mobile-pity-note {
    display: block;
    margin: 0;
    padding: 0 12px 8px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--ink-60);
  }

  .account-overview:not(.is-expanded) .recruitment-highlights {
    display: none;
  }

  .account-overview.is-expanded .recruitment-highlights {
    margin-top: 0;
    padding: 10px 12px 11px;
    border-top: 1px solid var(--line);
  }

  .highlights-heading {
    margin-bottom: 6px;
  }

  .highlights-heading h3 {
    font-size: 14px;
    line-height: 1.35;
  }

  .highlight-grid {
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }

  .summary-agent {
    gap: 8px;
    padding: 8px 10px;
    background: var(--surface);
    border: 1px solid var(--line);
  }

  .agent-metric-body {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 2px 10px;
  }

  .agent-metric-label {
    font-size: 12px;
    color: var(--ink-60);
  }

  .summary-agent-list {
    margin: 0;
    gap: 2px 12px;
  }

  .summary-agent-list li {
    gap: 4px;
  }

  .summary-agent-list strong {
    font-size: 14px;
  }

  .summary-agent-list small {
    font-size: 12px;
  }

  .summary-empty {
    margin: 0;
    font-size: 12px;
  }
}

@media (hover: hover) {
  .overview-expand-btn:hover {
    background: color-mix(in srgb, var(--surface) 94%, var(--ink) 6%);
  }
}
</style>
