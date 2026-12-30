<template>
  <HeartSchedule ref="report" class="sh-stats-report" :active="schedule" :month-view="isCalendar" :batch="pickups" :loading="pickupLoading" :empty-period="emptyPeriod"
    :rows="scheduleEntries" :selected-id="selectedRow?.id" :mobile-detail="mobileDetail" :save="savePickup"
    @batch="openBatch" @rumor="openBatch($event, true)" @switch-view="switchView" @select="selectAgent" @show-list="mobileDetail = false" @count-hearts="emit('count-hearts')">
    <template #filters>
      <div class="sh-heart-filters">
        <div class="sh-seg" role="group" aria-label="密探范围">
          <button
            type="button"
            class="sh-seg-btn"
            :class="{ 'is-active': scope === 'all' }" :aria-pressed="scope === 'all'"
            @click="setScope('all')"
          >
            全部 <span class="sh-seg-count">{{ allRows.length }}</span>
          </button>
          <button
            type="button"
            class="sh-seg-btn"
            :class="{ 'is-active': scope === 'fav' }" :aria-pressed="scope === 'fav'"
            @click="setScope('fav')"
          >
            特别关注 <span class="sh-seg-count">{{ favCount }}</span>
          </button>
          <button
            type="button"
            class="sh-seg-btn"
            :class="{ 'is-active': scope === 'gold' }" :aria-pressed="scope === 'gold'"
            @click="setScope('gold')"
          >
            金卡 <span class="sh-seg-count">{{ goldCount }}</span>
          </button>
        </div>
      </div>
    </template>

    <template #overview>
      <div class="sh-heart-overview" :class="{ 'is-single-day': singleDay }">
      <HeartKpis v-bind="kpis" />

      <section v-if="!singleDay" class="sh-card sh-rhythm-card">
        <div class="hc-trend-head">
          <div class="sh-card-head">
            <h3 class="sh-card-title">心纸走势</h3>
            <HeartViewSwitch v-model="chartView" />
          </div>
          <div class="sh-rhythm-legend">
            <span><i class="hc-line-key" /> 持有</span>
            <span><i class="sh-dot-frenzy" /> 攒下</span>
            <span><i class="sh-dot-lucky" /> 养成</span>
          </div>
          <div class="sh-granularity-controls">
            <div class="sh-seg" role="group" aria-label="统计粒度">
              <button type="button" class="sh-seg-btn" :class="{ 'is-active': granularity === 'day' }"
                :aria-pressed="granularity === 'day'" @click="granularity = 'day'">按日</button>
              <button type="button" class="sh-seg-btn" :class="{ 'is-active': granularity === 'week' }"
                :aria-pressed="granularity === 'week'" @click="granularity = 'week'">按周</button>
            </div>
            <div class="sh-tip-wrap sh-heart-tip" @keydown.esc="showTip = false">
              <button type="button" class="sh-tip-btn" aria-label="心纸统计口径" :aria-expanded="showTip"
                @click="showTip = !showTip"><CircleHelp :size="15" /></button>
              <div v-if="showTip" class="sh-tip-box">
                折线是持有合计，柱子是和上次盘点相比的攒下与养成。空心点表示有密探首次盘点到，合计会变高，但不算攒下。盘点后记的获得也算攒下。末点按当前持有计算。
              </div>
            </div>
          </div>
        </div>

        <div class="sh-rhythm-plot" role="group" aria-label="心纸变化节奏图" @keydown.esc="activeBucket = null">
          <div v-if="rhythmBuckets.length" class="sh-rhythm-stage"
            :class="{ 'is-week': granularity === 'week' }" :style="{ '--bucket-count': rhythmBuckets.length }">
            <span v-for="tick in line.ticks" :key="tick.y" class="hc-tick sh-num" :style="{ top: tick.y + 'px' }" aria-hidden="true">{{ fmt(tick.value) }}</span>
            <svg class="hc-line" :viewBox="`0 0 ${rhythmBuckets.length} 48`" preserveAspectRatio="none" aria-hidden="true">
              <line v-for="tick in line.ticks" :key="tick.y" x1="0" :x2="rhythmBuckets.length" :y1="tick.y" :y2="tick.y" class="hc-grid" />
              <path v-for="part in line.parts" :key="part.d" :d="part.d" :class="{ 'is-added': part.added }" />
            </svg>
            <button v-for="(b, idx) in rhythmBuckets" :key="b.date" type="button" class="sh-rhythm-slot"
              :aria-label="bucketLabel(b)" :class="{ 'is-active': activeBucket === idx }"
              data-chart-point :tabindex="idx === rhythmFocus ? 0 : -1" @keydown="onChartKeydown"
              @pointerenter="activeBucket = idx" @pointerleave="activeBucket = null"
              @focus="rhythmFocus = idx; activeBucket = idx" @blur="activeBucket = null" @click="activeBucket = idx">
              <span v-if="b.y != null" class="hc-dot" :class="{ 'is-added': b.added.length }" :style="{ top: b.y + 'px' }" aria-hidden="true" />
              <span v-if="b.gain > 0" class="sh-rhythm-bar sh-rhythm-gain" :style="{ '--bar-height': b.gainH + 'px' }"
                aria-hidden="true">
                <span v-if="showWeekCounts" class="sh-rhythm-count">+{{ fmt(b.gain) }}</span>
              </span>
              <span v-if="b.used > 0" class="sh-rhythm-bar sh-rhythm-used" :style="{ '--bar-height': b.usedH + 'px' }"
                aria-hidden="true">
                <span v-if="showWeekCounts" class="sh-rhythm-count">−{{ fmt(b.used) }}</span>
              </span>
              <span v-if="!b.gain && !b.used" class="sh-rhythm-zero" aria-hidden="true" />
              <span v-if="rhythmTicks.has(idx)" class="sh-rhythm-date sh-num" aria-hidden="true">{{ b.label }}</span>
            </button>
          </div>
          <p v-else class="sh-rhythm-empty sh-muted">当前时段暂无扫描记录</p>
          <div v-if="activeBucket != null && rhythmBuckets[activeBucket]"
            class="sh-tip-box sh-rhythm-tooltip" aria-hidden="true"
            :style="{ '--tip-x': ((activeBucket + 0.5) / rhythmBuckets.length * 100) + '%' }">
            {{ bucketLabel(rhythmBuckets[activeBucket]) }}
          </div>
        </div>
      </section>

      <p v-if="noScanInDay" class="sh-heart-scan-hint sh-muted">{{ scanHint }}</p>
      </div>
    </template>
    <template #calendar>
      <div class="sh-split hc-layout">
        <HeartKpis v-bind="kpis" />
        <HeartPaperCalendar :days="days" :selected="calendarDay" @select="pickedDay = $event">
          <template #switch><HeartViewSwitch v-model="chartView" /></template>
        </HeartPaperCalendar>
        <HeartPaperDay :row="calendarDay" @open-agent="openFromDay"
          @history="$emit('jump-history', { date: calendarDay.day, entityType: 'agent' })" />
      </div>
    </template>
    <template #master>
      <section class="sh-card sh-report-panel sh-split-master">
        <div class="sh-card-head">
          <div style="display: flex; align-items: center; gap: 6px; flex-wrap: wrap;">
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': sortBy === 'gain' }" :aria-pressed="sortBy === 'gain'"
              @click="sortBy = 'gain'"
            >
              攒下最多
            </button>
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': sortBy === 'used' }" :aria-pressed="sortBy === 'used'"
              @click="sortBy = 'used'"
            >
              用于养成
            </button>
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': sortBy === 'holding' }" :aria-pressed="sortBy === 'holding'"
              @click="sortBy = 'holding'"
            >
              持有最多
            </button>
            <button
              type="button"
              class="sh-pill-btn"
              :class="{ 'is-active': sortBy === 'gap' }" :aria-pressed="sortBy === 'gap'"
              aria-label="离目标最近" title="离目标最近"
              @click="sortBy = 'gap'"
            >
              {{ isPhone ? '快凑齐' : '离目标最近' }}
            </button>
          </div>
          <div class="sh-search-box sh-heart-search">
            <Search :size="13" class="sh-muted" />
            <input class="field-unstyled" v-model.trim="searchText" type="search" placeholder="找密探…" aria-label="找密探" />
          </div>
        </div>

        <div class="sh-agent-list sh-report-scroll" tabindex="0" role="region" aria-label="密探心纸列表">
          <button
            v-for="row in visibleRows"
            :key="row.id"
            type="button"
            class="sh-agent-row"
            :class="{
              'is-selected': selectedRow?.id === row.id,
              'is-still': row.gain === 0 && row.used === 0
            }"
            :aria-pressed="selectedRow?.id === row.id"
            @click="selectAgent(row.id)"
          >
            <span class="sh-ava is-sm" :data-rarity="xinzhiRarity(row.agent.id, row.agent.q)">
              <img
                v-if="!failedIcons.has(row.agent.id)"
                class="xinzhi-icon"
                :src="xinzhiIcon(row.agent)"
                :data-rarity="xinzhiRarity(row.agent.id, row.agent.q)"
                :alt="row.agent.name"
                @load="onXinzhiLoad"
                @error="onXinzhiError($event, row.agent.id)"
              />
              <span v-else class="sh-ava-letter">{{ row.agent.name.slice(0, 1) }}</span>
            </span>
            <div class="sh-agent-identity">
              <strong>{{ row.agent.name }}</strong>
              <Star v-if="row.isFav" :size="12" class="sh-fav-star" />
              <span class="sh-mini-tag">{{ row.agent.el }}</span>
            </div>
            <div class="sh-agent-nums">
              <span class="sh-agent-delta">
                <span v-if="row.gain > 0" class="sh-pos">+{{ row.gain }}</span>
                <span v-if="row.used > 0" class="sh-neg">−{{ row.used }}</span>
                <span v-if="row.gain === 0 && row.used === 0" class="sh-muted">0</span>
              </span>
              <span class="sh-agent-holding sh-muted">
                {{ fmt(row.holding) }}
              </span>
              <span
                v-if="sortBy === 'gap'"
                class="sh-agent-gap sh-num"
                :class="gapChipTone(row)"
              >
                {{ gapChip(row) }}
                <small v-if="etaChip(row)" class="hp-eta">{{ etaChip(row) }}</small>
              </span>
            </div>
          </button>

          <button
            v-if="hiddenStillCount > 0"
            type="button"
            class="sh-still-more"
            @click="showStill = true"
          >
            <span>另有 {{ hiddenStillCount }} 位本期没有变化，显示</span>
            <ChevronDown :size="14" />
          </button>

          <div v-if="!visibleRows.length && hiddenStillCount === 0" class="sh-muted" style="padding: 24px; text-align: center;">
            无匹配密探
          </div>
        </div>
      </section>

    </template>
    <template #default>
      <!-- 右侧详情：密探持有趋势 + 扫描日原位修正 -->
      <section v-if="selectedRow" class="sh-card sh-report-panel sh-split-detail">
        <button
          type="button"
          class="sh-mobile-back"
          ref="detailBack"
          @click="backToAgents"
        >
          <ArrowLeft :size="15" />
          <span>{{ schedule ? '返回升星日程' : fromCalendar ? '返回月历' : '返回密探列表' }}</span>
        </button>

        <div class="sh-card-head">
          <div style="display: flex; align-items: center; gap: 10px;">
            <span
              class="sh-ava is-lg"
              :class="{ 'is-avatar': (selectedRow.agent.avatar || getOperator(selectedRow.agent.id)?.avatarLink) && !failedAvatars.has(selectedRow.agent.id) }"
              :data-rarity="xinzhiRarity(selectedRow.agent.id, selectedRow.agent.q)"
            >
              <!-- 详情用图鉴头像，列表行用心纸图标；没有头像或加载失败时退回心纸图标。 -->
              <OperatorImage
                :operator-id="selectedRow.agent.id"
                v-if="(selectedRow.agent.avatar || getOperator(selectedRow.agent.id)?.avatarLink) && !failedAvatars.has(selectedRow.agent.id)"
                :src="avatarUrl(selectedRow.agent.avatar)"
                :alt="selectedRow.agent.name"
                @error="failedAvatars.add(selectedRow.agent.id)"
              />
              <img
                v-else-if="!failedIcons.has(selectedRow.agent.id)"
                class="xinzhi-icon"
                :src="xinzhiIcon(selectedRow.agent)"
                :data-rarity="xinzhiRarity(selectedRow.agent.id, selectedRow.agent.q)"
                :alt="selectedRow.agent.name"
                @load="onXinzhiLoad"
                @error="onXinzhiError($event, selectedRow.agent.id)"
              />
              <span v-else class="sh-ava-letter">{{ selectedRow.agent.name.slice(0, 1) }}</span>
            </span>
            <div>
              <div style="display: flex; align-items: center; gap: 6px;">
                <strong style="font-family: var(--font-s); font-size: 16px;">
                  {{ selectedRow.agent.name }}
                </strong>
                <span v-if="selectedRow.agent.q === 5" class="sh-mini-tag is-gold">金卡</span>
                <span class="sh-mini-tag">{{ selectedRow.agent.el }}</span>
                <Star v-if="selectedRow.isFav" :size="13" class="sh-fav-star" />
              </div>
              <div v-if="schedule" class="sh-num" style="font-size: 12px; margin-top: 3px;">
                <template v-if="currentStage">现在 {{ currentStage }}，</template>
                <template v-if="pickup?.issue === 'bag'">{{ dayParts(pickup.latest.date, pickups.today).short }} 盘点时有 {{ pickup.latest.holding == null ? '—' : fmt(pickup.latest.holding) + ' 片' }}</template>
                <template v-else>持有 {{ selectedRow.holding == null ? '—' : fmt(selectedRow.holding) + ' 片' }}</template>
              </div>
              <div v-else class="sh-num" style="font-size: 12px; margin-top: 3px; display: flex; gap: 10px;">
                <span>攒下 <b class="sh-pos">{{ selectedRow.gain }}</b></span>
                <span>养成 <b :class="selectedRow.used ? '' : 'sh-muted'">{{ selectedRow.used ? selectedRow.used : '0' }}</b></span>
                <span>当前 <b>{{ fmt(selectedRow.holding) }}</b></span>
              </div>
              <div v-if="selectedRow.postScanGained > 0" class="sh-num sh-muted" style="font-size: 11.5px; margin-top: 2px;">
                {{ shortDate(selectedRow.scanDate) }} 盘点后又记了 +{{ fmt(selectedRow.postScanGained) }}
              </div>
              <div class="sh-num sh-muted sh-heart-target" style="font-size: 11.5px; margin-top: 2px; display: flex; align-items: center; gap: 6px; flex-wrap: wrap;">
                <span>{{ gapDetail(selectedRow) }}</span>
                <button
                  v-if="canEditHeartTarget(selectedRow)"
                  type="button"
                  class="sh-btn-text sh-heart-target-trigger"
                  style="font-size: 11.5px;"
                  aria-haspopup="dialog"
                  :aria-expanded="heartTargetRowId === selectedRow.id"
                  :aria-controls="heartTargetRowId === selectedRow.id ? 'heart-target-panel' : undefined"
                  @click="openHeartTarget($event)"
                >
                  改目标
                </button>
              </div>
            </div>
          </div>
          <button
            type="button"
            class="sh-btn-text"
            @click="$emit('jump-history', { item: selectedRow.id, query: selectedRow.agent.name, entityType: 'agent' })"
          >
            <span>查记录</span>
            <ArrowUpRight :size="13" />
          </button>
        </div>

        <HeartPickupPanel v-if="pickup || (pickupLoading && eligible(selectedRow))" :key="[selectedRow.id, schedule, mobileDetail].join(':')"
          :save-heart-count="saveSelectedCount" :heart-save="heartSaves?.get(selectedRow.id)"
          :info="recentTargets.has(selectedRow.id) ? { ...pickup, eta: null } : pickup" :loading="pickupLoading" :batch="pickups" :save="savePickup"
          :operator-id="selectedRow.id" :name="selectedRow.agent.name" :target="gapEntry(selectedRow)" @batch="openBatch" @rumor="openBatch($event, true)" @focus-list="focusList"
          @update-operator="$emit('update-operator')" @count-hearts="$emit('count-hearts')" @fix-holding="fixHolding" />

        <!-- 心纸目标浮层：在原位弹出，不推挤详情布局 -->
        <PlannerGrowthOverlay
          v-if="heartTargetOpen"
          id="heart-target-panel"
          :title="(selectedRow.agent.name || '') + ' · 心纸目标'"
          :anchor="heartTargetAnchor"
          :busy="heartTargetBusy"
          @close="closeHeartTarget(true)"
        >
          <div style="display: flex; gap: 8px; align-items: flex-start; flex-wrap: wrap;">
            <label style="display: grid; gap: 4px; font-size: 12px;">
              <span class="sh-muted">目标星级</span>
              <select v-model="heartTargetStar" aria-label="目标星级" :disabled="heartTargetBusy">
                <option v-for="group in heartTargetGroups" :key="group.value" :value="group.value">{{ group.label }}</option>
                <option v-if="heartTargetAwakening" value="awakening">觉醒</option>
              </select>
            </label>
            <label v-if="heartTargetNodes.length" style="display: grid; gap: 4px; font-size: 12px;">
              <span class="sh-muted">目标节点</span>
              <select v-model.number="heartTargetNode" aria-label="目标节点" :disabled="heartTargetBusy">
                <option v-for="stage in heartTargetNodes" :key="stage.value" :value="stage.value">{{ stage.label }}</option>
              </select>
            </label>
          </div>
          <p v-if="heartTargetError" class="sh-edit-error" role="alert" style="padding: 6px 0 0;">{{ heartTargetError }}</p>
          <div style="display: flex; gap: 6px; align-items: center; margin-top: 12px;">
            <button
              v-if="heartTargetHasSaved"
              type="button"
              class="sh-btn-text"
              style="font-size: 12px;"
              :disabled="heartTargetBusy"
              @click="restoreHeartTarget"
            >
              恢复默认
            </button>
            <span style="flex: 1;" />
            <button
              type="button"
              class="sh-btn-ghost"
              style="height: 30px;"
              :disabled="heartTargetBusy"
              @click="closeHeartTarget(true)"
            >
              取消
            </button>
            <button
              type="button"
              class="sh-btn-primary"
              style="height: 30px;"
              :disabled="heartTargetBusy"
              @click="saveHeartTarget"
            >
              {{ heartTargetBusy ? '保存中…' : '保存' }}
            </button>
          </div>
        </PlannerGrowthOverlay>

        <!-- 密探个人扫描走势微图 -->
        <div ref="sparkFrame" class="sh-heart-spark">
          <svg class="sh-svg" :viewBox="`0 0 ${sparkWidth} ${sparkHeight}`" :style="{ height: sparkHeight + 'px' }"
            role="group" :aria-label="`${selectedRow.agent.name}心纸走势`" @keydown.esc.stop="clearSparkTip">
            <g v-for="tick in sparkMeta.yTicks" :key="tick.value" aria-hidden="true">
              <line :x1="sparkMeta.left" :x2="sparkMeta.right" :y1="tick.y" :y2="tick.y"
                stroke="var(--line)" stroke-dasharray="3 3" />
              <text class="sh-spark-tick" :x="sparkMeta.left - 7" :y="tick.y" dy=".35em" text-anchor="end">
                {{ fmt(tick.value) }}
              </text>
            </g>
            <path :d="sparkMeta.path" fill="none" stroke="var(--tea)" stroke-width="2" stroke-linejoin="round" />
            <g v-for="(pt, idx) in sparkMeta.points" :key="pt.recordId" class="sh-spark-point"
              :class="{ 'is-active': highlightedScan === pt.recordId || activeSparkPoint?.recordId === pt.recordId }"
              :tabindex="idx === sparkFocus ? 0 : -1" role="button" :aria-label="`${sparkPointLabel(pt)}，查看扫描记录`"
              data-chart-point @keydown="onChartKeydown" @focus="focusSparkPoint(pt, idx)" @blur="focusedSpark = ''"
              @pointerenter="hoveredSpark = pt.recordId" @pointerleave="hoveredSpark = ''"
              @click="revealScan(pt)" @keydown.enter.prevent="revealScan(pt)" @keydown.space.prevent="revealScan(pt)">
              <rect :x="pt.x - sparkMeta.hitWidth / 2" :width="sparkMeta.hitWidth" :height="sparkHeight - 16" fill="transparent" />
              <circle class="sh-spark-dot" :class="{ 'is-quiet': pt.delta === 0 }"
                :cx="pt.x" :cy="pt.y" :r="pt.delta === 0 ? 2 : 3.2"
                :fill="pt.delta < 0 ? 'var(--rouge)' : 'var(--accent-strong)'"
                stroke="var(--surface)" stroke-width="1.2" />
            </g>
            <text v-for="tick in sparkMeta.dateTicks" :key="tick.recordId" class="sh-spark-tick"
              :x="tick.x" :y="sparkHeight - 6" text-anchor="middle" aria-hidden="true">{{ tick.short }}</text>
          </svg>
          <div v-if="activeSparkPoint" class="sh-tip-box sh-spark-tooltip" aria-hidden="true"
            :style="{ '--tip-x': (activeSparkPoint.x / sparkWidth * 100) + '%' }">
            {{ sparkPointLabel(activeSparkPoint) }}
          </div>
        </div>

        <div class="sh-scan-toolbar">
          <div class="sh-seg" role="group" aria-label="扫描筛选">
            <button type="button" class="sh-seg-btn" :class="{ 'is-active': !showAllScans }"
              :aria-pressed="!showAllScans" @click="setScanMode(false)">仅看变动 {{ changedScans.length }} 天</button>
            <button type="button" class="sh-seg-btn" :class="{ 'is-active': showAllScans }"
              :aria-pressed="showAllScans" @click="setScanMode(true)">全部扫描 {{ reversedAgentHistory.length }} 天</button>
          </div>
        </div>

        <!-- 扫描日持有数表格 + 原位修正 -->
        <div ref="scanTable" class="sh-scan-table sh-report-scroll" tabindex="0" role="region" aria-label="扫描日记录">
          <div
            v-for="pt in visibleScans"
            :key="pt.recordId"
            :data-scan-id="pt.recordId"
            class="sh-scan-row"
            :class="{ 'is-highlighted': highlightedScan === pt.recordId }"
            tabindex="-1"
          >
            <span class="sh-num sh-no-wrap" style="font-weight: 700;">
              {{ pt === extraScan ? dayParts(pt.date, pickups?.today || businessDate()).short : pt.short }} <small class="sh-muted">{{ pt.dow }}</small>
            </span>

            <div>
              <span v-if="editingDate === pt.recordId" class="sh-inline-edit">
                <input
                  v-model.number="editDraft" :disabled="saving" ref="editInput"
                  type="number" inputmode="numeric"
                  min="0" max="2147483647"
                  class="sh-inline-num"
                  aria-label="修正当日持有数"
                  @keydown.enter="saveEdit(pt)"
                  @keydown.esc.stop="!saving && finishEdit(pt)"
                />
                <button
                  type="button"
                  class="sh-btn-primary"
                  style="height: 28px; padding: 0 9px; font-size: 11.5px;"
                  @click="saveEdit(pt)" :disabled="saving"
                >
                  保存
                </button>
                <button
                  type="button"
                  class="sh-btn-ghost"
                  style="height: 28px; padding: 0 7px; font-size: 11.5px;"
                  @click="finishEdit(pt)" :disabled="saving"
                >
                  取消
                </button>
              </span>
              <span v-else class="sh-num" style="font-weight: 800;">
                持有 {{ fmt(pt.holding) }}
                <span v-if="pt.corrected" class="sh-mini-tag is-gold" style="margin-left: 5px;">已修正</span>
              </span>
            </div>

            <span
              class="sh-num"
              style="font-weight: 800; text-align: right;"
              :class="pt.delta > 0 ? 'sh-pos' : pt.delta < 0 ? 'sh-neg' : 'sh-muted'"
            >
              {{ pt === extraScan ? '最近盘点' : pt.delta == null ? '期初' : pt.delta === 0 ? '0' : signed(pt.delta) }}
            </span>

            <button
              v-if="editingDate !== pt.recordId"
              type="button"
              class="sh-btn-text sh-edit-scan"
              style="justify-self: end;"
              @click="startEdit(pt)"
            >
              <Pencil :size="12" />
              <span>修正</span>
            </button>
            <span v-else />
            <button v-if="pt.corrected && editingDate !== pt.recordId" type="button" class="sh-btn-text sh-undo-correction"
              :disabled="saving" @click="saveEdit(pt, true)">撤销修正</button>
          </div>
          <button v-if="!showAllScans && hiddenScanCount" type="button" class="sh-still-more"
            @click="showRemainingScans">
            <span>另有 {{ hiddenScanCount }} 个无变动扫描日，显示全部</span>
            <ChevronDown :size="14" />
          </button>
        </div>
        <p v-if="saveError" class="sh-edit-error" role="alert">{{ saveError }}</p>
      </section>
    </template>
  </HeartSchedule>
  <RumorPicker v-if="batchAnchor && pickups && pickingRumor" :batch="pickups" :save="savePickup" @close="closeBatch" />
  <DuplicateBatch v-else-if="batchAnchor && pickups" :batch="pickups" :save="savePickup" @close="closeBatch" />
</template>

<script setup>
import { computed, nextTick, onMounted, reactive, ref, watch, watchEffect } from 'vue'
import { ArrowLeft, ArrowUpRight, ChevronDown, CircleHelp, Pencil, Search, Star } from '@lucide/vue'
import { AGENT_MAP, dayInfo, fmt, formatCnDate, shortDate, signed, useXinzhiIcon, xinzhiIcon } from './inventoryLedger.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'
import { buildHeartPaperHistory, heartPaperDays, summarizeHeartPaperWeeks } from '../../data/inventory/heartPaperChange.js'
import {
  HEART_GAP_STATE_RANK,
  HEART_TARGET_MAX_STAGE,
  heartGapFor,
  heartTargetChoices,
  heartTargetStageLabel,
  savedHeartTarget
} from '../../data/operatorHeartGap.js'
import {
  deleteOperatorHeartTarget,
  getOperatorCurrent,
  getOperatorHeartTargets,
  putOperatorHeartTarget
} from '../../api/operator.js'
import { calculateAwakeningRequirements, calculateStarRequirements } from '../../data/operatorRequirements.js'
import { operatorHuaji } from '../../utils/operatorHuaji.js'
import PlannerGrowthOverlay from '../operator/PlannerGrowthOverlay.vue'
import DuplicateBatch from './DuplicateBatch.vue'
import RumorPicker from './RumorPicker.vue'
import HeartKpis from './HeartKpis.vue'
import HeartViewSwitch from './HeartViewSwitch.vue'
import HeartPaperCalendar from './HeartPaperCalendar.vue'
import HeartPaperDay from './HeartPaperDay.vue'
import HeartSchedule from './HeartSchedule.vue'
import { scheduleRows, unownedRows } from '../../data/inventory/heartSchedule.js'
import HeartPickupPanel from './HeartPickupPanel.vue'
import { dayParts } from '../../data/inventory/heartPickup.js'
import { isMovieOperator } from '../../utils/operatorForms.js'
import OperatorImage from '@/components/operator/OperatorImage.vue'
import { getOperator } from '@/store/operatorCatalog.js'
import { avatarUrl } from '../../api/images.js'
import { businessDate } from '../../utils/businessDay.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { usePersistedTab } from '../../utils/persistedTab.js'

const props = defineProps({
  records: { type: Array, required: true },
  from: { type: String, required: true },
  to: { type: String, required: true },
  favorites: { type: Set, required: true },
  changeCount: { type: Function, required: true },
  saveHeartCount: Function,
  heartSaves: Map,
  pickups: Object,
  schedule: Boolean,
  emptyPeriod: Boolean,
  pickupLoading: Boolean,
  pickupVersion: Number,
  savePickup: Function,
  periodDays: { type: Number, required: true },
  accountId: { type: String, default: '' },
  game: { type: String, default: '' }
})
const emit = defineEmits(['switch-view', 'jump-history', 'update-operator', 'count-hearts', 'reload-pickups'])
const { failed: failedIcons, onXinzhiLoad, onXinzhiError } = useXinzhiIcon()
const failedAvatars = reactive(new Set())
const scope = usePersistedTab('yh_inventory_stats_heart_scope', 'all', ['all', 'fav', 'gold'])
const savedGranularity = usePersistedTab('yh_inventory_stats_heart_granularity', null, ['day', 'week'])
const granularity = computed({
  get: () => savedGranularity.value ?? (props.periodDays > 45 ? 'week' : 'day'),
  set: value => { savedGranularity.value = value }
})
const activeBucket = ref(null)
const rhythmFocus = ref(0)
const sparkFocus = ref(0)
const sparkFrame = ref(null)
const sparkWidth = ref(420)
const hoveredSpark = ref('')
const focusedSpark = ref('')
const showAllScans = ref(false)
const scanTable = ref(null)
const highlightedScan = ref('')
const correctedAgentId = ref('')
const sortBy = usePersistedTab('yh_inventory_stats_heart_sort', 'gain', ['gain', 'used', 'holding', 'gap'])
const searchText = ref('')
const showStill = ref(false)
const showTip = ref(false)
const mobileDetail = ref(false)
const detailBack = ref(null)
const selectedAgentId = ref('')
const report = ref(null)
const batchAnchor = ref(null)
const pickingRumor = ref(false)
function openBatch(anchor, rumor = false) {
  pickingRumor.value = rumor
  batchAnchor.value = anchor
  if (selectedRow.value) selectedAgentId.value = selectedRow.value.id
}
async function focusList() {
  mobileDetail.value = false
  await nextTick()
  report.value?.focusList()
}
async function closeBatch() {
  const anchor = batchAnchor.value
  batchAnchor.value = null
  await nextTick()
  if (anchor.isConnected) anchor.focus({ preventScroll: true })
  else focusList()
}
const editingDate = ref('')
const editDraft = ref(null)
const editInput = ref([])
const expectedCount = ref(null)
const saving = ref(false)
const saveError = ref('')
// 心纸目标差额：只读取当前养成与心纸统计自己的目标，失败时该列退化为「—」。
const gapStatus = ref('idle')
const gapCurrent = ref({})
const gapTargets = ref({})
let gapSequence = 0
// 「改目标」浮层：只保存当前选中密探的目标草稿，关掉即丢弃。
const heartTargetRowId = ref('')
const heartTargetAnchor = ref(null)
const heartTargetStar = ref(null)
const heartTargetNode = ref(null)
const heartTargetBusy = ref(false)
const heartTargetError = ref('')

const { isPhone, isDesktop } = useViewportTier()
watch([granularity, scope, () => props.from, () => props.to], () => {
  activeBucket.value = null
  rhythmFocus.value = 0
})

async function loadHeartGap() {
  const account = props.accountId
  if (props.emptyPeriod && !scheduleAgents.value.length) return
  if (!account) {
    gapStatus.value = 'idle'
    gapCurrent.value = {}
    gapTargets.value = {}
    return
  }
  const sequence = ++gapSequence
  gapStatus.value = 'loading'
  const [currentResult, targetResult] = await Promise.allSettled([
    getOperatorCurrent({ accountId: account, game: props.game || undefined }),
    getOperatorHeartTargets(account)
  ])
  if (sequence !== gapSequence || props.accountId !== account) return
  if (currentResult.status !== 'fulfilled' || targetResult.status !== 'fulfilled') {
    gapStatus.value = 'error'
    gapCurrent.value = {}
    gapTargets.value = {}
    return
  }
  const current = {}
  const docs = Array.isArray(currentResult.value) ? currentResult.value : currentResult.value ? [currentResult.value] : []
  docs.forEach(doc => Object.entries(doc?.entries || {}).forEach(([id, entry]) => {
    if (entry && typeof entry === 'object') current[id] = entry
  }))
  const targets = {}
  const items = Array.isArray(targetResult.value?.items) ? targetResult.value.items : []
  items.forEach(item => {
    const id = item?.operator_id || item?.operatorId
    if (id) targets[id] = item
  })
  gapCurrent.value = current
  gapTargets.value = targets
  gapStatus.value = 'ready'
}

onMounted(loadHeartGap)
watch(() => props.pickupVersion, loadHeartGap)
watch([() => props.accountId, () => props.game], () => {
  closeHeartTarget()
  void loadHeartGap()
})

const history = computed(() => buildHeartPaperHistory(props.records, props.from, props.to))
const heart = computed(() => ({ scanDays: history.value.scanned.size }))
// 单日时段（今日 / 昨日）：节奏图没有意义，改看与最近一次扫描的对比基准。
const singleDay = computed(() => props.from === props.to)
const baselineDate = computed(() => formatCnDate(history.value.priorDay))
const noScanInDay = computed(() => singleDay.value && !heart.value.scanDays)
const scanHint = computed(() => props.to === businessDate() ? '今天还没扫描' : '这天没有扫描')

function setScope(next) {
  scope.value = next
  showStill.value = false
}

const allRows = computed(() => {
  const agents = [...history.value.agents]
  const changes = props.pickups?.after_scan || {}
  const ids = new Set(agents.map(a => a.id))
  for (const [id, item] of Object.entries(props.pickups?.items || {})) {
    if (!ids.has(id) && item.latest && (props.schedule || item.latest.date <= props.to) && AGENT_MAP[id]) {
      agents.push({ id, saved: 0, used: 0, holding: item.missed ? null : item.latest.holding, series: [] })
      ids.add(id)
    }
  }
  // 全量盘点时没列出、之后才获得的密探也有余额，但没有扫描点。
  for (const [id, change] of Object.entries(changes)) {
    if (!ids.has(id) && change.date <= props.to && AGENT_MAP[id]) {
      agents.push({ id, saved: 0, used: 0, holding: change.holding, series: [] })
    }
  }
  return agents.map(item => {
    const info = props.pickups?.items?.[item.id]
    const change = changes[item.id]
    let gain = item.saved
    let postScanGained = 0
    for (const [day, count] of Object.entries(change?.gains || {})) {
      postScanGained += count
      if (day >= props.from && day <= props.to) gain += count
    }
    const settled = info?.latest && !info.issue && !info.missed && (props.schedule || info.latest.date <= props.to)
    const useBalance = change && (props.schedule || change.date <= props.to)
    let holding = useBalance && item.holding != null ? change.holding : item.holding
    if (info?.unowned && holding == null) holding = change?.holding ?? info.latest?.holding
    return {
      id: item.id,
      agent: AGENT_MAP[item.id] || { id: item.id, name: item.name, q: item.rarity },
      gain,
      postScanGained: useBalance ? postScanGained : 0,
      scanDate: change?.date,
      used: item.used,
      holding: settled ? info.holding : holding,
      isFav: props.favorites.has(item.id),
      series: item.series
    }
  })
})

function eligible(row) {
  return row?.agent.q === 5 && !isMovieOperator(row.agent)
}
function pickupFor(row) {
  return eligible(row) ? props.pickups?.items?.[row.id] : null
}
const pickup = computed(() => pickupFor(selectedRow.value))
const currentStage = computed(() => {
  if (pickup.value?.unowned) return ''
  const current = pickup.value?.current
  return heartTargetStageLabel({ target: current?.stage, awakening: current?.awakened }).replace(' · ', ' ')
})
function etaChip(row) {
  const item = pickupFor(row)
  return item?.eta && item.wait_days >= 0 && !item.issue && !recentTargets.has(row.id)
    ? '约 ' + dayParts(item.eta, props.pickups.today).short : ''
}
function fixHolding() {
  const latest = pickup.value?.latest
  const point = selectedAgentHistory.value.find(pt => pt.recordId === latest?.record_id)
  if (point) {
    setScanMode(true)
    startEdit(point)
  } else if (latest?.explicit) {
    extraScan.value = { ...dayInfo(latest.date), recordId: latest.record_id, holding: latest.holding, delta: null }
    startEdit(extraScan.value)
  } else emit('count-hearts')
}

const favCount = computed(() => allRows.value.filter(r => r.isFav).length)
const goldCount = computed(() => allRows.value.filter(r => r.agent.q === 5).length)

// 密探当前养成条目：图鉴资料 + 该子账号已扫描的养成数据。
function entryFor(row) {
  const current = pickupFor(row)?.current
  if (current) return { ...row.agent, huaji: { ...current, owned: true } }
  return row ? { ...row.agent, ...(gapCurrent.value[row.id] || {}) } : null
}

const recentTargets = reactive(new Set())
watch(() => props.pickups, () => recentTargets.clear())
// 事件回读和导入失败可能先后到达，切走详情后也要清理已解决的盘点。
watchEffect(() => {
  for (const [id, save] of props.heartSaves ?? []) {
    const info = props.pickups?.items?.[id]
    if (!save.busy && save.doc && info && info.issue !== 'bag') save.clear()
  }
})
const heartGaps = computed(() => {
  const result = {}
  for (const row of allRows.value) {
    const info = pickupFor(row)
    if (info?.unowned) result[row.id] = { state: 'unowned' }
    else if (info?.issue) result[row.id] = { state: 'waiting' }
    else if (info?.target && !recentTargets.has(row.id)) result[row.id] = info.target
    else if (gapStatus.value === 'ready') {
      const entry = entryFor(row)
      if (info) {
        const target = heartGapFor(entry, gapTargets.value[row.id], 0)
        if (target.state === 'ok') {
          const cost = calculateStarRequirements(1, target.target).heart + (target.awakening ? calculateAwakeningRequirements().heart : 0)
          target.gap = Math.max(0, cost - info.total - (info.post_scan_gained ?? 0))
        }
        result[row.id] = target
      } else result[row.id] = heartGapFor(entry, gapTargets.value[row.id], row.holding)
    }
  }
  return result
})

function gapEntry(row) {
  return (row && heartGaps.value[row.id]) || null
}

function gapRank(row) {
  const info = gapEntry(row)
  return info ? (HEART_GAP_STATE_RANK[info.state] ?? 3) : 3
}

function gapChip(row) {
  const info = gapEntry(row)
  if (!info) return '—'
  if (info.state === 'ok') return info.gap > 0 ? '差 ' + info.gap : '够了'
  if (info.state === 'full') return '已满'
  if (info.state === 'waiting') return pickupFor(row)?.issue === 'awaken' ? '待确认' : '待更新'
  if (info.state === 'pending') return '待确认'
  return '—'
}

function gapChipTone(row) {
  const info = gapEntry(row)
  return info?.state === 'ok' && info.gap === 0 ? 'sh-pos' : 'sh-muted'
}

function gapDetail(row) {
  const info = gapEntry(row)
  if (!info) return '心纸目标 —'
  if (info.state === 'unowned') return pickupFor(row)?.unowned ? '还没抽到' : '未拥有 · 招募心纸未计入'
  if (info.state === 'waiting') return pickupFor(row)?.issue === 'awaken' ? '觉醒待确认' : '心纸目标待更新'
  if (info.state === 'pending') return '化极待确认'
  if (info.state === 'full') return '已满'
  const label = heartTargetStageLabel(info)
  if (info.state === 'unknown') return '目标 ' + label
  return '目标 ' + label + ' · ' + (info.gap > 0 ? '还差 ' + info.gap + ' 片' : '已够')
    + (info.defaulted ? (info.awakening ? '（默认觉醒）' : '（默认下一星）') : '')
}

// —— 心纸目标：独立于养成规划，只写心纸统计自己的目标 ——

const heartTargetOpen = computed(() => Boolean(heartTargetRowId.value && selectedRow.value?.id === heartTargetRowId.value))

function heartTargetChoicesFor(row) {
  const entry = entryFor(row)
  if (!entry) return { groups: [], awakening: false }
  return heartTargetChoices(entry, operatorHuaji(entry).stage)
}

// 未拥有、待确认（SP 或缺数据）、已满都没有可设置的下一阶段，不显示入口。
function canEditHeartTarget(row) {
  const info = gapEntry(row)
  if (gapStatus.value !== 'ready' || !info || (info.state !== 'ok' && info.state !== 'unknown')) return false
  const choices = heartTargetChoicesFor(row)
  return choices.groups.length > 0 || choices.awakening
}

const heartTargetGroups = computed(() => (selectedRow.value ? heartTargetChoicesFor(selectedRow.value).groups : []))
const heartTargetAwakening = computed(() => (selectedRow.value ? heartTargetChoicesFor(selectedRow.value).awakening : false))
const heartTargetGroup = computed(() => heartTargetGroups.value.find(group => group.value === heartTargetStar.value) || null)
// 节点只在 1–4 星时可选；5 星与觉醒只有唯一阶段。
const heartTargetNodes = computed(() => {
  if (heartTargetStar.value === 'awakening' || Number(heartTargetStar.value) >= 5) return []
  return heartTargetGroup.value?.stages || []
})
const heartTargetStage = computed(() => {
  if (heartTargetStar.value === 'awakening') return HEART_TARGET_MAX_STAGE
  const stages = heartTargetGroup.value?.stages || []
  return (stages.find(stage => stage.value === heartTargetNode.value) || stages[0])?.value ?? null
})
const heartTargetHasSaved = computed(() =>
  Boolean(heartTargetRowId.value && Number(gapTargets.value[heartTargetRowId.value]?.revision) > 0)
)

// 切换星级后，节点若不在新星级的候选里就回到该星级的第一段。
watch(heartTargetStar, () => {
  const stages = heartTargetGroup.value?.stages || []
  if (!stages.some(stage => stage.value === heartTargetNode.value)) heartTargetNode.value = stages[0]?.value ?? null
})

function openHeartTarget(event) {
  const row = selectedRow.value
  if (!row || heartTargetBusy.value) return
  if (heartTargetRowId.value === row.id) {
    closeHeartTarget(true)
    return
  }
  const choices = heartTargetChoicesFor(row)
  const saved = savedHeartTarget(gapTargets.value[row.id])
  heartTargetAnchor.value = event?.currentTarget || null
  heartTargetRowId.value = row.id
  heartTargetError.value = ''
  const savedGroup = saved && !saved.awakened
    ? choices.groups.find(group => group.stages.some(stage => stage.value === saved.stage)) || null
    : null
  if (choices.awakening && (saved?.awakened || !choices.groups.length)) {
    heartTargetStar.value = 'awakening'
    heartTargetNode.value = null
    return
  }
  heartTargetStar.value = (savedGroup || choices.groups[0])?.value ?? null
  const stages = savedGroup?.stages || choices.groups[0]?.stages || []
  heartTargetNode.value = (stages.find(stage => stage.value === saved?.stage) || stages[0])?.value ?? null
}

function closeHeartTarget(restoreFocus = false) {
  heartTargetRowId.value = ''
  heartTargetError.value = ''
  if (restoreFocus) nextTick(() => heartTargetAnchor.value?.focus())
}

function applyHeartTarget(operatorId, item) {
  const next = { ...gapTargets.value }
  if (item) next[operatorId] = item
  else delete next[operatorId]
  gapTargets.value = next
  selectedAgentId.value = operatorId
  if (props.pickups?.items[operatorId]) {
    recentTargets.add(operatorId)
    emit('reload-pickups')
  }
}

function heartTargetErrorMessage(error) {
  if (error?.status === 409 || /conflict/i.test(error?.message || '')) return '目标已在其他地方更新，刷新页面后再试。'
  return '保存失败，请重试。'
}

async function saveHeartTarget() {
  const row = selectedRow.value
  const stage = heartTargetStage.value
  if (!row || !heartTargetOpen.value || heartTargetBusy.value || !stage) return
  heartTargetBusy.value = true
  heartTargetError.value = ''
  try {
    const saved = await putOperatorHeartTarget({
      accountId: props.accountId,
      operatorId: row.id,
      target: {
        target_stage: stage,
        awakening: heartTargetStar.value === 'awakening',
        expected_revision: Number(gapTargets.value[row.id]?.revision) || 0
      }
    })
    applyHeartTarget(row.id, saved)
    closeHeartTarget(true)
  } catch (error) {
    heartTargetError.value = heartTargetErrorMessage(error)
  } finally {
    heartTargetBusy.value = false
  }
}

async function restoreHeartTarget() {
  const row = selectedRow.value
  if (!row || heartTargetBusy.value) return
  heartTargetBusy.value = true
  heartTargetError.value = ''
  try {
    await deleteOperatorHeartTarget({
      accountId: props.accountId,
      operatorId: row.id,
      expectedRevision: Number(gapTargets.value[row.id]?.revision) || 0
    })
    applyHeartTarget(row.id, null)
    closeHeartTarget(true)
  } catch (error) {
    heartTargetError.value = heartTargetErrorMessage(error)
  } finally {
    heartTargetBusy.value = false
  }
}

const scopedRows = computed(() =>
  allRows.value.filter(r => {
    if (scope.value === 'fav') return r.isFav
    if (scope.value === 'gold') return r.agent.q === 5
    return true
  })
)

const changedCount = computed(
  () => scopedRows.value.filter(r => r.gain > 0 || r.used > 0).length
)

const scopeLabel = computed(() => {
  if (scope.value === 'fav') return '特别关注'
  if (scope.value === 'gold') return '金卡密探'
  return '全部密探'
})

const summary = computed(() => {
  let gain = 0
  let used = 0
  let usedAgents = 0
  let holding = 0
  let knownHoldings = 0
  for (const r of scopedRows.value) {
    gain += r.gain
    used += r.used
    if (r.used > 0) usedAgents++
    if (r.holding != null) { holding += r.holding; knownHoldings++ }
  }
  return {
    gain,
    used,
    usedAgents,
    holding: knownHoldings ? holding : null,
    knownHoldings,
    comparable: scopedRows.value.some(row => row.series.length > 1)
  }
})

const sortedScopedRows = computed(() => {
  const q = searchText.value.toLowerCase()
  return [...scopedRows.value]
    .filter(r => !q || r.agent.name.toLowerCase().includes(q))
    .sort((a, b) => {
      if (sortBy.value === 'gap') {
        return gapRank(a) - gapRank(b)
          || (gapEntry(a)?.gap ?? 0) - (gapEntry(b)?.gap ?? 0)
          || (b.holding ?? -1) - (a.holding ?? -1)
      }
      if (sortBy.value === 'used') return b.used - a.used || b.gain - a.gain
      if (sortBy.value === 'holding') return (b.holding ?? -1) - (a.holding ?? -1)
      return b.gain - a.gain || b.used - a.used || (b.holding ?? -1) - (a.holding ?? -1)
    })
})

const shouldShowAll = computed(
  () => showStill.value || (!!props.pickups && !changedCount.value) || sortBy.value === 'holding' || sortBy.value === 'gap' || !!searchText.value
)

const visibleRows = computed(() =>
  shouldShowAll.value
    ? sortedScopedRows.value
    : sortedScopedRows.value.filter(r => r.gain > 0 || r.used > 0 || r.id === correctedAgentId.value)
)

const hiddenStillCount = computed(() =>
  shouldShowAll.value ? 0 : sortedScopedRows.value.length - visibleRows.value.length
)

const scheduleAgents = computed(() => props.schedule
  ? allRows.value.filter(row => {
    const info = pickupFor(row)
    return info?.latest?.date && (!info.unowned || row.holding > 0)
  }) : [])
watch(() => !props.emptyPeriod || scheduleAgents.value.length > 0, visible => {
  if (visible && gapStatus.value === 'idle') void loadHeartGap()
})
const scheduleEntries = computed(() => scheduleRows(scheduleAgents.value, props.pickups))
const selectedRow = computed(() => {
  if (!props.schedule) return visibleRows.value.find(r => r.id === selectedAgentId.value) || visibleRows.value[0]
  const selected = scheduleAgents.value.find(row => row.id === selectedAgentId.value)
  if (selected) return selected
  const rows = scheduleEntries.value
  const first = rows.filter(row => row.status === 'scheduled').sort((a, b) => a.eta.localeCompare(b.eta) || a.gap - b.gap)[0]
    || rows.find(row => row.status === 'ready') || rows.find(row => row.status === 'check') || rows.find(row => row.blank)
    || unownedRows(rows)[0]
  return scheduleAgents.value.find(row => row.id === first?.id)
})
watch(() => selectedRow.value?.id, id => {
  if (props.schedule && id) selectedAgentId.value = id
}, { immediate: true })

function switchView(schedule) {
  if (schedule === props.schedule) return
  const row = selectedRow.value
  if (row && pickupFor(row)) {
    selectedAgentId.value = row.id
    if (!schedule) {
      if (scope.value === 'fav' && !row.isFav) scope.value = 'all'
      if (!row.agent.name.toLowerCase().includes(searchText.value.toLowerCase())) searchText.value = ''
      if (!row.gain && !row.used) showStill.value = true
    }
  }
  mobileDetail.value = false
  emit('switch-view', schedule)
}

const selectedAgentHistory = computed(() => (selectedRow.value?.series || []).map(point => ({
  ...dayInfo(point.day), recordId: point.id, holding: point.stock, delta: point.delta,
  corrected: point.originalCount != null
})))
const reversedAgentHistory = computed(() => [...selectedAgentHistory.value].reverse())
const changedScans = computed(() => reversedAgentHistory.value.filter((point, index, points) =>
  index === 0 || index === points.length - 1 || point.delta !== 0
))
const extraScan = ref(null)
const visibleScans = computed(() => {
  const rows = showAllScans.value ? reversedAgentHistory.value : changedScans.value
  return extraScan.value && !rows.some(p => p.recordId === extraScan.value.recordId) ? [extraScan.value, ...rows] : rows
})
const hiddenScanCount = computed(() => reversedAgentHistory.value.length - changedScans.value.length)

const chartView = usePersistedTab('yh_inventory_stats_heart_chart', 'trend', ['trend', 'calendar'])
const isCalendar = computed(() => !props.schedule && !singleDay.value && chartView.value === 'calendar' && days.value.length > 0)
const kpis = computed(() => ({
  summary: summary.value, scopeLabel: scopeLabel.value, singleDay: singleDay.value, baselineDate: baselineDate.value,
  scanDays: heart.value.scanDays, periodDays: props.periodDays, changedCount: changedCount.value
}))
const days = computed(() => heartPaperDays(history.value, scopedRows.value, props.from, props.to, props.pickups?.after_scan))
const pickedDay = ref('')
// 默认停在最近一个有变化的日子
const calendarDay = computed(() => days.value.find(row => row.day === pickedDay.value)
  || days.value.findLast(row => row.kind === 'change') || days.value.findLast(row => row.kind !== 'stale') || days.value.at(-1))
const fromCalendar = ref(false)
watch([() => props.accountId, () => props.game, scope], () => { pickedDay.value = '' })
watch([() => props.from, () => props.to], ([from, to]) => {
  if (pickedDay.value < from || pickedDay.value > to) pickedDay.value = ''
})
watch([chartView, () => props.schedule, () => props.accountId, () => props.game, scope, () => props.from, () => props.to], () => {
  if (fromCalendar.value || chartView.value === 'calendar') mobileDetail.value = false
  fromCalendar.value = false
})
async function openFromDay(id) {
  const top = window.scrollY
  pickedDay.value = calendarDay.value.day
  const row = scopedRows.value.find(row => row.id === id)
  if (!row) return
  if (!row.agent.name.toLowerCase().includes(searchText.value.toLowerCase())) searchText.value = ''
  if (!row.gain && !row.used) showStill.value = true
  chartView.value = 'trend'
  await nextTick()
  selectAgent(id)
  scrollBack = top
  fromCalendar.value = !isDesktop.value
}

const LINE_TOP = 7, LINE_BOTTOM = 41
const rhythmBuckets = computed(() => {
  const rows = granularity.value === 'day'
    ? days.value.filter(day => day.kind !== 'stale').map(day => {
      const { date, short, label, dow } = dayInfo(day.day)
      return { date, label: short, title: `${label} ${dow}`, gain: day.saved, used: day.used, total: day.total, added: day.added }
    })
    : summarizeHeartPaperWeeks(days.value).filter(week => week.scanned).reverse().map(week => ({
      date: week.start, label: shortDate(week.start), title: `${shortDate(week.start)}–${shortDate(week.end)}`,
      gain: week.saved, used: week.used, total: week.total, added: week.added
    }))
  const maxV = Math.max(1, ...rows.map(row => Math.max(row.gain, row.used)))
  const height = granularity.value === 'day' ? 30 : 32
  const { min, max } = bounds(rows)
  return rows.map(row => ({
    ...row, gainH: Math.max(2, row.gain / maxV * height), usedH: Math.max(2, row.used / maxV * height),
    y: row.total == null ? null : LINE_BOTTOM - (row.total - min) / (max - min) * (LINE_BOTTOM - LINE_TOP)
  }))
})
function bounds(rows) {
  const totals = rows.map(row => row.total).filter(total => total != null)
  if (!totals.length) return { min: 0, max: 1 }
  const low = Math.min(...totals), high = Math.max(...totals)
  const step = high - low > 100 ? 50 : 10
  const min = Math.max(0, Math.floor(low / step) * step), max = Math.ceil(high / step) * step
  return { min, max: max > min ? max : min + step }
}
const line = computed(() => {
  const points = rhythmBuckets.value.map((row, idx) => ({ ...row, x: idx + .5 })).filter(row => row.y != null)
  const { min, max } = bounds(points)
  return {
    ticks: points.length ? [{ value: max, y: LINE_TOP }, { value: min, y: LINE_BOTTOM }] : [],
    parts: points.slice(1).map((point, idx) => ({
      d: `M${points[idx].x} ${points[idx].y}L${point.x} ${point.y}`, added: point.added.length > 0
    }))
  }
})

const showWeekCounts = computed(() => granularity.value === 'week'
  && rhythmBuckets.value.length <= (isPhone.value ? 4 : 6)
  && rhythmBuckets.value.every(bucket => bucket.gain < 1000 && bucket.used < 1000))
const rhythmTicks = computed(() => {
  const count = rhythmBuckets.value.length
  const limit = isPhone.value ? 6 : 8
  if (count <= limit) return new Set(rhythmBuckets.value.map((_, idx) => idx))
  // 末位日期固定显示；与前一个刻度过近时只保留一个，避免相邻标签（如 12/9、12/10）叠在一起。
  const minGap = Math.max(isPhone.value ? 3 : 2, Math.ceil(count / 10))
  const stride = Math.ceil((count - 1) / 5)
  const ticks = new Set([0])
  for (let idx = stride; idx <= count - 1 - minGap; idx += stride) ticks.add(idx)
  ticks.add(count - 1)
  return ticks
})

function onChartKeydown(event) {
  if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return
  event.preventDefault()
  const points = Array.from(event.currentTarget.parentElement.querySelectorAll('[data-chart-point]'))
  const index = points.indexOf(event.currentTarget)
  if (event.key === 'Home') points[0].focus()
  else if (event.key === 'End') points.at(-1).focus()
  else points[index + (event.key === 'ArrowLeft' ? -1 : 1)]?.focus()
}

function bucketLabel(bucket) {
  return [bucket.title, bucket.total != null && `持有 ${fmt(bucket.total)}`, `攒下 ${fmt(bucket.gain)}`, `养成 ${fmt(bucket.used)}`,
    bucket.added.length && `首次盘点到 ${bucket.added.length} 位，共 ${fmt(bucket.added.reduce((n, item) => n + item.amount, 0))} 张`].filter(Boolean).join(' · ')
}

const sparkHeight = computed(() => isDesktop.value ? 78 : Math.min(78, Math.round(sparkWidth.value * 66 / 420 + 15)))

watch(sparkFrame, (frame, _, onCleanup) => {
  if (!frame) return
  const observer = new ResizeObserver(([{ contentRect }]) => {
    if (contentRect.width) sparkWidth.value = contentRect.width
  })
  observer.observe(frame)
  onCleanup(() => observer.disconnect())
})

const sparkMeta = computed(() => {
  const history = selectedAgentHistory.value
  if (!history.length) return { points: [], dateTicks: [], yTicks: [], path: '' }
  const values = history.map(point => point.holding)
  const min = Math.min(...values)
  const max = Math.max(...values)
  const span = max - min
  const left = Math.max(34, fmt(max).length * 7 + 10)
  const right = sparkWidth.value - 16
  const top = 10
  const bottom = sparkHeight.value - 24
  const y = value => span ? top + (max - value) / span * (bottom - top) : (top + bottom) / 2
  const midpoint = span > 1 ? Math.round((max + min) / 2) : (max + min) / 2
  const yTicks = (span ? [max, midpoint, min] : [min]).map(value => ({ value, y: y(value) }))
  const stride = (right - left) / Math.max(1, history.length - 1)
  const points = history.map((point, index) => ({
    ...point,
    x: history.length === 1 ? (left + right) / 2 : left + index * stride,
    y: y(point.holding)
  }))
  const path = points.map((point, index) => `${index === 0 ? 'M' : 'L'} ${point.x} ${point.y}`).join(' ')
  // Sample at even intervals, rounding to actual scan indices so both endpoints stay visible.
  const dateTicks = points.length <= 6 ? points
    : Array.from({ length: 6 }, (_, index) => points[Math.round(index * (points.length - 1) / 5)])
  return { left, right, points, path, dateTicks, yTicks, hitWidth: Math.min(26, stride) }
})

const activeSparkPoint = computed(() =>
  sparkMeta.value.points.find(point => point.recordId === (hoveredSpark.value || focusedSpark.value))
)

function sparkPointLabel(point) {
  return `${point.short} ${point.dow} · 持有 ${fmt(point.holding)} · ${point.delta == null ? '期初' : signed(point.delta)}`
}

function clearSparkTip() {
  hoveredSpark.value = ''
  focusedSpark.value = ''
}

function focusSparkPoint(point, index) {
  hoveredSpark.value = ''
  focusedSpark.value = point.recordId
  sparkFocus.value = index
}

function saveSelectedCount(change) {
  selectedAgentId.value = change.id
  correctedAgentId.value = change.id
  return props.saveHeartCount(change)
}

let scrollBack = 0
function selectAgent(id) {
  selectedAgentId.value = id
  if (correctedAgentId.value !== id) correctedAgentId.value = ''
  if (isDesktop.value) return
  scrollBack = window.scrollY
  mobileDetail.value = true
  nextTick(() => {
    detailBack.value?.focus({ preventScroll: true })
    detailBack.value?.closest('.sh-split-detail')?.scrollIntoView({ block: 'start', behavior: 'instant' })
  })
}

function backToAgents() {
  const list = detailBack.value?.closest('.sh-split')
  mobileDetail.value = false
  if (fromCalendar.value) {
    chartView.value = 'calendar'
    nextTick(() => {
      window.scrollTo({ top: scrollBack, behavior: 'instant' })
      report.value?.$el.querySelector('.hc-cell.is-selected')?.focus({ preventScroll: true })
    })
    return
  }
  nextTick(() => {
    const row = list?.querySelector(props.schedule ? '.hs-master .is-selected' : '.sh-agent-row[aria-pressed="true"]')
    window.scrollTo({ top: scrollBack, behavior: 'instant' })
    row?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
    row?.focus({ preventScroll: true })
  })
}

watch([() => selectedRow.value?.id, () => props.from, () => props.to], () => {
  editingDate.value = ''
  extraScan.value = null
  saveError.value = ''
  highlightedScan.value = ''
  sparkFocus.value = 0
  clearSparkTip()
  setScanMode(false)
  closeHeartTarget()
})

function setScanMode(all) {
  showAllScans.value = all
  if (scanTable.value) scanTable.value.scrollTop = 0
}

function scanRow(recordId) {
  return scanTable.value?.querySelector(`[data-scan-id="${CSS.escape(recordId)}"]`)
}

async function revealScan(point) {
  if (!changedScans.value.some(row => row.recordId === point.recordId)) showAllScans.value = true
  highlightedScan.value = point.recordId
  await nextTick()
  const row = scanRow(point.recordId)
  if (!row) return
  if (isDesktop.value) scrollToScan(row)
  else row.scrollIntoView({ block: 'nearest' })
  row.focus({ preventScroll: true })
}

function scrollToScan(row) {
  const bounds = scanTable.value.getBoundingClientRect()
  const rowBounds = row.getBoundingClientRect()
  if (rowBounds.top < bounds.top) scanTable.value.scrollTop += rowBounds.top - bounds.top - 6
  else if (rowBounds.bottom > bounds.bottom) scanTable.value.scrollTop += rowBounds.bottom - bounds.bottom + 6
}

function showRemainingScans() {
  const changed = new Set(changedScans.value.map(row => row.recordId))
  const firstHidden = reversedAgentHistory.value.find(row => !changed.has(row.recordId))
  if (firstHidden) revealScan(firstHidden)
}

function startEdit(pt) {
  editingDate.value = pt.recordId
  expectedCount.value = pt.holding
  editDraft.value = pt.holding
  saveError.value = ''
  nextTick(() => {
    const input = editInput.value[0]
    input?.focus({ preventScroll: isDesktop.value })
    if (isDesktop.value && input) scrollToScan(scanRow(pt.recordId))
    if (isPhone.value) input?.scrollIntoView({ block: 'center' })
  })
}

async function finishEdit(point, scrollTop = scanTable.value?.scrollTop) {
  editingDate.value = ''
  extraScan.value = null
  saveError.value = ''
  await nextTick()
  if (!scanTable.value) return
  scanTable.value.scrollTop = scrollTop
  const target = scanRow(point.recordId)?.querySelector('.sh-edit-scan') || scanTable.value
  target.focus({ preventScroll: true })
}

async function saveEdit(point, undo = false) {
  if (saving.value || !selectedRow.value) return
  const value = undo ? null : editDraft.value
  if (!undo && (!Number.isInteger(value) || value < 0 || value > 2147483647)) {
    saveError.value = '持有数须为 0 至 2,147,483,647 之间的整数。'
    return
  }
  if (!undo && value === expectedCount.value) {
    await finishEdit(point)
    return
  }
  const agentId = selectedRow.value.id
  const scrollTop = scanTable.value?.scrollTop
  correctedAgentId.value = agentId
  selectedAgentId.value = agentId
  saving.value = true
  saveError.value = ''
  try {
    await props.changeCount({
      recordId: point.recordId, agentId, value,
      expectedCount: undo ? point.holding : expectedCount.value
    })
    if (selectedRow.value?.id === agentId) await finishEdit(point, scrollTop)
  } catch (error) {
    saveError.value = error?.message || (undo ? '撤销失败，请重试' : '保存失败，请重试')
  } finally {
    saving.value = false
  }
}
</script>

<style>
.hc-line { position: absolute; inset: 0 0 auto; width: 100%; height: 48px; overflow: visible; pointer-events: none; }
.hc-line path { fill: none; stroke: var(--tea); stroke-width: 2; stroke-linecap: round; vector-effect: non-scaling-stroke; }
.hc-line path.is-added { stroke-dasharray: 1 5; }
.hc-grid { stroke: var(--line); stroke-dasharray: 3 3; vector-effect: non-scaling-stroke; }
.hc-tick { position: absolute; right: calc(100% + 6px); transform: translateY(-50%); color: var(--ink-60); font-size: 11px; line-height: 1; }
.hc-dot { position: absolute; left: 50%; z-index: 1; width: 6px; height: 6px; margin: -3px 0 0 -3px; border-radius: 50%; background: var(--tea); pointer-events: none; }
.hc-dot.is-added { width: 9px; height: 9px; margin: -4.5px 0 0 -4.5px; border: 2px solid var(--tea); background: var(--surface); }
.sh-rhythm-legend .hc-line-key { display: inline-block; width: 12px; height: 2px; margin-right: 1px; vertical-align: 3px; background: var(--tea); }
.sh-heart-report .hc-layout { margin-top: 8px; gap: 10px; }
.hc-layout > * { min-width: 0; }
@media (max-width: 767px) {
  .hc-trend-head { padding-bottom: 4px; }
  .sh-rhythm-card .sh-rhythm-legend { flex: 1 1 calc(100% - 190px); }
  .sh-rhythm-card .sh-rhythm-stage { margin-inline: 46px 10px; }
}
.hc-layout > .sh-kpi-strip { margin-top: 0; }
@media not all and (max-width: 1199px) {
  .sh-heart-report.sh-stats-report > .hc-layout { grid-template: 'kpi calendar' auto 'day calendar' minmax(0, 1fr) / 350px minmax(0, 1fr); }
  .hc-layout > .sh-kpi-strip { grid-area: kpi; grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .sh-heart-overview:not(.is-single-day), .hc-layout { --hc-top: 184px; }
  .sh-heart-overview:not(.is-single-day) { grid-auto-rows: minmax(var(--hc-top), auto); }
  .hc-layout > .sh-kpi-strip { min-height: var(--hc-top); padding-bottom: 0; }
  .hc-layout .hc-calendar > .sh-card-head { padding-block: 3px; }
  .sh-heart-overview:not(.is-single-day) .sh-kpi-cell, .hc-layout .sh-kpi-cell { justify-content: center; }
  .hc-calendar { grid-area: calendar; }
  .hc-day-panel { grid-area: day; }
}
.hp-eta { display: block; color: var(--ink-60); font-size: 10.5px; font-weight: 700; white-space: nowrap; }
@media not all and (max-width: 1199px) {
  .sh-heart-report .sh-split-detail:has(.hm-slot) { overflow-y: auto; }
  .sh-heart-report .sh-split-detail:has(.hm-slot) .sh-scan-table { min-height: 132px; }
}
/* 有没有「改目标」头部都一样高，处理完提示后下方不移位 */
.sh-heart-report .sh-heart-target { min-height: 24px; }
@media (max-width: 1199px) {
  .sh-heart-report .sh-split-detail,
  .sh-heart-report .sh-split-master .is-selected {
    scroll-margin-top: calc(var(--mobile-shell-follow-top, 72px) + 12px);
  }
}
@media (max-width: 767px) {
  .sh-heart-report .sh-split-detail .sh-card-head { position: relative; }
  .sh-heart-report .sh-split-detail .sh-card-head > .sh-btn-text { position: absolute; top: 12px; right: 10px; }
}
</style>
