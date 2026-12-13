<template>
  <section ref="posterRoot" class="yr-poster" data-theme="light">
    <div class="yr-poster-pattern" :style="{ backgroundImage: `url(${patternUrl})` }" aria-hidden="true"></div>

    <header class="yr-poster-head">
      <div class="yr-poster-title">
        <p class="yr-poster-kicker">YuanHub 年度回顾</p>
        <h1>{{ year }} 年度档案</h1>
        <p v-if="data.journey" class="yr-poster-meta">
          <span class="yr-poster-tag">始于 {{ fmtDot(data.journey.startDate) }}</span>
          <span>已同行 {{ data.journey.days.toLocaleString() }} 天</span>
        </p>
      </div>
      <span v-if="cover.length" class="yr-poster-cover" aria-hidden="true">
        <YrAvatar v-for="(a, i) in cover" :key="i" class="yr-poster-cover-avatar" :avatar="a.avatar" :name="a.name" :rarity="a.rarity" />
      </span>
    </header>

    <section v-if="hero.length || data.baijinbi" class="yr-poster-card yr-poster-stats" aria-label="年度统计">
      <div v-if="hero.length" class="yr-poster-hero" :style="{ '--cols': hero.length }">
        <div v-for="h in hero" :key="h.label">
          <strong>{{ h.value }}</strong><small>{{ h.unit }}</small>
          <span>{{ h.label }}</span>
        </div>
      </div>
      <dl v-if="data.baijinbi" class="yr-poster-coin">
        <img :src="asset(data.baijinbi.icon)" alt="" width="32" height="32" crossorigin="anonymous" />
        <div><dt>白金币收进</dt><dd class="yr-incoming">{{ data.baijinbi.collected.toLocaleString() }}</dd></div>
        <div><dt>白金币花出</dt><dd class="yr-outgoing">{{ data.baijinbi.spent.toLocaleString() }}</dd></div>
        <div><dt>{{ net >= 0 ? '净攒下' : '多花了' }}</dt><dd>{{ Math.abs(net).toLocaleString() }}</dd></div>
      </dl>
    </section>

    <div v-if="data.xinzhi || data.recruitment" class="yr-poster-pair" :class="{ 'yr-single': !data.xinzhi || !data.recruitment }">
      <section v-if="data.xinzhi" class="yr-poster-card yr-poster-panel" aria-label="心纸前三">
        <h2>心纸攒得最多</h2>
        <ol class="yr-poster-xz">
          <li v-for="(x, i) in data.xinzhi.top" :key="i">
            <YrAvatar class="yr-poster-xz-avatar" :avatar="x.avatar" :name="x.name" :rarity="x.rarity" />
            <span class="yr-poster-xz-main">
              <span class="yr-poster-xz-line"><b>{{ x.name }}</b><em>{{ x.count }}<small>张</small></em></span>
              <span class="yr-poster-bar"><i :style="{ width: x.count / data.xinzhi.top[0].count * 100 + '%' }"></i></span>
            </span>
          </li>
        </ol>
      </section>

      <section v-if="data.recruitment" class="yr-poster-card yr-poster-panel" aria-label="抽卡回忆">
        <h2>抽卡回忆</h2>
        <div v-if="data.recruitment.firstGold" class="yr-poster-moment">
          <YrAvatar class="yr-poster-moment-avatar" :avatar="data.recruitment.firstGold.avatar" :name="data.recruitment.firstGold.name" :rarity="5" />
          <span><em>{{ data.recruitment.firstLabel }} · {{ fmtMD(data.recruitment.firstGold.date) }}</em><b>{{ data.recruitment.firstGold.name }}</b></span>
        </div>
        <div v-if="data.recruitment.busiestDay" class="yr-poster-busy">
          <em>记录最多的一天 · {{ fmtMD(data.recruitment.busiestDay.date) }} 记下 {{ data.recruitment.busiestDay.count }} 位</em>
          <span v-if="data.recruitment.busiestDay.agents?.length" class="yr-poster-busy-row">
            <YrAvatar v-for="(a, i) in data.recruitment.busiestDay.agents" :key="i" class="yr-poster-busy-avatar" :avatar="a.avatar" :name="a.name" :rarity="5" />
          </span>
        </div>
      </section>
    </div>

    <p v-if="data.missing.length" class="yr-poster-date">{{ data.missing.join('、') }}暂不可用</p>
    <footer class="yr-poster-foot">
      <div class="yr-poster-brand">
        <img :src="logoUrl" alt="YuanHub" width="34" height="34" />
        <span><strong>YuanHub</strong><em>{{ year }} 年度回顾</em></span>
      </div>
      <span class="yr-poster-date">已记录 · 截至 {{ cutoff }}</span>
    </footer>
  </section>
</template>

<script setup>
import { computed, ref } from 'vue'
import YrAvatar from '../recruitment/RecruitmentShareAvatar.vue'

const props = defineProps({ data: Object, year: Number, cutoff: String })
const posterRoot = ref(null)
defineExpose({ posterRoot })

const base = import.meta.env.BASE_URL
const asset = p => (p ? base + p.replace(/^\//, '') : '')
const patternUrl = base + 'maayuan/maayuan-pattern.webp'
const logoUrl = base + 'brand/yuanhub-logo.webp'
const parts = d => d.split('-').map(Number)
const fmtDot = d => { const [y, m, day] = parts(d); return `${y}.${m}.${day}` }
const fmtMD = d => { const [, m, day] = parts(d); return `${m}.${day}` }

// 头部右侧叠放三位已当前已记录的密探，给海报一个视觉落点
const cover = computed(() => props.data.operators?.featured?.slice(0, 3) ?? [])
const hero = computed(() => {
  const d = props.data
  const list = []
  if (d.journey) list.push({ value: d.journey.days.toLocaleString(), unit: '天', label: '一起走过' })
  if (d.operators) list.push({ value: d.operators.count, unit: '位', label: '记录的密探' })
  if (d.recruitment) list.push({ value: d.recruitment.datedGoldCount, unit: '位', label: '已记录的绝密' })
  return list
})
const net = computed(() => (props.data.baijinbi ? props.data.baijinbi.collected - props.data.baijinbi.spent : 0))
</script>

<style scoped>
.yr-poster {
  position: relative;
  isolation: isolate;
  overflow: hidden;
  box-sizing: border-box;
  width: 540px;
  padding: 28px 22px 20px;
  background-color: var(--paper);
  background-image: linear-gradient(135deg, var(--paper) 0%, var(--cream) 58%, var(--paper) 100%);
  color: var(--ink);
  font: 14px/1.5 var(--font-b);
}
.yr-poster * { box-sizing: border-box; }
.yr-poster-pattern { position: absolute; inset: 0; z-index: 0; pointer-events: none; background-repeat: repeat; background-position: 64px -78px; background-size: 1120px 1120px; opacity: .075; }
.yr-poster > :not(.yr-poster-pattern) { position: relative; z-index: 1; }

.yr-poster-head { display: flex; justify-content: space-between; align-items: flex-end; gap: 14px; padding: 0 2px; }
.yr-poster-title { min-width: 0; }
.yr-poster-kicker { margin: 0 0 4px; font: 700 12px/1.4 var(--font-b); letter-spacing: .18em; color: var(--accent-strong); }
.yr-poster-head h1 { margin: 0; font: 900 32px/1.18 var(--font-s); letter-spacing: .02em; }
.yr-poster-meta { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin: 10px 0 0; font: 500 12px/1.4 var(--font-b); color: var(--ink-60); }
.yr-poster-tag { padding: 2px 8px; border: 1px solid var(--yellow-deep); border-radius: 6px; background: var(--yellow); font: 700 11px/1.4 var(--font-d); color: var(--ink); }
.yr-poster-cover { display: flex; flex: none; padding-bottom: 2px; }
.yr-poster-cover-avatar { width: 64px !important; height: 64px !important; border-radius: 12px !important; box-shadow: 0 0 0 3px var(--paper); }
.yr-poster-cover-avatar + .yr-poster-cover-avatar { margin-left: -18px; }
.yr-poster-cover-avatar:nth-child(2) { transform: translateY(-8px); }

.yr-poster-card { border: 1px solid var(--line); border-radius: 16px; background: var(--surface); }

.yr-poster-stats { margin-top: 18px; padding: 18px 16px 14px; }
.yr-poster-hero { display: grid; grid-template-columns: repeat(var(--cols, 3), minmax(0, 1fr)); }
.yr-poster-hero > div { display: flex; flex-wrap: wrap; justify-content: center; align-items: baseline; column-gap: 3px; min-width: 0; text-align: center; }
.yr-poster-hero > div + div { border-left: 1px solid var(--line); }
.yr-poster-hero strong { font: 700 36px/1 var(--font-d); font-variant-numeric: tabular-nums; }
.yr-poster-hero > div:first-child strong { color: var(--accent-strong); }
.yr-poster-hero small { font: 700 13px var(--font-b); color: var(--ink-60); }
.yr-poster-hero span { flex-basis: 100%; margin-top: 6px; font: 500 12px/1.3 var(--font-b); color: var(--ink-60); white-space: nowrap; }
.yr-poster-coin { display: flex; align-items: center; gap: 12px; margin: 16px 0 0; padding-top: 14px; border-top: 1px dashed var(--line); }
.yr-poster-coin img { flex: none; }
.yr-poster-coin > div { flex: 1; min-width: 0; }
.yr-poster-coin > div + div { padding-left: 12px; border-left: 1px solid var(--line); }
.yr-poster-coin dt { font: 500 11px/1.3 var(--font-b); color: var(--ink-35); }
.yr-poster-coin:first-child { margin: 0; padding: 0; border: 0; }
.yr-poster-coin dd { overflow-wrap: anywhere; margin: 3px 0 0; font: 700 19px/1.2 var(--font-d); font-variant-numeric: tabular-nums; }
.yr-poster-coin dd.yr-incoming { color: var(--accent-strong); }
.yr-poster-coin dd.yr-outgoing { color: var(--slate-deep, var(--slate)); }

.yr-poster-pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin-top: 12px; }
.yr-poster-pair.yr-single { grid-template-columns: minmax(0, 1fr); }
.yr-poster-panel { padding: 14px 14px 14px; }
.yr-poster-panel h2 { margin: 0; padding-bottom: 9px; border-bottom: 1px solid var(--line); font: 900 15px/1.3 var(--font-s); }

.yr-poster-xz { display: grid; gap: 10px; margin: 12px 0 0; padding: 0; list-style: none; }
.yr-poster-xz li { display: flex; align-items: center; gap: 9px; min-width: 0; }
.yr-poster-xz-avatar { flex: none; width: 38px !important; height: 38px !important; border-radius: 9px !important; }
.yr-poster-xz-main { display: grid; grid-template-columns: minmax(0, 1fr); flex: 1; gap: 5px; min-width: 0; }
.yr-poster-xz-line { display: flex; justify-content: space-between; align-items: baseline; gap: 6px; }
.yr-poster-xz-line b { overflow: hidden; font: 900 13px/1.2 var(--font-s); text-overflow: ellipsis; white-space: nowrap; }
.yr-poster-xz-line em { flex: none; font: 700 14px/1 var(--font-d); font-style: normal; color: var(--accent-strong); font-variant-numeric: tabular-nums; }
.yr-poster-xz-line small { margin-left: 1px; font: 600 10px var(--font-b); color: var(--ink-60); }
.yr-poster-bar { display: block; height: 4px; overflow: hidden; border-radius: 2px; background: var(--cream); }
.yr-poster-bar i { display: block; height: 100%; border-radius: inherit; background: var(--yellow-deep); }

.yr-poster-moment { display: flex; align-items: center; gap: 10px; margin-top: 12px; }
.yr-poster-moment-avatar { flex: none; width: 44px !important; height: 44px !important; }
.yr-poster-moment > span { display: grid; gap: 2px; min-width: 0; }
.yr-poster-moment em, .yr-poster-busy em { font: 500 11px/1.3 var(--font-b); font-style: normal; color: var(--ink-60); }
.yr-poster-moment b { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font: 900 16px/1.2 var(--font-s); color: var(--accent-strong); }
.yr-poster-busy { display: grid; gap: 8px; margin-top: 12px; padding-top: 10px; border-top: 1px dashed var(--line); }
.yr-poster-busy-row { display: flex; flex-wrap: wrap; gap: 6px; }
.yr-poster-busy-avatar { width: 36px !important; height: 36px !important; border-radius: 8px !important; }

.yr-poster-foot { display: flex; justify-content: space-between; align-items: center; gap: 16px; margin-top: 16px; padding: 2px 4px 0; }
.yr-poster-brand { display: flex; align-items: center; gap: 10px; }
.yr-poster-brand img { display: block; flex: none; }
.yr-poster-brand span { display: flex; flex-direction: column; gap: 1px; }
.yr-poster-brand strong { font: 800 13px/1.2 var(--font-d); letter-spacing: .04em; color: var(--tea); }
.yr-poster-brand em { font: 500 11px/1.2 var(--font-b); font-style: normal; color: var(--ink-35); }
.yr-poster-date { font: 500 11px/1.4 var(--font-d); color: var(--ink-35); }
</style>
