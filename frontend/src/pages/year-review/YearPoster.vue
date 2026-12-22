<template>
  <article ref="posterRoot" class="yp-sheet" data-theme="light" :aria-label="m.year + ' 年度回顾分享图'">
    <div class="yp-pattern" :style="{ backgroundImage: `url(${sharePatternUrl})` }" aria-hidden="true"></div>

    <header class="yp-topbar">
      <div class="yp-brand">
        <img class="yp-logo" :src="logoUrl" alt="YuanHub" width="26" height="26" crossorigin="anonymous" />
        <span class="yp-brand-title">YuanHub · {{ m.year }} 年度记录</span>
      </div>
      <span class="yp-span">{{ m.spanLabel }}</span>
    </header>

    <section class="yp-cover">
      <div class="yp-cover-glow" aria-hidden="true"></div>
      <div class="yp-cover-year-bg" aria-hidden="true">{{ m.year }}</div>

      <div class="yp-cover-top">
        <div class="yp-cover-kicker">
          <span class="yp-year-pill">{{ m.year }}</span>
          <span class="yp-game-tag">{{ m.game }}</span>
        </div>
        <h1 class="yp-cover-title">
          <span>这一年，</span>
          <span class="yp-nowrap">在 YuanHub 记下的事</span>
        </h1>
      </div>

      <div v-if="coverAnchor" class="yp-anchor">
        <div class="yp-anchor-main">
          <span class="yp-anchor-label">
            <CalendarDays v-if="coverAnchor.kind === 'rec'" :size="14" aria-hidden="true" />
            <Sparkles v-else-if="coverAnchor.kind === 'pulls'" :size="14" aria-hidden="true" />
            <BookOpen v-else :size="14" aria-hidden="true" />
            {{ coverAnchor.label }}
          </span>
          <div class="yp-anchor-num">
            <strong>{{ coverAnchor.value }}</strong>
            <small>{{ coverAnchor.unit }}</small>
          </div>
          <p class="yp-anchor-sub">{{ coverAnchor.sub }}</p>
        </div>

        <div v-if="m.recMonths.length" class="yp-anchor-rhythm">
          <div class="yp-rhythm-bars" :class="{ 'is-dense': m.recMonths.length > 6 }" aria-hidden="true">
            <span
              v-for="row in m.recMonths"
              :key="row.m"
              class="yp-rbar"
              :class="{ peak: row.m === m.recBusiest?.m }"
              :style="{ height: Math.max(row.n ? 16 : 6, pct(row.n, m.recPeak)) + '%' }"
            ></span>
          </div>
          <div class="yp-rhythm-foot">
            <span>{{ m.recMonths[0].m }}–{{ m.recMonths[m.recMonths.length - 1].m }} 月趋势</span>
            <b v-if="m.recBusiest">{{ m.recBusiest.m }} 月最多</b>
          </div>
        </div>

        <div v-else-if="coverAnchor.sideText" class="yp-anchor-side">
          <span>{{ coverAnchor.sideLabel }}</span>
          <strong>{{ coverAnchor.sideText }}</strong>
        </div>
      </div>

      <div v-if="m.rec?.modules?.length" class="yp-cover-mods">
        <div class="yp-mod-bar" aria-hidden="true">
          <span
            v-for="mod in m.rec.modules"
            :key="mod.key"
            :class="'mod-' + mod.key"
            :style="{ width: Math.max(8, pct(mod.n, m.rec.total)) + '%' }"
          ></span>
        </div>
        <div class="yp-mod-items">
          <span v-for="mod in m.rec.modules" :key="mod.key">
            <i :class="'mod-' + mod.key"></i>{{ mod.label }} <b>{{ num(mod.n) }}</b>
          </span>
        </div>
      </div>
    </section>

    <section v-if="m.pulls || m.coin" class="yp-core">
      <div v-if="m.pulls" class="yp-pulls-band">
        <div class="yp-pulls-left">
          <span class="yp-band-kicker">
            <Sparkles :size="14" aria-hidden="true" />
            {{ m.pulls.incomplete ? '卡池已记录抽数' : m.year + ' 卡池共抽' }}
          </span>
          <div class="yp-pulls-big">
            <strong>{{ num(m.pulls.total) }}</strong>
            <small>抽</small>
          </div>
        </div>

        <div class="yp-pulls-facts">
          <div class="yp-pf-item">
            <span>绝密出金</span>
            <strong class="is-accent">{{ m.pulls.golds }}<small>次</small></strong>
          </div>
          <div class="yp-pf-item">
            <span>涉及卡池</span>
            <strong>{{ m.pools.length }}<small>个</small></strong>
          </div>
          <div v-if="m.perGold" class="yp-pf-item">
            <span>平均出金</span>
            <strong>{{ m.perGold }}<small>抽</small></strong>
          </div>
          <div v-else-if="m.pulls.fourStars" class="yp-pf-item">
            <span>机密密探</span>
            <strong>{{ m.pulls.fourStars }}<small>位</small></strong>
          </div>
        </div>
      </div>

      <div v-if="m.coin" class="yp-coin-card">
        <div class="yp-coin-head">
          <div class="yp-coin-title">
            <img :src="itemIconUrl('baijinbi')" data-item-icon alt="" width="22" height="22" crossorigin="anonymous" />
            <h2>白金币收进与消耗</h2>
          </div>
          <span v-if="m.balance" class="yp-balance-pill">
            {{ dot(m.balance.date) }} 余额 {{ num(m.balance.value) }}（{{ m.balance.tickets }} 符传）
          </span>
        </div>

        <div class="yp-coin-grid">
          <div class="yp-coin-col is-in">
            <div class="yp-coin-row">
              <span class="yp-coin-label">收进</span>
              <strong class="yp-coin-num">{{ num(m.coin.collected) }}</strong>
            </div>
            <div class="yp-coin-track">
              <span class="yp-coin-fill" :style="{ width: (m.coin.collected && Math.max(8, pct(m.coin.collected, m.coinMaxPair))) + '%' }"></span>
            </div>
          </div>
          <div class="yp-coin-col is-out">
            <div class="yp-coin-row">
              <span class="yp-coin-label">消耗</span>
              <strong class="yp-coin-num">{{ num(m.coin.spent) }}</strong>
            </div>
            <div class="yp-coin-track">
              <span class="yp-coin-fill" :style="{ width: (m.coin.spent && Math.max(8, pct(m.coin.spent, m.coinMaxPair))) + '%' }"></span>
            </div>
          </div>
        </div>

        <div v-if="m.coin.spentParts.length || m.coin.estimated" class="yp-coin-foot">
          <div v-if="m.coin.spentParts.length" class="yp-coin-parts">
            <span v-for="(part, i) in m.coin.spentParts" :key="part.key" class="yp-nowrap">
              <template v-if="i === 0">消耗去向 · </template>{{ spentLabel(part) }}
            </span>
          </div>
          <div v-if="m.coin.estimated">收支含按库存变化估算的部分</div>
        </div>
      </div>
    </section>

    <section v-if="m.recruitment" class="yp-showcase">
      <div class="yp-sec-head">
        <div class="yp-sec-title-wrap">
          <h2 class="yp-sec-title">{{ m.year }} 记下的出金</h2>
          <span class="yp-count-badge">
            共 {{ m.recruitment.goldCount }} 次<template v-if="m.hasRepeatGolds"> · {{ m.uniqueGolds.length }} 位</template>
          </span>
        </div>
        <span v-if="m.recruitment.topPool" class="yp-sec-meta">
          {{ m.recruitment.topPool.name }} 出金 {{ m.recruitment.topPool.count }} 次
        </span>
      </div>

      <div v-if="posterGoldMode === 'feature'" class="yp-gold-features" :class="'count-' + posterGoldItems.length">
        <div v-for="ev in posterGoldItems" :key="ev.id + '-' + ev.date" class="yp-gold-feature-card">
          <YrAvatar class="yp-gf-avatar" :avatar="ev.avatar" :name="ev.name" :rarity="5" />
          <div class="yp-gf-info">
            <div class="yp-gf-head">
              <strong class="yp-gf-name">{{ ev.name }}</strong>
              <span v-if="ev.count > 1" class="yp-gf-tag duplicate">×{{ ev.count }}</span>
              <span v-else class="yp-gf-tag">绝密</span>
            </div>
            <span class="yp-gf-meta">
              <template v-if="poolNameOf(ev.pool)">{{ poolNameOf(ev.pool) }}</template>
              <template v-if="poolNameOf(ev.pool) && ev.date"> · </template>
              <template v-if="ev.date">{{ dot(ev.date) }}</template>
            </span>
          </div>
        </div>
      </div>

      <div v-else-if="posterGoldMode === 'medium'" class="yp-gold-grid is-cols-5">
        <div v-for="g in posterGoldItems" :key="g.id" class="yp-gold-cell">
          <div class="yp-gold-av-wrap">
            <YrAvatar class="yp-gold-av-lg" :avatar="g.avatar" :name="g.name" :rarity="5" />
            <span v-if="g.count > 1" class="yp-gold-dup">×{{ g.count }}</span>
          </div>
          <span class="yp-gold-name">{{ g.name }}</span>
          <span v-if="g.date && !m.hasRepeatGolds" class="yp-gold-date">{{ dot(g.date) }}</span>
        </div>
      </div>

      <div v-else class="yp-gold-grid is-cols-6">
        <div v-for="g in posterGoldItems" :key="g.id" class="yp-gold-cell">
          <div class="yp-gold-av-wrap">
            <YrAvatar class="yp-gold-av-md" :avatar="g.avatar" :name="g.name" :rarity="5" />
            <span v-if="g.count > 1" class="yp-gold-dup">×{{ g.count }}</span>
          </div>
          <span class="yp-gold-name">{{ g.name }}</span>
        </div>
        <div v-if="posterGoldOverflow > 0" class="yp-gold-cell">
          <div class="yp-gold-more">还有 {{ posterGoldOverflow }} 位</div>
        </div>
      </div>

      <div v-if="m.pools.length > 0 && m.pools.length <= 2" class="yp-pool-mini-row">
        <span v-for="p in m.pools" :key="p.id" class="yp-pool-mini-chip">
          <b>{{ p.name }}</b>
          <template v-if="!p.pulls && p.incomplete">未记抽数</template>
          <template v-else>{{ p.incomplete ? '已记录 ' : '' }}{{ p.pulls }} 抽</template>
        </span>
      </div>
      <p v-else-if="m.pulls" class="yp-showcase-foot">
        涵盖 {{ m.pools.length }} 个卡池<template v-if="m.pulls.fourStars"> · 机密 {{ m.pulls.fourStars }} 位</template><template v-if="m.rec?.busiestDay"> · 单日最多记下 {{ m.rec.busiestDay.n }} 次（{{ dot(m.rec.busiestDay.date) }}）</template>
      </p>
    </section>

    <section v-else-if="rosterFaces.length" class="yp-showcase">
      <div class="yp-sec-head">
        <div class="yp-sec-title-wrap">
          <h2 class="yp-sec-title">{{ rosterTitle }}</h2>
        </div>
        <span class="yp-sec-meta">{{ m.rosterSummary }}</span>
      </div>
      <div class="yp-roster-grid" :class="{ 'is-row': rosterFaces.length <= 4 }">
        <div v-for="op in rosterFaces" :key="op.id" class="yp-roster-cell">
          <YrAvatar class="yp-roster-av" :avatar="op.avatar" :name="op.name" :rarity="op.rarity || 5" />
          <span class="yp-roster-name">{{ op.name }}</span>
        </div>
      </div>
      <p v-if="m.rec?.busiestDay" class="yp-showcase-foot">
        在 YuanHub 记下 {{ num(m.rec.total) }} 次 · 覆盖 {{ m.rec.days }} 天 · 单日最多 {{ m.rec.busiestDay.n }} 次（{{ dot(m.rec.busiestDay.date) }}）
      </p>
    </section>

    <div v-if="m.recruitment && m.roster" class="yp-roster-strip">
      <span class="yp-strip-label">名册概况</span>
      <span class="yp-strip-text">{{ m.rosterSummary }}</span>
    </div>
    <footer class="yp-footer">
      <div class="yp-footer-brand">
        <img class="yp-footer-logo" :src="logoUrl" alt="YuanHub" width="32" height="32" crossorigin="anonymous" />
        <div class="yp-footer-text">
          <strong>YuanHub</strong>
          <span>{{ m.year }} 年度记录</span>
        </div>
      </div>
      <div class="yp-footer-date">
        <span>{{ m.spanLabel }} · 共 {{ m.spanDays }} 天</span>
        <span>{{ m.cutoffLabel }}</span>
      </div>
    </footer>
  </article>
</template>

<script setup>
import { computed, ref } from 'vue'
import { BookOpen, CalendarDays, Sparkles } from '@lucide/vue'
import YrAvatar from '@/pages/recruitment/RecruitmentShareAvatar.vue'
import { itemIconUrl } from '@/store/itemCatalog.js'
import { sharePatternUrl } from '@/utils/shareImage.js'
import { dot, num, pct } from './model.js'

const props = defineProps({
  data: { type: Object, required: true },
})

const posterRoot = ref(null)
defineExpose({ posterRoot })

const m = computed(() => props.data)
const logoUrl = import.meta.env.BASE_URL + 'brand/yuanhub-logo.webp'

const coverAnchor = computed(() => {
  const d = m.value
  if (!d.pulls && !d.coin && d.roster) {
    return {
      kind: 'roster',
      label: '当前在册密探',
      value: num(d.roster.owned),
      unit: '位',
      sub: [
        d.roster.awakened ? `觉醒 ${d.roster.awakened} 位` : '',
        d.roster.fivePlus ? `五星以上 ${d.roster.fivePlus} 位` : '',
      ].filter(Boolean).join(' · ') || '已记录密探养成',
      sideLabel: d.rec ? '今年记录' : '',
      sideText: d.rec ? `${num(d.rec.total)} 次 · ${d.rec.days} 天` : '',
    }
  }
  if (d.rec) {
    return {
      kind: 'rec',
      label: '在 YuanHub 记录',
      value: num(d.rec.total),
      unit: '次',
      sub: d.rec.busiestDay
        ? `${d.rec.days} 天有记录 · 单日最多 ${d.rec.busiestDay.n} 次（${dot(d.rec.busiestDay.date)}）`
        : `${d.rec.days} 天有记录`,
    }
  }
  if (d.pulls) {
    return {
      kind: 'pulls',
      label: d.pulls.incomplete ? '卡池已记录抽数' : `${d.year} 卡池共抽`,
      value: num(d.pulls.total),
      unit: '抽',
      sub: `${d.pools.length} 个卡池 · 出金 ${d.pulls.golds} 次`,
    }
  }
  if (d.xinzhi && !d.coin && !d.recruitment) {
    const first = d.xinzhi.top[0]
    return { label: '收进最多的心纸', value: num(first.count), unit: '张', sub: first.name }
  }
  return null
})

function spentLabel(part) {
  if (part.key === 'exchange' && part.tickets) return `${part.label} ${num(part.tickets)} 张（${num(part.value)}）`
  return `${part.label} ${num(part.value)}`
}

const poolNameOf = id => m.value.pools.find(pool => pool.id === id)?.name

// 觉醒的密探太少时改列名册里的密探，与翻页里的名册页一致
const showAwakened = computed(() => m.value.roster?.awakened >= 4)
const rosterFaces = computed(() => (showAwakened.value ? m.value.roster.faces : m.value.operators?.featured || m.value.roster?.faces || []).slice(0, 6))
const rosterTitle = computed(() => showAwakened.value ? '已觉醒的密探'
  : m.value.operators?.recent ? '最近记录的密探' : m.value.roster ? '在册的密探' : '已记录的密探')

const posterGoldSource = computed(() => m.value.hasRepeatGolds || !m.value.goldEvents.length || m.value.goldEvents.length > 10
  ? m.value.uniqueGolds
  : m.value.goldEvents)

const posterGoldMode = computed(() => {
  const len = posterGoldSource.value.length
  if (len <= 3) return 'feature'
  if (len <= 10) return 'medium'
  return 'dense'
})

const posterGoldItems = computed(() => {
  const list = posterGoldSource.value
  if (list.length <= 24) return list
  return list.slice(0, 23)
})

const posterGoldOverflow = computed(() => {
  const list = posterGoldSource.value
  return list.length > 24 ? list.length - 23 : 0
})
</script>

<style scoped src="./yearPoster.css"></style>
