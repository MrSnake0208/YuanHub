<template>
  <div>
    <!-- 顶部三资源高密度概览（白金币 +邮件/+茱萸 默认不勾） -->
    <div class="sh-draw-summary">
      <article
        v-for="res in draw.resources"
        :key="res.id"
        class="sh-res-card"
        :class="{ 'is-selected': !isCalendar && activeResId === res.id }"
        @click="selectResource(res.id)"
      >
        <div class="sh-res-top">
          <button type="button" class="sh-res-id sh-btn-text" :aria-pressed="!isCalendar && activeResId === res.id" @click.stop="selectResource(res.id)">
            <img :src="icon(res.id)" @load="showItemIcon" @error="hideFailedItemIcon" alt="" />
            <span>{{ res.name }}</span>
          </button>
          <span
            class="sh-delta-badge"
            :class="res.delta > 0 ? 'is-pos' : res.delta < 0 ? 'is-neg' : ''"
          >
            {{ signed(res.delta) }}
          </span>
        </div>

        <div class="sh-res-main">
          <strong class="sh-res-val">{{ fmt(res.n) }}</strong>
          <span class="sh-res-meta sh-muted sh-num">
            <span>{{ res.firstCount ? '首笔盘点' : '期初' }} {{ fmt(res.start) }}</span>
            <span>入 <b class="sh-pos">+{{ fmt(res.totalIncome) }}</b></span>
            <span v-if="res.totalExpense < 0">出 <b class="sh-neg">{{ signed(res.totalExpense) }}</b></span>
            <span v-if="res.adjustment">盘点 <b :class="res.adjustment > 0 ? 'sh-pos' : 'sh-neg'">{{ signed(res.adjustment) }}</b></span>
          </span>
        </div>

        <!-- 白金币可勾小块：默认不勾，未勾时弱化显示「全部算上 14,549」，勾后加粗「已选合计」 -->
        <div v-if="res.id === 'baijinbi'" class="sh-coin-eq" @click.stop>
          <button
            type="button"
            class="sh-eq-chip"
            :class="{ 'is-on': includeMail }"
            :aria-pressed="includeMail"
            @click="includeMail = !includeMail; if (!isCalendar && !isCompare) activeResId = 'baijinbi'"
          >
            <Check v-if="includeMail" :size="12" />
            <Mail v-else :size="12" />
            <span>+邮件 {{ fmt(draw.mail) }}</span>
          </button>
          <button
            type="button"
            class="sh-eq-chip"
            :class="{ 'is-on': includeZhuyu }"
            :aria-pressed="includeZhuyu"
            @click="includeZhuyu = !includeZhuyu; if (!isCalendar && !isCompare) activeResId = 'baijinbi'"
          >
            <Check v-if="includeZhuyu" :size="12" />
            <Sparkles v-else :size="12" />
            <span>+茱萸 {{ fmt(zhuyuCoinValue) }}</span>
          </button>

          <span v-if="hasCoinAddition" class="sh-eq-total is-strong">
            <span>已选合计</span>
            <strong>{{ fmt(coinEffectiveTotal) }}</strong>
          </span>
          <span v-else class="sh-eq-total is-subtle">
            <span>全部算上</span>
            <span class="sh-num">{{ fmt(coinAllTotal) }}</span>
          </span>
        </div>

        <!-- 符传 / 天机符传底行 -->
        <div v-else class="sh-res-foot" @click.stop>
          <span v-if="res.id === 'fuchuan'" class="sh-res-foot-info">
            <span>待领邮件 {{ fmt(draw.mailTickets) }}</span>
            <span>盘点 {{ res.lastCount || '—' }}</span>
          </span>
          <span v-else class="sh-res-foot-info">
            <span>盘点 {{ res.lastCount || '—' }}</span>
            <span>日均 {{ dailyAvg(res) }}</span>
          </span>
          <button
            type="button"
            class="sh-btn-text"
            @click="$emit('jump-history', { item: res.id, query: res.name, entityType: 'item' })"
          >
            <span>查流水</span>
            <ArrowUpRight :size="13" />
          </button>
        </div>
      </article>
    </div>

    <!-- 主体两栏：左 走势图或月历，右 当日明细与账目 -->
    <div class="sh-draw-grid" :class="{ 'is-single-day': singleDay }">
      <!-- 单日时段只有一个点，走势图没有意义：隐藏走势卡，保留资源总数、当日明细与收支去向 -->
      <section v-if="!singleDay" class="sh-card sh-report-panel">
        <div class="sh-card-head">
          <div style="display: flex; align-items: center; gap: 8px; flex-wrap: wrap;">
            <h3 class="sh-card-title">
              {{ isCalendar ? '抽卡资源月历' : isCompare ? '三项走势对比' : `${activeRes.name}走势与逐日变动` }}
            </h3>
            <span v-if="(isCalendar || isCompare || activeRes.id === 'baijinbi') && hasCoinAddition" class="sh-mini-tag is-gold">
              {{ isCalendar || isCompare ? '白金币按已选合计' : '已选合计' }}
            </span>
            <div class="sh-seg" role="group" aria-label="抽卡资源视图">
              <button type="button" class="sh-seg-btn" :class="{ 'is-active': !isCalendar }"
                :aria-pressed="!isCalendar" @click="view = 'trend'">走势图</button>
              <button type="button" class="sh-seg-btn" :class="{ 'is-active': isCalendar }"
                :aria-pressed="isCalendar" @click="view = 'calendar'">月历</button>
            </div>
          </div>
          <div v-if="!isCalendar" class="resource-controls">
            <div class="sh-seg" role="group" aria-label="切换资源">
              <button
                type="button"
                class="sh-seg-btn"
                :class="{ 'is-active': isCompare }"
                :aria-pressed="isCompare"
                @click="activeResId = 'compare'"
              >
                对比
              </button>
              <button
                v-for="r in draw.resources"
                :key="r.id"
                type="button"
                class="sh-seg-btn"
                :class="{ 'is-active': activeResId === r.id }"
                :aria-pressed="activeResId === r.id"
                @click="activeResId = r.id"
              >
                {{ r.name }}
              </button>
            </div>
            <div class="sh-tip-wrap">
              <button
                type="button"
                class="sh-tip-btn"
                aria-label="统计口径说明"
                @click="showTip = !showTip"
              >
                <CircleHelp :size="15" />
              </button>
              <div v-if="showTip && isCompare" class="sh-tip-box">
                {{ compareStyle === 'overlay'
                  ? '「叠加」把三条线都以本期第一笔已知余额为 0%，比较的是涨跌幅度，不是数量；「分行」三项各用自己的刻度。下方日格同时列出三项当日净增减，点击日期在右侧查看三项余额与流水。'
                  : '「分行」三项各用自己的刻度，横向日期对齐；「叠加」把三条线放进一张图比较涨跌幅度。下方日格同时列出三项当日净增减，点击日期在右侧查看三项余额与流水。' }}
              </div>
              <div v-else-if="showTip" class="sh-tip-box">
                折线默认展示实际背包余额，下方日格展示当日净增减；点击任意日期在右侧查看当天对应流水。勾选「+邮件」或「+茱萸（每份折合 50 白金币）」后，走势图同步切换为已选合计口径。
              </div>
            </div>
          </div>
        </div>

        <div class="sh-chart-box" :class="{ 'sh-report-scroll': isCalendar }">
          <p v-if="mailError" role="alert">{{ mailError }} <button class="sh-btn-text" type="button" @click="loadMail">重新读取</button></p>
          <p v-else-if="mailLoading" role="status">正在读取邮件历史…</p>
          <template v-if="isCalendar">
            <div class="calendar-scroll" tabindex="0" role="region" aria-label="抽卡资源月历">
              <div class="calendar-content">
                <div class="weekdays">
                  <span v-for="day in ['日', '一', '二', '三', '四', '五', '六']" :key="day">{{ day }}</span>
                </div>
                <div class="calendar">
                  <span v-for="n in offset" :key="'blank' + n" class="day blank" aria-hidden="true"></span>
                  <button v-for="(day, idx) in draw.days" :key="day.date" type="button" class="day"
                    :class="{ 'is-month-start': day.date.endsWith('-01'), 'is-range-start': idx === 0 }"
                    :aria-pressed="selectedIdx === idx" @click="selectedIdx = idx">
                    <time :datetime="day.date" :aria-label="day.date">
                      <span v-if="idx === 0 || day.date.endsWith('-01')" class="month-marker">{{ Number(day.date.slice(5, 7)) }}月</span>
                      {{ Number(day.date.slice(-2)) }}
                    </time>
                    <span v-for="r in dayResources" :key="r.id" class="resource-row" :class="{ 'coin-row': r.id === 'baijinbi' }">
                      <img :src="icon(r.id)" @load="showItemIcon" @error="hideFailedItemIcon" :alt="r.name" width="18" height="18" />
                      <b :class="r.series[idx] == null ? 'sh-muted' : r.daily[idx] > 0 ? 'sh-pos' : r.daily[idx] < 0 ? 'sh-neg' : 'sh-muted'">
                        {{ calendarText(r, day.date, idx) }}
                      </b>
                      <small>{{ fmt(r.series[idx]) }}</small>
                    </span>
                    <span v-if="showPapers" class="resource-row">
                      <Star :size="16" aria-label="关注心纸" role="img" />
                      <b :class="paperDays?.get(day.date)?.total > 0 ? 'sh-pos' : 'sh-muted'">{{ paperText(day.date) }}</b>
                    </span>
                  </button>
                  <span v-for="n in trailingDays" :key="'end' + n" class="day blank" aria-hidden="true"></span>
                </div>
              </div>
            </div>
            <div class="calendar-state-legend">
              <span>基准：首次已知库存，变化暂不可比较</span>
              <span>0：与上次记录相比零变化</span>
              <span>未更新：沿用旧记录，不代表零变化</span>
              <span>无基准 / —：无法计算</span>
            </div>
          </template>
          <template v-else-if="isCompare">
            <div class="cmp-toolbar">
              <div class="cmp-legend" role="group" aria-label="显示或隐藏资源">
                <button
                  v-for="s in compareSeries"
                  :key="s.id"
                  type="button"
                  class="cmp-legend-btn"
                  :class="{ 'is-off': hidden.has(s.id) }"
                  :aria-pressed="!hidden.has(s.id)"
                  :aria-disabled="visibleSeries.length === 1 && !hidden.has(s.id)"
                  :style="{ '--c': s.color }"
                  @click="toggleSeries(s.id)"
                >
                  <i />
                  <span>{{ s.name }}</span>
                  <b v-if="compareStyle === 'overlay'" class="sh-num" :class="s.endRel > 0 ? 'sh-pos' : s.endRel < 0 ? 'sh-neg' : 'sh-muted'">
                    {{ pctText(s.endRel) }}
                  </b>
                  <b v-else class="sh-num" :class="s.delta > 0 ? 'sh-pos' : s.delta < 0 ? 'sh-neg' : 'sh-muted'">
                    {{ signed(s.delta) }}
                  </b>
                </button>
              </div>
              <div class="sh-seg cmp-style-seg" role="group" aria-label="对比画法">
                <button type="button" class="sh-seg-btn" :class="{ 'is-active': compareStyle === 'rows' }"
                  :aria-pressed="compareStyle === 'rows'" @click="compareStyle = 'rows'">分行</button>
                <button type="button" class="sh-seg-btn" :class="{ 'is-active': compareStyle === 'overlay' }"
                  :aria-pressed="compareStyle === 'overlay'" @click="compareStyle = 'overlay'">叠加</button>
              </div>
            </div>
            <svg
              class="sh-svg"
              :viewBox="`${-relAxisInset} 0 ${W + relAxisInset} ${CH}`"
              role="img"
              :aria-label="compareStyle === 'overlay' ? '三项抽卡资源涨跌幅对比' : '三项抽卡资源走势对比'"
            >
              <template v-if="compareStyle === 'overlay'">
                <g v-for="t in relTicks" :key="t.y">
                  <line :x1="PAD.l" :x2="W - PAD.r" :y1="t.y" :y2="t.y"
                    :stroke="t.val === 0 ? 'var(--ink-35)' : 'var(--line)'"
                    :stroke-dasharray="t.val === 0 ? undefined : '3 3'" />
                  <text :x="PAD.l - 8" :y="t.y + 4" text-anchor="end" fill="var(--ink-60)"
                    font-size="13" font-family="var(--font-d)" font-weight="700">{{ pctText(t.val) }}</text>
                </g>
              </template>
              <g v-for="band in compareStyle === 'rows' ? rowBands : []" :key="'band-' + band.id">
                  <line :x1="PAD.l" :x2="W - PAD.r" :y1="band.bottom" :y2="band.bottom" stroke="var(--line)" />
                  <text :x="PAD.l - 8" :y="band.top + 14" text-anchor="end" fill="var(--ink)"
                    font-size="13" font-family="var(--font-b)" font-weight="800">{{ band.short }}</text>
                  <text :x="PAD.l - 8" :y="band.top + 30" text-anchor="end" fill="var(--ink-60)"
                    font-size="12" font-family="var(--font-d)" font-weight="700">{{ compactNum(band.max) }}</text>
                  <text :x="PAD.l - 8" :y="band.bottom - 2" text-anchor="end" fill="var(--ink-35)"
                    font-size="11" font-family="var(--font-d)" font-weight="700">{{ compactNum(band.min) }}</text>
              </g>

              <line
                v-if="selectedPoint"
                :x1="selectedPoint.x" :x2="selectedPoint.x" :y1="PAD.t" :y2="CH - 22"
                stroke="var(--accent)" stroke-width="1.5" stroke-dasharray="3 2"
              />

              <g v-for="s in visibleSeries" :key="'s-' + s.id">
                <path v-if="s.area" :d="s.area" :fill="s.color" fill-opacity="0.14" />
                <path :d="s.line" fill="none" :stroke="s.color" stroke-width="2.2"
                  stroke-linejoin="round" stroke-linecap="round" />
                <circle
                  v-for="(pt, idx) in s.points"
                  v-show="pt.y != null"
                  :key="pt.date"
                  :cx="pt.x"
                  :cy="pt.y ?? 0"
                  :r="idx === selectedIdx ? 4.5 : pt.delta ? 2.4 : 1.6"
                  :fill="s.color"
                  stroke="var(--surface)"
                  :stroke-width="idx === selectedIdx ? 2 : 1"
                />
              </g>

              <rect
                v-for="(pt, idx) in chartPoints"
                :key="'hit-' + pt.date"
                :x="pt.x - stepX / 2" :y="PAD.t" :width="stepX" :height="CH - PAD.t - 20"
                fill="transparent" style="cursor: pointer;"
                @click="selectedIdx = idx"
              />

              <text
                v-for="tick in xAxisTicks"
                :key="tick.date"
                :x="tick.x" :y="CH - 5" text-anchor="middle" fill="var(--ink-60)"
                font-size="13" font-family="var(--font-d)" font-weight="700"
              >
                {{ tick.short }}
              </text>
            </svg>

            <div class="sh-day-grid-scroll sh-report-scroll"
              :tabindex="isDesktop || chartPoints.length > 30 ? 0 : undefined" role="region" aria-label="三项逐日净变化">
              <div class="sh-day-strip cmp-day-strip" role="listbox" aria-label="按日净变化">
                <button
                  v-for="(pt, idx) in chartPoints"
                  :key="'cc-' + pt.date"
                  type="button"
                  role="option"
                  class="sh-day-cell cmp-cell"
                  :class="{ 'is-selected': idx === selectedIdx, 'is-quiet': compareSeries.every(s => !s.daily[idx]) }"
                  :aria-selected="idx === selectedIdx"
                  :aria-label="`${pt.label}，${baseSeries.map(s => `${s.name}净变 ${signed(s.daily[idx])}`).join('，')}`"
                  @click="selectedIdx = idx"
                >
                  <span class="sh-day-cell-d">{{ pt.short }}</span>
                  <span
                    v-for="s in compareSeries"
                    :key="s.id"
                    class="cmp-cell-v sh-num"
                    :class="[s.daily[idx] > 0 ? 'sh-pos' : s.daily[idx] < 0 ? 'sh-neg' : 'is-zero', { 'is-off': hidden.has(s.id) }]"
                  >
                    <img :src="icon(s.id)" @load="showItemIcon" @error="hideFailedItemIcon" :alt="s.name" width="12" height="12" />
                    {{ s.daily[idx] === 0 ? '·' : compactSigned(s.daily[idx]) }}
                  </span>
                </button>
              </div>
            </div>
          </template>
          <template v-else>
          <svg
            class="sh-svg"
            :viewBox="`0 0 ${W} ${H}`"
            role="img"
            :aria-label="`${activeRes.name}库存走势与逐日变动`"
          >
            <!-- 纵轴网格与刻度 -->
            <g v-for="t in yTicks" :key="t.y">
              <line
                :x1="PAD.l"
                :x2="W - PAD.r"
                :y1="t.y"
                :y2="t.y"
                stroke="var(--line)"
                stroke-dasharray="3 3"
              />
              <text
                :x="PAD.l - 8"
                :y="t.y + 4"
                text-anchor="end"
                fill="var(--ink-60)"
                font-size="13"
                font-family="var(--font-d)"
                font-weight="700"
              >
                {{ fmt(t.val) }}
              </text>
            </g>

            <!-- 选中日竖线 -->
            <line
              v-if="selectedPoint"
              :x1="selectedPoint.x"
              :x2="selectedPoint.x"
              :y1="PAD.t"
              :y2="H - 22"
              stroke="var(--accent)"
              stroke-width="1.5"
              stroke-dasharray="3 2"
            />

            <!-- 面积填充 -->
            <path
              v-if="areaPath"
              :d="areaPath"
              fill="var(--yellow)"
              fill-opacity="0.22"
            />

            <!-- 折线 -->
            <path
              v-if="linePath"
              :d="linePath"
              fill="none"
              stroke="var(--tea)"
              stroke-width="2.2"
              stroke-linejoin="round"
              stroke-linecap="round"
            />

            <!-- 折线数据点 -->
            <g v-for="(pt, idx) in chartPoints" v-show="pt.val != null" :key="pt.date">
              <title>{{ pt.label }} · 余额 {{ fmt(pt.val) }}</title>
              <circle
                v-if="idx === selectedIdx"
                :cx="pt.x"
                :cy="pt.y"
                r="8"
                fill="var(--yellow)"
                fill-opacity="0.7"
              />
              <circle
                :cx="pt.x"
                :cy="pt.y"
                :r="idx === selectedIdx ? 4.5 : pt.delta !== 0 ? 3 : 2"
                :fill="idx === selectedIdx ? 'var(--tea)' : pt.delta < 0 ? 'var(--rouge)' : 'var(--accent-strong)'"
                stroke="var(--surface)"
                stroke-width="1.5"
                style="cursor: pointer;"
                @click="selectedIdx = idx"
              />
            </g>
            <text v-if="firstPoint" :x="firstPoint.x + 6" :y="Math.max(PAD.t + 10, firstPoint.y - 7)"
              fill="var(--ink)" stroke="var(--surface)" stroke-width="3" paint-order="stroke"
              font-size="14" font-family="var(--font-d)" font-weight="800">
              {{ fmt(firstPoint.val) }}
            </text>

            <!-- 下部逐日净变基准线 -->
            <line
              :x1="PAD.l"
              :x2="W - PAD.r"
              :y1="BAR_ZERO"
              :y2="BAR_ZERO"
              stroke="var(--line)"
            />
            <text
              :x="PAD.l - 8"
              :y="BAR_ZERO + 3"
              text-anchor="end"
              fill="var(--ink-35)"
              font-size="12"
              font-family="var(--font-b)"
              font-weight="700"
            >
              日变
            </text>

            <!-- 逐日净变柱条 -->
            <g v-for="(pt, idx) in chartPoints" :key="'b-' + pt.date">
              <rect
                v-if="pt.delta != null && pt.delta !== 0"
                :x="pt.x - barWidth / 2"
                :y="pt.delta > 0 ? BAR_ZERO - pt.barH : BAR_ZERO"
                :width="barWidth"
                :height="Math.max(2, pt.barH)"
                :rx="2"
                :fill="pt.delta > 0 ? 'var(--accent)' : 'var(--rouge)'"
                :opacity="idx === selectedIdx ? 1 : 0.72"
                style="cursor: pointer;"
                @click="selectedIdx = idx"
              />
              <circle
                v-else
                :cx="pt.x"
                :cy="BAR_ZERO"
                r="1.5"
                fill="var(--line)"
              />
              <!-- 扩大点击列热区 -->
              <rect
                :x="pt.x - stepX / 2"
                :y="PAD.t"
                :width="stepX"
                :height="H - PAD.t - 20"
                fill="transparent"
                style="cursor: pointer;"
                @click="selectedIdx = idx"
              />
            </g>

            <!-- 横轴日期标签 -->
            <text
              v-for="tick in xAxisTicks"
              :key="tick.date"
              :x="tick.x"
              :y="H - 5"
              text-anchor="middle"
              fill="var(--ink-60)"
              font-size="13"
              font-family="var(--font-d)"
              font-weight="700"
            >
              {{ tick.short }}
            </text>
          </svg>

          <!-- 10×3 带数字日格：color-mix 混 --yellow-deep / --rouge 深浅上色，零变化虚线弱化 -->
          <div class="sh-day-grid-scroll" :class="{ 'sh-report-scroll': chartPoints.length > 30 }"
            :tabindex="chartPoints.length > 30 ? 0 : undefined" role="region" aria-label="逐日净变化">
            <div class="sh-day-strip" role="listbox" aria-label="按日净变化">
              <button
                v-for="(pt, idx) in chartPoints"
                :key="'c-' + pt.date"
                type="button"
                role="option"
                class="sh-day-cell"
                :class="{
                  'is-pos': pt.delta > 0,
                  'is-neg': pt.delta < 0,
                  'is-quiet': pt.delta == null || pt.delta === 0,
                  'is-selected': idx === selectedIdx
                }"
                :style="dayCellStyle(pt)"
                :aria-selected="idx === selectedIdx"
                :aria-label="`${pt.label}，余额 ${fmt(pt.val)}，净变 ${signed(pt.delta)}`"
                @click="selectedIdx = idx"
              >
                <span class="sh-day-cell-d">{{ pt.short }}</span>
                <span
                  class="sh-day-cell-v"
                  :class="pt.delta > 0 ? 'sh-pos' : pt.delta < 0 ? 'sh-neg' : 'sh-muted'"
                >
                  {{ pt.delta === 0 ? '0' : compactSigned(pt.delta) }}
                </span>
              </button>
            </div>
          </div>
          </template>
        </div>
      </section>

      <!-- 右侧：上半 当天明细，下半 收支去向 -->
      <div v-if="isCalendar || isCompare" class="sh-side-stack">
        <section class="sh-card sh-report-panel sh-draw-day">
          <div class="sh-card-head">
            <h3 class="sh-card-title">
              <CalendarDays :size="15" />
              <span>{{ selectedDayObj.label }} {{ selectedDayObj.dow }}</span>
            </h3>
            <button
              type="button"
              class="sh-btn-text"
              @click="$emit('jump-history', { date: selectedDayObj.date })"
            >
              <span>历史查看</span>
              <ArrowUpRight :size="13" />
            </button>
          </div>
          <div class="cmp-day-kpi">
            <div v-for="s in dayResources" :key="s.id" class="cmp-day-row">
              <span class="cmp-day-name">
                <img :src="icon(s.id)" @load="showItemIcon" @error="hideFailedItemIcon" alt="" width="16" height="16" />
                {{ s.name }}
              </span>
              <span class="sh-muted">余额</span>
              <strong class="sh-num">{{ fmt(s.series[selectedIdx]) }}</strong>
              <strong class="sh-num" :class="s.daily[selectedIdx] > 0 ? 'sh-pos' : s.daily[selectedIdx] < 0 ? 'sh-neg' : 'sh-muted'">
                {{ isCalendar ? calendarText(s, selectedDayObj.date, selectedIdx) : signed(s.daily[selectedIdx]) }}
              </strong>
            </div>
            <div v-if="showPapers" class="cmp-day-row paper-summary">
              <span class="cmp-day-name"><Star :size="16" />关注心纸</span>
              <button v-if="paperError" type="button" class="sh-btn-ghost" @click="loadPapers">读取失败，重试</button>
              <strong v-else class="sh-num" :class="{ 'sh-pos': selectedPapers?.total > 0 }">{{ paperText(selectedDayObj.date) }}</strong>
            </div>
          </div>
          <div :key="'cmp-' + selectedDayObj.date" class="sh-day-rec-list sh-report-scroll"
            tabindex="0" role="region" aria-label="当天明细">
            <template v-if="compareDayRecords.length || selectedPapers?.gains.size">
              <div v-for="[id, count] in selectedPapers?.gains" :key="id" class="sh-day-rec-row">
                <span>{{ AGENT_MAP[id]?.name || id }}</span>
                <strong class="sh-num sh-pos">{{ signed(count) }}</strong>
              </div>
              <div v-for="rec in compareDayRecords" :key="rec.id" class="sh-day-rec-row">
                <div style="min-width: 0;">
                  <div style="display: flex; align-items: center; gap: 6px;">
                    <span class="sh-num sh-muted" style="font-size: 11px;">{{ rec.time }}</span>
                    <span class="sh-kind-badge" :class="kindLabelColor(rec.kind)">{{ rec.title }}</span>
                    <span style="font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">
                      {{ rec.source }}
                    </span>
                  </div>
                </div>
                <div class="sh-num cmp-rec-amounts">
                  <span
                    v-for="ln in rec.matchedLines"
                    :key="ln[0]"
                    :class="ln[2] > 0 ? 'sh-pos' : ln[2] < 0 ? 'sh-neg' : 'sh-muted'"
                  >
                    {{ ln[1] }} {{ signed(ln[2]) }}
                  </span>
                </div>
              </div>
            </template>
            <div v-else-if="!showPapers || paperDays" class="sh-muted" style="padding: 18px 8px; text-align: center; font-size: 12px;">
              {{ isCalendar ? '当日无变动记录' : '当日三项均无变动记录' }}
            </div>
          </div>
        </section>

        <section class="sh-card sh-report-panel sh-draw-flow">
          <div class="sh-card-head">
            <h3 class="sh-card-title">本期三项账目</h3>
          </div>
          <div class="sh-card-body sh-report-scroll" tabindex="0" role="region" aria-label="本期三项账目">
            <table class="cmp-ledger">
              <thead>
                <tr><th scope="col">资源</th><th scope="col">期初</th><th scope="col">收入</th><th scope="col">支出</th><th scope="col">盘点</th><th scope="col">当前</th></tr>
              </thead>
              <tbody>
                <tr v-for="r in draw.resources" :key="r.id">
                  <th scope="row">
                    <button type="button" class="sh-btn-text cmp-ledger-name" @click="selectResource(r.id)">
                      <img :src="icon(r.id)" @load="showItemIcon" @error="hideFailedItemIcon" alt="" width="16" height="16" />
                      {{ r.name }}
                    </button>
                  </th>
                  <td class="sh-num">{{ fmt(r.start) }}</td>
                  <td class="sh-num sh-pos">+{{ fmt(r.totalIncome) }}</td>
                  <td class="sh-num" :class="{ 'sh-neg': r.totalExpense < 0 }">{{ r.totalExpense ? signed(r.totalExpense) : '0' }}</td>
                  <td class="sh-num" :class="r.adjustment > 0 ? 'sh-pos' : r.adjustment < 0 ? 'sh-neg' : 'sh-muted'">{{ signed(r.adjustment) }}</td>
                  <td class="sh-num"><strong>{{ fmt(r.n) }}</strong></td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      </div>
      <div v-else class="sh-side-stack">
        <section class="sh-card sh-report-panel sh-draw-day">
          <div class="sh-card-head">
            <h3 class="sh-card-title">
              <CalendarDays :size="15" />
              <span>{{ selectedDayObj.label }} {{ selectedDayObj.dow }}</span>
            </h3>
            <button
              type="button"
              class="sh-btn-text"
              @click="$emit('jump-history', { date: selectedDayObj.date, item: activeRes.id, query: activeRes.name, entityType: 'item' })"
            >
              <span>历史查看</span>
              <ArrowUpRight :size="13" />
            </button>
          </div>
          <div class="sh-day-kpi">
            <div class="sh-day-stat">
              <span class="sh-muted">当日{{ activeRes.name }}余额</span>
              <strong class="sh-num">{{ fmt(selectedPoint?.val) }}</strong>
            </div>
            <div class="sh-day-stat">
              <span class="sh-muted">当日净变</span>
              <strong class="sh-num" :class="selectedDelta > 0 ? 'sh-pos' : selectedDelta < 0 ? 'sh-neg' : 'sh-muted'">
                {{ selectedDelta === 0 ? '0' : signed(selectedDelta) }}
              </strong>
            </div>
          </div>

          <div :key="selectedDayObj.date + activeRes.id" class="sh-day-rec-list sh-report-scroll"
            tabindex="0" role="region" aria-label="当天明细">
            <template v-if="selectedDayRecords.length">
              <div
                v-for="rec in selectedDayRecords"
                :key="rec.id"
                class="sh-day-rec-row"
              >
                <div style="min-width: 0;">
                  <div style="display: flex; align-items: center; gap: 6px;">
                    <span class="sh-num sh-muted" style="font-size: 11px;">{{ rec.time }}</span>
                    <span class="sh-kind-badge" :class="kindLabelColor(rec.kind)">{{ rec.title }}</span>
                    <span style="font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">
                      {{ rec.source }}
                    </span>
                  </div>
                </div>
                <div class="sh-num" style="font-weight: 800; white-space: nowrap;">
                  <span
                    v-for="(ln, i) in rec.matchedLines"
                    :key="ln[0]"
                    :class="ln[2] > 0 ? 'sh-pos' : 'sh-neg'"
                    :style="{ marginLeft: i ? '8px' : '0' }"
                  >
                    {{ ln[1] }} {{ signed(ln[2]) }}
                  </span>
                </div>
              </div>
            </template>
            <div
              v-else
              class="sh-muted"
              style="padding: 18px 8px; text-align: center; font-size: 12px;"
            >
              当日无{{ activeRes.name }}变动记录
            </div>
          </div>
        </section>

        <section class="sh-card sh-report-panel sh-draw-flow">
          <div class="sh-card-head">
            <h3 class="sh-card-title">收支去向</h3>
            <div class="sh-seg" role="group" aria-label="收支方向">
              <button type="button" class="sh-seg-btn" :aria-pressed="flowDirection === 'income'"
                :class="{ 'is-active': flowDirection === 'income' }" @click="flowDirection = 'income'">
                收入 <b class="sh-num sh-pos">+{{ fmt(activeRes.totalIncome) }}</b>
              </button>
              <button type="button" class="sh-seg-btn" :aria-pressed="flowDirection === 'expense'"
                :class="{ 'is-active': flowDirection === 'expense' }" @click="flowDirection = 'expense'">
                支出 <b class="sh-num" :class="{ 'sh-neg': activeRes.totalExpense < 0 }">{{ signed(activeRes.totalExpense) }}</b>
              </button>
            </div>
          </div>
          <div :key="flowDirection + activeRes.id" class="sh-card-body sh-report-scroll"
            tabindex="0" role="region" :aria-label="flowDirection === 'income' ? '收入去向' : '支出去向'">
            <div v-if="flowRows.length" class="sh-bar-list">
              <button
                v-for="row in flowRows"
                :key="row.channel"
                type="button"
                class="sh-bar-item"
                @click="$emit('jump-history', { source: row.channel, item: activeRes.id, query: activeRes.name, entityType: 'item' })"
              >
                <div class="sh-bar-item-body">
                  <div class="sh-bar-row">
                    <span>{{ row.source }}</span>
                    <span class="sh-num" :class="flowDirection === 'income' ? 'sh-pos' : 'sh-neg'">
                      {{ signed(row.n) }}
                      <small class="sh-flow-share sh-muted">{{ pct(row.n, flowTotal) }}%</small>
                    </span>
                  </div>
                  <div class="sh-bar-track">
                    <div class="sh-bar-fill" :class="{ 'is-exp': flowDirection === 'expense' }"
                      :style="{ width: pct(row.n, flowTotal) + '%' }" />
                  </div>
                </div>
                <ChevronRight :size="14" class="sh-bar-arrow" />
              </button>
            </div>
            <div v-else-if="!showAdjustment" class="sh-muted">
              {{ flowDirection === 'income' ? '本期无收入记录' : '本期无支出记录' }}
            </div>
            <div v-if="showAdjustment" class="sh-bar-row sh-snapshot-adjustment">
              <span>盘点调整</span>
              <strong class="sh-num" :class="flowDirection === 'income' ? 'sh-pos' : 'sh-neg'">{{ signed(activeRes.adjustment) }}</strong>
            </div>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>

<script setup>
import { hideFailedItemIcon, showItemIcon } from '../../store/itemCatalog.js'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { ArrowUpRight, CalendarDays, Check, ChevronRight, CircleHelp, Mail, Sparkles, Star } from '@lucide/vue'
import { AGENT_MAP, drawLedger, fmt, signed, icon, kindLabelColor } from './inventoryLedger.js'
import { settleRecentHarvest } from './inventorySettlement.js'
import { localDayKey } from '../../data/inventory/acquiredStats.js'
import { businessDate } from '../../utils/businessDay.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { DRAW_RESOURCES } from '../../data/inventory/resourceBalance.js'

const props = defineProps({
  records: { type: Array, required: true },
  from: { type: String, required: true },
  to: { type: String, required: true },
  readMailbox: { type: Function, required: true },
  loadMailbox: { type: Function, required: true },
  favorites: { type: Set, default: () => new Set() },
  loadAgentRecords: Function,
  mailboxRevision: Number
})
defineEmits(['jump-history'])

const DRAW_VIEW_STORAGE_KEY = 'inventory-draw-resource-view'
const DRAW_LAYOUT_STORAGE_KEY = 'inventory-draw-layout'
const view = ref('trend')
try {
  if (localStorage.getItem(DRAW_LAYOUT_STORAGE_KEY) === 'calendar') view.value = 'calendar'
} catch { /* 无法读取本机偏好时仍可切换 */ }
watch(view, layout => {
  showTip.value = false
  try {
    localStorage.setItem(DRAW_LAYOUT_STORAGE_KEY, layout)
  } catch { /* 无法保存本机偏好时保留当前选择 */ }
})
const DRAW_COMPARE_STYLE_STORAGE_KEY = 'inventory-draw-compare-style'
const activeResId = ref('baijinbi')
const compareStyle = ref('rows')
try {
  const saved = localStorage.getItem(DRAW_VIEW_STORAGE_KEY)
  if (saved === 'compare' || DRAW_RESOURCES.some(r => r.id === saved)) activeResId.value = saved
} catch { /* 无法读取本机偏好时仍可切换 */ }
try {
  const saved = localStorage.getItem(DRAW_COMPARE_STYLE_STORAGE_KEY)
  if (saved === 'rows' || saved === 'overlay') compareStyle.value = saved
} catch { /* 无法读取本机偏好时仍可切换 */ }

watch(activeResId, id => {
  try {
    localStorage.setItem(DRAW_VIEW_STORAGE_KEY, id)
  } catch { /* 无法保存本机偏好时保留当前选择 */ }
})
watch(compareStyle, style => {
  try {
    localStorage.setItem(DRAW_COMPARE_STYLE_STORAGE_KEY, style)
  } catch { /* 无法保存本机偏好时保留当前选择 */ }
})
const isCompare = computed(() => activeResId.value === 'compare')
const singleDay = computed(() => props.from === props.to)
const isCalendar = computed(() => !singleDay.value && view.value === 'calendar')
const hidden = ref(new Set())
const flowDirection = ref('income')
const includeMail = ref(false)
const includeZhuyu = ref(false)
const DRAW_ZHUYU_STORAGE_KEY = 'inventory-draw-zhuyu'
try {
  includeZhuyu.value = localStorage.getItem(DRAW_ZHUYU_STORAGE_KEY) === 'true'
} catch { /* 无法读取本机偏好时仍可切换 */ }
watch(includeZhuyu, value => {
  try {
    localStorage.setItem(DRAW_ZHUYU_STORAGE_KEY, String(value))
  } catch { /* 无法保存本机偏好时保留当前选择 */ }
})
const showTip = ref(false)
const selectedIdx = ref(0)
const mailbox = ref(null)
const mailData = ref(null)
const mailError = ref('')
const mailLoading = ref(false)
let mailSeq = 0
let summarySeq = 0
const basis = computed(() => includeMail.value ? (includeZhuyu.value ? 'all' : 'mailbox') : includeZhuyu.value ? 'zhuyu' : 'actual')
const draw = computed(() => drawLedger(
  includeMail.value && mailData.value ? mailData.value.records : props.records,
  props.from, props.to, mailData.value?.history.at(-1) || (props.to === businessDate() ? mailbox.value : null),
  mailData.value?.history || [], basis.value
))

const dayResources = computed(() => isCalendar.value && !includeZhuyu.value
  ? [...draw.value.resources, draw.value.zhuyuResource] : draw.value.resources)

function selectResource(id) {
  if (isCalendar.value) view.value = 'trend'
  activeResId.value = id
}

const offset = computed(() => draw.value.days.length ? new Date(props.from + 'T00:00:00Z').getUTCDay() : 0)
const trailingDays = computed(() => (7 - (offset.value + draw.value.days.length) % 7) % 7)

function calendarText(resource, date, idx) {
  if (resource.series[idx] == null) return '无基准'
  if (!resource.recordedDays.has(date)) return '未更新'
  if (resource.daily[idx] == null || (date === resource.firstCount && !resource.daily[idx])) return '基准'
  return signed(resource.daily[idx])
}

const showPapers = computed(() => isCalendar.value && props.favorites.size > 0 && !!props.loadAgentRecords)
const paperDays = ref(null)
const paperError = ref(false)
let paperSeq = 0
let paperLoading = false

async function loadPapers() {
  if (!showPapers.value || paperDays.value || paperLoading) return
  const seq = ++paperSeq
  const isCurrent = () => seq === paperSeq
  paperLoading = true
  paperError.value = false
  try {
    const records = await props.loadAgentRecords(props.from, props.to, isCurrent)
    if (isCurrent()) paperDays.value = settleRecentHarvest(records, props.from, props.favorites).paperDays
  } catch {
    if (isCurrent()) paperError.value = true
  } finally {
    if (isCurrent()) paperLoading = false
  }
}

watch([() => props.records, () => props.from, () => props.to, () => JSON.stringify([...props.favorites].sort())], () => {
  paperSeq++
  paperDays.value = null
  paperLoading = false
  paperError.value = false
  loadPapers()
}, { immediate: true })
watch(isCalendar, loadPapers)

function paperText(date) {
  if (paperError.value) return '读取失败'
  if (!paperDays.value) return '加载中'
  const day = paperDays.value.get(date)
  return !day ? '未更新' : day.total == null ? '基准' : signed(day.total)
}

async function loadMail() {
  const seq = ++mailSeq
  mailData.value = null
  mailError.value = ''
  mailLoading.value = includeMail.value
  if (!includeMail.value) return
  const from = localDayKey(props.records.at(-1)?.effective_at) || props.from
  try {
    const result = await props.loadMailbox(from < props.from ? from : props.from, props.to)
    if (seq === mailSeq) mailData.value = result
  } catch (err) {
    if (seq === mailSeq) mailError.value = err?.message || '邮件历史读取失败'
  } finally {
    if (seq === mailSeq) mailLoading.value = false
  }
}

watch(() => [props.mailboxRevision, props.records], async () => {
  const seq = ++summarySeq
  try {
    const result = await props.readMailbox()
    if (seq === summarySeq) mailbox.value = result
  } catch {
    if (seq === summarySeq) mailbox.value = null
  }
}, { immediate: true })
watch(() => [includeMail.value, props.mailboxRevision, props.from, props.to, props.records], loadMail)
onBeforeUnmount(() => { mailSeq++; summarySeq++; paperSeq++ })

watch(() => [props.from, props.to], () => {
  selectedIdx.value = Math.max(0, draw.value.days.length - 1)
}, { immediate: true })

const zhuyuCoinValue = computed(() => draw.value.zhuyu == null ? null : draw.value.zhuyu * 50)
const hasCoinAddition = computed(() => includeMail.value || includeZhuyu.value)
const coinRes = computed(() => draw.value.resources[0])
const coinEffectiveTotal = computed(() => {
  const counts = [coinRes.value.n, includeMail.value ? draw.value.mail : 0, includeZhuyu.value ? zhuyuCoinValue.value : 0]
  return counts.some(count => count == null) ? null : counts.reduce((sum, count) => sum + count, 0)
})
const coinAllTotal = computed(() => [coinRes.value.n, draw.value.mail, zhuyuCoinValue.value].some(x => x == null)
  ? null : coinRes.value.n + draw.value.mail + zhuyuCoinValue.value)
const activeRes = computed(() => isCompare.value ? coinRes.value : draw.value.resources.find(r => r.id === activeResId.value))

const flowRows = computed(() => activeRes.value[flowDirection.value])
const flowTotal = computed(() => flowDirection.value === 'income' ? activeRes.value.totalIncome : activeRes.value.totalExpense)
const showAdjustment = computed(() => flowDirection.value === 'income'
  ? activeRes.value.adjustment > 0
  : activeRes.value.adjustment < 0)

const { isDesktop } = useViewportTier()
const W = 680
const H = computed(() => isDesktop.value ? 236 : 266)
const PAD = { t: 18, r: 16, b: 86, l: 54 }
const LINE_H = computed(() => H.value - PAD.t - PAD.b)
const BAR_ZERO = computed(() => H.value - 46)
const BAR_MAX_H = 22

const yBounds = computed(() => {
  const vals = activeRes.value.series.filter(v => v != null)
  if (!vals.length) return { min: 0, max: 1 }
  let min = Math.min(...vals)
  let max = Math.max(...vals)
  if (min === max) {
    min = Math.max(0, min - 10)
    max = max + 10
  } else {
    const pad = Math.ceil((max - min) * 0.14)
    min = Math.floor((min - pad) / 10) * 10
    max = Math.ceil((max + pad) / 10) * 10
    if (min < 0 && Math.min(...vals) >= 0) min = 0
  }
  return { min, max }
})

const yTicks = computed(() => {
  const { min, max } = yBounds.value
  const steps = 3
  const list = []
  for (let i = 0; i <= steps; i++) {
    const ratio = i / steps
    const val = Math.round(max - (max - min) * ratio)
    const y = Math.round(PAD.t + LINE_H.value * ratio)
    list.push({ val, y })
  }
  return list
})

const maxAbsDaily = computed(() => {
  const m = Math.max(...activeRes.value.daily.map(d => Math.abs(d)), 1)
  return m
})

const stepX = computed(() => {
  const n = Math.max(1, draw.value.days.length - 1)
  return (W - PAD.l - PAD.r) / n
})

const barWidth = computed(() => Math.min(14, Math.max(4, stepX.value * 0.56)))

const chartPoints = computed(() => {
  const { min, max } = yBounds.value
  const span = Math.max(1, max - min)
  const len = draw.value.days.length
  return draw.value.days.map((d, i) => {
    const val = activeRes.value.series[i]
    const delta = activeRes.value.daily[i]
    const x = len === 1 ? (PAD.l + W - PAD.r) / 2 : PAD.l + i * stepX.value
    const y = val == null ? null : PAD.t + ((max - val) / span) * LINE_H.value
    const barH = (Math.abs(delta) / maxAbsDaily.value) * BAR_MAX_H
    return {
      ...d,
      val,
      delta,
      x: Math.round(x * 10) / 10,
      y: y == null ? null : Math.round(y * 10) / 10,
      barH: Math.round(barH * 10) / 10
    }
  })
})
const firstPoint = computed(() => chartPoints.value.find(point => point.val != null))

function dayCellStyle(pt) {
  if (!pt.delta) return {}
  const k = Math.max(0.18, Math.abs(pt.delta) / maxAbsDaily.value)
  return { '--k': k.toFixed(3) }
}

const linePath = computed(() => {
  return chartPoints.value
    .map((p, i, points) => p.y == null ? '' : `${points[i - 1]?.y == null ? 'M' : 'L'} ${p.x} ${p.y}`)
    .join(' ')
})

const areaPath = computed(() => {
  const points = chartPoints.value.filter(p => p.y != null)
  if (points.length < 2 || linePath.value.split('M').length !== 2) return ''
  const first = points[0]
  const last = points.at(-1)
  const bottomY = PAD.t + LINE_H.value
  return `${linePath.value} L ${last.x} ${bottomY} L ${first.x} ${bottomY} Z`
})

const xAxisTicks = computed(() => {
  const pts = chartPoints.value
  if (pts.length <= 7) return pts
  const stride = Math.max(1, Math.floor((pts.length - 1) / 5))
  const ticks = []
  for (let i = 0; i < pts.length; i += stride) {
    ticks.push(pts[i])
  }
  if (ticks[ticks.length - 1]?.date !== pts[pts.length - 1]?.date) {
    ticks.push(pts[pts.length - 1])
  }
  return ticks
})

const selectedPoint = computed(() => chartPoints.value[selectedIdx.value] || chartPoints.value[0])
const selectedDayObj = computed(
  () => draw.value.days[selectedIdx.value] || draw.value.days[0] || { date: '', label: '', dow: '' }
)
const selectedDelta = computed(() => activeRes.value.daily[selectedIdx.value])
const selectedPapers = computed(() => showPapers.value ? paperDays.value?.get(selectedDayObj.value.date) : null)

const selectedDayRecords = computed(() => {
  const date = selectedDayObj.value.date
  if (!date) return []
  return draw.value.rows.filter(r => r.date === date && r.lines)
    .map(r => {
      const matchedLines = r.lines.filter(ln => ln[0] === activeRes.value.id)
      return { ...r, matchedLines }
    })
    .filter(r => r.matchedLines.length > 0)
})

function pct(part, total) {
  if (!total) return 0
  return Math.max(2, Math.round((part / total) * 100))
}

function dailyAvg(res) {
  const d = Math.max(1, draw.value.days.length)
  return res.delta == null ? '—' : (res.delta / d).toFixed(1)
}

// ---- 三项对比 ----
const colorOf = id => DRAW_RESOURCES.find(r => r.id === id)?.color
const SHORT = { baijinbi: '白金币', fuchuan: '符传', tianjifuchuan: '天机' }
const CH = computed(() => isDesktop.value ? 220 : 250)
const ROW_GAP = 12

function toggleSeries(id) {
  const next = new Set(hidden.value)
  if (next.has(id)) next.delete(id)
  else if (next.size < 2) next.add(id)
  hidden.value = next
}

const baseSeries = computed(() => draw.value.resources.map(({ id, name, series, daily, delta }) => {
  const base = series.find(v => v != null)
  const rel = series.map(v => v == null || !base ? null : (v - base) / base * 100)
  const endRel = rel.findLast(v => v != null) ?? null
  return { id, name, color: colorOf(id), series, daily, delta, rel, endRel }
}))

const plotBottom = computed(() => CH.value - 30)

const relBounds = computed(() => {
  const vals = baseSeries.value.filter(s => !hidden.value.has(s.id)).flatMap(s => s.rel).filter(v => v != null)
  const lo = Math.min(0, ...vals)
  const hi = Math.max(0, ...vals)
  if (lo === hi) return { min: -10, max: 10, step: 10 }
  const raw = (hi - lo) / 3
  const step = [5, 10, 20, 25, 50, 100].find(n => n >= raw) || Math.ceil(raw / 100) * 100
  return { min: Math.floor(lo / step) * step, max: Math.ceil(hi / step) * step, step }
})
function relY(v) {
  const { min, max } = relBounds.value
  return PAD.t + (max - v) / (max - min) * (plotBottom.value - PAD.t)
}
const relTicks = computed(() => {
  const { min, max, step } = relBounds.value
  const ticks = []
  for (let v = max; v >= min; v -= step) ticks.push({ val: v, y: Math.round(relY(v) * 10) / 10 })
  return ticks
})
const relAxisInset = computed(() => {
  if (compareStyle.value !== 'overlay') return 0
  const longest = Math.max(...relTicks.value.map(t => pctText(t.val).length))
  return Math.max(0, 8 + longest * 9 - PAD.l)
})

const rowBands = computed(() => {
  const shown = baseSeries.value.filter(s => !hidden.value.has(s.id))
  const h = (plotBottom.value - PAD.t - ROW_GAP * (shown.length - 1)) / shown.length
  return shown.map((s, i) => {
    const vals = s.series.filter(v => v != null)
    let min = vals.length ? Math.min(...vals) : 0
    let max = vals.length ? Math.max(...vals) : 1
    if (min === max) { min -= 1; max += 1 }
    const top = PAD.t + i * (h + ROW_GAP)
    return { id: s.id, short: SHORT[s.id], min, max, top, bottom: top + h }
  })
})

const compareSeries = computed(() => baseSeries.value.map(s => {
  const overlay = compareStyle.value === 'overlay'
  const band = overlay ? null : rowBands.value.find(b => b.id === s.id)
  const points = chartPoints.value.map((pt, i) => {
    const y = overlay
      ? (s.rel[i] == null ? null : relY(s.rel[i]))
      : band && s.series[i] != null
        ? band.bottom - 3 - (s.series[i] - band.min) / (band.max - band.min) * (band.bottom - band.top - 8)
        : null
    return { date: pt.date, x: pt.x, y: y == null ? null : Math.round(y * 10) / 10, delta: s.daily[i] }
  })
  const line = points.map((p, i) => p.y == null ? '' : `${points[i - 1]?.y == null ? 'M' : 'L'} ${p.x} ${p.y}`).join(' ')
  const drawn = points.filter(p => p.y != null)
  const area = band && drawn.length > 1 && line.split('M').length === 2
    ? `${line} L ${drawn.at(-1).x} ${band.bottom} L ${drawn[0].x} ${band.bottom} Z` : ''
  return { ...s, points, line, area }
}))
const visibleSeries = computed(() => compareSeries.value.filter(s => !hidden.value.has(s.id)))

const compareDayRecords = computed(() => {
  const date = selectedDayObj.value.date
  return draw.value.rows.filter(r => r.date === date && r.entityType === 'item' && r.lines)
    .map(r => ({ ...r, matchedLines: r.lines.filter(([id]) => dayResources.value.some(res => res.id === id)) }))
    .filter(r => r.matchedLines.length > 0)
})

function pctText(v) {
  if (v == null) return '—'
  const n = Math.round(v * 10) / 10
  return (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n) + '%'
}

function compactNum(n) {
  return Math.abs(n) >= 10000 ? (n / 10000).toFixed(1) + '万' : fmt(Math.round(n))
}

function compactSigned(n) {
  const amount = Math.abs(n)
  if (amount >= 1000) {
    return (n > 0 ? '+' : '−') + (amount / 1000).toFixed(amount >= 9950 ? 0 : 1) + 'k'
  }
  return signed(n)
}

</script>

<style scoped>
.resource-controls { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
.resource-controls .sh-seg { flex-wrap: wrap; }
.calendar-scroll { flex: none; min-width: 0; overflow-x: auto; container-type: inline-size; }
.calendar-content { min-width: 588px; }
.weekdays, .calendar { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
.weekdays span { text-align: center; padding: 8px; font-size: 12px; color: var(--ink-60); }
.calendar { border-top: 1px solid var(--line); border-left: 1px solid var(--line); }
.day {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  grid-auto-rows: max-content;
  min-width: 0;
  min-height: 118px;
  align-content: start;
  gap: 5px;
  padding: 9px;
  text-align: left;
  color: var(--ink);
  border: 0;
  border-top: 2px solid transparent;
  border-right: 1px solid var(--line);
  border-bottom: 1px solid var(--line);
  background: var(--surface);
  cursor: pointer;
}
.day.blank { background: var(--cream); cursor: default; }
.day.is-month-start {
  border-top-color: var(--accent);
  background: linear-gradient(180deg, var(--theme-wash-strong, rgba(239,210,142,.18)), var(--surface) 28%);
}
.day.is-range-start:not(.is-month-start) { border-top-color: var(--brand-blue); }
.day[aria-pressed=true] { background: var(--paper); box-shadow: inset 0 0 0 2px var(--accent); }
.day:focus-visible { outline: 2px solid var(--accent-strong); outline-offset: -3px; }
.day time { font: 800 13px/1.3 var(--font-d); }
.month-marker { margin-right: 4px; font: 900 10px/1.3 var(--font-s); }
.day.is-month-start time, .day.is-range-start time { color: var(--theme-accent-text, var(--accent-strong)); }
.resource-row {
  display: grid;
  min-width: 0;
  grid-template-columns: 18px minmax(0, 1fr) auto;
  align-items: center;
  gap: 4px;
  font: 600 11px var(--font-d);
}
.resource-row img { object-fit: contain; }
.resource-row .sh-pos { color: var(--theme-success-text, #527658); }
.resource-row b, .resource-row small { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.resource-row small { color: var(--ink-60); font-size: 10px; text-align: right; }
.calendar-state-legend { display: flex; flex-wrap: wrap; gap: 6px 16px; margin: 12px 0 0; color: var(--ink-60); font-size: 11px; line-height: 1.6; }
@container (max-width: 1000px) {
  .day { padding: 6px 3px; gap: 4px; }
  .resource-row { grid-template-columns: 16px minmax(0, 1fr) auto; gap: 0 2px; line-height: 16px; }
  .resource-row img { width: 16px; height: 16px; }
  .coin-row { grid-template-columns: 16px minmax(0, 1fr); }
  .coin-row small { grid-column: 1 / -1; line-height: 14px; }
}

.cmp-toolbar {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 6px;
}

.cmp-legend {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  min-width: 0;
}

.cmp-style-seg {
  flex: none;
  padding: 2px;
}

.cmp-style-seg .sh-seg-btn {
  height: 24px;
  padding: 0 9px;
  font-size: 12px;
}

.cmp-legend-btn {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink);
  font-family: var(--font-b);
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
}

.cmp-legend-btn::after {
  content: '';
  position: absolute;
  inset: -6px -2px;
}

.cmp-legend-btn i {
  flex: none;
  background: var(--c);
  width: 14px;
  height: 3px;
  border-radius: 2px;
}

.cmp-legend-btn.is-off {
  color: var(--ink-35);
  border-style: dashed;
}

.cmp-legend-btn.is-off i { background: var(--line); }
.cmp-legend-btn.is-off b { visibility: hidden; }

.cmp-day-strip { container-type: inline-size; }

.cmp-cell {
  align-items: stretch;
  padding: 4px 4px 5px;
  gap: 0;
}

.cmp-cell .sh-day-cell-d { text-align: center; margin-bottom: 1px; }

.cmp-cell-v {
  display: flex;
  align-items: center;
  gap: 3px;
  font-size: 11px;
  font-weight: 800;
  line-height: 1.32;
  white-space: nowrap;
  overflow: hidden;
}

.cmp-cell-v img, .cmp-day-name img, .cmp-ledger-name img { flex: none; object-fit: contain; }
.cmp-cell-v.is-zero { color: var(--ink-35); }
.cmp-cell-v.is-off { opacity: .3; }

.cmp-cell.is-quiet:not(.is-selected) { opacity: .6; }

.cmp-day-kpi {
  display: grid;
  gap: 2px;
  margin: 8px 14px 6px;
  padding: 6px 10px;
  border-radius: 9px;
  background: var(--cream);
}

.cmp-day-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(64px, auto) minmax(56px, auto);
  align-items: center;
  gap: 8px;
  font-size: 12px;
}

.cmp-day-row strong { text-align: right; font-size: 14px; font-weight: 900; }
.paper-summary { grid-template-columns: 1fr auto; }
.cmp-day-kpi:has(.paper-summary) + .sh-day-rec-list { max-height: 45vh; overflow-y: auto; }

.cmp-day-name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-weight: 800;
  color: var(--ink);
}

.cmp-rec-amounts {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  column-gap: 8px;
  font-weight: 800;
  white-space: nowrap;
}

.cmp-ledger {
  width: 100%;
  border-collapse: collapse;
  font-size: 12.5px;
}

.cmp-ledger th,
.cmp-ledger td {
  padding: 7px 4px;
  text-align: right;
  white-space: nowrap;
  border-bottom: 1px solid var(--line);
}

.cmp-ledger thead th {
  color: var(--ink-60);
  font-size: var(--fs-caption);
  font-weight: 700;
  padding-top: 2px;
}

.cmp-ledger th:first-child { text-align: left; }
.cmp-ledger tbody tr:last-child > * { border-bottom: 0; }

.cmp-ledger-name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--ink);
  font-weight: 800;
}

@media (min-width: 768px) {
  .cmp-day-strip { grid-template-columns: repeat(auto-fill, minmax(max(51px, calc((100% - 36px) / 10)), 1fr)); }
  @container (max-width: 636px) {
    .cmp-cell { padding-inline: 1px; }
    .cmp-cell-v { gap: 1px; font-size: 10.5px; letter-spacing: -.4px; }
  }
}

@media (max-width: 767px) {
  .cmp-ledger th:nth-child(2),
  .cmp-ledger td:nth-child(2) { display: none; }
  .cmp-day-strip { grid-template-columns: repeat(auto-fill, minmax(max(49px, calc((100% - 20px) / 6)), 1fr)); }
  .cmp-cell { padding-inline: 1px; }
  .cmp-cell-v { gap: 1px; font-size: 10.5px; }
}
</style>
