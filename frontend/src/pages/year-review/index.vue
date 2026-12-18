<template>
  <main id="main-content" class="yr-stage">
    <button type="button" class="yr-nav" aria-label="上一页" :disabled="index === 0" @click="go(-1)"><ChevronLeft :size="22" aria-hidden="true" /></button>

    <div class="yr-story" :class="{ 'yr-sharing': slide.key === 'summary' }" @click="onTap" @error.capture="onAvatarError">
      <div class="yr-pattern" :style="{ backgroundImage: `url(${patternUrl})` }" aria-hidden="true"></div>
      <ol class="yr-progress" aria-hidden="true">
        <li v-for="(s, i) in slides" :key="s.key" :class="{ 'yr-done': i <= index }"><span></span></li>
      </ol>
      <button type="button" class="yr-close" aria-label="关闭年度回顾" @click.stop="close"><X :size="20" aria-hidden="true" /></button>

      <Transition :key="data ? 'review' : 'status'" name="yr-fade" mode="out-in">
        <section :key="slide.key" class="yr-slide" tabindex="0" :aria-label="slide.label">
          <header class="yr-head yr-in" style="--i:0">
            <p class="yr-kicker">{{ slide.kicker || slide.label }}</p>
            <h1 aria-live="polite"><template v-for="(line, i) in slide.title" :key="i"><br v-if="i">{{ line }}</template></h1>
          </header>

          <template v-if="slide.key === 'status'">
            <router-link v-if="!owner" :to="{ path: '/login', query: { redirect: route.fullPath } }">去登录</router-link>
            <router-link v-else-if="!validYear" :to="{ name: 'year-review' }">查看最近的年度回顾</router-link>
            <button v-else-if="accountError || failed" type="button" class="yr-retry" @click="loadAccounts">重试</button>
            <router-link v-else-if="!loadingAccounts && !account" to="/user/profile#game-accounts">管理游戏账号</router-link>
          </template>
          <template v-else-if="slide.key === 'journey' || slide.key === 'empty'">
            <div v-if="data.journey" class="yr-card yr-meet yr-in" style="--i:1">
              <img :src="logoUrl" alt="" width="52" height="52" />
              <div class="yr-meet-text">
                <span>第一次记录</span>
                <b>{{ fmtDot(data.journey.startDate) }}</b>
              </div>
              <div class="yr-meet-days">
                <strong>{{ count(data.journey.days) }}</strong><small>天</small>
                <span>一起走过</span>
              </div>
            </div>
            <div v-if="slide.key === 'journey'" class="yr-card yr-toc yr-in" style="--i:2">
              <h2 class="yr-card-title">这一年已记录</h2>
              <ul>
                <li v-if="data.records">
                  <strong>{{ data.records.total.toLocaleString() }}<small>次</small></strong>
                  <span>在 YuanHub 的记录 · {{ data.records.days }} 天</span>
                </li>
                <li v-if="data.pulls">
                  <strong>{{ data.pulls.total.toLocaleString() }}<small>抽</small></strong>
                  <span>{{ data.pulls.pools.length }} 个卡池{{ data.pulls.incomplete ? ' · 已记录抽数' : '合计' }}</span>
                </li>
                <li v-if="data.operators">
                  <span class="yr-stack"><YrAvatar v-for="a in data.operators.featured.slice(0, 3)" :key="a.id" class="yr-stack-avatar" :avatar="a.avatar" :name="a.name" :rarity="a.rarity" /></span>
                  <strong>{{ data.operators.count }}<small>位</small></strong>
                  <span>当前已记录的密探</span>
                </li>
                <li v-if="data.baijinbi">
                  <img class="yr-toc-icon" :src="itemIconUrl('baijinbi')" @load="showItemIcon" @error="hideFailedItemIcon" alt="" width="40" height="40" />
                  <strong>{{ data.baijinbi.collected.toLocaleString() }}</strong>
                  <span>白金币收进</span>
                </li>
                <li v-if="data.xinzhi">
                  <img class="yr-toc-icon" :src="data.xinzhi.top[0].xinzhiIcon" :data-rarity="data.xinzhi.top[0].rarity" @load="onXinzhiLoad" @error="onHeartError" alt="" width="40" height="40" />
                  <strong class="yr-name">{{ data.xinzhi.top[0].name }}</strong>
                  <span>心纸攒得最多</span>
                </li>
                <li v-if="data.recruitment">
                  <span class="yr-stack"><YrAvatar v-for="a in data.recruitment.golds.slice(0, 3)" :key="a.id" class="yr-stack-avatar" :avatar="a.avatar" :name="a.name" :rarity="5" /></span>
                  <strong>{{ data.recruitment.goldCount }}<small>次</small></strong>
                  <span>已记录的绝密</span>
                </li>
              </ul>
            </div>
            <div v-else class="yr-card yr-empty yr-in" style="--i:2">
              <h2 class="yr-card-title">从这里开始记录</h2>
              <router-link v-for="link in emptyLinks" :key="link.to" :to="link.to">
                <img :src="link.agent ? xinzhiIconUrl(link.agent) : itemIconUrl(link.item)" :data-rarity="link.agent && xinzhiRarity(link.agent)"
                  alt="" width="36" height="36" @load="onXinzhiLoad" @error="fallbackItemIcon($event) || onHeartError($event)" />
                <span><b>{{ link.label }}</b><em>{{ link.hint }}</em></span>
                <ChevronRight :size="18" aria-hidden="true" />
              </router-link>
            </div>
            <div class="yr-context">
              <DataAccountContextBar compact is-logged-in :accounts="accounts" :account-id="activeAccount.id" :game="game" />
              <span>截至 {{ fmtDot(data.cutoff) }}</span>
            </div>
            <p v-if="data.missing.length" class="yr-note" role="alert">
              {{ data.missing.join('、') }}暂不可用 <button type="button" class="yr-retry" @click="retry++">重试</button>
            </p>
            <router-link v-else-if="slide.key !== 'empty' && !data.recruitment && !data.pulls" class="yr-note" to="/recruitment">记下今年的抽卡，绝密会出现在这里</router-link>
          </template>

          <!-- 密探：头像墙 -->
          <div v-else-if="slide.key === 'operators'" class="yr-card yr-wall yr-in" style="--i:1">
            <h2 class="yr-card-title">{{ data.operators.recent ? '最近记录的密探' : '我的密探' }}<span>共 {{ data.operators.count }} 位</span></h2>
            <ul>
              <li v-for="(a, i) in wall" :key="a.id" class="yr-in" :style="{ '--i': 2 + i * 0.35 }">
                <YrAvatar class="yr-wall-avatar" :avatar="a.avatar" :name="a.name" :rarity="a.rarity" />
                <span>{{ a.name }}</span>
              </li>
              <li v-if="wallMore" class="yr-in" :style="{ '--i': 2 + wall.length * 0.35 }">
                <span class="yr-wall-more">+{{ wallMore }}</span>
                <span>还有</span>
              </li>
            </ul>
          </div>

          <!-- 白金币：收进 / 花出 / 结余 -->
          <template v-else-if="slide.key === 'baijinbi'">
            <div class="yr-card yr-flow yr-in" style="--i:1">
              <p class="yr-flow-label"><ArrowDownLeft :size="16" aria-hidden="true" />收进</p>
              <p class="yr-flow-num yr-incoming"><img :src="itemIconUrl('baijinbi')" @load="showItemIcon" @error="hideFailedItemIcon" alt="" width="40" height="40" />{{ count(data.baijinbi.collected) }}</p>
              <span class="yr-bar"><i :style="{ width: coinBar.in * t + '%' }"></i></span>
            </div>
            <div class="yr-card yr-flow yr-in" style="--i:2">
              <p class="yr-flow-label"><ArrowUpRight :size="16" aria-hidden="true" />花出</p>
              <p class="yr-flow-num yr-outgoing"><img :src="itemIconUrl('baijinbi')" @load="showItemIcon" @error="hideFailedItemIcon" alt="" width="40" height="40" />{{ count(data.baijinbi.spent) }}</p>
              <span class="yr-bar yr-outgoing"><i :style="{ width: coinBar.out * t + '%' }"></i></span>
            </div>
            <div class="yr-card yr-net yr-in" style="--i:3">
              <span>{{ coinNet >= 0 ? '今年净攒下' : '今年多花了' }}</span>
              <strong>{{ Math.abs(coinNet).toLocaleString() }}</strong>
              <span>白金币</span>
            </div>
          </template>

          <!-- 心纸：第一名大卡 + 前三 -->
          <template v-else-if="slide.key === 'xinzhi'">
            <div class="yr-card yr-champ yr-in" style="--i:1">
              <span class="yr-champ-art">
                <YrAvatar class="yr-champ-avatar" :avatar="xzTop.avatar" :name="xzTop.name" :rarity="xzTop.rarity" />
                <b class="yr-rank">1</b>
              </span>
              <div class="yr-champ-info">
                <strong class="yr-champ-name">{{ xzTop.name }}</strong>
                <p class="yr-champ-count"><img :src="xzTop.xinzhiIcon" :data-rarity="xzTop.rarity" @load="onXinzhiLoad" @error="onHeartError" alt="" width="34" height="34" />{{ count(xzTop.count) }}<small>张</small></p>
                <span>今年收进的心纸</span>
              </div>
            </div>
            <div v-if="xzRest.length" class="yr-card yr-ranks yr-in" style="--i:2">
              <h2 class="yr-card-title">紧随其后</h2>
              <ol>
                <li v-for="r in xzRest" :key="r.id">
                  <b class="yr-rank yr-small">{{ r.rank }}</b>
                  <YrAvatar class="yr-ranks-avatar" :avatar="r.avatar" :name="r.name" :rarity="r.rarity" />
                  <span class="yr-ranks-name">{{ r.name }}</span>
                  <span class="yr-bar yr-thin"><i :style="{ width: r.count / xzTop.count * 100 * t + '%' }"></i></span>
                  <span class="yr-ranks-count"><img :src="r.xinzhiIcon" :data-rarity="r.rarity" @load="onXinzhiLoad" @error="onHeartError" alt="" width="20" height="20" />{{ r.count }}</span>
                </li>
              </ol>
            </div>
          </template>

          <!-- 抽卡回忆：两个高光 + 今年的绝密 -->
          <template v-else-if="slide.key === 'recruitment'">
            <div v-if="data.recruitment.topGold || data.recruitment.topPool" class="yr-card yr-moments yr-in" style="--i:1">
              <div v-if="data.recruitment.topGold">
                <span class="yr-moment-label">抽到最多的绝密</span>
                <span class="yr-moment-body">
                  <YrAvatar class="yr-moment-avatar" :avatar="data.recruitment.topGold.avatar" :name="data.recruitment.topGold.name" :rarity="5" />
                  <span><b>{{ data.recruitment.topGold.name }}</b><em>×{{ data.recruitment.topGold.count }}</em></span>
                </span>
              </div>
              <div v-if="data.recruitment.topPool">
                <span class="yr-moment-label">出金最多的卡池</span>
                <b>{{ data.recruitment.topPool.name }}</b>
                <span class="yr-moment-body">
                  <span class="yr-stack yr-tight"><YrAvatar v-for="a in data.recruitment.topPool.agents" :key="a.id" class="yr-stack-avatar yr-small" :avatar="a.avatar" :name="a.name" :rarity="5" /></span>
                  <em>出金 {{ data.recruitment.topPool.count }} 次</em>
                </span>
              </div>
            </div>
            <div class="yr-card yr-golds yr-in" style="--i:2">
              <h2 class="yr-card-title">今年的绝密<span>按抽到次数</span></h2>
              <ol>
                <li v-for="g in goldGrid" :key="g.id">
                  <span class="yr-gold-art">
                    <YrAvatar class="yr-gold-avatar" :avatar="g.avatar" :name="g.name" :rarity="5" />
                    <b v-if="g.count >= 2" class="yr-gold-count">×{{ g.count }}</b>
                  </span>
                </li>
                <li v-if="goldMore"><span class="yr-gold-more">+{{ goldMore }}</span></li>
              </ol>
            </div>
          </template>

          <YearSummary v-else-if="slide.key === 'summary'" :data="data" @replay="index = 0" />
        </section>
      </Transition>

      <p v-if="index < slides.length - 1" class="yr-hint" aria-hidden="true">轻点继续</p>
    </div>

    <button type="button" class="yr-nav" aria-label="下一页" :disabled="index === slides.length - 1" @click="go(1)"><ChevronRight :size="22" aria-hidden="true" /></button>
  </main>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ArrowDownLeft, ArrowUpRight, ChevronLeft, ChevronRight, X } from '@lucide/vue'
import { listAccounts } from '@/api/accounts.js'
import { fallbackXinzhiIcon, onXinzhiLoad } from '@/api/request.js'
import { itemIconUrl, hideFailedItemIcon, showItemIcon, fallbackItemIcon } from '@/store/itemCatalog.js'
import DataAccountContextBar from '@/components/DataAccountContextBar.vue'
import { FEATURE_KEYS } from '@/config/features.js'
import { auth } from '@/store/auth.js'
import { activeAccount, isAccountGame } from '@/store/activeAccount.js'
import { useAccountListUpdates } from '@/store/accountList.js'
import { subscribeAccountEvents } from '@/store/accountEvents.js'
import { BUSINESS_TIMEZONE, dateInZone } from '@/utils/businessDay.js'
import { isFeatureAccessible } from '@/utils/featureAccess.js'
import { sharePatternUrl as patternUrl } from '@/utils/shareImage.js'
import YrAvatar from '../recruitment/RecruitmentShareAvatar.vue'
import YearSummary from './YearSummary.vue'
import { xinzhiIconUrl } from '@/store/operatorCatalog.js'
import { xinzhiRarity } from '@/utils/xinzhiRarity.js'
import { getYearReview } from './api.js'
import { reviewWindow } from './window.js'

const route = useRoute()
const router = useRouter()
const asset = path => import.meta.env.BASE_URL + path.replace(/^\//, '')
const logoUrl = asset('brand/yuanhub-logo.webp')
const owner = computed(() => auth.isLoggedIn && isFeatureAccessible(FEATURE_KEYS.YEAR_REVIEW, auth) ? auth.userInfo?.id : null)
watch(() => !auth.adminAccessLoading && !owner.value, denied => {
  if (denied) void router.replace({ name: 'today' })
}, { immediate: true })
const accounts = shallowRef([])
const account = computed(() => accounts.value.find(row => row.id === activeAccount.id))
const game = computed(() => activeAccount.gameFor(activeAccount.id))
const year = computed(() => Number(route.query.year ?? reviewWindow() ?? dateInZone(BUSINESS_TIMEZONE).slice(0, 4)))
const validYear = computed(() => Number.isInteger(year.value) && year.value >= 1000 && year.value <= Number(dateInZone(BUSINESS_TIMEZONE).slice(0, 4)))
const loadingAccounts = ref(false)
const accountError = ref(false)
const failed = ref(false)
const retry = ref(0)
const data = shallowRef(null)
const index = ref(0)
let accountRequest = 0
function applyAccounts(rows) {
  activeAccount.syncAccounts(rows)
  if (!rows.some(row => row.id === activeAccount.id)) activeAccount.set(rows[0]?.id)
  accounts.value = rows
  loadingAccounts.value = false
  accountError.value = false
}
async function loadAccounts() {
  const sequence = ++accountRequest
  accounts.value = []
  accountError.value = false
  loadingAccounts.value = !!owner.value
  if (!owner.value) return
  try {
    const rows = await listAccounts(owner.value, () => {
      if (sequence === accountRequest) void loadAccounts()
    })
    if (sequence === accountRequest) applyAccounts(rows)
  } catch {
    if (sequence !== accountRequest) return
    loadingAccounts.value = false
    accountError.value = true
  }
}
watch(owner, loadAccounts, { immediate: true, flush: 'sync' })
useAccountListUpdates(rows => {
  accountRequest++
  applyAccounts(rows)
})
const unsubscribe = subscribeAccountEvents(({ event, data: change }) => {
  if (['account_deleted', 'account_updated'].includes(event) && !change?.preview &&
      (change?.account_id || change?.accountId) === activeAccount.id) void loadAccounts()
})
watch([owner, account, game, year, retry], async ([user, selected, version, requestedYear], _, cleanup) => {
  data.value = null
  index.value = 0
  failed.value = false
  if (!user || !selected) return
  if (!isAccountGame(version) || !validYear.value) {
    failed.value = true
    return
  }
  const request = new AbortController()
  cleanup(() => request.abort())
  try {
    const review = await getYearReview(user, selected.id, version, requestedYear, request.signal)
    if (!request.signal.aborted) data.value = review
  } catch (error) {
    if (request.signal.aborted) return
    if (error?.status === 403) return router.replace({ name: 'today' })
    failed.value = true
  }
}, { immediate: true, flush: 'sync' })

function close() {
  if (window.history.state?.back) router.back()
  else router.replace({ name: 'today' })
}
const status = computed(() => {
  if (!owner.value) return '请先登录'
  if (!validYear.value) return '请选择已开始的年份'
  if (accountError.value) return '游戏账号读取失败'
  if (loadingAccounts.value) return '正在读取游戏账号…'
  if (!account.value) return '先创建或选择游戏账号'
  return failed.value ? '年度回顾读取失败' : '正在整理年度回顾…'
})
const slides = computed(() => {
  const d = data.value
  if (!d) return [{ key: 'status', label: '年度回顾', kicker: 'YuanHub 年度回顾', title: [status.value] }]
  const kicker = d.year + ' 年度回顾'
  const list = []
  if (d.operators) list.push({ key: 'operators', label: '密探', title: [d.operators.count + ' 位密探的养成，', '都记在这里'] })
  if (d.baijinbi) list.push({ key: 'baijinbi', label: '白金币', title: ['收进来的，', '花出去的'] })
  if (d.xinzhi) list.push({ key: 'xinzhi', label: '心纸', title: ['今年心纸攒得最多的是', d.xinzhi.top[0].name] })
  if (d.recruitment) list.push({ key: 'recruitment', label: '抽卡回忆', title: ['今年已记录', d.recruitment.goldCount + ' 次出金'] })
  const hasPoster = d.records || d.pulls || d.baijinbi || d.roster || d.recruitment?.events.length
  if (!list.length && !hasPoster) return [{
    key: 'empty', label: '年度回顾', kicker,
    title: d.missing.length ? ['暂时没有', '可以显示的记录'] : ['今年还没有', '可以回顾的记录'],
  }]
  list.unshift({ key: 'journey', label: '相遇', kicker, title: ['这一年，', '在 YuanHub 记下的事'] })
  if (hasPoster) list.push({ key: 'summary', label: '年度海报', kicker, title: ['把这一年', '存成一张图'] })
  return list
})
const slide = computed(() => slides.value[index.value] || slides.value[0])

function go(step) {
  index.value = Math.max(0, Math.min(slides.value.length - 1, index.value + step))
}
function onTap(event) {
  if (event.target.closest('button, a, [role="region"]')) return
  const rect = event.currentTarget.getBoundingClientRect()
  go(event.clientX - rect.left < rect.width * 0.3 ? -1 : 1)
}
function onKey(event) {
  if (event.defaultPrevented || event.altKey || event.metaKey || event.ctrlKey || document.querySelector('[aria-modal="true"]')) return
  if (event.key === 'ArrowRight') go(1)
  if (event.key === 'ArrowLeft') go(-1)
  if (event.key === 'Escape') close()
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => {
  accountRequest++
  unsubscribe()
  window.removeEventListener('keydown', onKey)
  cancelAnimationFrame(raf)
})

function onAvatarError(event) {
  const image = event.target
  if (image.matches('.share-avatar img')) image.replaceWith(Array.from(image.alt || '?')[0])
}
function onHeartError(event) {
  if (!fallbackXinzhiIcon(event)) event.currentTarget.hidden = true
}
// 每进一页，数字在卡片入场后从 0 滚到目标值；系统要求减少动效时直接显示
const t = ref(1)
let raf = 0
const reduceMotion = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches
function runCount() {
  cancelAnimationFrame(raf)
  if (reduceMotion) { t.value = 1; return }
  const start = performance.now()
  t.value = 0
  const tick = now => {
    const p = Math.min(1, (now - start - 360) / 800)
    t.value = p <= 0 ? 0 : 1 - Math.pow(1 - p, 3)
    if (p < 1) raf = requestAnimationFrame(tick)
  }
  raf = requestAnimationFrame(tick)
}
const count = n => Math.round(n * t.value).toLocaleString()

// 头像墙一屏 12 格，超出时最后一格写剩余人数
const wallLimit = 12
const wall = computed(() => {
  const o = data.value.operators
  if (!o) return []
  return o.featured.slice(0, o.count > wallLimit ? wallLimit - 1 : wallLimit)
})
const wallMore = computed(() => Math.max(0, (data.value.operators?.count ?? 0) - wall.value.length))

const coinBar = computed(() => {
  const { collected, spent } = data.value.baijinbi ?? { collected: 0, spent: 0 }
  const max = Math.max(collected, spent, 1)
  return { in: collected / max * 100, out: spent / max * 100 }
})
const coinNet = computed(() => (data.value.baijinbi ? data.value.baijinbi.collected - data.value.baijinbi.spent : 0))

const xzTop = computed(() => data.value.xinzhi?.top?.[0])
const xzRest = computed(() => data.value.xinzhi?.top?.slice(1, 3) ?? [])

const goldLimit = 24
const goldGrid = computed(() => {
  const r = data.value.recruitment
  if (!r) return []
  return r.golds.slice(0, r.golds.length > goldLimit ? goldLimit - 1 : goldLimit)
})
const goldMore = computed(() => (data.value.recruitment?.golds.length ?? 0) - goldGrid.value.length)

const emptyLinks = [
  { to: '/operator', label: '录入密探', hint: '记下养成进度', agent: 'char_046_zhouyu' },
  { to: '/inventory', label: '记录资源', hint: '白金币、心纸的收支', item: 'baijinbi' },
  { to: '/recruitment', label: '记录抽卡', hint: '记下今年抽到的绝密', agent: 'char_104_zhugeliang' },
]

const parts = d => d.split('-').map(Number)
const fmtDot = d => { const [y, m, day] = parts(d); return `${y}.${m}.${day}` }

watch(slide, runCount, { immediate: true })
</script>

<style scoped>
.yr-stage { position: fixed; inset: 0; display: flex; align-items: center; justify-content: center; gap: 24px; color: var(--ink); font-family: var(--font-b); }
.yr-stage *, .yr-stage *::before, .yr-stage *::after { box-sizing: border-box; }

.yr-story {
  position: relative;
  isolation: isolate;
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background-color: var(--paper);
  background-image: linear-gradient(160deg, var(--paper) 0%, var(--cream) 55%, var(--paper) 100%);
  cursor: pointer;
  user-select: none;
  -webkit-tap-highlight-color: transparent;
}
.yr-pattern { position: absolute; inset: 0; z-index: -1; pointer-events: none; background-repeat: repeat; background-position: 40px -60px; background-size: 820px 820px; opacity: .075; }

.yr-progress { position: absolute; top: calc(10px + env(safe-area-inset-top)); left: 20px; right: 60px; z-index: 3; display: flex; gap: 5px; margin: 0; padding: 0; list-style: none; }
.yr-progress li { flex: 1; height: 3px; overflow: hidden; border-radius: 2px; background: var(--line); }
.yr-progress li span { display: block; width: 0; height: 100%; background: var(--accent); transition: width .4s ease; }
.yr-progress li.yr-done span { width: 100%; }
.yr-close { position: absolute; top: env(safe-area-inset-top); right: 8px; z-index: 4; display: grid; width: 44px; height: 44px; place-items: center; border: 0; background: none; color: var(--ink-60); cursor: pointer; }

.yr-slide { display: flex; flex: 1; flex-direction: column; gap: 12px; min-height: 0; margin: calc(42px + env(safe-area-inset-top)) 0 calc(42px + env(safe-area-inset-bottom)); padding: 6px 20px 10px; overflow-y: auto; overscroll-behavior: contain; }

.yr-head { padding: 0 4px 8px; }
.yr-kicker { margin: 0 0 6px; font: 700 12px/1.4 var(--font-b); letter-spacing: .18em; color: var(--accent-strong); }
.yr-head h1 { margin: 0; font: 900 28px/1.3 var(--font-s); letter-spacing: .02em; }

.yr-card { border: 1px solid var(--line); border-radius: 16px; background: var(--surface); }
.yr-card-title { display: flex; align-items: baseline; gap: 8px; margin: 0; padding-bottom: 10px; border-bottom: 1px solid var(--line); font: 900 16px/1.3 var(--font-s); }
.yr-card-title span { font: 500 12px var(--font-b); color: var(--ink-35); }

/* 叠放头像 */
.yr-stack { display: flex; }
.yr-stack-avatar { width: 40px !important; height: 40px !important; box-shadow: 0 0 0 2px var(--surface); }
.yr-stack-avatar + .yr-stack-avatar { margin-left: -12px; }
.yr-stack-avatar.yr-small { width: 34px !important; height: 34px !important; }
.yr-stack.yr-tight .yr-stack-avatar + .yr-stack-avatar { margin-left: -14px; }

/* 相遇 */
.yr-meet { display: flex; align-items: center; gap: 14px; padding: 16px 18px; }
.yr-meet img { flex: none; border-radius: 12px; }
.yr-meet-text { display: grid; flex: 1; gap: 2px; min-width: 0; }
.yr-meet-text span { font: 500 12px var(--font-b); color: var(--ink-60); }
.yr-meet-text b { font: 700 22px/1.2 var(--font-d); font-variant-numeric: tabular-nums; }
.yr-meet-days { display: flex; flex-wrap: wrap; justify-content: flex-end; align-items: baseline; column-gap: 2px; padding-left: 14px; border-left: 1px solid var(--line); text-align: right; }
.yr-meet-days strong { font: 700 34px/1 var(--font-d); color: var(--accent-strong); font-variant-numeric: tabular-nums; }
.yr-meet-days small { font: 700 13px var(--font-b); color: var(--ink-60); }
.yr-meet-days span { flex-basis: 100%; margin-top: 4px; font: 500 12px var(--font-b); color: var(--ink-60); }

.yr-toc { padding: 15px 16px 16px; }
.yr-toc ul { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; margin: 0; padding: 14px 0 0; list-style: none; }
.yr-toc li { display: grid; align-content: start; gap: 4px; min-height: 150px; padding: 14px; border-radius: 12px; background: var(--cream); }
.yr-toc li > :first-child { margin-bottom: 8px; }
.yr-toc-icon { display: block; }
.yr-toc strong { font: 700 26px/1.1 var(--font-d); font-variant-numeric: tabular-nums; }
.yr-toc strong.yr-name { font: 900 22px/1.25 var(--font-s); }
.yr-toc strong small { margin-left: 2px; font: 700 13px var(--font-b); color: var(--ink-60); }
.yr-toc li > span:last-child { font: 500 12px var(--font-b); color: var(--ink-60); }

/* 密探头像墙 */
.yr-wall { padding: 15px 16px 16px; }
.yr-wall ul { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 14px 10px; margin: 0; padding: 14px 0 0; list-style: none; }
.yr-wall li { display: grid; justify-items: center; gap: 6px; min-width: 0; }
.yr-wall-avatar { width: 100% !important; height: auto !important; aspect-ratio: 1; border-radius: 12px !important; }
.yr-wall li > span:last-child { max-width: 100%; overflow: hidden; font: 700 13px/1.2 var(--font-s); text-overflow: ellipsis; white-space: nowrap; }
.yr-wall-more { display: grid; width: 100%; aspect-ratio: 1; place-items: center; border: 1.5px dashed var(--ink-35); border-radius: 12px; background: var(--cream); font: 700 22px var(--font-d); color: var(--ink-60); }

/* 白金币 */
.yr-flow { display: grid; gap: 10px; padding: 18px 18px 20px; }
.yr-flow-label { display: flex; align-items: center; gap: 6px; margin: 0; font: 700 13px var(--font-b); letter-spacing: .12em; color: var(--ink-60); }
.yr-flow-num { display: flex; align-items: center; gap: 10px; margin: 0; font: 700 46px/1 var(--font-d); letter-spacing: -.01em; font-variant-numeric: tabular-nums; }
.yr-flow-num.yr-incoming { color: var(--accent-strong); }
.yr-flow-num.yr-outgoing { color: var(--slate-deep, var(--slate)); }
.yr-flow-num img { flex: none; }
.yr-bar { display: block; height: 10px; overflow: hidden; border-radius: 5px; background: var(--cream); }
.yr-bar i { display: block; height: 100%; border-radius: inherit; background: var(--yellow-deep); }
.yr-bar.yr-outgoing i { background: var(--slate); }
.yr-bar.yr-thin { height: 6px; }
.yr-net { display: flex; align-items: baseline; justify-content: center; gap: 8px; padding: 16px; border-style: dashed; background: var(--cream); font: 500 14px var(--font-b); color: var(--ink-60); }
.yr-net strong { font: 700 26px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }

/* 心纸 */
.yr-champ { display: flex; align-items: center; gap: 18px; padding: 18px; }
.yr-champ-art { position: relative; flex: none; }
.yr-champ-avatar { width: 136px !important; height: 136px !important; border-width: 3px !important; border-radius: 16px !important; }
.yr-rank { position: absolute; top: -8px; left: -8px; display: grid; min-width: 28px; height: 28px; place-items: center; border-radius: 8px; background: var(--yellow); font: 800 15px/1 var(--font-d); color: var(--ink); box-shadow: 0 0 0 2px var(--surface); }
.yr-rank.yr-small { position: static; min-width: 22px; height: 22px; border-radius: 6px; box-shadow: none; background: var(--cream); font-size: 12px; }
.yr-champ-info { display: grid; gap: 6px; min-width: 0; }
.yr-champ-name { font: 900 28px/1.15 var(--font-s); }
.yr-champ-count { display: flex; align-items: center; gap: 6px; margin: 0; font: 700 36px/1 var(--font-d); color: var(--accent-strong); font-variant-numeric: tabular-nums; }
.yr-champ-count small { align-self: flex-end; margin-bottom: 3px; font: 700 13px var(--font-b); color: var(--ink-60); }
.yr-champ-info > span { font: 500 12px var(--font-b); color: var(--ink-60); }

.yr-ranks { padding: 15px 16px 8px; }
.yr-ranks ol { margin: 0; padding: 0; list-style: none; }
.yr-ranks li { display: grid; grid-template-columns: 22px 52px 64px minmax(0, 1fr) auto; align-items: center; gap: 10px; padding: 12px 0; }
.yr-ranks li + li { border-top: 1px solid var(--line); }
.yr-ranks-avatar { width: 52px !important; height: 52px !important; }
.yr-ranks-name { overflow: hidden; font: 900 15px/1.2 var(--font-s); text-overflow: ellipsis; white-space: nowrap; }
.yr-ranks-count { display: flex; align-items: center; gap: 3px; font: 700 16px var(--font-d); font-variant-numeric: tabular-nums; }

/* 抽卡回忆 */
.yr-moments { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); padding: 14px 4px; }
.yr-moments > div { display: grid; grid-template-rows: auto 1fr; gap: 10px; min-width: 0; padding: 0 12px; }
.yr-moments > div:only-child { grid-column: 1 / -1; }
.yr-moments > div + div { border-left: 1px solid var(--line); }
.yr-moment-label { font: 500 12px var(--font-b); color: var(--ink-60); }
.yr-moment-body { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; min-width: 0; }
.yr-moment-avatar { flex: none; width: 48px !important; height: 48px !important; }
.yr-moment-body > span:last-child { display: grid; min-width: 0; }
.yr-moments b { overflow-wrap: anywhere; font: 900 16px/1.3 var(--font-s); color: var(--accent-strong); }
.yr-moment-body em { font: 500 12px var(--font-d); font-style: normal; color: var(--ink-60); white-space: nowrap; }

.yr-golds { padding: 15px 16px 14px; }
.yr-golds ol { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 12px 6px; margin: 0; padding: 14px 0 0; list-style: none; }
.yr-golds li { display: grid; justify-items: center; gap: 4px; min-width: 0; }
.yr-gold-art { position: relative; }
.yr-gold-avatar { width: 46px !important; height: 46px !important; }
.yr-gold-count { position: absolute; bottom: -4px; right: -3px; min-width: 18px; padding: 1px 3px; border-radius: 5px; background: var(--yellow); font: 700 10px/1.2 var(--font-d); text-align: center; color: var(--ink); }
.yr-gold-more { display: grid; width: 46px; height: 46px; place-items: center; border: 1.5px dashed var(--ink-35); border-radius: 10px; background: var(--cream); font: 700 13px var(--font-d); color: var(--ink-60); }

/* 无数据 */
.yr-empty { display: grid; padding: 15px 16px 6px; }
.yr-empty a { display: flex; align-items: center; gap: 12px; min-height: 64px; color: var(--ink); text-decoration: none; }
.yr-empty a + a { border-top: 1px solid var(--line); }
.yr-empty a img { flex: none; border-radius: 10px; }
.yr-empty a > span { display: grid; flex: 1; gap: 2px; }
.yr-empty b { font: 900 15px/1.3 var(--font-s); }
.yr-empty em { font: 500 12px var(--font-b); font-style: normal; color: var(--ink-60); }
.yr-empty a svg { color: var(--ink-35); }

.yr-hint { position: absolute; left: 0; right: 0; bottom: calc(18px + env(safe-area-inset-bottom)); margin: 0; font: 500 12px var(--font-b); letter-spacing: .2em; text-align: center; color: var(--ink-35); pointer-events: none; }

/* 入场：卡片依次上浮 */
.yr-stage :deep(.yr-in) { animation: yr-rise .5s cubic-bezier(.2, .7, .2, 1) both; animation-delay: calc(var(--i, 0) * 90ms + 40ms); }
@keyframes yr-rise {
  from { opacity: 0; transform: translateY(14px); }
  to { opacity: 1; transform: none; }
}
.yr-fade-leave-active { transition: opacity .18s ease; }
.yr-fade-leave-to { opacity: 0; }

.yr-nav { display: none; }

@media (min-width: 768px) {
  .yr-stage { background: var(--paper); }
  .yr-story { width: 430px; height: min(900px, calc(100dvh - 48px)); border: 1px solid var(--line); border-radius: 20px; box-shadow: 0 20px 60px color-mix(in srgb, var(--ink) 10%, transparent); }
  .yr-story.yr-sharing { width: min(582px, calc(100% - 144px)); }
  .yr-nav { display: grid; width: 48px; height: 48px; place-items: center; border: 1px solid var(--line); border-radius: 50%; background: var(--surface); color: var(--ink); cursor: pointer; }
  .yr-nav:disabled { opacity: .35; cursor: default; }
  .yr-hint { display: none; }
}

@media (max-width: 767px) {
  .yr-story { height: 100dvh; }
  .yr-sharing .yr-slide { padding-inline: 8px; }
}

@media (prefers-reduced-motion: reduce) {
  .yr-stage :deep(.yr-in) { animation: none; }
  .yr-fade-leave-active, .yr-progress li span { transition: none; }
}

.yr-slide > * { flex-shrink: 0; min-width: 0; }
.yr-head h1, .yr-flow-num, .yr-net, .yr-toc strong, .yr-champ-info, .yr-ranks-count { overflow-wrap: anywhere; }
.yr-net, .yr-champ-count { flex-wrap: wrap; }
.yr-toc li, .yr-flow, .yr-champ-info, .yr-moments > div, .yr-moment-body > span:last-child { grid-template-columns: minmax(0, 1fr); }
.yr-moments .yr-stack { flex: none; }
.yr-gold-art { width: 100%; max-width: 46px; }
.yr-gold-avatar, .yr-gold-more { width: 100% !important; height: auto !important; aspect-ratio: 1; }
.yr-context { display: flex; gap: 8px; align-items: center; justify-content: space-between; }
.yr-context > :first-child { min-width: 0; }
.yr-context > span { flex: none; }
.yr-context, .yr-note, .yr-retry { margin: 0; color: var(--ink-60); font: 500 12px/1.5 var(--font-b); }
.yr-retry { padding: 8px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); cursor: pointer; }
.yr-stage :focus-visible { outline: 2px solid var(--tea); outline-offset: -2px; }
@media (max-width: 375px) {
  .yr-slide { padding-inline: 12px; }
  .yr-head h1 { font-size: 25px; }
  .yr-toc li { padding: 10px; min-height: 134px; }
  .yr-toc strong { font-size: 22px; }
  .yr-meet { padding: 12px; gap: 8px; }
  .yr-meet-text b { font-size: 18px; }
  .yr-meet-days { padding-left: 8px; }
  .yr-champ-avatar { width: 104px !important; height: 104px !important; }
  .yr-moments > div { padding-inline: 6px; }
  .yr-moment-body { gap: 5px; }
  .yr-ranks li { gap: 5px; grid-template-columns: 22px 42px 56px minmax(0, 1fr) auto; }
  .yr-ranks-avatar { width: 42px !important; height: 42px !important; }
}
</style>
