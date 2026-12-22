<template>
  <main id="main-content" class="year-review st" @click="onTap" @error.capture="onAvatarError"
    @touchstart.passive="onTouchStart" @touchend.passive="onSwipe" @touchcancel.passive="cancelSwipe">
    <div class="st-pattern" :style="{ backgroundImage: `url(${patternUrl})` }" aria-hidden="true"></div>
    <span class="st-sr" role="status" aria-atomic="true">{{ announcement }}</span>
    <header class="st-top">
      <ol v-if="pages.length > 1" class="st-prog" aria-label="年度回顾页码">
        <li v-for="(p, i) in pages" :key="p.key">
          <button type="button" :class="{ on: i <= index }" :aria-label="`第 ${i + 1} 页：${p.name}`"
            :aria-current="i === index ? 'page' : undefined" @click="index = i"><i></i><span>{{ p.name }}</span></button>
        </li>
      </ol>
      <div class="st-bar">
        <DataAccountContextBar v-if="data" class="st-acc" compact is-logged-in :accounts="accounts" :account-id="activeAccount.id" :game="game" />
        <button type="button" class="st-x" aria-label="关闭年度回顾" @click="close"><X :size="20" aria-hidden="true" /></button>
      </div>
    </header>

    <section v-if="!data" class="st-status" aria-live="polite">
      <h1>{{ status }}</h1>
      <router-link v-if="!owner" class="btn" :to="{ path: '/login', query: { redirect: route.fullPath } }">去登录</router-link>
      <router-link v-else-if="!validYear" class="btn" :to="{ name: 'year-review' }">查看最近的年度回顾</router-link>
      <button v-else-if="accountError || failed" type="button" class="btn" @click="loadAccounts">重试</button>
      <router-link v-else-if="!loadingAccounts && !account" class="btn" to="/user/profile#game-accounts">管理游戏账号</router-link>
    </section>
    <div v-else class="st-body">
      <div class="st-viewport">
        <Transition :name="dir > 0 ? 'go' : 'back'" mode="out-in">
          <section v-fit-page :key="page.key" class="pg" :class="'pg-' + page.key" :aria-label="page.name">
            <!-- 封面 -->
            <template v-if="page.key === 'cover'">
              <div class="pg-l">
                <b class="cv-year" aria-hidden="true">{{ m.year }}</b>
                <h1>这一年，<br><span class="nb">在 YuanHub 记下的事</span></h1>
                <p class="lead">{{ m.spanLabel }}，{{ m.spanDays }} 天</p>
                <router-link v-if="!m.pulls && !m.recruitment && !drawsMissing" class="st-note" to="/recruitment">记下今年的抽卡，绝密会出现在这里</router-link>
              </div>
              <div class="pg-r cv-board">
                <div class="tea">
                  <div><span class="lb">{{ anchor.label }}</span><p class="fig"><span class="st-sr">{{ num(anchor.value) }}</span><span aria-hidden="true">{{ n(anchor.value) }}</span><small>{{ anchor.unit }}</small></p><p class="sub">{{ anchor.sub }}</p></div>
                  <div v-if="m.recMonths.length > 1" class="mini" aria-hidden="true"><i v-for="r in m.recMonths" :key="r.m" :class="{ peak: r.m === m.recBusiest.m }" :style="{ height: h(r.n, m.recPeak, 6) }"></i></div>
                </div>
                <div v-if="subs.length" class="subs">
                  <div v-for="c in subs" :key="c.key" class="card" :class="'is-' + c.key">
                    <span class="lb">{{ c.label }}</span><p class="fig"><span class="st-sr">{{ num(c.value) }}</span><span aria-hidden="true">{{ n(c.value) }}</span><small>{{ c.unit }}</small></p><p v-if="c.sub" class="sub">{{ c.sub }}</p>
                  </div>
                </div>
              </div>
            </template>

            <!-- 没有记录 -->
            <template v-else-if="page.key === 'empty'">
              <div class="pg-l"><b class="cv-year" aria-hidden="true">{{ m.year }}</b><h1 v-if="m.missing.length">暂时没有<br>可以显示的记录</h1><h1 v-else>今年还没有<br>可以回顾的记录</h1></div>
              <div class="pg-r card em"><h2>从这里开始记</h2>
                <router-link v-for="link in emptyLinks" :key="link.to" :to="link.to">
                  <img v-if="link.agent" :src="xinzhiIconUrl(link.agent)" :data-rarity="xinzhiRarity(link.agent)"
                    alt="" width="44" height="44" @load="onXinzhiLoad" @error="onHeartError" />
                  <img v-else :src="itemIconUrl(link.item)" data-item-icon alt="" width="44" height="44"
                    @load="showItemIcon" @error="fallbackItemIcon($event) || onHeartError($event)" />
                  <b>{{ link.label }}</b><ChevronRight :size="18" aria-hidden="true" />
                </router-link>
              </div>
            </template>

            <!-- 出金 -->
            <template v-else-if="page.key === 'gold'">
              <div class="pg-l">
                <h1>记下 <b><span class="st-sr">{{ num(m.recruitment.goldCount) }}</span><span aria-hidden="true">{{ n(m.recruitment.goldCount) }}</span></b> 次出金</h1>
                <dl class="facts">
                  <div v-if="m.perGold"><dt>平均一次</dt><dd>{{ m.perGold }}<small>抽</small></dd></div>
                  <div v-if="m.pulls?.fourStars"><dt>另有机密</dt><dd>{{ m.pulls.fourStars }}<small>位</small></dd></div>
                  <div v-if="m.recruitment.topGold"><dt>抽到最多</dt><dd class="zh"><span>{{ m.recruitment.topGold.name }}</span><small>{{ m.recruitment.topGold.count }} 次</small></dd></div>
                  <div v-else-if="m.recruitment.topPool?.count > 1"><dt>出金最多的卡池</dt><dd class="zh"><span>{{ m.recruitment.topPool.name }}</span><small>{{ m.recruitment.topPool.count }} 次</small></dd></div>
                </dl>
              </div>
              <div class="pg-r card">
                <ul v-if="golds.length <= 3" class="few">
                  <li v-for="(g, i) in golds" :key="i" class="in" :style="{ '--i': i }">
                    <span class="av-w"><YrAvatar class="av" :avatar="g.avatar" :name="g.name" :rarity="5" /><em v-if="g.count > 1">×{{ g.count }}</em></span>
                    <div><b>{{ g.name }}</b><span>{{ [poolName(g.pool), g.date && dot(g.date)].filter(Boolean).join('，') }}</span></div></li>
                </ul>
                <ul v-else class="wall" :class="{ many: golds.length > 12 }" :style="{ '--mc': golds.length % 5 === 0 || (golds.length % 4 && golds.length % 5 > golds.length % 4) ? 5 : 4 }">
                  <li v-for="(g, i) in golds" :key="i" class="in" :style="{ '--i': i * .35 }"><span class="av-w"><YrAvatar class="av" :avatar="g.avatar" :name="g.name" :rarity="5" /><em v-if="g.count > 1">×{{ g.count }}</em></span><b>{{ g.name }}</b><small v-if="g.date && !m.hasRepeatGolds">{{ dot(g.date) }}</small></li>
                </ul>
                <p v-if="goldRest" class="rest">还有 {{ goldRest }} 位</p>
              </div>
            </template>

            <!-- 卡池 -->
            <template v-else-if="page.key === 'pools'">
              <div class="pg-l">
                <h1><small v-if="m.pulls.incomplete">已记录</small><b><span class="st-sr">{{ num(m.pulls.total) }}</span><span aria-hidden="true">{{ n(m.pulls.total) }}</span></b> 抽，<br class="wide"><span class="nb">给了 {{ m.pools.length }} 个卡池</span></h1>
                <p v-if="topPool && m.pools.length > 1" class="lead"><span>{{ topPool.name }}</span>抽得最多，{{ topPool.pulls }} 抽</p>
              </div>
              <div class="pg-r card">
                <ol class="pools" :class="{ two: pools.length > 8 }">
                  <li v-for="(p, i) in pools" :key="p.id" :class="{ peak: p.pulls === m.poolPeak, 'm-hide': i >= poolCap && m.pools.length > poolCap }">
                    <strong>{{ p.name }}</strong><span class="when">{{ poolSpan(p) }}</span>
                    <span class="faces"><YrAvatar v-for="(g, j) in p.goldOps.slice(0, 4)" :key="j" class="av" :avatar="g.avatar" :name="g.name" :rarity="5" /></span>
                    <b v-if="p.pulls || !p.incomplete">{{ p.pulls }}<small>抽</small></b><b v-else class="none">未记抽数</b><i class="bar"><i :style="{ width: h(p.pulls, m.poolPeak, 4) }"></i></i>
                  </li>
                </ol>
                <p v-if="m.pools.length > pools.length" class="rest only-d">另外 {{ m.pools.length - pools.length }} 个卡池</p>
                <p v-if="m.pools.length > poolCap" class="rest only-m">另外 {{ m.pools.length - poolCap }} 个卡池{{ restIncomplete ? '已记录' : '共' }} {{ num(poolRestPulls) }} 抽</p>
              </div>
            </template>

            <!-- 白金币 -->
            <template v-else-if="page.key === 'coin'">
              <div class="pg-l">
                <h1><img :src="itemIconUrl('baijinbi')" data-item-icon @load="showItemIcon" @error="hideFailedItemIcon" alt="" width="52" height="52" />白金币</h1>
                <dl class="facts big">
                  <div class="c-in"><dt><i></i>收进</dt><dd><span class="st-sr">{{ num(m.coin.collected) }}</span><span aria-hidden="true">{{ n(m.coin.collected) }}</span></dd></div>
                  <div class="c-out"><dt><i></i>消耗</dt><dd><span class="st-sr">{{ num(m.coin.spent) }}</span><span aria-hidden="true">{{ n(m.coin.spent) }}</span></dd></div>
                </dl>
                <p v-if="m.balance || m.coin.estimated" class="lead">
                  <template v-if="m.balance">{{ dot(m.balance.date) }} 盘点余额 {{ num(m.balance.value) }}</template>
                  <br v-if="m.balance && m.coin.estimated" />
                  <template v-if="m.coin.estimated">收支含按库存变化估算的部分</template>
                </p>
              </div>
              <div class="pg-r card">
                <ol class="cols" :class="{ dense: m.coinMonths.length > 6 }"><li v-for="r in m.coinMonths" :key="r.m" :aria-label="`${r.m} 月收进 ${r.in}，消耗 ${r.out}`"><span class="st-col"><i class="c-in" :style="{ height: h(r.in, m.coinPeak, 2) }"></i><i class="c-out" :style="{ height: h(r.out, m.coinPeak, 2) }"></i></span><em>{{ r.m }}<small>月</small></em></li></ol>
                <ul v-if="m.coin.spentParts?.length" class="parts"><li v-for="p in m.coin.spentParts" :key="p.key"><span>{{ p.label }}</span><b>{{ num(p.value) }}</b><small v-if="p.tickets">{{ num(p.tickets) }} 张符传</small></li></ul>
              </div>
            </template>

            <!-- 记录 -->
            <template v-else-if="page.key === 'rec'">
              <div class="pg-l">
                <h1>在 YuanHub<br class="wide"> <span class="nb">记了 <b><span class="st-sr">{{ num(m.rec.total) }}</span><span aria-hidden="true">{{ n(m.rec.total) }}</span></b> 次</span></h1>
                <dl class="facts">
                  <div><dt>有记录</dt><dd>{{ m.rec.days }}<small>天</small></dd></div>
                  <div v-if="m.rec.busiestDay"><dt>{{ md(m.rec.busiestDay.date) }}最多</dt><dd>{{ m.rec.busiestDay.n }}<small>次</small></dd></div>
                </dl>
              </div>
              <div class="pg-r tea tall">
                <ol class="cols one" :class="{ dense: m.recMonths.length > 6 }"><li v-for="r in m.recMonths" :key="r.m" :class="{ peak: r.m === m.recBusiest.m }"><span class="st-col"><i :style="{ height: h(r.n, m.recPeak, 2) }"><u>{{ r.n }}</u></i></span><em>{{ r.m }}<small>月</small></em></li></ol>
                <ul class="parts"><li v-for="p in m.rec.modules" :key="p.key"><span>{{ p.label }}</span><b>{{ num(p.n) }}</b></li></ul>
              </div>
            </template>

            <!-- 名册与心纸 -->
            <template v-else-if="page.key === 'roster'">
              <div class="pg-l">
                <h1 v-if="m.roster">名册里有 <br class="wide"><b><span class="st-sr">{{ num(m.roster.owned) }}</span><span aria-hidden="true">{{ n(m.roster.owned) }}</span></b> 位密探</h1>
                <h1 v-else-if="m.operators">记录了 {{ m.operators.count }} 位密探</h1>
                <h1 v-else>收进最多的心纸</h1>
                <dl v-if="m.roster" class="facts">
                  <div v-if="m.roster.awakened"><dt>已觉醒</dt><dd>{{ m.roster.awakened }}<small>位</small></dd></div>
                  <div v-if="m.roster.fivePlus"><dt>五星以上</dt><dd>{{ m.roster.fivePlus }}<small>位</small></dd></div>
                </dl>
              </div>
              <div class="pg-r rx" :class="{ both: m.xinzhi && faces.length }">
                <div v-if="faces.length" class="card"><h2>{{ facesTitle }}</h2><ul class="wall" :class="{ small: m.xinzhi }"><li v-for="(g, i) in faces" :key="g.id" class="in" :style="{ '--i': i * .4 }"><YrAvatar class="av" :avatar="g.avatar" :name="g.name" :rarity="g.rarity" /><b>{{ g.name }}</b></li></ul></div>
                <div v-if="m.xinzhi" class="card"><h2>收进最多的心纸</h2>
                  <ol class="xz"><li v-for="g in m.xinzhi.top" :key="g.id"><YrAvatar class="av" :avatar="g.avatar" :name="g.name" :rarity="g.rarity || 5" /><strong>{{ g.name }}</strong><i class="bar"><i :style="{ width: h(g.count, m.xinzhi.top[0].count, 6) }"></i></i><b>{{ num(g.count) }}<small>张</small></b></li></ol>
                </div>
              </div>
            </template>

            <!-- 保存 -->
            <template v-else-if="page.key === 'share'">
              <div class="pg-l">
                <h1>把这一年<br class="wide">存成一张图</h1>
                <button type="button" class="only-m st-replay" aria-label="从头再看" title="从头再看" @click="replay"><RotateCcw :size="17" aria-hidden="true" /></button>
                <div class="acts only-d">
                  <button type="button" class="btn" :disabled="!previewUrl" @click="download"><Download :size="18" aria-hidden="true" />保存图片</button>
                  <button v-if="shareFile" type="button" class="btn line" @click="share">分享</button>
                  <button type="button" class="btn line" @click="replay"><RotateCcw :size="17" aria-hidden="true" />从头再看</button>
                </div>
              </div>
              <div class="pg-r fit"><YearSummary :url="previewUrl" :height="height || 1190" :error="error" @retry="generate" @failed="previewFailed" /></div>
            </template>
          </section>
        </Transition>
      </div>
      <p v-if="(page.key === 'cover' || page.key === 'empty') && m.missing.length" class="st-note" role="alert">
        {{ m.missing.join('、') }}暂不可用 <button type="button" @click="retry++">重试</button>
      </p>
    </div>

    <footer v-if="pages.length > 1" class="st-foot">
      <button type="button" ref="prevButton" class="st-prev" aria-label="上一页" :disabled="index === 0" @click="go(-1)"><ChevronLeft :size="22" aria-hidden="true" /></button>
      <span class="st-no">{{ index + 1 }} / {{ pages.length }}</span>
      <button ref="nextButton" type="button" class="btn st-next" :disabled="page.key === 'share'" @click="go(1)">{{ index === 0 ? '开始翻看' : '下一页' }}<ChevronRight :size="19" aria-hidden="true" /></button>
      <template v-if="page.key === 'share'">
        <button v-if="shareFile" type="button" class="btn line only-m" @click="share">分享</button>
        <button type="button" class="btn only-m" :disabled="!previewUrl" @click="download"><Download :size="18" aria-hidden="true" />保存图片</button>
        <span class="st-ph only-d"></span>
      </template>
    </footer>
    <Teleport v-if="generating && m" to="body">
      <div class="yr-render" aria-hidden="true" inert><YearPoster ref="sheet" :data="m" /></div>
    </Teleport>
  </main>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ChevronLeft, ChevronRight, Download, RotateCcw, X } from '@lucide/vue'
import { listAccounts } from '@/api/accounts.js'
import { fallbackXinzhiIcon, onXinzhiLoad } from '@/api/images.js'
import { itemIconUrl, fallbackItemIcon, hideFailedItemIcon, showItemIcon } from '@/store/itemCatalog.js'
import DataAccountContextBar from '@/components/DataAccountContextBar.vue'
import { auth } from '@/store/auth.js'
import { activeAccount, isAccountGame } from '@/store/activeAccount.js'
import { useAccountListUpdates } from '@/store/accountList.js'
import { subscribeAccountEvents } from '@/store/accountEvents.js'
import { BUSINESS_TIMEZONE, dateInZone } from '@/utils/businessDay.js'
import { sharePatternUrl as patternUrl } from '@/utils/shareImage.js'
import YrAvatar from '../recruitment/RecruitmentShareAvatar.vue'
import YearSummary from './YearSummary.vue'
import { xinzhiIconUrl } from '@/store/operatorCatalog.js'
import { xinzhiRarity } from '@/utils/xinzhiRarity.js'
import { getYearReview } from './api.js'
import { canAccessYearReview } from './window.js'
import { buildReviewModel, dot, md, num, poolSpan } from './model.js'
import { useYearPoster } from './poster.js'
import YearPoster from './YearPoster.vue'

const route = useRoute()
const router = useRouter()
const owner = computed(() => canAccessYearReview(auth, route.query.year) ? auth.userInfo.id : null)
watch(() => !auth.adminAccessLoading && !owner.value, denied => {
  if (denied) void router.replace({ name: 'today' })
}, { immediate: true })
const accounts = shallowRef([])
const account = computed(() => accounts.value.find(row => row.id === activeAccount.id))
const game = computed(() => activeAccount.gameFor(activeAccount.id))
const year = computed(() => Number(route.query.year ?? dateInZone(BUSINESS_TIMEZONE).slice(0, 4)))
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

const m = computed(() => buildReviewModel(data.value))
const drawsMissing = computed(() => m.value.missing.some(label => label === '出金记录' || label === '卡池抽数'))
// 每个有数据的主题一页，没有数据的主题不出现
const pages = computed(() => {
  const d = m.value
  if (!d) return []
  if (!d.hasContent) return [{ key: 'empty', name: '年度回顾' }]
  return [
    { key: 'cover', name: '封面' },
    d.recruitment && { key: 'gold', name: '出金' },
    d.pools.length && { key: 'pools', name: '卡池' },
    d.coin && { key: 'coin', name: '白金币' },
    d.rec && { key: 'rec', name: '记录' },
    (d.roster || d.operators || d.xinzhi) && { key: 'roster', name: d.roster || d.operators ? '名册' : '心纸' },
    { key: 'share', name: '保存图片' },
  ].filter(Boolean)
})
const page = computed(() => pages.value[index.value])
const { sheet, height, error, generating, previewUrl, shareFile, generate, previewFailed, share, download } = useYearPoster(m, page)
const dir = ref(1)
const prevButton = ref(null)
const nextButton = ref(null)
const announcement = ref('')
function go(step) {
  if (!page.value) return
  index.value = Math.max(0, Math.min(pages.value.length - 1, index.value + step))
}
function replay() {
  index.value = 0
  nextTick(() => nextButton.value?.focus())
}

const overlays = '[aria-modal="true"], dialog[open], [role="dialog"], [role="menu"], [role="listbox"]'
const fields = 'input, select, textarea, [contenteditable], ' + overlays
const controls = 'button, a, ' + fields
const hasOverlay = () => Array.from(document.querySelectorAll(overlays)).some(el => el.getClientRects().length)
const selecting = () => window.getSelection()?.isCollapsed === false
let touch
let ignoreTapUntil = 0
function onTap(event) {
  if (event.defaultPrevented || event.target.closest(controls) || hasOverlay() || selecting() || performance.now() < ignoreTapUntil) return
  go(event.clientX < innerWidth * .3 ? -1 : 1)
}
function cancelSwipe() {
  touch = null
  ignoreTapUntil = performance.now() + 350
}
function onTouchStart(event) {
  if (event.touches.length !== 1 || event.target.closest(controls) || hasOverlay() || selecting()) return cancelSwipe()
  touch = event.touches[0]
  ignoreTapUntil = 0
}
function onSwipe(event) {
  if (!touch || event.touches.length || selecting() || hasOverlay()) return cancelSwipe()
  const end = event.changedTouches[0]
  const dx = end.clientX - touch.clientX
  const dy = end.clientY - touch.clientY
  touch = null
  if (Math.max(Math.abs(dx), Math.abs(dy)) < 10) return
  cancelSwipe()
  if (Math.abs(dx) >= 48 && Math.abs(dx) > Math.abs(dy)) go(dx < 0 ? 1 : -1)
}
function onKey(event) {
  if (event.defaultPrevented || event.isComposing || event.altKey || event.ctrlKey || event.metaKey || hasOverlay()) return
  if (event.key === 'Escape') return close()
  if (event.target.closest?.(fields)) return
  if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
    event.preventDefault()
    go(event.key === 'ArrowRight' ? 1 : -1)
  }
}

function onAvatarError(event) {
  const image = event.target
  if (image.matches('.share-avatar img')) image.replaceWith(Array.from(image.alt || '?')[0])
}
function onHeartError(event) {
  if (!fallbackXinzhiIcon(event)) event.currentTarget.hidden = true
}

// 每进一页数字从 0 滚到目标值，柱条同步长出
const t = ref(1)
let raf = 0
function run() {
  cancelAnimationFrame(raf)
  if (document.hidden || motion.matches) { t.value = 1; return }
  const from = performance.now()
  t.value = 0
  const tick = now => {
    const p = Math.min(1, Math.max(0, now - from - 220) / 750)
    t.value = 1 - Math.pow(1 - p, 3)
    if (p < 1) raf = requestAnimationFrame(tick)
  }
  raf = requestAnimationFrame(tick)
}
const motion = matchMedia('(prefers-reduced-motion: reduce)')
function finishCount() {
  cancelAnimationFrame(raf)
  t.value = 1
}
watch(page, (current, previous) => {
  if (!current) {
    announcement.value = ''
    return finishCount()
  }
  dir.value = pages.value.indexOf(current) > pages.value.indexOf(previous) ? 1 : -1
  if (index.value === 0 && document.activeElement === prevButton.value) nextTick(() => nextButton.value?.focus())
  if (current.key === 'share' && document.activeElement === nextButton.value) nextTick(() => prevButton.value?.focus())
  run()
})
onMounted(() => {
  window.addEventListener('keydown', onKey)
  document.addEventListener('visibilitychange', finishCount)
  motion.addEventListener('change', finishCount)
})
onBeforeUnmount(() => {
  accountRequest++
  unsubscribe()
  window.removeEventListener('keydown', onKey)
  document.removeEventListener('visibilitychange', finishCount)
  motion.removeEventListener('change', finishCount)
  cancelAnimationFrame(raf)
})

// 只在实际可用高度不够时缩放正文，页头和翻页按钮保持原尺寸。
const vFitPage = {
  mounted(el) {
    // 标题只播报一次最终数值，不把动画帧放入实时区域。
    const title = el.querySelector('h1').cloneNode(true)
    title.querySelectorAll('[aria-hidden]').forEach(node => node.remove())
    announcement.value = `第 ${index.value + 1} 页，${title.textContent}`
    if (el.classList.contains('pg-share')) return
    const host = el.parentElement
    const fit = () => {
      if (!host.clientHeight || !el.offsetHeight) return
      const scale = Math.min(1, host.clientHeight / el.offsetHeight)
      el.style.scale = String(scale)
      if (el.classList.contains('pg-cover')) el.style.setProperty('--tap-height', 44 / scale + 'px')
    }
    fit()
    el.observer = new ResizeObserver(fit)
    el.observer.observe(el)
    el.observer.observe(host)
  },
  beforeUnmount(el) { el.observer?.disconnect() },
}

const n = v => num(Math.round(v * t.value))
const h = (v, peak, min) => (v ? Math.max(min, v / peak * 100) * t.value : 0) + '%'

const anchor = computed(() => {
  const d = m.value
  if (d.rec && (d.pulls || d.coin)) return { label: '在 YuanHub 记录', value: d.rec.total, unit: '次', sub: `${d.rec.days} 天有记录` }
  if (d.roster) return { label: '名册里的密探', value: d.roster.owned, unit: '位', sub: d.roster.awakened ? `已觉醒 ${d.roster.awakened} 位` : '' }
  if (d.pulls) return { label: d.pulls.incomplete ? '已记录抽数' : `${d.year} 年卡池`, value: d.pulls.total, unit: '抽', sub: `${d.pools.length} 个卡池` }
  if (d.recruitment) return { label: '记下的出金', value: d.recruitment.goldCount, unit: '次', sub: '' }
  if (d.rec) return { label: '在 YuanHub 记录', value: d.rec.total, unit: '次', sub: `${d.rec.days} 天有记录` }
  if (d.coin) return { label: '白金币收进', value: d.coin.collected, unit: '', sub: '' }
  if (d.operators) return { label: '记录的密探', value: d.operators.count, unit: '位', sub: '' }
  const first = d.xinzhi.top[0]
  return { label: '收进最多的心纸', value: first.count, unit: '张', sub: first.name }
})
const subs = computed(() => {
  const d = m.value
  return [
    d.pulls && { key: 'pulls', label: d.pulls.incomplete ? '已记录抽数' : `${d.year} 年卡池`, value: d.pulls.total, unit: '抽', sub: d.recruitment ? `出金 ${d.recruitment.goldCount} 次` : `${d.pools.length} 个卡池` },
    d.coin && { key: 'coin', label: '白金币收进', value: d.coin.collected, unit: '', sub: `消耗 ${num(d.coin.spent)}` },
    d.rec && { key: 'rec', label: '在 YuanHub 记录', value: d.rec.total, unit: '次', sub: `${d.rec.days} 天有记录` },
    d.roster && { key: 'roster', label: '名册里的密探', value: d.roster.owned, unit: '位', sub: d.roster.fivePlus ? `五星以上 ${d.roster.fivePlus} 位` : '' },
  ].filter(c => c && c.label !== anchor.value.label).slice(0, 2)
})

const goldAll = computed(() => m.value.hasRepeatGolds || !m.value.goldEvents.length
  ? m.value.uniqueGolds
  : m.value.goldEvents)
const golds = computed(() => goldAll.value.slice(0, 24))
const goldRest = computed(() => goldAll.value.length - golds.value.length)
const poolName = id => m.value.pools.find(p => p.id === id)?.name
// 手机一屏放不下全部卡池时，先列抽数最多的几个
const poolCap = 7
const rankedPools = computed(() => [...m.value.pools].sort((a, b) => b.pulls - a.pulls))
const pools = computed(() => rankedPools.value.slice(0, 20))
const restIncomplete = computed(() => rankedPools.value.slice(poolCap).some(p => p.incomplete))
const topPool = computed(() => rankedPools.value[0]?.pulls ? rankedPools.value[0] : null)
const poolRestPulls = computed(() => rankedPools.value.slice(poolCap).reduce((sum, pool) => sum + pool.pulls, 0))

// 觉醒的密探太少撑不起一页时，改列名册里的密探
const useAwakened = computed(() => Boolean(m.value.roster?.awakened) && (Boolean(m.value.xinzhi) || m.value.roster.awakened >= 4))
const faces = computed(() => (useAwakened.value ? m.value.roster?.faces : m.value.operators?.featured || m.value.roster?.faces || []).slice(0, m.value.xinzhi ? 6 : 12))
const facesTitle = computed(() => useAwakened.value ? '已觉醒的密探'
  : m.value.operators?.recent ? '最近记录的密探' : m.value.roster ? '在册的密探' : '已记录的密探')
const emptyLinks = [
  { to: '/operator', label: '录入密探', agent: 'char_046_zhouyu' },
  { to: '/inventory', label: '记录资源', item: 'baijinbi' },
  { to: '/recruitment', label: '记录抽卡', agent: 'char_104_zhugeliang' },
]
</script>

<style scoped src="./yearReview.css"></style>
