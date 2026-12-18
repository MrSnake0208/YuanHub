<template>
  <article ref="posterRoot" class="yr-poster" data-theme="light">
    <header :class="isCompact ? 'compact-cover' : 'yr-cover'">
      <div class="yr-top">
        <img :src="logoUrl" alt="YuanHub" width="28" height="28" />
        <span class="yr-brand">YUANHUB · {{ game }}</span>
        <em>{{ dot(x.spanStart) }} – {{ dot(cutoff) }}<template v-if="x.rec"> · 在 YuanHub 的 {{ x.spanDays }} 天</template></em>
      </div>

      <div class="yr-mast">
        <div>
          <span class="yr-edition">{{ year }} 年度特刊</span>
          <h1>绣衣楼 · 年度记录</h1>
        </div>
        <b class="yr-year">{{ year }}</b>
      </div>

      <template v-if="!isCompact">
        <!-- 主视觉：密探图只有 391×285 的小图，一律按原图大小用，不放大 -->
        <!-- 3 位以上出金 → 左封面人物（原尺寸） + 右出金头像墙 -->
        <div v-if="x.golds.length >= 3" class="feature-stage">
          <figure v-if="x.art" class="feature-person">
            <div class="feature-shot share-avatar">
              <img v-if="x.art.avatar" crossorigin="anonymous" :src="x.art.avatar" :alt="x.art.name" width="196" height="143" />
              <span class="yr-panel-no">01</span>
            </div>
            <figcaption class="feature-meta">
              <span class="feature-k">{{ year }} 封面人物</span>
              <strong>{{ x.art.name }}</strong>
              <em v-if="x.artNote">{{ x.artNote }}</em>
              <span v-if="poolNameOf(artGold?.pool)" class="feature-pool">{{ poolNameOf(artGold.pool) }}</span>
              <dl v-if="x.pulls" class="feature-facts">
                <div><dt>机密</dt><dd>{{ x.pulls.fourStars }}<small>位</small></dd></div>
                <div v-if="x.perGold"><dt>平均</dt><dd>{{ x.perGold }}<small>抽一金</small></dd></div>
              </dl>
            </figcaption>
          </figure>

          <div class="feature-wall">
            <div class="yr-gp-hd">
              <span>{{ year }} 记下的出金</span>
              <b>共 {{ x.golds.length }} 次</b>
            </div>
            <ul class="feature-wall-grid" :style="{ '--cols': coverGolds.length > 9 ? 4 : 3 }">
              <li v-for="(g, i) in coverGolds" :key="i">
                <YrAvatar class="feature-wall-av" :avatar="g.avatar" :name="g.name" :rarity="g.rarity" />
                <strong>{{ g.name }}</strong>
                <small v-if="g.date">{{ dot(g.date) }}</small>
              </li>
            </ul>
            <p v-if="extraGolds.length" class="yr-gp-more">
              其余 {{ extraGolds.length }} 次详见内页 P.{{ pad2(secNo.pulls) }}
            </p>
            <p v-else-if="x.pulls" class="yr-gp-more">
              来自 {{ x.pools.length }} 个卡池 · 详见内页 P.{{ pad2(secNo.pulls) }}
            </p>
          </div>
        </div>

        <!-- 1–2 位出金 → 原尺寸横卡并排 -->
        <ol v-else-if="x.golds.length" class="feature-duo" :class="{ 'is-single': x.golds.length === 1 }">
          <li v-for="(g, idx) in x.golds" :key="idx">
            <div class="feature-shot share-avatar">
              <img v-if="g.avatar" crossorigin="anonymous" :src="g.avatar" :alt="g.name" width="196" height="143" />
              <span class="yr-panel-no">0{{ idx + 1 }}</span>
            </div>
            <div class="feature-meta">
              <span class="feature-k"><template v-if="g.date">{{ dot(g.date) }} · </template>记下出金</span>
              <strong>{{ g.name }}</strong>
              <span v-if="poolNameOf(g.pool)" class="feature-pool">{{ poolNameOf(g.pool) }}</span>
            </div>
          </li>
        </ol>

        <!-- 没有出金时优先展示已觉醒密探 -->
        <div v-else-if="rosterCoverOps.length" class="feature-wall is-roster">
          <div class="yr-gp-hd">
            <span>{{ x.roster.awakened ? '已觉醒密探' : '在册密探' }}</span>
            <b>共 {{ x.roster.awakened || x.roster.owned }} 位</b>
          </div>
          <ul class="feature-wall-grid" :style="{ '--cols': wallCols(rosterCoverOps.length) }">
            <li v-for="o in rosterCoverOps" :key="o.id">
              <YrAvatar class="feature-wall-av" :avatar="o.avatar" :name="o.name" :rarity="o.rarity" />
              <strong>{{ o.name }}</strong>
            </li>
          </ul>
          <p v-if="x.rosterLine" class="yr-gp-more">{{ x.rosterLine }}</p>
        </div>

        <!-- 封面底部：非对称等权三件主数字带（中格加宽，白金币与左右平权） -->
        <div v-if="x.rec || x.coin || x.pulls || x.roster" class="yr-cover-bar" :class="{ 'is-two': !x.rec || !x.coin || !(x.pulls || x.roster) }">
          <div v-if="x.rec" class="yr-tile is-tea">
            <span class="yr-tk">在 YuanHub 记录了</span>
            <p class="yr-tnum"><b>{{ num(x.rec.total) }}</b><small>次</small></p>
            <em>{{ x.rec.days }} 天有记录</em>
          </div>

          <div v-if="x.coin" class="yr-tile is-coin">
            <span class="yr-tk is-coin-hd">
              <img crossorigin="anonymous" data-item-icon :src="itemIcon('baijinbi')" alt="白金币" width="15" height="15" />
              白金币
            </span>
            <dl class="yr-tcoin">
              <div><dt>收进</dt><dd class="is-in">{{ num(x.coin.collected) }}</dd></div>
              <div><dt>消耗</dt><dd>{{ num(x.coin.spent) }}</dd></div>
            </dl>
            <em v-if="x.balance">余额可换 {{ num(x.balance.tickets) }} 符传</em>
          </div>

          <div v-if="x.pulls" class="yr-tile is-amber">
            <span class="yr-tk">{{ year }} 卡池{{ x.pulls.incomplete ? '' : '合计' }}</span>
            <p class="yr-tnum" :class="{ 'is-incomplete': x.pulls.incomplete }"><small v-if="x.pulls.incomplete" class="yr-known">已记录</small><b>{{ num(x.pulls.total) }}</b><small>抽</small></p>
            <em>{{ x.pools.length }} 池 · 出金 {{ x.pulls.golds }} 次</em>
          </div>

          <div v-else-if="x.roster" class="yr-tile is-amber">
            <span class="yr-tk">在册密探</span>
            <p class="yr-tnum"><b>{{ x.roster.owned }}</b><small>位</small></p>
            <em><template v-if="x.roster.awakened">觉醒 {{ x.roster.awakened }} 位 · </template>五星以上 {{ x.roster.fivePlus }} 位</em>
          </div>
        </div>
      </template>
      <template v-else>
        <template v-if="x.pulls || x.golds.length">
          <ol v-if="x.golds.length" class="compact-duo">
            <li
              v-for="(g, idx) in x.golds"
              :key="idx"
              class="compact-duo-card"
              :class="{ 'is-rev': idx === 1 && x.golds.length === 2, 'is-second': idx === 1 }"
            >
              <div class="compact-shot share-avatar">
                <img v-if="g.avatar" crossorigin="anonymous" :src="g.avatar" :alt="g.name" width="196" height="143" />
                <span class="compact-no" :class="{ 'is-amber': idx === 1 }">0{{ idx + 1 }}</span>
              </div>
              <div class="compact-duo-body">
                <div class="compact-duo-hd">
                  <span><template v-if="g.date">{{ dot(g.date) }} · </template>记下出金</span>
                  <em v-if="poolObjOf(g.pool)?.start && poolObjOf(g.pool).type !== 'permanent'">{{ poolSpan(poolObjOf(g.pool)) }}</em>
                </div>
                <strong class="compact-duo-name">{{ g.name }}</strong>
                <div v-if="poolObjOf(g.pool)" class="compact-duo-pool">
                  <span class="compact-pool-tag">卡池</span>
                  <b>{{ poolObjOf(g.pool).name }}</b>
                  <em><small v-if="poolObjOf(g.pool).incomplete">已记录 </small>{{ poolObjOf(g.pool).pulls }}<small>抽</small></em>
                </div>
              </div>
            </li>
          </ol>

          <!-- 兜底：有卡池抽数但未出金 -->
          <div v-else class="compact-pools-fallback">
            <div class="yr-gp-hd">
              <span>{{ year }} 记下的卡池</span>
              <b>共 {{ x.pools.length }} 个</b>
            </div>
            <ul class="compact-pf-list">
              <li v-for="p in x.pools" :key="p.id">
                <strong>{{ p.name }}</strong>
                <span>{{ poolSpan(p) }}</span>
                <b><small v-if="p.incomplete">已记录 </small>{{ p.pulls }}<small>抽</small></b>
              </li>
            </ul>
          </div>

          <div v-if="x.rec || x.pulls" class="compact-kpis">
            <div v-if="x.rec" class="compact-kpi is-tea">
              <span class="compact-kpi-k">在 YuanHub 记录了</span>
              <p class="compact-kpi-num"><b>{{ num(x.rec.total) }}</b><small>次</small></p>
              <em>{{ x.rec.days }} 天有记录<template v-if="x.recBusiestMonth"> · {{ x.recBusiestMonth }} 月最多</template></em>
            </div>
            <div v-if="x.pulls" class="compact-kpi is-amber">
              <span class="compact-kpi-k">记下 {{ year }} 年 {{ x.pools.length }} 个卡池</span>
              <p class="compact-kpi-num"><small v-if="x.pulls.incomplete" class="yr-known">已记录</small><b>{{ num(x.pulls.total) }}</b><small>抽</small></p>
              <em>出金 {{ x.pulls.golds }} 次 · 机密 {{ x.pulls.fourStars }} 位<template v-if="x.perGold"> · 均 {{ x.perGold }} 抽</template></em>
            </div>
          </div>
        </template>

        <template v-else>
          <div v-if="x.rec" class="compact-solo-lead">
            <div class="compact-solo-main">
              <span class="compact-kpi-k">在 YuanHub 记录了</span>
              <p class="compact-solo-num"><b>{{ num(x.rec.total) }}</b><small>次</small></p>
            </div>
            <dl class="compact-solo-facts">
              <div>
                <dt>有记录天数</dt>
                <dd><b>{{ x.rec.days }}</b> 天</dd>
              </div>
              <div v-if="x.rec.busiestDay">
                <dt>单日最多</dt>
                <dd><b>{{ dot(x.rec.busiestDay.date) }}</b> · {{ x.rec.busiestDay.n }} 次</dd>
              </div>
              <div v-else-if="x.recBusiestMonth">
                <dt>最多月份</dt>
                <dd><b>{{ x.recBusiestMonth }} 月</b></dd>
              </div>
            </dl>
          </div>

          <div v-if="rosterCoverOps.length" class="compact-roster-card">
            <div class="yr-gp-hd">
              <span>{{ x.roster.awakened ? '已觉醒密探' : '在册密探' }}</span>
              <b>共 {{ x.roster.awakened || x.roster.owned }} 位</b>
            </div>
            <ul class="compact-roster-grid" :style="{ '--cols': rosterCompactCols }">
              <li v-for="(o, idx) in rosterCoverOps" :key="o.id">
                <div class="compact-av-frame">
                  <YrAvatar class="compact-roster-av" :avatar="o.avatar" :name="o.name" :rarity="o.rarity" />
                  <span class="compact-av-no">0{{ idx + 1 }}</span>
                </div>
                <strong>{{ o.name }}</strong>
              </li>
            </ul>
            <p v-if="x.rosterLine" class="compact-roster-line">
              <span>名册概况</span>
              <em>{{ x.rosterLine }}</em>
            </p>
          </div>
        </template>
      </template>
    </header>

    <template v-if="!isCompact">
      <!-- 专题页 P.01：记录志（茶棕主导 · 杂志导语头 + 月度节律 + 比例彩带） -->
      <section v-if="x.rec" class="yr-spread yr-sec-rec">
        <div class="yr-folio">
          <span class="yr-folio-no is-tea">P.{{ pad2(secNo.rec) }}</span>
          <span class="yr-folio-tag">RECORD LOG · 记录志</span>
          <em>{{ dot(x.spanStart) }} – {{ dot(cutoff) }}</em>
        </div>

        <div class="yr-rec-opener">
          <div class="yr-rec-lead">
            <span class="yr-kicker">在 YuanHub 记录了</span>
            <p class="yr-hero-num"><b>{{ num(x.rec.total) }}</b><small>次</small></p>
          </div>
          <dl class="yr-rec-notes">
            <div>
              <dt>有记录天数</dt>
              <dd><b>{{ x.rec.days }}</b> 天</dd>
            </div>
            <div v-if="x.rec.busiestDay">
              <dt>单日最多</dt>
              <dd><b>{{ md(x.rec.busiestDay.date) }}</b> · {{ x.rec.busiestDay.n }} 次</dd>
            </div>
          </dl>
        </div>

        <!-- 每月记录柱图 -->
        <div v-if="x.recMonths.length" class="yr-block">
          <div class="yr-subhd">
            <h3>每月记录次数</h3>
            <span>{{ x.recMonths[0].m }} 月起<template v-if="x.recBusiestMonth"> · {{ x.recBusiestMonth }} 月最多</template></span>
          </div>
          <ol class="yr-rbars" :class="{ 'is-dense': x.recMonths.length > 6 }" :style="{ '--mc': x.recMonths.length }">
            <li v-for="m in x.recMonths" :key="m.m" :class="{ 'is-peak': m.m === x.recBusiestMonth }">
              <b>{{ m.n }}</b>
              <span class="yr-rcol"><i :style="{ height: barSize(m.n, x.recPeak, 8) }"></i></span>
              <em>{{ x.recMonths.length > 6 ? m.m : m.m + '月' }}</em>
            </li>
          </ol>
        </div>

        <!-- 模块占比彩带 + 横向分栏 -->
        <div v-if="x.rec.modules?.length" class="yr-block">
          <div class="yr-subhd">
            <h3>按模块拆分</h3>
            <span>共 {{ x.rec.modules.length }} 类记录</span>
          </div>
          <div class="yr-ribbon" aria-hidden="true">
            <i
              v-for="mod in x.rec.modules"
              :key="mod.key"
              :class="'is-' + mod.key"
              :style="{ flexGrow: mod.n }"
            ></i>
          </div>
          <ol class="yr-mod-cards" :style="{ '--mod-cols': x.rec.modules.length }">
            <li v-for="mod in x.rec.modules" :key="mod.key">
              <span class="yr-mod-name"><i :class="'is-' + mod.key"></i>{{ mod.label }}</span>
              <p class="yr-mod-val">
                <b>{{ num(mod.n) }}</b><small>次</small>
                <em v-if="x.rec.modules.length > 1">{{ share(mod.n, x.rec.total) }}%</em>
              </p>
            </li>
          </ol>
        </div>
      </section>

      <!-- 专题页 P.02：白金币账页（暖米插页 · 收进消耗对照 + 去向目录 + 月度双柱 + 盘点票据） -->
      <section v-if="x.coin" class="yr-spread yr-sec-coin">
        <div class="yr-folio">
          <span class="yr-folio-no is-acc">P.{{ pad2(secNo.coin) }}</span>
          <span class="yr-folio-tag">BAIJINBI LEDGER · 白金币账页</span>
          <em>截至 {{ dot(cutoff) }}</em>
        </div>

        <div class="yr-coin-head">
          <div>
            <h2>白金币收进与消耗</h2>
            <p>{{ x.coinStart === 1 ? `${year} 年收进与消耗记录` : `${x.coinStart} 月起记下的收进与消耗` }}</p>
          </div>
          <img crossorigin="anonymous" data-item-icon :src="itemIcon('baijinbi')" alt="白金币" width="34" height="34" />
        </div>

        <div class="yr-coin-duo">
          <div class="yr-coin-card is-in">
            <span>白金币收进</span>
            <b>{{ num(x.coin.collected) }}</b>
          </div>
          <div class="yr-coin-card is-out">
            <span>白金币消耗</span>
            <b>{{ num(x.coin.spent) }}</b>
          </div>
        </div>

        <!-- 消耗去向：杂志目录点线 + 构成彩带 -->
        <div v-if="x.coin.spentParts?.length" class="yr-block">
          <div class="yr-subhd">
            <h3>消耗去向</h3>
            <span>合消耗 {{ num(x.coin.spent) }}</span>
          </div>
          <div class="yr-spent-ribbon" aria-hidden="true">
            <i
              v-for="p in x.coin.spentParts"
              :key="p.key"
              :class="'is-' + p.key"
              :style="{ flexGrow: p.value }"
            ></i>
          </div>
          <ul class="yr-dir">
            <li v-for="p in x.coin.spentParts" :key="p.key">
              <span class="yr-dir-l">
                <i class="yr-dir-dot" :class="'is-' + p.key"></i>
                <strong>{{ p.label }}</strong>
                <em v-if="p.tickets" class="yr-dir-tag">{{ num(p.tickets) }} 张符传</em>
              </span>
              <i class="yr-dots" aria-hidden="true"></i>
              <b>{{ num(p.value) }}</b>
            </li>
          </ul>
        </div>

        <!-- 每月收支双柱图 -->
        <div v-if="x.coinMonths.length" class="yr-block">
          <div class="yr-subhd">
            <h3>每月收进 / 消耗</h3>
            <span class="yr-leg"><i></i>收进<i class="is-out"></i>消耗</span>
          </div>
          <ol class="yr-dual" :class="{ 'is-dense': x.coinMonths.length > 6 }" :style="{ '--mc': x.coinMonths.length }">
            <li v-for="m in x.coinMonths" :key="m.m">
              <div class="yr-dual-cols">
                <span class="is-in"><i :style="{ height: barSize(m.in, x.coinPeak, 6) }"></i></span>
                <span class="is-out"><i :style="{ height: barSize(m.out, x.coinPeak, 6) }"></i></span>
              </div>
              <em v-if="x.coinMonths.length <= 6">{{ shortK(m.in) }}/{{ shortK(m.out) }}</em>
              <b>{{ x.coinMonths.length > 6 ? m.m : m.m + '月' }}</b>
            </li>
          </ol>
        </div>

        <!-- 最近盘点余额（次一级票据条） -->
        <div v-if="x.balance" class="yr-bal">
          <img crossorigin="anonymous" data-item-icon :src="itemIcon('fuchuan')" alt="符传" width="26" height="26" />
          <div class="yr-bal-txt">
            <span>最近一次盘点 · {{ dot(x.balance.date, !x.balance.date.startsWith(String(year))) }}</span>
            <strong>余额 {{ num(x.balance.value) }} 白金币</strong>
          </div>
          <p class="yr-exch">可换 <strong>{{ num(x.balance.tickets) }}</strong> 张符传</p>
        </div>
      </section>

      <!-- 卡池图鉴 -->
      <section v-if="x.pulls || extraGolds.length" class="yr-spread yr-sec-pulls">
        <div class="yr-folio">
          <span class="yr-folio-no is-amber">P.{{ pad2(secNo.pulls) }}</span>
          <span class="yr-folio-tag">POOL ARCHIVE · {{ year }} {{ x.pulls ? '卡池图鉴' : '出金记录' }}</span>
          <em v-if="x.pulls">共 {{ x.pools.length }} 个卡池</em>
        </div>

        <div v-if="x.pulls" class="yr-pulls-head">
          <div>
            <h2>{{ year }} 年卡池实录</h2>
            <p>记下 {{ year }} 年 {{ x.pools.length }} 个卡池，{{ x.pulls.incomplete ? '已记录' : '共' }} {{ num(x.pulls.total) }} 抽</p>
          </div>
          <dl class="yr-pulls-stats">
            <div><dt>出金</dt><dd><b class="is-acc">{{ x.pulls.golds }}</b><small>次</small></dd></div>
            <div><dt>机密</dt><dd><b>{{ x.pulls.fourStars }}</b><small>位</small></dd></div>
            <div v-if="x.perGold"><dt>平均</dt><dd><b>{{ x.perGold }}</b><small>抽/金</small></dd></div>
          </dl>
        </div>

        <!-- 常规清单（≤ 8 个卡池）：两层编辑档案卡，32px 大头像 + 姓名徽章，一眼看清每池出了谁 -->
        <ol v-if="x.pulls && x.pools.length <= 8" class="yr-pool-cards">
          <li v-for="p in x.pools" :key="p.id" :class="{ 'is-peak': p.pulls === x.poolPeak && x.pools.length > 2, 'is-perm': p.type === 'permanent' }">
            <div class="yr-pc-top" :class="{ 'is-incomplete': p.incomplete }">
              <div class="yr-pc-name">
                <strong>{{ p.name }}</strong>
                <span>{{ poolSpan(p) }}</span>
              </div>
              <div class="yr-pc-bar">
                <i :style="{ width: barSize(p.pulls, x.poolPeak, 8) }"></i>
              </div>
              <b class="yr-pc-pulls"><small v-if="p.incomplete">已记录 </small>{{ p.pulls }}<small>抽</small></b>
            </div>

            <ul v-if="p.goldOps.length" class="yr-pc-golds">
              <li v-for="(g, i) in p.goldOps" :key="i">
                <YrAvatar class="yr-pc-av" :avatar="g.avatar" :name="g.name" :rarity="g.rarity" />
                <span>{{ g.name }}</span>
              </li>
            </ul>
          </li>
        </ol>

        <ol v-else-if="x.pulls" class="yr-pool-grid">
          <li
            v-for="p in x.pools"
            :key="p.id"
            :class="{ 'is-peak': p.pulls === x.poolPeak, 'is-perm': p.type === 'permanent' }"
          >
            <div class="yr-pg-top">
              <strong>{{ p.name }}</strong>
              <b><small v-if="p.incomplete">已记录 </small>{{ p.pulls }}<small>抽</small></b>
            </div>
            <div class="yr-pg-bar">
              <i :style="{ width: barSize(p.pulls, x.poolPeak, 8) }"></i>
            </div>
            <div class="yr-pg-bot">
              <span class="yr-pg-date">{{ poolSpan(p) }}</span>
              <div v-if="p.goldOps.length === 1" class="yr-pg-one">
                <YrAvatar class="yr-pg-av" :avatar="p.goldOps[0].avatar" :name="p.goldOps[0].name" :rarity="p.goldOps[0].rarity" />
                <em>{{ p.goldOps[0].name }}</em>
              </div>
              <div v-else-if="p.goldOps.length > 1" class="yr-pg-many">
                <YrAvatar v-for="(g, i) in p.goldOps" :key="i" class="yr-pg-av" :avatar="g.avatar" :name="g.name" :rarity="g.rarity" />
              </div>
            </div>
          </li>
        </ol>

        <!-- 超出封面容量的出金 -->
        <div v-if="extraGolds.length" class="yr-block yr-extra-golds">
          <div class="yr-subhd">
            <h3>承接封面 · 第 {{ coverGolds.length + 1 }}–{{ x.golds.length }} 次出金</h3>
            <span>共 {{ extraGolds.length }} 次</span>
          </div>
          <ul class="yr-extra-wall">
            <li v-for="(g, i) in extraGolds" :key="i">
              <YrAvatar class="yr-ew-av" :avatar="g.avatar" :name="g.name" :rarity="g.rarity" />
              <strong>{{ g.name }}</strong>
              <small v-if="g.date">{{ dot(g.date) }}</small>
            </li>
          </ul>
        </div>
      </section>
    </template>

    <template v-else>
      <!-- 正文：一页编年记事（将月度记录、单日峰值与卡池出金串成时间轴） -->
      <section v-if="x.rec || x.pulls" class="yr-spread compact-chron">
        <div class="yr-folio">
          <span class="yr-folio-no is-tea">P.01</span>
          <span class="yr-folio-tag">CHRONICLE · 编年记事</span>
          <em>{{ dot(x.spanStart) }} – {{ dot(cutoff) }}</em>
        </div>

        <p class="compact-chron-intro">
          <template v-if="x.pulls && x.rec">
            自 {{ md(x.spanStart) }} 起，在 YuanHub 记录了 <b>{{ num(x.rec.total) }}</b> 次，记下 {{ year }} 年 <b>{{ x.pools.length }}</b> 个卡池，{{ x.pulls.incomplete ? '已记录' : '共' }} <b>{{ num(x.pulls.total) }}</b> 抽。
          </template>
          <template v-else-if="x.rec">
            自 {{ md(x.spanStart) }} 起，在 YuanHub 记录了 <b>{{ num(x.rec.total) }}</b> 次，分布于 <b>{{ x.rec.days }}</b> 天。
          </template>
          <template v-else-if="x.pulls">
            记下 {{ year }} 年 <b>{{ x.pools.length }}</b> 个卡池，{{ x.pulls.incomplete ? '已记录' : '共' }} <b>{{ num(x.pulls.total) }}</b> 抽。
          </template>
        </p>

        <!-- 月度时间轴 -->
        <ol v-if="timeline.rows.length" class="compact-tl">
          <li v-for="row in timeline.rows" :key="row.m" :class="{ 'is-peak': row.isPeak }">
            <div class="compact-tl-m">
              <b>{{ pad2(row.m) }}</b>
              <small>月</small>
            </div>
            <div class="compact-tl-axis" aria-hidden="true"><i></i></div>
            <div class="compact-tl-card">
              <div class="compact-tl-rec">
                <div class="compact-tl-bar">
                  <i :style="{ width: barSize(row.n, x.recPeak, 10) }"></i>
                </div>
                <span class="compact-tl-cnt"><b>{{ num(row.n) }}</b><small>次</small></span>
              </div>

              <div v-if="row.notes.length" class="compact-tl-notes">
                <span v-for="(note, ni) in row.notes" :key="ni" :class="{ 'is-acc': note.accent }">{{ note.text }}</span>
              </div>

              <ul v-if="row.pools.length" class="compact-tl-pools">
                <li v-for="p in row.pools" :key="p.id">
                  <div class="compact-tl-pinfo">
                    <span class="compact-tl-ptag">{{ p.type === 'permanent' ? '常驻' : '卡池' }}</span>
                    <strong>{{ p.name }}</strong>
                    <em v-if="p.type !== 'permanent' && poolSpan(p)">{{ poolSpan(p) }}</em>
                  </div>
                  <div class="compact-tl-pright">
                    <div v-if="p.goldOps.length" class="compact-tl-golds">
                      <span v-for="(g, gi) in p.goldOps" :key="gi" class="compact-tl-gchip">
                        <YrAvatar class="compact-tl-av" :avatar="g.avatar" :name="g.name" :rarity="g.rarity" />
                        <b>{{ g.name }}</b>
                      </span>
                    </div>
                    <b class="compact-tl-ppulls"><small v-if="p.incomplete">已记录 </small>{{ p.pulls }}<small>抽</small></b>
                  </div>
                </li>
              </ul>
            </div>
          </li>
        </ol>

        <!-- 兜底：常驻池或无月份落点的卡池 -->
        <div v-if="timeline.unplaced.length" class="compact-unplaced">
          <div class="yr-subhd">
            <h3>其他卡池</h3>
            <span>共 {{ timeline.unplaced.length }} 个</span>
          </div>
          <ul class="compact-tl-pools is-standalone">
            <li v-for="p in timeline.unplaced" :key="p.id">
              <div class="compact-tl-pinfo">
                <span class="compact-tl-ptag">{{ p.type === 'permanent' ? '常驻' : '卡池' }}</span>
                <strong>{{ p.name }}</strong>
                <em v-if="p.type !== 'permanent' && poolSpan(p)">{{ poolSpan(p) }}</em>
              </div>
              <div class="compact-tl-pright">
                <div v-if="p.goldOps.length" class="compact-tl-golds">
                  <span v-for="(g, gi) in p.goldOps" :key="gi" class="compact-tl-gchip">
                    <YrAvatar class="compact-tl-av" :avatar="g.avatar" :name="g.name" :rarity="g.rarity" />
                    <b>{{ g.name }}</b>
                  </span>
                </div>
                <b class="compact-tl-ppulls"><small v-if="p.incomplete">已记录 </small>{{ p.pulls }}<small>抽</small></b>
              </div>
            </li>
          </ul>
        </div>

        <!-- 底部双栏摘要（有卡池：记录构成 × 招募统计；无卡池且多类目：记录构成；单类目：轻角注条） -->
        <div v-if="x.pulls && x.rec?.modules?.length" class="compact-sum-grid">
          <div class="compact-sum-box">
            <div class="compact-sum-hd">
              <h3>记录按模块拆分</h3>
              <span>{{ x.rec.days }} 天</span>
            </div>
            <div v-if="x.rec.modules.length > 1" class="yr-ribbon compact-ribbon" aria-hidden="true">
              <i
                v-for="mod in x.rec.modules"
                :key="mod.key"
                :class="'is-' + mod.key"
                :style="{ flexGrow: mod.n }"
              ></i>
            </div>
            <ul class="compact-mod-list">
              <li v-for="mod in x.rec.modules" :key="mod.key">
                <span class="yr-mod-name"><i :class="'is-' + mod.key"></i>{{ mod.label }}</span>
                <b class="compact-mod-n">{{ num(mod.n) }}<small>次</small></b>
                <em v-if="x.rec.modules.length > 1">{{ share(mod.n, x.rec.total) }}%</em>
              </li>
            </ul>
          </div>

          <div class="compact-sum-box is-amber">
            <div class="compact-sum-hd">
              <h3>{{ year }} 卡池汇总</h3>
              <span>{{ x.pools.length }} 个卡池</span>
            </div>
            <dl class="compact-pull-kpis">
              <div><dt>{{ x.pulls.incomplete ? '已记录' : '合计' }}</dt><dd><b>{{ num(x.pulls.total) }}</b><small>抽</small></dd></div>
              <div><dt>出金</dt><dd><b class="is-acc">{{ x.pulls.golds }}</b><small>次</small></dd></div>
              <div><dt>机密</dt><dd><b>{{ x.pulls.fourStars }}</b><small>位</small></dd></div>
              <div v-if="x.perGold"><dt>平均</dt><dd><b>{{ x.perGold }}</b><small>抽/金</small></dd></div>
            </dl>
          </div>
        </div>

        <div v-else-if="x.rec?.modules?.length > 1" class="compact-sum-box compact-sum-single">
          <div class="compact-sum-hd">
            <h3>记录按模块拆分</h3>
            <span>共 {{ x.rec.modules.length }} 类记录</span>
          </div>
          <div class="yr-ribbon compact-ribbon" aria-hidden="true">
            <i
              v-for="mod in x.rec.modules"
              :key="mod.key"
              :class="'is-' + mod.key"
              :style="{ flexGrow: mod.n }"
            ></i>
          </div>
          <ol class="yr-mod-cards" :style="{ '--mod-cols': x.rec.modules.length }">
            <li v-for="mod in x.rec.modules" :key="mod.key">
              <span class="yr-mod-name"><i :class="'is-' + mod.key"></i>{{ mod.label }}</span>
              <p class="yr-mod-val">
                <b>{{ num(mod.n) }}</b><small>次</small>
                <em>{{ share(mod.n, x.rec.total) }}%</em>
              </p>
            </li>
          </ol>
        </div>

        <p v-else-if="x.rec?.modules?.length === 1" class="compact-mod-note">
          <span class="yr-mod-name"><i :class="'is-' + x.rec.modules[0].key"></i>记录类目：{{ x.rec.modules[0].label }}</span>
          <em>{{ num(x.rec.modules[0].n) }} 次 · {{ x.rec.days }} 天有记录</em>
        </p>
      </section>
    </template>

    <footer class="yr-foot">
      <p v-if="x.rosterLine && (!isCompact || x.pulls || x.golds.length)" class="yr-digest">
        <span>名册概况</span>
        <em>{{ x.rosterLine }}</em>
      </p>
      <div class="yr-colophon">
        <img :src="logoUrl" alt="YuanHub" width="34" height="34" />
        <div>
          <strong>YuanHub · 绣衣楼 {{ year }} 年刊</strong>
          <span>{{ dot(x.spanStart) }} – {{ dot(cutoff) }} · 截至 {{ dot(cutoff, true) }}</span>
        </div>
        <b class="yr-foot-yr">{{ year }}</b>
      </div>
    </footer>
  </article>
</template>

<script setup>
import { computed, ref } from 'vue'
import { itemIconUrl as itemIcon } from '@/store/itemCatalog.js'
import YrAvatar from '../recruitment/RecruitmentShareAvatar.vue'
import { barSize, dot, md, month, num, poolSpan, share } from './poster.js'

const props = defineProps({
  data: { type: Object, required: true },
  year: Number,
  cutoff: String,
  game: String,
})
const posterRoot = ref(null)
defineExpose({ posterRoot })

const logoUrl = import.meta.env.BASE_URL + 'brand/yuanhub-logo.webp'
const x = computed(() => props.data)
const isCompact = computed(() => !x.value.coin && x.value.golds.length < 3)
const coverGolds = computed(() => x.value.golds.slice(0, 12))
const extraGolds = computed(() => x.value.golds.slice(12))
const artGold = computed(() => x.value.golds.find(g => g.id === x.value.art?.id))
const rosterCoverOps = computed(() => x.value.roster?.faces || [])
const rosterCompactCols = computed(() => rosterCoverOps.value.length <= 4 ? rosterCoverOps.value.length : 3)
const wallCols = n => Math.min(n, 6)
const poolMap = computed(() => new Map(x.value.pools.map(p => [p.id, p])))
const poolObjOf = id => poolMap.value.get(id)
const poolNameOf = id => poolObjOf(id)?.name
const pad2 = n => String(n).padStart(2, '0')
const shortK = v => v >= 10000 ? (v / 10000).toFixed(1) + 'w' : v >= 1000 ? (v / 1000).toFixed(1) + 'k' : String(v)

const secNo = computed(() => {
  const rec = Number(!!x.value.rec)
  const coin = rec + Number(!!x.value.coin)
  return { rec, coin, pulls: coin + 1 }
})

// 招募归年和站内记录归日不同。没有对应月份的卡池单独列出，不补造记录。
const timeline = computed(() => {
  const { rec, recMonths, recBusiestMonth, spanStart } = x.value
  const rows = recMonths.map(({ m, n }, i) => {
    const isPeak = recMonths.length > 1 && m === recBusiestMonth
    const notes = []
    if (!i) notes.push({ text: dot(spanStart) + ' 起记' })
    if (isPeak) notes.push({ text: '本月记录最多', accent: true })
    if (rec.busiestDay && month(rec.busiestDay.date) === m) {
      notes.push({ text: `单日最多 ${dot(rec.busiestDay.date)} · ${rec.busiestDay.n} 次`, accent: true })
    }
    return { m, n, isPeak, notes, pools: [] }
  })
  const unplaced = []
  for (const pool of x.value.pools) {
    const date = pool.type === 'permanent' ? pool.goldOps[0]?.date : pool.start
    const row = date?.startsWith(String(props.year)) && rows.find(r => r.m === month(date))
    if (row) row.pools.push(pool)
    else unplaced.push(pool)
  }
  const last = rows.at(-1)
  if (last && !last.pools.length && !last.notes.length) last.notes.push({ text: '截至 ' + dot(props.cutoff) })
  return { rows, unplaced }
})
</script>

<style scoped>
.yr-poster {
  position: relative; box-sizing: border-box; width: 100%; max-width: 540px; overflow: hidden;
  background: var(--surface); color: var(--ink); font: 14px/1.55 var(--font-b);
}
.yr-poster *, .yr-poster *::before, .yr-poster *::after { box-sizing: border-box; }

/* ===================== 封面 540×720 ===================== */
.yr-cover {
  display: flex; flex-direction: column; min-height: 720px; padding: 16px 20px 18px;
  background: linear-gradient(180deg, var(--cream) 0%, var(--paper) 100%);
}
.yr-top {
  display: flex; align-items: center; gap: 8px; padding-bottom: 9px; border-bottom: 2px solid var(--accent-strong);
  font: 700 11px/1 var(--font-d); letter-spacing: .08em; color: var(--accent-strong);
}
.yr-top img { flex: none; border-radius: 6px; object-fit: contain; }
.yr-brand { flex: none; }
.yr-top em {
  margin-left: auto; font: 600 10.5px/1.1 var(--font-b); font-style: normal;
  color: var(--ink-60); letter-spacing: .02em; font-variant-numeric: tabular-nums;
}

.yr-mast { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; margin-top: 10px; }
.yr-edition {
  display: inline-block; padding: 2px 8px; background: var(--tea); color: var(--cream);
  font: 700 10px/1.4 var(--font-b); letter-spacing: .14em;
}
.yr-mast h1 { margin: 5px 0 0; font: 900 30px/1.08 var(--font-s); letter-spacing: .06em; color: var(--ink); }
.yr-year { font: 800 48px/.86 var(--font-d); color: var(--accent-strong); font-variant-numeric: tabular-nums; }

/* 封面主视觉：密探图最大 196×143（原图 391×285 的一半，导出 2 倍时正好不放大） */
.feature-stage { flex: 1; display: grid; grid-template-columns: 198px minmax(0, 1fr); gap: 10px; margin-top: 12px; }
.feature-person {
  display: flex; flex-direction: column; margin: 0;
  border: 1px solid var(--line); border-top: 3px solid var(--accent); background: var(--surface);
}
.feature-person .feature-meta { flex: 1; justify-content: flex-start; padding: 14px 12px 12px; }
.feature-facts { display: grid; gap: 8px; margin: auto 0 0; padding-top: 10px; border-top: 1px dashed var(--line); }
.feature-facts > div { display: flex; align-items: baseline; justify-content: space-between; }
.feature-facts dt { font: 600 11px var(--font-b); color: var(--ink-60); }
.feature-facts dd { margin: 0; font: 800 22px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.feature-facts small { margin-left: 2px; font: 600 10.5px var(--font-b); color: var(--ink-60); }
.feature-shot {
  position: relative; flex: none; width: 196px; height: 143px; overflow: hidden;
  background: radial-gradient(circle at 50% 28%, var(--surface) 0%, var(--cream) 64%, var(--paper) 100%);
}
.feature-shot img, .compact-shot img { display: block; width: 196px; max-width: 196px; height: 143px; object-fit: contain; }
.yr-panel-no {
  position: absolute; left: 6px; top: 6px; z-index: 3; padding: 2px 6px;
  background: var(--accent-strong); color: var(--cream); font: 800 10px/1.2 var(--font-d);
}
.feature-meta { display: flex; flex-direction: column; justify-content: center; gap: 5px; min-width: 0; }
.feature-k { font: 700 10.5px/1.2 var(--font-b); letter-spacing: .06em; color: var(--tea); }
.feature-meta strong { font: 900 34px/1.05 var(--font-s); letter-spacing: .04em; color: var(--ink); }
.feature-meta em {
  align-self: flex-start; padding: 2px 7px; background: color-mix(in srgb, var(--yellow) 94%, var(--surface));
  font: 800 10.5px/1.35 var(--font-b); font-style: normal; color: var(--ink);
}
.feature-pool { font: 600 11px/1.2 var(--font-b); color: var(--ink-60); }

.feature-wall {
  flex: 1; display: flex; flex-direction: column; padding: 10px 12px 9px; min-width: 0;
  border: 1px solid var(--line); border-top: 3px solid var(--yellow-deep); background: var(--surface);
}
.feature-wall.is-roster { margin-top: 12px; }
.yr-gp-hd { display: flex; align-items: baseline; justify-content: space-between; gap: 6px; padding-bottom: 7px; border-bottom: 1px solid var(--line); }
.yr-gp-hd span { font: 900 13px/1.2 var(--font-s); color: var(--ink); }
.yr-gp-hd b { font: 800 12px/1 var(--font-d); color: var(--accent-strong); }
.feature-wall-grid {
  display: grid; grid-template-columns: repeat(var(--cols), minmax(0, 1fr)); gap: 8px 8px;
  margin: auto 0; padding: 10px 0 6px; list-style: none;
}
.feature-wall-grid li { display: grid; justify-items: center; gap: 3px; min-width: 0; }
.feature-wall-av { width: 100% !important; max-width: 76px; height: auto !important; aspect-ratio: 1; }
.feature-wall-grid strong {
  max-width: 100%; overflow: hidden; font: 900 12px/1.2 var(--font-s); color: var(--ink);
  text-overflow: ellipsis; white-space: nowrap;
}
.feature-wall-grid small { margin-top: -2px; font: 600 9.5px/1 var(--font-d); color: var(--ink-35); font-variant-numeric: tabular-nums; }
.feature-wall.is-roster .feature-wall-av { max-width: 104px; }
.feature-wall.is-roster strong { font-size: 14px; }
.yr-gp-more {
  margin: auto 0 0; padding-top: 6px; border-top: 1px dashed var(--line);
  font: 600 10.5px/1.3 var(--font-b); color: var(--ink-60); text-align: center;
}

/* 1–2 位出金：原尺寸横卡并排 */
.feature-duo { display: flex; justify-content: center; gap: 16px; margin: 12px 0 0; padding: 0; list-style: none; }
.feature-duo li {
  display: flex; flex-direction: column; gap: 10px; padding: 8px 8px 12px;
  border: 1px solid var(--line); border-top: 3px solid var(--yellow-deep); background: var(--surface);
}
.feature-duo li:first-child { border-top-color: var(--accent); }
.feature-duo .feature-meta { padding: 0 4px; }
.feature-duo .feature-meta strong { font-size: 26px; }
.feature-duo.is-single li { flex-direction: row; gap: 16px; width: 100%; }

/* 封面底部三件主角大数带（中间白金币格加宽，三块等权） */
.yr-cover-bar {
  display: grid; grid-template-columns: minmax(0, .92fr) minmax(0, 1.16fr) minmax(0, .92fr); gap: 8px;
  margin-top: auto; padding-top: 12px;
}
.yr-cover-bar.is-two { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }

.yr-tile { display: flex; flex-direction: column; padding: 12px 12px 10px; min-width: 0; }
.yr-tile.is-tea, .yr-tile.is-amber, .compact-kpi {
  border: 1px solid var(--line); background: var(--surface); color: var(--ink);
}
.yr-tile.is-tea, .compact-kpi.is-tea { border-top: 3px solid var(--tea-deep); }
.yr-tile.is-amber, .compact-kpi.is-amber { border-top: 3px solid var(--accent-strong); }
.yr-tile:only-child, .compact-kpi:only-child { grid-column: 1 / -1; }
.yr-tile.is-amber .yr-tnum b, .compact-kpi.is-amber .compact-kpi-num b { color: var(--accent-strong); }
.yr-tile.is-coin {
  padding: 10px 12px 10px;
  border: 1px solid color-mix(in srgb, var(--yellow-deep) 75%, var(--line));
  border-top: 3px solid var(--accent);
  background: color-mix(in srgb, var(--yellow) 16%, var(--surface));
  color: var(--ink);
}

.yr-tk { font: 700 10.5px/1.2 var(--font-b); letter-spacing: .04em; }
.yr-tile.is-tea .yr-tk, .yr-tile.is-amber .yr-tk { color: var(--ink-60); }
.yr-tk.is-coin-hd { display: inline-flex; align-items: center; gap: 5px; color: var(--tea-deep); font-weight: 800; }
.yr-tk.is-coin-hd img { flex: none; object-fit: contain; }

.yr-tnum { margin: 8px 0 0; white-space: nowrap; }
.yr-tnum b { font: 800 38px/.95 var(--font-d); color: var(--tea-deep); font-variant-numeric: tabular-nums; letter-spacing: -.02em; }
.yr-cover-bar.is-two .yr-tile { padding: 13px 15px 11px; }
.yr-cover-bar.is-two .yr-tnum b { font-size: 42px; }
.yr-cover-bar.is-two .yr-tnum small { font-size: 13px; }
.yr-cover-bar.is-two .yr-tile > em { margin-top: 8px; padding-top: 0; font-size: 11px; }
.yr-tnum small { margin-left: 3px; font: 700 12px var(--font-b); color: var(--ink); }

.yr-tile > em { margin: auto 0 0; padding-top: 7px; font: 600 10.5px/1.3 var(--font-b); font-style: normal; }
.yr-tile.is-tea > em, .yr-tile.is-amber > em { color: var(--ink-60); }
.yr-tile.is-coin > em { color: var(--tea); }

.yr-tcoin { display: grid; gap: 5px; margin: 7px 0 0; }
.yr-tcoin > div { display: flex; align-items: baseline; justify-content: space-between; gap: 6px; }
.yr-tcoin dt { font: 700 11px/1 var(--font-b); color: var(--ink-60); white-space: nowrap; }
.yr-tcoin dd {
  margin: 0; font: 800 23px/1 var(--font-d); color: var(--ink);
  font-variant-numeric: tabular-nums; letter-spacing: -.02em; white-space: nowrap;
}
.yr-tcoin dd.is-in { color: var(--accent-strong); }

/* ===================== 专题页公共刊眉 ===================== */
.yr-spread { padding: 20px 22px 22px; border-top: 2px solid var(--ink); }
.yr-sec-coin { background: var(--cream); }

.yr-folio {
  display: flex; align-items: center; gap: 8px; padding-bottom: 10px; border-bottom: 1px solid var(--line);
}
.yr-folio-no {
  flex: none; padding: 3px 7px; color: var(--cream);
  font: 800 11px/1.1 var(--font-d); letter-spacing: .06em;
}
.yr-folio-no.is-tea { background: var(--tea-deep); }
.yr-folio-no.is-acc { background: var(--accent-strong); }
.yr-folio-no.is-amber { background: var(--accent-strong); }
.yr-folio-tag { font: 700 10.5px/1 var(--font-d); letter-spacing: .08em; color: var(--ink-60); }
.yr-folio em { margin-left: auto; font: 600 10.5px/1 var(--font-d); font-style: normal; color: var(--ink-35); font-variant-numeric: tabular-nums; }

.yr-block { margin-top: 16px; }
.yr-subhd { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; padding-bottom: 6px; border-bottom: 1px solid var(--line); }
.yr-subhd h3 { margin: 0; font: 900 13.5px/1.2 var(--font-s); color: var(--ink); }
.yr-subhd span { font: 600 11px/1.2 var(--font-b); color: var(--ink-60); }

/* ===================== P.01 记录志 ===================== */
.yr-rec-opener {
  display: grid; grid-template-columns: minmax(0, 1.08fr) minmax(0, 1fr); gap: 14px; align-items: center;
  margin-top: 14px;
}
.yr-kicker { display: block; font: 900 14px/1.2 var(--font-s); color: var(--tea-deep); }
.yr-hero-num { margin: 4px 0 0; }
.yr-hero-num b { font: 800 44px/.92 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; letter-spacing: -.03em; }
.yr-hero-num small { margin-left: 4px; font: 700 14px var(--font-b); color: var(--ink-60); }

.yr-rec-notes {
  display: grid; gap: 8px; margin: 0; padding: 2px 0 2px 14px;
  border-left: 2.5px solid var(--tea);
}
.yr-rec-notes dt { font: 600 10.5px/1.2 var(--font-b); color: var(--ink-60); }
.yr-rec-notes dd { margin: 2px 0 0; font: 700 13px/1.25 var(--font-b); color: var(--ink); font-variant-numeric: tabular-nums; }
.yr-rec-notes dd b { font: 800 15px/1 var(--font-d); color: var(--tea-deep); }

/* 每月记录柱图 */
.yr-rbars {
  display: grid; grid-template-columns: repeat(var(--mc), minmax(0, 1fr)); gap: 8px; align-items: end;
  margin: 10px 0 0; padding: 12px 10px 9px;
  border-bottom: 1.5px solid var(--ink); background: var(--cream); list-style: none;
}
.yr-rbars.is-dense { gap: 4px; padding: 10px 6px 8px; }
.yr-rbars li { display: grid; justify-items: center; gap: 4px; }
.yr-rbars b { font: 700 11px/1 var(--font-d); color: var(--ink-60); font-variant-numeric: tabular-nums; }
.yr-rbars.is-dense b { font-size: 9px; }
.yr-rbars .is-peak b { color: var(--accent-strong); font-weight: 800; }
.yr-rcol { display: flex; align-items: flex-end; width: 100%; max-width: 30px; height: 64px; background: color-mix(in srgb, var(--paper) 65%, var(--surface)); }
.yr-rbars.is-dense .yr-rcol { max-width: 18px; height: 58px; }
.yr-rcol i { display: block; width: 100%; background: var(--yellow-deep); }
.yr-rbars .is-peak .yr-rcol i { background: var(--accent); }
.yr-rbars em { font: 600 11px/1 var(--font-d); font-style: normal; color: var(--ink-60); }
.yr-rbars.is-dense em { font-size: 10px; }

/* 模块占比彩带 + 分栏卡 */
.yr-ribbon { display: flex; gap: 2px; height: 10px; margin-top: 10px; overflow: hidden; }
.yr-ribbon i { display: block; min-width: 6px; height: 100%; }
.yr-ribbon .is-inventory, .yr-mod-name .is-inventory { background: var(--tea-deep); }
.yr-ribbon .is-recruitment, .yr-mod-name .is-recruitment { background: var(--accent); }
.yr-ribbon .is-operators, .yr-mod-name .is-operators { background: var(--yellow-deep); }

.yr-mod-cards {
  display: grid; grid-template-columns: repeat(var(--mod-cols), minmax(0, 1fr)); gap: 8px;
  margin: 8px 0 0; padding: 0; list-style: none;
}
.yr-mod-cards li { padding: 9px 11px; border: 1px solid var(--line); background: var(--cream); }
.yr-mod-name { display: inline-flex; align-items: center; gap: 6px; font: 900 12.5px/1.2 var(--font-s); color: var(--ink); }
.yr-mod-name i { display: inline-block; width: 8px; height: 8px; flex: none; }
.yr-mod-val { display: flex; align-items: baseline; gap: 2px; margin: 5px 0 0; }
.yr-mod-val b { font: 800 22px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.yr-mod-val small { font: 600 10.5px var(--font-b); color: var(--ink-60); }
.yr-mod-val em { margin-left: auto; font: 700 11px/1 var(--font-d); font-style: normal; color: var(--ink-35); font-variant-numeric: tabular-nums; }

/* ===================== P.02 白金币账页 ===================== */
.yr-coin-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-top: 14px; }
.yr-coin-head h2 { margin: 0; font: 900 21px/1.15 var(--font-s); color: var(--ink); }
.yr-coin-head p { margin: 3px 0 0; font: 500 12px/1.35 var(--font-b); color: var(--ink-60); }
.yr-coin-head img { flex: none; object-fit: contain; }

.yr-coin-duo { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; margin-top: 12px; }
.yr-coin-card {
  display: flex; flex-direction: column; gap: 5px; padding: 12px 14px;
  border: 1px solid var(--line); border-top-width: 3px; background: var(--surface);
}
.yr-coin-card.is-in { border-top-color: var(--accent); }
.yr-coin-card.is-out { border-top-color: var(--accent-strong); }
.yr-coin-card span { font: 700 11px/1.2 var(--font-b); color: var(--ink-60); }
.yr-coin-card b { font: 800 30px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; letter-spacing: -.02em; }
.yr-coin-card.is-in b { color: var(--accent-strong); }

/* 消耗去向目录 */
.yr-spent-ribbon { display: flex; gap: 2px; height: 7px; margin-top: 10px; }
.yr-spent-ribbon i { display: block; min-width: 6px; height: 100%; }
.yr-spent-ribbon .is-exchange, .yr-dir-dot.is-exchange { background: var(--accent); }
.yr-spent-ribbon .is-other, .yr-dir-dot.is-other { background: var(--tea); }
.yr-spent-ribbon .is-growth, .yr-dir-dot.is-growth { background: var(--yellow-deep); }

.yr-dir { display: grid; gap: 9px; margin: 11px 0 0; padding: 0; list-style: none; }
.yr-dir li { display: flex; align-items: baseline; gap: 8px; }
.yr-dir-l { display: inline-flex; align-items: center; gap: 6px; flex: none; }
.yr-dir-dot { display: inline-block; width: 8px; height: 8px; flex: none; background: var(--tea); }
.yr-dir-l strong { font: 900 13.5px/1.2 var(--font-s); color: var(--ink); }
.yr-dir-tag {
  padding: 1px 6px; background: var(--yellow); color: var(--ink);
  font: 700 10.5px/1.35 var(--font-b); font-style: normal;
}
.yr-dots { flex: 1; border-bottom: 1.5px dotted var(--ink-35); transform: translateY(-2px); }
.yr-dir b { flex: none; font: 800 19px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }

/* 每月收支双柱图 */
.yr-leg { display: inline-flex; align-items: center; gap: 5px; font: 600 11px var(--font-b); color: var(--ink-60); }
.yr-leg i { display: inline-block; width: 9px; height: 9px; background: var(--accent); }
.yr-leg i.is-out { margin-left: 6px; background: var(--yellow-deep); }

.yr-dual {
  display: grid; grid-template-columns: repeat(var(--mc), minmax(0, 1fr)); gap: 8px;
  margin: 10px 0 0; padding: 12px 10px 9px;
  border-bottom: 1.5px solid var(--ink); background: var(--surface); list-style: none;
}
.yr-dual.is-dense { gap: 4px; padding: 10px 6px 8px; }
.yr-dual li { display: grid; justify-items: center; gap: 4px; }
.yr-dual-cols { display: flex; align-items: flex-end; gap: 3px; height: 58px; }
.yr-dual.is-dense .yr-dual-cols { gap: 2px; height: 54px; }
.yr-dual-cols span { display: flex; align-items: flex-end; width: 13px; height: 100%; background: var(--paper); }
.yr-dual.is-dense .yr-dual-cols span { width: 7px; }
.yr-dual-cols i { display: block; width: 100%; }
.yr-dual-cols .is-in i { background: var(--accent); }
.yr-dual-cols .is-out i { background: var(--yellow-deep); }
.yr-dual em { font: 600 9px/1 var(--font-d); font-style: normal; color: var(--ink-35); font-variant-numeric: tabular-nums; }
.yr-dual b { font: 700 11px/1 var(--font-d); color: var(--ink-60); }
.yr-dual.is-dense b { font-size: 10px; }

/* 盘点余额票据条 */
.yr-bal {
  display: flex; align-items: center; gap: 10px; margin-top: 14px; padding: 10px 12px;
  border: 1px solid var(--line); border-left: 3px solid var(--tea-deep); background: var(--surface);
}
.yr-bal img { flex: none; object-fit: contain; }
.yr-bal-txt { display: grid; gap: 1px; }
.yr-bal-txt span { font: 600 10.5px/1.2 var(--font-b); color: var(--ink-60); }
.yr-bal-txt strong { font: 800 15px/1.2 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.yr-exch {
  margin: 0 0 0 auto; padding: 3px 9px; background: var(--yellow);
  font: 700 12px/1.4 var(--font-b); color: var(--ink); white-space: nowrap;
}
.yr-exch strong { font: 800 15px/1 var(--font-d); }

/* ===================== P.03 卡池图鉴 ===================== */
.yr-pulls-head {
  display: flex; align-items: flex-end; justify-content: space-between; gap: 10px;
  margin-top: 14px;
}
.yr-pulls-head > div { min-width: 0; }
.yr-pulls-head h2 { margin: 0; font: 900 21px/1.15 var(--font-s); color: var(--ink); }
.yr-pulls-head p { margin: 4px 0 0; font: 600 12px/1.35 var(--font-b); color: var(--ink-60); }

.yr-pulls-stats {
  display: flex; align-items: baseline; gap: 10px; margin: 0; flex: none;
  padding: 6px 10px; border: 1px solid var(--line); background: var(--cream);
}
.yr-pulls-stats > div { display: grid; justify-items: center; gap: 2px; padding-left: 10px; border-left: 1px solid var(--line); }
.yr-pulls-stats > div:first-child { padding-left: 0; border-left: 0; }
.yr-pulls-stats dt { font: 600 10px/1 var(--font-b); color: var(--ink-60); }
.yr-pulls-stats dd { margin: 0; white-space: nowrap; }
.yr-pulls-stats b { font: 800 19px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.yr-pulls-stats b.is-acc { color: var(--accent-strong); }
.yr-pulls-stats small { margin-left: 1px; font: 600 9.5px var(--font-b); color: var(--ink-60); }

/* 常规卡池档案卡（≤ 8 池）：大头像 + 姓名徽章 */
.yr-pool-cards { display: grid; gap: 8px; margin: 14px 0 0; padding: 0; list-style: none; }
.yr-pool-cards > li {
  padding: 10px 12px; border: 1px solid var(--line); border-left: 3px solid var(--yellow-deep);
  background: var(--surface);
}
.yr-pool-cards > li.is-peak { border-left-color: var(--accent); background: color-mix(in srgb, var(--cream) 72%, var(--surface)); }
.yr-pool-cards > li.is-perm { border-left-color: var(--line); background: var(--cream); }

.yr-pc-top { display: grid; grid-template-columns: 118px minmax(0, 1fr) 54px; align-items: center; gap: 10px; }
.yr-pc-top.is-incomplete { grid-template-columns: 118px minmax(0, 1fr) auto; }
.yr-pc-name { display: grid; gap: 1px; min-width: 0; }
.yr-pc-name strong { overflow: hidden; font: 900 14.5px/1.2 var(--font-s); color: var(--ink); text-overflow: ellipsis; white-space: nowrap; }
.yr-pc-name span { font: 600 10px/1.2 var(--font-d); color: var(--ink-35); font-variant-numeric: tabular-nums; }

.yr-pc-bar { height: 10px; background: var(--paper); overflow: hidden; }
.yr-pc-bar i { display: block; height: 100%; background: var(--yellow-deep); }
.yr-pool-cards > li.is-peak .yr-pc-bar i { background: var(--accent); }
.yr-pool-cards > li.is-perm .yr-pc-bar i { background: var(--ink-35); }

.yr-pc-pulls { font: 800 18px/1 var(--font-d); text-align: right; color: var(--ink); font-variant-numeric: tabular-nums; }
.yr-pc-pulls small { margin-left: 2px; font: 600 10.5px var(--font-b); color: var(--ink-60); }

.yr-pc-golds {
  display: flex; flex-wrap: wrap; gap: 6px; margin: 9px 0 0; padding: 8px 0 0;
  border-top: 1px dashed var(--line); list-style: none;
}
.yr-pc-golds li {
  display: inline-flex; align-items: center; gap: 6px; padding: 2px 9px 2px 3px;
  border: 1px solid color-mix(in srgb, var(--accent) 32%, var(--line));
  background: var(--cream);
}
.yr-pc-av { width: 32px !important; height: 32px !important; flex: none; }
.yr-pc-golds span { font: 900 12.5px/1.1 var(--font-s); color: var(--ink); }

/* 紧凑双栏图鉴（> 8 池） */
.yr-pool-grid {
  display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 7px;
  margin: 14px 0 0; padding: 0; list-style: none;
}
.yr-pool-grid > li {
  display: flex; flex-direction: column; gap: 5px; padding: 8px 9px;
  border: 1px solid var(--line); border-top: 2px solid var(--yellow-deep); background: var(--surface); min-width: 0;
}
.yr-pool-grid > li.is-peak { border-top-color: var(--accent); background: color-mix(in srgb, var(--cream) 78%, var(--surface)); }
.yr-pool-grid > li.is-perm { border-top-color: var(--line); background: var(--cream); }
.yr-pool-grid > li:last-child:nth-child(odd) { grid-column: 1 / -1; }

.yr-pg-top { display: flex; align-items: baseline; justify-content: space-between; gap: 6px; }
.yr-pg-top strong { overflow: hidden; font: 900 12.5px/1.2 var(--font-s); color: var(--ink); text-overflow: ellipsis; white-space: nowrap; }
.yr-pg-top b { flex: none; font: 800 14.5px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.yr-pg-top small { margin-left: 1px; font: 600 9.5px var(--font-b); color: var(--ink-60); }

.yr-pg-bar { height: 4px; background: var(--paper); overflow: hidden; }
.yr-pg-bar i { display: block; height: 100%; background: var(--yellow-deep); }
.yr-pool-grid > li.is-peak .yr-pg-bar i { background: var(--accent); }
.yr-pool-grid > li.is-perm .yr-pg-bar i { background: var(--ink-35); }

.yr-pg-bot { display: flex; align-items: center; justify-content: space-between; gap: 6px; min-height: 26px; }
.yr-pg-date { font: 600 10px/1.1 var(--font-d); color: var(--ink-35); font-variant-numeric: tabular-nums; white-space: nowrap; }
.yr-pg-one { display: inline-flex; align-items: center; gap: 5px; min-width: 0; }
.yr-pg-one em {
  overflow: hidden; font: 900 11.5px/1.1 var(--font-s); font-style: normal; color: var(--ink);
  text-overflow: ellipsis; white-space: nowrap;
}
.yr-pg-many { display: flex; justify-content: flex-end; gap: 3px; flex-wrap: wrap; min-width: 0; }
.yr-pg-av { width: 26px !important; height: 26px !important; flex: none; }

/* 封面承接补录（仅当超出封面展示数时呈现） */
.yr-extra-wall {
  display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 9px 7px;
  margin: 10px 0 0; padding: 0; list-style: none;
}
.yr-extra-wall li { display: grid; justify-items: center; gap: 3px; min-width: 0; }
.yr-ew-av { width: 100% !important; max-width: 62px; height: auto !important; aspect-ratio: 1; }
.yr-extra-wall strong {
  max-width: 100%; overflow: hidden; font: 900 11px/1.2 var(--font-s); color: var(--ink);
  text-overflow: ellipsis; white-space: nowrap;
}
.yr-extra-wall small { font: 600 9.5px/1 var(--font-d); color: var(--ink-35); font-variant-numeric: tabular-nums; }

/* ===================== 版权页脚 ===================== */
.yr-foot {
  padding: 16px 22px 20px; border-top: 3px double var(--ink);
  background: var(--paper);
}
.yr-digest {
  display: flex; align-items: baseline; gap: 8px; margin: 0 0 12px; padding-bottom: 10px;
  border-bottom: 1px dashed var(--line);
}
.yr-digest span {
  flex: none; padding: 1px 6px; background: var(--tea); color: var(--cream);
  font: 700 10px/1.4 var(--font-b); letter-spacing: .08em;
}
.yr-digest em { font: 700 12px/1.4 var(--font-s); font-style: normal; color: var(--tea-deep); }

.yr-colophon { display: flex; align-items: center; gap: 11px; }
.yr-colophon img { flex: none; border-radius: 8px; object-fit: contain; }
.yr-colophon div { display: grid; gap: 2px; }
.yr-colophon strong { font: 900 14.5px/1.2 var(--font-s); color: var(--ink); }
.yr-colophon span { font: 500 11px/1.3 var(--font-b); color: var(--ink-35); }
.yr-foot-yr { margin-left: auto; font: 800 26px/1 var(--font-d); color: color-mix(in srgb, var(--tea) 26%, transparent); font-variant-numeric: tabular-nums; }

/* ===================== 少数据小刊分支 ===================== */
.compact-cover {
  display: flex; flex-direction: column; padding: 16px 20px 18px;
  background: linear-gradient(180deg, var(--cream) 0%, var(--paper) 100%);
}

/* 1–2 金横幅人物卡：密探图严格 196×143 不放大，第 2 张右图左文形成对角平衡 */
.compact-duo { display: grid; gap: 10px; margin: 14px 0 0; padding: 0; list-style: none; }
.compact-duo-card {
  display: grid; grid-template-columns: 196px minmax(0, 1fr);
  border: 1px solid var(--line); border-top: 3px solid var(--accent); background: var(--surface);
}
.compact-duo-card.is-second { border-top-color: var(--yellow-deep); }
.compact-duo-card.is-rev { grid-template-columns: minmax(0, 1fr) 196px; }
.compact-duo-card.is-rev .compact-shot { order: 2; }
.compact-duo-card.is-rev .compact-duo-body { order: 1; border-left: 0; border-right: 1px solid var(--line); }

.compact-shot {
  position: relative; width: 196px; height: 143px; overflow: hidden;
  background: radial-gradient(circle at 50% 28%, var(--surface) 0%, var(--cream) 64%, var(--paper) 100%);
}
.compact-no {
  position: absolute; left: 6px; top: 6px; z-index: 3; padding: 2px 6px;
  background: var(--accent-strong); color: var(--cream); font: 800 10px/1.2 var(--font-d);
}
.compact-no.is-amber { background: var(--accent-strong); }
.compact-duo-card.is-rev .compact-no { left: auto; right: 6px; }

.compact-duo-body {
  display: flex; flex-direction: column; justify-content: space-between; min-width: 0;
  padding: 12px 15px 11px; border-left: 1px solid var(--line);
}
.compact-duo-hd { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; }
.compact-duo-hd span { font: 700 10.5px/1.2 var(--font-b); letter-spacing: .04em; color: var(--tea); white-space: nowrap; }
.compact-duo-hd em { font: 600 10px/1.2 var(--font-d); font-style: normal; color: var(--ink-35); font-variant-numeric: tabular-nums; white-space: nowrap; }

.compact-duo-name {
  margin: 4px 0 auto; font: 900 30px/1.1 var(--font-s); letter-spacing: .05em; color: var(--ink);
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}

.compact-duo-pool {
  display: flex; align-items: baseline; gap: 7px; padding-top: 8px; margin-top: 8px;
  border-top: 1px dashed var(--line); min-width: 0;
}
.compact-pool-tag {
  flex: none; padding: 1px 5px; background: var(--paper); border: 1px solid var(--line);
  font: 700 9.5px/1.3 var(--font-b); color: var(--ink-60);
}
.compact-duo-pool b {
  min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  font: 900 13.5px/1.2 var(--font-s); color: var(--ink);
}
.compact-duo-pool em {
  margin-left: auto; flex: none; font: 800 18px/1 var(--font-d); font-style: normal;
  color: var(--accent-strong); font-variant-numeric: tabular-nums;
}
.compact-duo-pool em small { margin-left: 2px; font: 600 10.5px var(--font-b); color: var(--ink-60); }

/* 兜底：有卡池但无出金 */
.compact-pools-fallback {
  margin-top: 14px; padding: 11px 14px;
  border: 1px solid var(--line); border-top: 3px solid var(--yellow-deep); background: var(--surface);
}
.compact-pf-list { display: grid; gap: 7px; margin: 9px 0 0; padding: 0; list-style: none; }
.compact-pf-list li { display: flex; align-items: baseline; gap: 8px; }
.compact-pf-list strong { font: 900 14px/1.2 var(--font-s); color: var(--ink); }
.compact-pf-list span { font: 600 10.5px/1.2 var(--font-d); color: var(--ink-35); font-variant-numeric: tabular-nums; }
.compact-pf-list b { margin-left: auto; font: 800 18px/1 var(--font-d); color: var(--accent-strong); font-variant-numeric: tabular-nums; }
.compact-pf-list small { margin-left: 2px; font: 600 10.5px var(--font-b); color: var(--ink-60); }

/* 小刊封面底部：紧凑黄金比例双主角横带 */
.compact-kpis { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; margin-top: 12px; }
.compact-kpi {
  display: flex; flex-direction: column; padding: 12px 15px 11px; min-width: 0;
}
.compact-kpi-k { font: 700 10.5px/1.25 var(--font-b); letter-spacing: .04em; color: var(--ink-60); }
.compact-kpi-num { margin: 5px 0 0; white-space: nowrap; }
.compact-kpi-num b {
  font: 800 42px/.95 var(--font-d); color: var(--tea-deep);
  font-variant-numeric: tabular-nums; letter-spacing: -.02em;
}
.compact-kpi-num small { margin-left: 3px; font: 700 12.5px var(--font-b); color: var(--ink); }
.compact-kpi > em {
  margin-top: 7px; font: 600 10.5px/1.3 var(--font-b); font-style: normal;
  color: var(--ink-60);
}

/* 名册封面：大字排版记录头条横幅 + 觉醒密探画廊 */
.compact-solo-lead {
  display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 16px;
  margin-top: 14px; padding: 15px 18px;
  background: var(--surface); color: var(--ink);
  border: 1px solid var(--line); border-left: 4px solid var(--tea-deep);
}
.compact-solo-num { margin: 4px 0 0; white-space: nowrap; }
.compact-solo-num b {
  font: 800 54px/.92 var(--font-d); color: var(--tea-deep);
  font-variant-numeric: tabular-nums; letter-spacing: -.03em;
}
.compact-solo-num small { margin-left: 4px; font: 700 14px var(--font-b); color: var(--ink); }
.compact-solo-facts {
  display: grid; gap: 8px; margin: 0; padding: 2px 0 2px 16px;
  border-left: 1px dashed var(--line);
}
.compact-solo-facts dt { font: 600 10px/1.2 var(--font-b); color: var(--ink-60); }
.compact-solo-facts dd {
  margin: 2px 0 0; font: 600 12.5px/1.2 var(--font-b); color: var(--ink);
  font-variant-numeric: tabular-nums; white-space: nowrap;
}
.compact-solo-facts dd b { font: 800 15px/1 var(--font-d); color: var(--accent-strong); }

.compact-roster-card {
  margin-top: 12px; padding: 12px 14px 11px;
  border: 1px solid var(--line); border-top: 3px solid var(--yellow-deep); background: var(--surface);
}
.compact-roster-grid {
  display: grid; grid-template-columns: repeat(var(--cols), minmax(0, 1fr)); gap: 10px;
  margin: 12px 0 0; padding: 0; list-style: none;
}
.compact-roster-grid li { display: grid; justify-items: center; gap: 6px; min-width: 0; }
.compact-av-frame {
  position: relative; width: 100%; max-width: 108px; padding: 4px;
  border: 1px solid var(--line); background: var(--cream);
}
.compact-roster-av { width: 100% !important; height: auto !important; aspect-ratio: 1; display: block; }
.compact-av-no {
  position: absolute; left: 4px; top: 4px; padding: 1px 4px;
  background: color-mix(in srgb, var(--accent-strong) 88%, transparent); color: var(--cream);
  font: 700 9px/1.2 var(--font-d);
}
.compact-roster-grid strong {
  max-width: 100%; overflow: hidden; font: 900 13.5px/1.2 var(--font-s); color: var(--ink);
  text-overflow: ellipsis; white-space: nowrap;
}
.compact-roster-line {
  display: flex; align-items: baseline; gap: 8px; margin: 12px 0 0; padding-top: 9px;
  border-top: 1px dashed var(--line);
}
.compact-roster-line span {
  flex: none; padding: 1px 6px; background: var(--paper); border: 1px solid var(--line);
  font: 700 10px/1.4 var(--font-b); color: var(--tea-deep);
}
.compact-roster-line em {
  font: 700 12px/1.4 var(--font-s); font-style: normal; color: var(--ink-60);
}

/* ===================== 少数据正文：编年记事 ===================== */
.compact-chron { background: var(--surface); }
.compact-chron-intro {
  margin: 12px 0 0; padding: 9px 12px;
  border-left: 3px solid var(--tea); background: var(--cream);
  font: 600 12.5px/1.5 var(--font-b); color: var(--ink-60);
}
.compact-chron-intro b { font: 800 14px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }

/* 竖向月度时间轴 */
.compact-tl { display: grid; gap: 0; margin: 14px 0 0; padding: 0; list-style: none; }
.compact-tl > li {
  display: grid; grid-template-columns: 42px 16px minmax(0, 1fr); gap: 8px;
  padding-bottom: 10px;
}
.compact-tl > li:last-child { padding-bottom: 0; }

.compact-tl-m { display: flex; align-items: baseline; justify-content: flex-end; padding-top: 8px; white-space: nowrap; }
.compact-tl-m b { font: 800 22px/1 var(--font-d); color: var(--accent-strong); font-variant-numeric: tabular-nums; }
.compact-tl-m small { margin-left: 2px; font: 700 10.5px var(--font-b); color: var(--ink-60); }
.compact-tl > li.is-peak .compact-tl-m b { color: var(--accent-strong); }

.compact-tl-axis { position: relative; display: flex; justify-content: center; }
.compact-tl-axis::before {
  content: ''; position: absolute; top: 0; bottom: 0; width: 1.5px;
  background: var(--line);
}
.compact-tl > li:first-child .compact-tl-axis::before { top: 15px; }
.compact-tl > li:last-child .compact-tl-axis::before { bottom: calc(100% - 15px); }
.compact-tl-axis i {
  position: relative; z-index: 1; width: 9px; height: 9px; margin-top: 12px;
  border-radius: 50%; background: var(--yellow-deep); border: 2px solid var(--surface);
  box-shadow: 0 0 0 1px var(--yellow-deep);
}
.compact-tl > li.is-peak .compact-tl-axis i {
  background: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 28%, transparent);
}

.compact-tl-card {
  padding: 9px 12px; border: 1px solid var(--line); background: var(--cream); min-width: 0;
}
.compact-tl > li.is-peak .compact-tl-card {
  border-left: 3px solid var(--accent);
  background: color-mix(in srgb, var(--yellow) 10%, var(--cream));
}

.compact-tl-rec { display: flex; align-items: center; gap: 10px; }
.compact-tl-bar { flex: 1; height: 8px; background: color-mix(in srgb, var(--paper) 80%, var(--surface)); overflow: hidden; }
.compact-tl-bar i { display: block; height: 100%; background: var(--yellow-deep); }
.compact-tl > li.is-peak .compact-tl-bar i { background: var(--accent); }
.compact-tl-cnt { flex: none; white-space: nowrap; }
.compact-tl-cnt b { font: 800 17px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.compact-tl > li.is-peak .compact-tl-cnt b { color: var(--accent-strong); }
.compact-tl-cnt small { margin-left: 2px; font: 600 10.5px var(--font-b); color: var(--ink-60); }

.compact-tl-notes { display: flex; flex-wrap: wrap; gap: 5px 10px; margin-top: 5px; }
.compact-tl-notes span { font: 600 10.5px/1.3 var(--font-b); color: var(--ink-60); font-variant-numeric: tabular-nums; }
.compact-tl-notes span.is-acc { color: var(--tea-deep); font-weight: 700; }

/* 时间轴内嵌卡池与出金行 */
.compact-tl-pools {
  display: grid; gap: 6px; margin: 8px 0 0; padding: 8px 0 0;
  border-top: 1px dashed var(--line); list-style: none;
}
.compact-tl-pools.is-standalone { margin-top: 8px; padding-top: 0; border-top: 0; }
.compact-tl-pools li {
  display: flex; align-items: center; justify-content: space-between; gap: 8px;
  padding: 5px 8px; border: 1px solid var(--line); background: var(--surface); min-width: 0;
}
.compact-tl-pinfo { display: flex; align-items: baseline; gap: 6px; min-width: 0; }
.compact-tl-ptag {
  flex: none; padding: 1px 5px; background: var(--accent-strong); color: var(--cream);
  font: 700 9px/1.3 var(--font-b);
}
.compact-tl-pinfo strong {
  min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  font: 900 13px/1.2 var(--font-s); color: var(--ink);
}
.compact-tl-pinfo em {
  flex: none; font: 600 10px/1.1 var(--font-d); font-style: normal;
  color: var(--ink-35); font-variant-numeric: tabular-nums;
}
.compact-tl-pright { display: flex; align-items: center; gap: 8px; flex: none; }
.compact-tl-golds { display: flex; align-items: center; gap: 5px; }
.compact-tl-gchip {
  display: inline-flex; align-items: center; gap: 4px; padding: 1px 6px 1px 2px;
  border: 1px solid color-mix(in srgb, var(--accent) 34%, var(--line));
  background: var(--cream);
}
.compact-tl-av { width: 22px !important; height: 22px !important; flex: none; }
.compact-tl-gchip b { font: 900 11.5px/1.1 var(--font-s); color: var(--ink); }
.compact-tl-ppulls { font: 800 15px/1 var(--font-d); color: var(--accent-strong); font-variant-numeric: tabular-nums; }
.compact-tl-ppulls small { margin-left: 1px; font: 600 10px var(--font-b); color: var(--ink-60); }

.compact-unplaced { margin-top: 14px; }

/* 正文底部双栏摘要 */
.compact-sum-grid {
  display: grid; grid-template-columns: minmax(0, 1.05fr) minmax(0, .95fr); gap: 10px;
  margin-top: 16px;
}
.compact-sum-box {
  display: flex; flex-direction: column; padding: 11px 12px;
  border: 1px solid var(--line); border-top: 2px solid var(--tea); background: var(--cream);
}
.compact-sum-box.is-amber { border-top-color: var(--accent-strong); }
.compact-sum-single { margin-top: 16px; }
.compact-sum-hd {
  display: flex; align-items: baseline; justify-content: space-between; gap: 6px;
  padding-bottom: 6px; border-bottom: 1px solid var(--line);
}
.compact-sum-hd h3 { margin: 0; font: 900 12.5px/1.2 var(--font-s); color: var(--ink); }
.compact-sum-hd span { font: 600 10.5px/1.2 var(--font-b); color: var(--ink-60); }

.compact-ribbon { height: 7px; margin-top: 8px; }
.compact-mod-list { display: grid; gap: 6px; margin: 8px 0 0; padding: 0; list-style: none; }
.compact-mod-list li { display: flex; align-items: baseline; gap: 6px; }
.compact-mod-n { margin-left: auto; font: 800 16px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.compact-mod-n small { margin-left: 2px; font: 600 10px var(--font-b); color: var(--ink-60); }
.compact-mod-list em {
  width: 30px; text-align: right; font: 700 10.5px/1 var(--font-d); font-style: normal;
  color: var(--ink-35); font-variant-numeric: tabular-nums;
}

.compact-pull-kpis {
  display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px 10px;
  margin: auto 0 0; padding-top: 9px;
}
.compact-pull-kpis dt { font: 600 10px/1.2 var(--font-b); color: var(--ink-60); }
.compact-pull-kpis dd { margin: 2px 0 0; white-space: nowrap; }
.compact-pull-kpis b { font: 800 20px/1 var(--font-d); color: var(--ink); font-variant-numeric: tabular-nums; }
.compact-pull-kpis b.is-acc { color: var(--accent-strong); }
.compact-pull-kpis small { margin-left: 2px; font: 600 10px var(--font-b); color: var(--ink-60); }

/* 单模块轻角注（如 rosteronly 仅「密探」一类） */
.compact-mod-note {
  display: flex; align-items: center; justify-content: space-between; gap: 8px;
  margin: 14px 0 0; padding: 8px 11px;
  border: 1px solid var(--line); background: var(--cream);
}
.compact-mod-note em {
  font: 600 11px/1.2 var(--font-b); font-style: normal; color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}

.yr-known { margin-right: 4px; }
.yr-tnum.is-incomplete b { font-size: 30px; }
.yr-tnum b, .yr-tcoin dd, .yr-coin-card b, .compact-kpi-num b, .compact-solo-num b {
  overflow-wrap: anywhere; white-space: normal;
}
.yr-pc-pulls, .compact-tl-ppulls { white-space: nowrap; }
.compact-tl-pools li { flex-wrap: wrap; }
.compact-tl-pright { margin-left: auto; }
</style>
