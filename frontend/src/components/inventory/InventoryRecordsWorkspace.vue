<template>
  <div class="inventory-ledger" :class="{ 'is-snap-picking': snapPicking }" ref="workspace" @keydown.esc="onEscape">
    <!-- 顶部检索栏
         桌面顺序：1.对象 2.时段 3.日历按钮 4.类型下拉 5.搜索 6.「⋯」
         手机三行：1.对象+时段下拉+日历图标(+⋯) / 2.搜索+类型下拉 / 3.快捷chip横滑 -->
    <div class="sh-hist-toolbar">
      <div class="sh-hist-controls">
        <!-- 1. 对象 -->
        <div class="sh-seg sh-hc-entity" role="group" aria-label="记录对象">
          <button
            v-for="opt in OBJECTS"
            :key="opt.id"
            type="button"
            class="sh-seg-btn"
            :aria-pressed="typeFilter === opt.id" :class="{ 'is-active': typeFilter === opt.id }"
            @click="(typeFilter !== opt.id || exactItem) && afterEdit(() => setType(opt.id))"
          >
            {{ opt.label }}
          </button>
        </div>

        <!-- 2. 时段：桌面三按钮，手机下拉 -->
        <div class="sh-period-group sh-hc-period-desktop" role="group" aria-label="按时段筛选">
          <button
            v-for="p in DATE_SCOPES"
            :key="p.id"
            type="button"
            class="sh-period-chip"
            :class="{ 'is-active': dateScope === p.id }"
            @click="dateScope !== p.id && afterEdit(() => applyDateScope(p.id))"
          >
            {{ p.label }}
          </button>
        </div>

        <select
          class="sh-select sh-hc-period-mobile"
          aria-label="按时段筛选"
          :value="dateScope"
          @change="changeFilter($event, dateScope, applyDateScope)"
        >
          <option v-if="dateScope === 'jump' || dateScope === 'range'" :value="dateScope">{{ dateScope === 'jump' ? formatCnDate(jumpDate) : '统计时段' }}</option>
          <option v-for="p in DATE_SCOPES" :key="p.id" :value="p.id">{{ p.label }}</option>
        </select>

        <!-- 3. 日历按钮（迷你月历，可切月） -->
        <div class="sh-menu-wrap sh-hc-cal">
          <button
            type="button"
            class="sh-btn-icon sh-btn-icon-sm"
            :class="{ 'is-active': dateScope === 'jump' || calOpen }"
            aria-label="按日期筛选"
            :aria-expanded="calOpen"
            @click="calOpen = !calOpen; menuOpen = false"
          >
            <CalendarDays :size="15" />
          </button>
          <div v-if="calOpen" class="sh-cal-pop">
            <InventoryMiniCalendar
              mode="single"
              :selected-date="jumpDate"
              :active-dates="recordDateSet"
              @view-month="loadCalendarDates"
              @select-date="date => afterEdit(() => onPickCalendarDate(date))"
            />
          </div>
        </div>

        <!-- 4. 类型下拉 -->
        <select
          :value="kindFilter" @change="changeFilter($event, kindFilter, value => kindFilter = value)"
          class="sh-select sh-hc-kind"
          aria-label="记录类型"
        >
          <option v-for="k in HISTORY_KINDS" :key="k.id" :value="k.id">{{ k.label }}</option>
        </select>

        <!-- 5. 搜索（查全部记录） -->
        <div class="sh-search-box sh-hc-search">
          <Search :size="14" class="sh-muted" />
          <input
            class="field-unstyled"
            v-model.trim="searchText" maxlength="128"
            type="search"
            placeholder="搜道具 / 密探 / 来源"
            aria-label="搜索记录"
          />
          <button
            v-if="query"
            type="button"
            class="sh-btn-text"
            style="padding: 2px;"
            aria-label="清空搜索"
            @click="afterEdit(() => setQuery(''))"
          >
            <X :size="13" />
          </button>
        </div>

        <!-- 6. 「⋯」：导入本地报告、重新读取 -->
        <div class="sh-menu-wrap sh-hc-more">
          <button
            type="button"
            class="sh-btn-icon sh-btn-icon-sm"
            aria-label="更多操作"
            :aria-expanded="menuOpen"
            @click="menuOpen = !menuOpen; calOpen = false"
          >
            <Ellipsis :size="16" />
          </button>
          <div v-if="menuOpen" class="sh-popover">
            <button
              type="button"
              class="sh-popover-item"
              @click="menuOpen = false; $emit('open-report', $event.currentTarget)" :disabled="reportDisabled"
            >
              <FileUp :size="14" />
              <span>导入本地报告</span>
            </button>
            <button
              type="button"
              class="sh-popover-item"
              @click="menuOpen = false; afterEdit(reload)"
            >
              <RefreshCw :size="14" />
              <span>重新读取</span>
            </button>
          </div>
        </div>
      </div>

      <!-- 快捷追踪 chip：显示当前时段净变化，点击筛选列表，无前缀、无额外汇总条 -->
      <div class="sh-hist-quick" role="group" aria-label="快捷追踪">
        <button
          v-for="item in quickTraceList"
          :key="item.name"
          type="button"
          class="sh-pill-btn sh-quick-chip"
          :class="{ 'is-active': exactItem === item.id }"
          :aria-pressed="exactItem === item.id"
          @click="afterEdit(() => toggleQuickTrace(item))"
        >
          <span>{{ item.name }}</span>
          <b
            class="sh-num"
            :class="item.net > 0 ? 'sh-pos' : item.net < 0 ? 'sh-neg' : 'sh-muted'"
          >
            {{ item.net === 0 ? '0' : signed(item.net) }}
          </b>
        </button>
      </div>

      <!-- 从统计跳来或选定日期时的筛选 chip 行 -->
      <div v-if="hasActivePresetChips" class="sh-active-filters">
        <span v-if="jumpDate" class="sh-filter-chip">
          <span>{{ formatCnDate(jumpDate) }}</span>
          <button
            type="button"
            class="sh-filter-chip-x"
            aria-label="清除日期筛选"
            @click="afterEdit(clearJumpDate)"
          >
            <X :size="12" />
          </button>
        </span>

        <span v-if="sourceFilter != null" class="sh-filter-chip">
          <span>来源：{{ sourceLabel(sourceFilter) }}</span>
          <button
            type="button"
            class="sh-filter-chip-x"
            aria-label="清除来源筛选"
            @click="afterEdit(() => sourceFilter = null)"
          >
            <X :size="12" />
          </button>
        </span>

        <span v-if="dateScope === 'range'" class="sh-filter-chip">
          <span>{{ formatCnDate(fromDate) }} – {{ formatCnDate(toDate) }}</span>
          <button type="button" class="sh-filter-chip-x" aria-label="清除时段筛选" @click="afterEdit(clearJumpDate)"><X :size="12" /></button>
        </span>
      </div>
    </div>

    <!-- 同页左右分栏：左 按天分组记录流，右 详情/盘点差异板 -->
    <div class="sh-split" :class="{ 'is-mobile-detail': mobileDetail }">
      <section class="sh-card sh-split-master" style="overflow: hidden;">
        <div v-if="error" class="sh-card-body" role="alert">
          {{ error }} <button type="button" class="sh-btn-text" @click="reload">重新读取</button>
        </div>
        <div v-if="loading && !groupedRecords.length" class="sh-card-body" role="status">正在读取记录…</div>
        <div v-else-if="!error && !groupedRecords.length" class="sh-muted" style="padding: 32px 16px; text-align: center;">
          <p style="margin-bottom: 10px;">没有符合条件的记录</p>
          <button
            v-if="jumpDate || sourceFilter != null || query || kindFilter !== 'all' || typeFilter || dateScope !== 'all'"
            type="button"
            class="sh-btn-ghost"
            @click="afterEdit(resetAllFilters)"
          >
            清除筛选
          </button>
        </div>

        <template v-for="group in groupedRecords" :key="group.date">
          <div class="sh-date-group-head">
            <span class="sh-segments"><span>{{ group.dateLabel }}</span><span>{{ group.dow }}</span></span>
            <span v-if="group.topChanges.length" class="sh-day-head-sum sh-num sh-segments">
              <template v-for="s in group.topChanges" :key="s.id">
                <span class="sh-no-wrap">
                  <span :title="s.spent ? s.name + '（消耗）' : s.name">{{ s.name }}</span>
                  <b :class="s.v > 0 ? 'sh-pos' : 'sh-neg'">{{ signed(s.v) }}</b>
                </span>
              </template>
            </span>
            <span v-else-if="group.snapshotChangedTotal > 0" class="sh-day-head-sum sh-num">
              盘点 {{ group.snapshotChangedTotal }} 项变动
            </span>
            <span v-else class="sh-day-head-sum sh-num">
              {{ group.items.length }} 条
            </span>
          </div>

          <div
            v-for="rec in group.items"
            :key="rec.id"
            class="sh-rec-item"
            :class="{
              'is-selected': selectedId === rec.id,
              'is-deleted': deletedSet.has(rec.id),
              'is-undone': rec.undone
            }"
            @click="selectRecord(rec.id)"
          >
            <div class="sh-rec-head">
              <button type="button" class="sh-rec-select" :data-record-id="rec.id"
                :aria-label="`查看 ${rec.dateLabel} ${rec.time} ${rec.title} ${rec.source}`"
                :aria-pressed="selectedId === rec.id" @click.stop="selectRecord(rec.id)" />
              <div class="sh-rec-meta">
                <span class="sh-num sh-muted" style="font-size: 11.5px;">{{ rec.time }}</span>
                <span class="sh-kind-badge" :class="kindLabelColor(rec.kind)">{{ rec.title }}</span>
                <span class="sh-rec-source">{{ rec.source }}</span>
              </div>

              <div class="sh-rec-status" @click.stop>
                <span v-if="rec.undone && !deletedSet.has(rec.id)" class="sh-mini-tag">已撤销</span>
                <button
                  v-if="deletedSet.has(rec.id)" :disabled="!!busyId || mutationDisabled"
                  type="button"
                  class="sh-btn-ghost sh-inline-undo"
                  @click="afterEdit(() => undoDelete(rec))"
                >
                  <RotateCcw :size="12" />
                  <span>撤销删除</span>
                </button>
              </div>
            </div>

            <!-- 已删除：原位显示提示 -->
            <div v-if="deletedSet.has(rec.id)" class="sh-rec-deleted-note">
              <Check :size="13" />
              <span>已删除，库存已重新计算</span>
            </div>

            <!-- 盘点 / 导入行：N 位密探 / N 种道具 · M 项有变化 -->
            <div v-else-if="rec.snapshot" class="sh-rec-snap-line sh-num">
              <span class="sh-segments"><span>{{ rec.snapshot.total }} {{ rec.agent ? '位密探' : '种道具' }}</span>
                <span v-if="snapCache[rec.id].unknownCount < rec.snapshot.total"><b>{{ snapCache[rec.id].changedItems.length }}</b> 项有变化</span>
              </span>
            </div>

            <!-- 普通变动行：最多 3 个带图标的变动 chip，超出写「等 N 项」 -->
            <div v-else-if="rec.lines" class="sh-rec-chips">
              <span
                v-for="{ line: ln } in rec.displayLines.slice(0, 3)"
                :key="ln[0]"
                class="sh-line-chip"
              >
                <img
                  v-if="rec.agent && !failedIcons.has(ln[0])"
                  class="xinzhi-icon"
                  :src="xinzhiIconUrl(ln[0])"
                  :data-rarity="xinzhiRarity(ln[0], AGENT_MAP[ln[0]]?.q)"
                  alt=""
                  @load="onXinzhiLoad"
                  @error="onXinzhiError($event, ln[0])"
                />
                <span v-else-if="rec.agent" class="sh-line-chip-letter">{{ ln[1].slice(0, 1) }}</span>
                <img v-else :src="icon(ln[0])" @load="showItemIcon" @error="hideFailedItemIcon" alt="" />
                <span>{{ ln[1] }}</span>
                <b class="sh-num" :class="ln[2] > 0 ? 'sh-pos' : 'sh-neg'">
                  {{ signed(ln[2]) }}
                </b>
              </span>
              <span v-if="rec.lines.length > 3" class="sh-muted sh-more-count">
                等 {{ rec.lines.length }} 项
              </span>
            </div>
          </div>
        </template>

        <!-- 列表底部：「已显示 30 / 48 · 加载更多」 -->
        <div v-if="raw.length > 0" class="sh-list-footer sh-num">
          <span class="sh-muted">已显示 {{ raw.length }}<template v-if="total != null"> / {{ total }}</template></span>
          <template v-if="nextCursor">
            <span class="sh-muted">·</span>
            <button type="button" class="sh-btn-text" @click="loadPage(false)" :disabled="loading">
              {{ loading ? '正在读取…' : '加载更多' }}
            </button>
          </template>
        </div>
      </section>

      <!-- 右侧同页详情面板 -->
      <section
        v-if="selectedRecord"
        class="sh-card sh-split-detail sh-split-sticky"
        :class="{ 'is-deleted': deletedSet.has(selectedRecord.id) }"
        style="overflow: hidden;"
      >
        <button
          type="button"
          class="sh-mobile-back"
          @click="backToList" ref="backButton"
        >
          <ArrowLeft :size="15" />
          <span>返回列表</span>
        </button>

        <div class="sh-card-head">
          <div style="min-width: 0;">
            <div style="display: flex; align-items: center; gap: 6px; flex-wrap: wrap;">
              <span class="sh-kind-badge" :class="kindLabelColor(selectedRecord.kind)">
                {{ selectedRecord.title }}
              </span>
              <span v-if="selectedRecord.undone && !deletedSet.has(selectedRecord.id)" class="sh-mini-tag">
                已撤销
              </span>
            </div>
            <div class="sh-num sh-muted sh-segments" style="font-size: 12px; margin-top: 5px;">
              <span>{{ selectedRecord.dateLabel }} {{ selectedRecord.dow }} {{ selectedRecord.time }}</span>
              <span>{{ selectedRecord.source }}</span>
            </div>
          </div>

          <div class="sh-detail-actions" :class="{ 'sh-count-actions': canEditCounts }">
            <template v-if="deletedSet.has(selectedRecord.id)">
              <span class="sh-deleted-inline-note">
                <Check :size="14" />
                <span>已删除，库存已重新计算</span>
              </span>
              <button
                type="button"
                class="sh-btn-ghost"
                @click="undoDelete(selectedRecord)" :disabled="!!busyId || mutationDisabled"
              >
                <RotateCcw :size="13" />
                <span>撤销删除</span>
              </button>
            </template>
            <template v-else-if="countEdit">
              <button type="button" class="sh-btn-ghost" :disabled="!!busyId" @click="leaveCountEdit(true)">取消</button>
              <button type="button" class="sh-btn-primary" :class="{ 'is-busy': !!busyId }" :aria-busy="!!busyId"
                :disabled="!canSaveCounts" @click="saveCounts">
                <span class="btn-label">保存</span><Loader2 v-if="busyId" class="btn-spinner" :size="14" aria-hidden="true" />
              </button>
            </template>
            <template v-else>
              <OperatorUpgradeUndo v-if="selectedRecord.undoable"
                :account-id="accountId" :transaction-id="selectedRecord.transaction"
                :disabled="!!busyId || mutationDisabled" @undone="reload(); $emit('upgrade-undone')" />
              <button v-if="snapCandidates.length" ref="snapPickTrigger" type="button" class="sh-btn-ghost"
                :disabled="!!busyId || mutationDisabled || backfillDisabled || snapReadPending || !!snapReadError"
                :aria-pressed="snapPicking" @click="snapPicking ? exitSnapPicking(true) : startSnapPicking()">
                补记来源
              </button>
              <button v-if="canEditCounts" ref="editTrigger" type="button" class="sh-btn-ghost"
                :disabled="!!busyId || mutationDisabled" @click="startCountEdit">改数量</button>
              <button
                v-if="selectedRecord.deletable"
                type="button"
                class="sh-btn-danger-ghost"
                @click="softDelete(selectedRecord)" :disabled="!!busyId || mutationDisabled"
              >
                <Trash2 :size="13" />
                <span>删除</span>
              </button>
              <button
                v-if="selectedRecord.undone && selectedRecord.pairId"
                type="button"
                class="sh-btn-text"
                @click="jumpToPair(selectedRecord.pairId)"
              >
                <span>看撤销返还</span>
                <ArrowRight :size="13" />
              </button>
            </template>
          </div>
        </div>

        <!-- 详情主体（删除后原位变淡） -->
        <div class="sh-detail-body">
          <p v-if="actionError || pairError" class="sh-card-body" role="alert">{{ actionError || pairError }}</p>
          <p v-if="selectedRecord.kind === 'mail' && deletedSet.has(selectedRecord.id)" class="sh-card-body">邮件储备不会退回，可在清单调整储备。</p>
          <p v-if="selectedRecord.transaction?.startsWith('reset_')" class="sh-card-body">请在该密探的重置记录中整笔撤销。</p>
          <p v-if="selectedRecord.kind === 'spend' && selectedRecord.original.record_type === 'consumption_delta' && !selectedRecord.transaction"
            class="sh-card-body">缺少升级交易记录，无法撤销。</p>
          <!-- 详情分支 A：盘点 / 导入快照 -->
          <template v-if="selectedSnapshot">
            <div class="sh-snap-toolbar">
              <div class="sh-num sh-snap-counts sh-segments">
                <span class="sh-pos">增加 {{ selectedSnapshot.addedCount }}</span>
                <span :class="selectedSnapshot.reducedCount ? 'sh-neg' : 'sh-muted'">
                  减少 {{ selectedSnapshot.reducedCount }}
                </span>
                <span class="sh-muted">未变 {{ selectedSnapshot.unchangedCount }}</span>
                <span v-if="selectedSnapshot.unknownCount" class="sh-muted">{{ selectedSnapshot.unknownCount }} 项无上次值</span>
                <button v-if="snapshotWindow" type="button" class="sh-tip-btn sh-snap-info"
                  :class="{ 'sh-neg': snapReadError }" :popovertarget="snapInfoId"
                  :aria-label="snapReadError ? '已记流水读取失败，查看说明并重试' : '查看已记和差额说明'"
                  @click="positionSnapInfo">
                  <CircleAlert v-if="snapReadError" :size="15" aria-hidden="true" />
                  <Info v-else :size="15" aria-hidden="true" />
                </button>
                <div v-if="snapshotWindow" :key="snapshotWindowKey" :id="snapInfoId" popover="auto" class="sh-tip-box sh-item-float" :style="snapInfoStyle">
                  <p>「已记」是两次盘点之间的获得减去消耗；「差」是这次盘点的变化减去已记数量。</p>
                  <p>仅支持补记正差额的获得来源。</p>
                  <p v-if="snapReadPending" role="status">正在读取已记流水…</p>
                  <p v-if="snapReadError" role="alert">{{ snapReadError }} <button type="button" class="sh-btn-text" @click="loadSnapshotNet">重试</button></p>
                </div>
              </div>

              <div class="sh-snap-tools" :class="{ 'has-snap-window': snapshotWindow }">
                <div class="sh-snap-controls" :class="{ 'is-covered': snapPicking }" :inert="snapPicking">
                  <div class="sh-seg" role="group" aria-label="盘点项筛选">
                    <button
                      type="button"
                      class="sh-seg-btn"
                      :class="{ 'is-active': snapFilter === 'changed' }"
                      :aria-pressed="snapFilter === 'changed'"
                      @click="snapFilter = 'changed'"
                    >
                      仅看变动 <span class="sh-seg-count">{{ selectedSnapshot.changedItems.length }}</span>
                    </button>
                    <button v-if="snapCoveredCount" type="button"
                      class="sh-seg-btn" :class="{ 'is-active': snapFilter === 'unrecorded' }"
                      :aria-pressed="snapFilter === 'unrecorded'" @click="snapFilter = 'unrecorded'">
                      未记全 <span class="sh-seg-count">{{ snapUnrecordedItems.length }}</span>
                    </button>
                    <button
                      type="button"
                      class="sh-seg-btn"
                      :class="{ 'is-active': snapFilter === 'all' }"
                      :aria-pressed="snapFilter === 'all'"
                      @click="snapFilter = 'all'"
                    >
                      全部 <span class="sh-seg-count">{{ selectedSnapshot.items.length }}</span>
                    </button>
                  </div>

                  <div class="sh-search-box sh-snap-search">
                    <Search :size="13" class="sh-muted" />
                    <input class="field-unstyled" v-model.trim="snapQuery" type="search" placeholder="筛本次盘点项…" aria-label="筛本次盘点项" />
                  </div>
                </div>
                <div v-if="snapPicking" class="sh-snap-pick-bar" role="group" aria-label="补记来源">
                  <span class="sh-snap-pick-count sh-num" role="status">已选 {{ snapSelection.length }} 项</span>
                  <button ref="snapSelectAllButton" type="button" class="sh-btn-text"
                    :disabled="snapReadPending || !!snapReadError || !snapCandidates.length || snapSelection.length === snapCandidates.length"
                    @click="snapSelected = new Set(snapCandidates.map(item => item.id))">全选正差额（{{ snapCandidates.length }}）</button>
                  <button type="button" class="sh-btn-text" :disabled="!snapSelection.length" @click="snapSelected = new Set()">清空</button>
                  <button type="button" class="sh-btn-icon sh-btn-icon-sm sh-snap-pick-exit" aria-label="退出点选" @click="exitSnapPicking(true)"><X :size="16" aria-hidden="true" /></button>
                  <button type="button" class="sh-btn-primary sh-snap-pick-next"
                    :aria-disabled="!canSubmitSnapSelection" @click="openSnapBackfill($event.currentTarget)">去记一笔（{{ snapSelection.length }}）</button>
                </div>
              </div>
            </div>

            <div class="sh-snap-grid" :aria-busy="snapReadPending || undefined">
              <div
                v-for="item in filteredSnapItems"
                :key="item.id"
                class="sh-snap-cell"
                :class="{
                  'is-changed': item.changed && !item.covered,
                  'is-same': !item.changed,
                  'is-snap-muted': item.covered || snapPicking && !item.selectable,
                  'is-snap-selected': snapPicking && item.selectable && snapSelected.has(item.id)
                }"
              >
                <div style="display: flex; align-items: center; gap: 6px; min-width: 0;">
                  <span
                    v-if="selectedRecord.agent"
                    class="sh-ava is-sm"
                    :data-rarity="xinzhiRarity(item.id, AGENT_MAP[item.id]?.q)"
                  >
                    <img
                      v-if="!failedIcons.has(item.id)"
                      class="xinzhi-icon"
                      :src="xinzhiIconUrl(item.id)"
                      :data-rarity="xinzhiRarity(item.id, AGENT_MAP[item.id]?.q)"
                      :alt="item.name"
                      @load="onXinzhiLoad"
                      @error="onXinzhiError($event, item.id)"
                    />
                    <span v-else class="sh-ava-letter">{{ item.name.slice(0, 1) }}</span>
                  </span>
                  <img
                    v-else
                    :src="icon(item.id)" @load="showItemIcon" @error="hideFailedItemIcon"
                    :alt="item.name"
                    class="sh-item-icon"
                    style="width: 22px; height: 22px;"
                  />
                  <span style="font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">
                    {{ item.name }}
                  </span>
                </div>

                <div class="sh-num" style="text-align: right; white-space: nowrap;">
                  <template v-if="item.prev != null">
                    <span class="sh-muted" style="font-size: 11px;">{{ fmt(item.prev) }} → </span>
                    <strong style="margin-right: 5px;">{{ fmt(item.curr) }}</strong>
                    <b :class="item.delta > 0 ? 'sh-pos' : item.delta < 0 ? 'sh-neg' : 'sh-muted'">{{ signed(item.delta) }}</b>
                  </template>
                  <template v-else>
                    <span class="sh-muted">{{ fmt(item.curr) }}</span>
                  </template>
                </div>
                <span v-if="item.recorded" class="sh-snap-recorded sh-num"
                  :title="item.covered ? '已记全' : `已记 ${signed(item.recorded)} · 差 ${signed(item.remaining)}`">
                  <span v-if="item.covered" class="sh-muted"><Check :size="12" aria-hidden="true" /> 已记全</span>
                  <template v-else>已记 {{ signed(item.recorded) }} · <b :class="item.remaining > 0 ? 'sh-pos' : 'sh-neg'">差 {{ signed(item.remaining) }}</b></template>
                </span>
                <button type="button" class="sh-btn-text sh-snap-trace" :class="{ 'is-covered': snapPicking }" @click="traceItem(item.id, item.name)">只看此项</button>
                <template v-if="snapPicking && item.selectable">
                  <span class="sh-snap-pick-mark" aria-hidden="true"><Check v-if="snapSelected.has(item.id)" :size="13" /></span>
                  <button type="button" class="sh-snap-pick-cell" :aria-pressed="snapSelected.has(item.id)"
                    :aria-label="`${item.name}，差 ${signed(item.remaining)}`"
                    :disabled="snapReadPending || !!snapReadError" @click="toggleSnapSelection(item.id)" />
                </template>
              </div>

              <div
                v-if="!filteredSnapItems.length"
                class="sh-muted"
                style="grid-column: 1 / -1; padding: 20px; text-align: center;"
              >
                {{ snapQuery ? '没有匹配的项目' : snapFilter === 'changed' ? '暂无可确认的变动' : snapFilter === 'unrecorded' ? '没有未记全的变动' : '没有匹配的项目' }}
              </div>
            </div>
          </template>

          <!-- 详情分支 B：普通变动记录 -->
          <template v-else-if="selectedRecord.lines">
            <div class="sh-history-lines">
              <div
                v-for="{ line: ln, index } in selectedRecord.displayLines"
                :key="ln[0]"
                class="sh-day-rec-row sh-history-line"
                :class="{ 'is-editable': canEditCounts, 'is-editing': countEdit }"
              >
                <div style="display: flex; align-items: center; gap: 9px; min-width: 0;">
                  <span
                    v-if="selectedRecord.agent"
                    class="sh-ava is-sm"
                    :data-rarity="xinzhiRarity(ln[0], AGENT_MAP[ln[0]]?.q)"
                  >
                    <img
                      v-if="!failedIcons.has(ln[0])"
                      class="xinzhi-icon"
                      :src="xinzhiIconUrl(ln[0])"
                      :data-rarity="xinzhiRarity(ln[0], AGENT_MAP[ln[0]]?.q)"
                      :alt="ln[1]"
                      @load="onXinzhiLoad"
                      @error="onXinzhiError($event, ln[0])"
                    />
                    <span v-else class="sh-ava-letter">{{ ln[1].slice(0, 1) }}</span>
                  </span>
                  <img v-else :src="icon(ln[0])" @load="showItemIcon" @error="hideFailedItemIcon" :alt="ln[1]" class="sh-item-icon" />
                  <span class="sh-history-label">
                    <strong class="sh-history-name" :title="ln[1]">{{ ln[1] }}</strong>
                    <span v-if="countErrors[index]" :id="countErrorId + index" class="field-error" role="alert">
                      {{ countErrors[index] }}
                    </span>
                  </span>
                </div>

                <div class="sh-history-values">
                  <small v-if="selectedRecord.original.entries[index].original_count != null" class="sh-num sh-muted">
                    原 {{ signed(selectedRecord.original.entries[index].original_count) }}
                  </small>
                  <strong
                    class="sh-num sh-history-count"
                    :class="ln[2] > 0 ? 'sh-pos' : 'sh-neg'"
                  >
                    {{ signed(ln[2]) }}
                  </strong>
                  <button
                    type="button"
                    class="sh-btn-text"
                    @click="traceItem(ln[0], ln[1])"
                  >
                    只看此项
                  </button>
                </div>
                <fieldset v-if="countEdit" class="sh-count-field" :disabled="!!busyId || mutationDisabled">
                  <OperatorStepper v-model="countEdit.values[index]" :min="1" :max="MAX_COUNT" :label="ln[1] + '数量'">
                    <input v-model="countEdit.values[index]" class="field-unstyled" type="text" inputmode="numeric"
                      :aria-label="ln[1] + '数量'" :aria-invalid="!!countErrors[index]"
                      :aria-describedby="countErrors[index] ? countErrorId + index : undefined"
                      @focus="$event.target.select()" />
                  </OperatorStepper>
                </fieldset>
              </div>

              <!-- 若当前查看的是「撤销返还」，提供回到原升级记录的跳转 -->
              <div
                v-if="selectedRecord.kind === 'restore' && selectedRecord.pairId"
                class="sh-paired-row"
              >

                <button
                  type="button"
                  class="sh-btn-text"
                  @click="jumpToPair(selectedRecord.pairId)"
                >
                  <span>看原记录</span>
                  <ArrowRight :size="13" />
                </button>
              </div>
            </div>
          </template>
          <details class="sh-record-info">
            <summary>记录信息</summary>
            <dl>
              <dt>编号</dt><dd>{{ selectedRecord.id }}</dd>
              <template v-if="selectedRecord.original.staminaCost != null">
                <dt>体力</dt><dd>{{ selectedRecord.original.staminaCost }}</dd>
              </template>
              <template v-if="selectedRecord.original.stock_effect !== 'applied'">
                <dt>库存状态</dt><dd>{{ selectedRecord.original.stock_effect === 'history_only' ? '仅历史' : '已归档' }}</dd>
              </template>
            </dl>
          </details>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { ArrowLeft, ArrowRight, CalendarDays, Check, CircleAlert, Ellipsis, FileUp, Info, Loader2, RefreshCw, RotateCcw, Search, Trash2, X } from '@lucide/vue'
import { listRecords } from '../../api/inventory.js'
import { xinzhiIconUrl } from '../../store/operatorCatalog.js'
import { localDayKey } from '../../data/inventory/acquiredStats.js'
import { REWARD_CHANNELS } from '../../data/inventory/rewardChannels.js'
import { hideFailedItemIcon, showItemIcon, useItemCatalog } from '../../store/itemCatalog.js'
import { addCalendarDays, businessDate, businessDayStartIso, nextBusinessDayStartIso } from '../../utils/businessDay.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { useUnsavedChanges } from '../../utils/useUnsavedChanges.js'
import OperatorStepper from '../operator/editor/OperatorStepper.vue'
import OperatorUpgradeUndo from '../operator/OperatorUpgradeUndo.vue'
import InventoryMiniCalendar from './InventoryMiniCalendar.vue'
import { AGENT_MAP, addSnapshotFlow, fmt, formatCnDate, icon, kindLabelColor, ledgerOpeningAt, orderStockRecords, parseSnapshot,
  recordRow, signed, sourceLabel, stockPeriod, useXinzhiIcon } from './inventoryLedger.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'

const OBJECTS = [{ id: '', label: '全部' }, { id: 'item', label: '道具' }, { id: 'agent', label: '心纸' }]
const DATE_SCOPES = [{ id: 'all', label: '全部时段' }, { id: '7d', label: '近7日' }, { id: '30d', label: '近30日' }]
const HISTORY_KINDS = [
  { id: 'all', label: '全部类型' }, { id: 'gain', label: '获得' }, { id: 'use', label: '使用与兑换' },
  { id: 'grow', label: '养成与撤销' }, { id: 'count', label: '盘点与导入' }
]
const QUICK_TRACE_ITEMS = [
  { id: 'baijinbi', name: '白金币' }, { id: 'zhuyu', name: '茱萸' },
  { id: 'fuchuan', name: '符传' }, { id: 'tianjifuchuan', name: '天机符传' }
]
const props = defineProps({
  accountId: { type: String, required: true },
  userId: { type: String, required: true },
  active: Boolean,
  busyId: String,
  actionError: String,
  reportDisabled: Boolean,
  backfillDisabled: Boolean,
  mutationDisabled: Boolean,
  deleted: { type: Array, required: true }
})
const emit = defineEmits(['delete', 'restore', 'save-counts', 'clear-error', 'open-report', 'upgrade-undone', 'backfill'])
const { items, catalogSnapshot } = useItemCatalog()
const { isPhone } = useViewportTier()
const { failed: failedIcons, onXinzhiLoad, onXinzhiError } = useXinzhiIcon()
const workspace = ref(null)
const backButton = ref(null)
const mobileDetail = ref(false)
const raw = ref([])
const nextCursor = ref(null)
const total = ref(null)
const loading = ref(false)
const error = ref('')
const typeFilter = ref('')
const kindFilter = ref('all')
const dateScope = ref('all')
const jumpDate = ref('')
const fromDate = ref('')
const toDate = ref('')
const query = ref('')
const exactItem = ref('')
const sourceFilter = ref(null)
const appliedKey = ref('')
const selectedId = ref('')
const pinnedRecord = ref(null)
const pairError = ref('')
const calOpen = ref(false)
const menuOpen = ref(false)
const snapFilter = ref('changed')
const snapQuery = ref('')
const snapPicking = ref(false)
const snapSelected = ref(new Set())
const snapVisibleIds = ref([])
const snapPickTrigger = ref(null)
const snapSelectAllButton = ref(null)
const snapInfoId = 'inventory-snap-info-' + useId()
const snapInfoStyle = ref({})
const snapNet = ref(null)
const snapReadPending = ref(false)
const snapReadError = ref('')
const recordDateSet = ref(null)
const quickNet = ref({})
const boundarySummary = ref(null)
let loadSeq = 0
let summarySeq = 0
let calSeq = 0
let pairSeq = 0
let boundarySeq = 0
let snapSeq = 0
let timer

const dates = computed(() => ({
  from: fromDate.value ? businessDayStartIso(fromDate.value) : undefined,
  to: toDate.value ? nextBusinessDayStartIso(toDate.value) : undefined
}))
const searchItems = computed(() => {
  const q = query.value.toLowerCase()
  if (!q || exactItem.value) return []
  const catalog = [
    ...(typeFilter.value === 'agent' ? [] : items.value),
    ...(typeFilter.value === 'item' ? [] : [...Object.values(AGENT_MAP), ...(catalogSnapshot.value?.entities || []).filter(row => row.entity_type === 'agent')])
  ]
  return [...new Set(catalog.filter(row => [row.id, row.name, ...(row.aliases || [])]
    .some(value => value?.toLowerCase().includes(q))).map(row => row.id))]
})
const filters = computed(() => ({
  accountId: props.accountId, ...dates.value, entityType: typeFilter.value || undefined,
  item: exactItem.value || searchItems.value, kind: kindFilter.value === 'all' ? undefined : kindFilter.value,
  source: sourceFilter.value ?? undefined,
  searchSource: !exactItem.value && query.value ? (REWARD_CHANNELS.find(channel => channel.label === query.value)?.id || query.value) : undefined
}))
const filterKey = computed(() => JSON.stringify(filters.value))
const hasActivePresetChips = computed(() => jumpDate.value || sourceFilter.value != null || dateScope.value === 'range')
const deletedSet = computed(() => new Set(props.deleted.map(row => row.recordId)))

function heartPaperPriority(id) {
  return -(Number(xinzhiRarity(id, AGENT_MAP[id]?.q)) || 0)
}

function historyItemPriority(row, id) {
  if (row.agent) return heartPaperPriority(id)
  if (!row.channel.includes('洛阳')) return 0
  return id === 'baijinbi' ? -2 : id === 'zhuyu' ? -1 : 0
}

function historyRecordRow(record) {
  const row = recordRow(record)
  // 编辑数量及原始数量都按原记录索引读取，只有展示顺序变化。
  const displayLines = row.lines?.map((line, index) => ({ line, index, priority: historyItemPriority(row, line[0]) }))
    .sort((a, b) => a.priority - b.priority)
  return { ...row, displayLines }
}

const rows = computed(() => {
  const present = new Set(raw.value.map(record => record.record_id))
  const tombstones = props.deleted.filter(row => row.filterKey === appliedKey.value && !present.has(row.recordId))
  return [...raw.value, ...tombstones.map(row => row.record)].sort((a, b) =>
    Date.parse(b.effective_at) - Date.parse(a.effective_at) || (a.record_id < b.record_id ? 1 : -1)
  ).map(historyRecordRow)
})
const snapCache = computed(() => Object.fromEntries(rows.value.filter(row => row.snapshot)
  .map(row => [row.id, parseSnapshot(row)])))
const MAX_COUNT = 2147483647
const countErrorId = 'history-count-' + useId() + '-'
const editTrigger = ref(null)
const countEdit = ref(null)
const selectedRecord = computed(() => countEdit.value?.record || rows.value.find(row => row.id === selectedId.value)
  || pinnedRecord.value || rows.value[0] || null)
const selectedSnapshot = computed(() => selectedRecord.value?.snapshot ? parseSnapshot(selectedRecord.value) : null)
const snapshotWindow = computed(() => {
  const record = selectedRecord.value
  if (!props.active || !record?.agent || !record.snapshot || deletedSet.value.has(record.id)) return null
  const { previous_snapshot_at: previousAt, effective_at: effectiveAt } = record.original
  const start = Date.parse(previousAt), end = Date.parse(effectiveAt)
  if (!(start < end)) return null
  return { key: JSON.stringify([props.userId, props.accountId, record.id, previousAt, effectiveAt]), previousAt, effectiveAt, start, end }
})
const snapshotWindowKey = computed(() => snapshotWindow.value?.key)
const snapItems = computed(() => {
  const net = snapNet.value?.key === snapshotWindowKey.value ? snapNet.value?.net : null
  return (selectedSnapshot.value?.items || []).map(item => {
    const recorded = item.prev == null || !net ? 0 : net.get(item.id) ?? 0
    const remaining = item.prev == null || !net ? null : item.delta - recorded
    return { ...item, recorded, remaining, covered: recorded !== 0 && remaining === 0, selectable: item.changed && remaining > 0 }
  })
})
const snapItemById = computed(() => new Map(snapItems.value.map(item => [item.id, item])))
const snapChangedItems = computed(() => (selectedSnapshot.value?.changedItems || []).map(item => snapItemById.value.get(item.id)))
const snapUnrecordedItems = computed(() => snapChangedItems.value.filter(item => !item.covered))
const snapCoveredCount = computed(() => snapItems.value.filter(item => item.covered).length)
const snapCandidates = computed(() => snapChangedItems.value.filter(item => item.selectable))
const snapSelection = computed(() => snapCandidates.value.filter(item => snapSelected.value.has(item.id)))
const canSubmitSnapSelection = computed(() => snapSelection.value.length && !snapReadPending.value &&
  !snapReadError.value && !props.mutationDisabled && !props.backfillDisabled && !props.busyId)
const filteredSnapItems = computed(() => {
  if (snapPicking.value) return snapVisibleIds.value.map(id => snapItemById.value.get(id)).filter(Boolean)
  const list = snapFilter.value === 'changed' ? snapChangedItems.value
    : snapFilter.value === 'unrecorded' ? snapUnrecordedItems.value : snapItems.value
  const q = snapQuery.value.toLowerCase()
  return list.filter(item => item.name.toLowerCase().includes(q))
    .sort((a, b) => historyItemPriority(selectedRecord.value, a.id) - historyItemPriority(selectedRecord.value, b.id))
})
const quickTraceList = computed(() => QUICK_TRACE_ITEMS.map(item => ({ ...item, net: quickNet.value[item.id] })))
const readOptions = () => ({ fresh: true, expectedUserId: props.userId })

const canEditCounts = computed(() => {
  const row = selectedRecord.value
  return row?.original.record_type === 'reward_delta' && row.deletable && row.kind !== 'mail' && !deletedSet.value.has(row.id)
})
const countErrors = computed(() => countEdit.value?.values.map(value => {
  if (!/^-?\d+$/.test(value)) return '请填整数'
  if (Number(value) < 1) return '至少填 1'
  return Number(value) > MAX_COUNT ? '数量太大' : ''
}) ?? [])
const countChanges = computed(() => {
  const edit = countEdit.value
  if (!edit) return []
  return edit.record.original.entries.flatMap(({ id, count }, index) => {
    const value = edit.values[index]
    return !countErrors.value[index] && Number(value) === count ? [] : [{ id, count: Number(value), expected_count: count }]
  })
})
const countsDirty = computed(() => countChanges.value.length > 0)
const confirmDiscardCounts = useUnsavedChanges(countsDirty, '获得数量')
const canSaveCounts = computed(() => countsDirty.value && !props.busyId && !props.mutationDisabled &&
  !countErrors.value.some(Boolean))

function startCountEdit() {
  if (!canEditCounts.value || props.busyId || props.mutationDisabled) return
  emit('clear-error')
  pairSeq++
  pairError.value = ''
  const record = selectedRecord.value
  selectedId.value = record.id
  mobileDetail.value = true
  countEdit.value = { record, values: record.lines.map(line => String(line[2])) }
  nextTick(() => workspace.value?.querySelector('.sh-count-field input')?.focus({ preventScroll: true }))
}
function finishCountEdit(focus) {
  countEdit.value = null
  emit('clear-error')
  if (focus) nextTick(() => editTrigger.value?.focus({ preventScroll: true }))
}
async function leaveCountEdit(focus = false) {
  if (!countEdit.value) return true
  if (props.busyId || !(await confirmDiscardCounts())) return false
  finishCountEdit(focus)
  return true
}
function onEscape(event) {
  if (countEdit.value) event.preventDefault()
  if (!calOpen.value && !menuOpen.value) void leaveCountEdit(true)
  calOpen.value = menuOpen.value = false
}
async function afterEdit(action) {
  if (!countEdit.value || await leaveCountEdit()) action()
}
const pendingQuery = ref(null)
const searchText = computed({
  get: () => pendingQuery.value ?? query.value,
  async set(text) {
    if (countEdit.value) pendingQuery.value = text
    await afterEdit(() => setQuery(text))
    pendingQuery.value = null
  }
})
function changeFilter(event, previous, apply) {
  const value = event.target.value
  if (countEdit.value) event.target.value = previous
  afterEdit(() => apply(value))
}
function saveCounts() {
  if (canSaveCounts.value) emit('save-counts', countEdit.value.record.id, countChanges.value)
}
function applySavedCounts(id, entries) {
  if (countEdit.value?.record.id !== id) return
  selectedId.value = id
  const index = raw.value.findIndex(record => record.record_id === id)
  if (index < 0) pinnedRecord.value = historyRecordRow({ ...countEdit.value.record.original, entries })
  else if (error.value) raw.value = raw.value.map(record => record.record_id === id ? { ...record, entries } : record)
  finishCountEdit(true)
}

function applyDateScope(id) {
  dateScope.value = id
  jumpDate.value = ''
  calOpen.value = false
  const today = businessDate()
  fromDate.value = id === '7d' ? addCalendarDays(today, -6) : id === '30d' ? addCalendarDays(today, -29) : ''
  toDate.value = id === 'all' ? '' : today
}
function onPickCalendarDate(date) {
  calOpen.value = false
  dateScope.value = 'jump'
  jumpDate.value = fromDate.value = toDate.value = date
}
function clearJumpDate() {
  applyDateScope('all')
}
function setQuery(text, item = '') {
  query.value = text
  exactItem.value = item
}
function setType(type) {
  typeFilter.value = type
  exactItem.value = ''
}
function resetAllFilters() {
  setType('')
  kindFilter.value = 'all'
  setQuery('')
  sourceFilter.value = null
  applyDateScope('all')
}
function toggleQuickTrace(item) {
  if (exactItem.value === item.id) { setQuery(''); return }
  typeFilter.value = 'item'
  setQuery(item.name, item.id)
}
function traceItem(id, name) {
  typeFilter.value = selectedRecord.value.entityType
  setQuery(name, id)
  mobileDetail.value = false
}
function applyExternalFilter(payload = {}) {
  resetAllFilters()
  menuOpen.value = false
  typeFilter.value = payload.entityType || ''
  kindFilter.value = payload.kind || 'all'
  sourceFilter.value = payload.source ?? null
  setQuery(payload.query || '', payload.item || '')
  if (payload.date) onPickCalendarDate(payload.date)
  else if (payload.from && payload.to) {
    dateScope.value = 'range'
    fromDate.value = payload.from
    toDate.value = payload.to
  }
  mobileDetail.value = false
}
async function selectRecord(id) {
  if (countEdit.value && (countEdit.value.record.id === id || !(await leaveCountEdit()))) return
  pinnedRecord.value = null
  selectedId.value = id
  mobileDetail.value = true
  if (isPhone.value) nextTick(() => backButton.value?.focus())
}
async function backToList() {
  if (!(await leaveCountEdit())) return
  exitSnapPicking()
  mobileDetail.value = false
  await nextTick()
  const selected = [...(workspace.value?.querySelectorAll('[data-record-id]') || [])]
    .find(node => node.dataset.recordId === selectedId.value)
  ;(selected || workspace.value?.querySelector('.sh-hc-search input'))?.focus()
}
async function jumpToPair(id) {
  const seq = ++pairSeq
  pairError.value = ''
  if (rows.value.some(row => row.id === id)) { selectRecord(id); return }
  try {
    const result = await listRecords({ accountId: props.accountId, recordId: id, details: true, limit: 1 }, readOptions())
    if (seq !== pairSeq) return
    if (!result.items?.[0]) throw new Error('关联记录已不存在')
    pinnedRecord.value = historyRecordRow(result.items[0])
    selectedId.value = id
  } catch (err) {
    if (seq === pairSeq) pairError.value = err?.message || '关联记录读取失败'
  }
}
function softDelete(record) {
  exitSnapPicking()
  emit('delete', record.original, appliedKey.value)
}
function undoDelete(record) {
  const notice = props.deleted.find(row => row.recordId === record.id)
  if (notice) emit('restore', notice)
}
watch(() => selectedRecord.value?.id, () => {
  snapFilter.value = 'changed'
  snapQuery.value = ''
  pairError.value = ''
})
watch([snapshotWindowKey, mobileDetail], () => exitSnapPicking())
watch(snapshotWindowKey, loadSnapshotNet)

function positionSnapInfo(event) {
  const box = event.currentTarget.getBoundingClientRect()
  const viewport = document.documentElement.clientWidth
  const left = Math.min(Math.max(8, box.left), viewport - Math.min(270, viewport - 16) - 8)
  snapInfoStyle.value = box.bottom < window.innerHeight / 2
    ? { left: left + 'px', top: box.bottom + 5 + 'px' }
    : { left: left + 'px', bottom: window.innerHeight - box.top + 5 + 'px' }
}
function startSnapPicking() {
  snapVisibleIds.value = filteredSnapItems.value.map(item => item.id)
  snapPicking.value = true
  nextTick(() => snapSelectAllButton.value?.focus({ preventScroll: true }))
}
function exitSnapPicking(restoreFocus = false) {
  snapPicking.value = false
  snapSelected.value = new Set()
  snapVisibleIds.value = []
  if (!snapCoveredCount.value && snapFilter.value === 'unrecorded') snapFilter.value = 'changed'
  if (restoreFocus) nextTick(() => (snapPickTrigger.value || backButton.value)?.focus({ preventScroll: true }))
}
function toggleSnapSelection(id) {
  if (snapSelected.value.has(id)) snapSelected.value.delete(id)
  else snapSelected.value.add(id)
}
function openSnapBackfill(trigger) {
  if (!canSubmitSnapSelection.value) return
  const { previousAt, effectiveAt } = snapshotWindow.value
  emit('backfill', {
    previousAt, effectiveAt,
    entries: snapSelection.value.map(({ id, name, remaining }) => ({ id, name, count: remaining, entity_type: 'agent' }))
  }, trigger)
}
function finishSnapBackfill() {
  snapSelected.value = new Set()
  snapSeq++
  snapReadPending.value = !!snapshotWindow.value
}

async function loadSnapshotNet() {
  const seq = ++snapSeq
  const range = snapshotWindow.value
  snapReadError.value = ''
  snapReadPending.value = !!range
  if (!range) { snapNet.value = null; return }
  const current = () => seq === snapSeq && snapshotWindowKey.value === range.key
  const net = new Map()
  try {
    // MongoDB 时间为毫秒；列表接口的 [from, to) 转成 (上次盘点, 本次盘点]。
    const done = await eachPage({
      entityType: 'agent', kind: 'delta', details: true,
      from: new Date(range.start + 1).toISOString(), to: new Date(range.end + 1).toISOString()
    }, current, record => {
      const at = Date.parse(record.effective_at)
      if (at > range.start && at <= range.end) addSnapshotFlow(net, record)
    })
    if (!done) return
    snapNet.value = { key: range.key, net }
    const eligible = new Set(snapCandidates.value.map(item => item.id))
    snapSelected.value = new Set([...snapSelected.value].filter(id => eligible.has(id)))
    if (!snapPicking.value && snapFilter.value === 'unrecorded' && !snapCoveredCount.value) snapFilter.value = 'changed'
  } catch {
    if (current()) snapReadError.value = '未能读取已记流水。'
  } finally {
    if (current()) snapReadPending.value = false
  }
}

async function loadPage(reset = true) {
  if (!props.active || !props.accountId || (!reset && (loading.value || !nextCursor.value))) return
  const seq = ++loadSeq
  const key = filterKey.value
  if (key !== appliedKey.value) {
    raw.value = []; nextCursor.value = null; total.value = null
    selectedId.value = ''; pinnedRecord.value = null; mobileDetail.value = false
  }
  const cursor = reset ? undefined : nextCursor.value
  loading.value = true
  error.value = ''
  try {
    if (searchItems.value.length > 200) throw new Error('匹配道具或密探过多，请再输入几个字。')
    const target = reset ? Math.max(30, raw.value.length) : 30
    const loaded = []
    let next = cursor
    let count = total.value
    do {
      const page = await listRecords({
        ...filters.value, cursor: next, limit: Math.min(100, target - loaded.length),
        details: true, includeTotal: reset && !next
      }, readOptions())
      if (seq !== loadSeq || key !== filterKey.value) return
      loaded.push(...page.items)
      if (reset && !next) count = page.total ?? null
      if (next && next === page.next_cursor) throw new Error('记录分页游标重复')
      next = page.next_cursor
    } while (next && loaded.length < target)
    raw.value = reset ? loaded : [...raw.value, ...loaded]
    appliedKey.value = key
    nextCursor.value = next || null
    if (reset) total.value = count
    if (!selectedId.value) selectedId.value = raw.value[0]?.record_id || ''
  } catch (err) {
    if (seq === loadSeq) error.value = err?.message || '记录读取失败'
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function eachPage(params, isCurrent, collect) {
  let cursor
  do {
    const page = await listRecords({ accountId: props.accountId, ...params, cursor, limit: 100 }, readOptions())
    if (!isCurrent()) return false
    if (cursor && cursor === page.next_cursor) throw new Error('记录分页游标重复')
    for (const record of page.items) collect(record)
    cursor = page.next_cursor
  } while (cursor)
  return true
}
async function loadQuick() {
  const seq = ++summarySeq
  const { from, to } = dates.value
  const fromDay = fromDate.value
  const toDay = toDate.value
  const isCurrent = () => seq === summarySeq
  quickNet.value = {}
  const entityType = 'item'
  const ids = QUICK_TRACE_ITEMS.map(item => item.id)
  const records = []
  const collect = record => {
    const entries = record.entries.filter(entry => ids.includes(entry.id))
    if (entries.length || record.snapshot_scope === 'full') records.push({ ...record, entries })
  }
  try {
    const opening = await ledgerOpeningAt({ accountId: props.accountId, entityType, ids, from }, readOptions(), isCurrent)
    if (!isCurrent()) return
    const range = { from: opening, to, entityType }
    const done = await Promise.all([
      eachPage({ ...range, kind: 'count' }, isCurrent, collect),
      eachPage({ ...range, kind: 'delta', item: ids }, isCurrent, collect)
    ])
    if (!isCurrent() || !done.every(Boolean)) return
    const ordered = orderStockRecords(records)
    quickNet.value = Object.fromEntries(ids.map(id => [id, stockPeriod(ordered, id, fromDay, toDay).net]))
  } catch {
    // An unreadable period stays unknown, rather than showing zero.
  }
}
async function loadCalendarDates(month) {
  const seq = ++calSeq
  recordDateSet.value = null
  const start = month + '-01'
  const year = Number(month.slice(0, 4)), nextMonth = Number(month.slice(5)) + 1
  const end = nextMonth === 13 ? `${year + 1}-01-01` : `${year}-${String(nextMonth).padStart(2, '0')}-01`
  const marked = new Set()
  try {
    const done = await eachPage({ from: businessDayStartIso(start), to: businessDayStartIso(end) },
      () => seq === calSeq && calOpen.value, row => marked.add(localDayKey(row.effective_at)))
    if (done) recordDateSet.value = marked
  } catch {
    // Dates remain selectable even while availability is unknown.
  }
}
function dailyHighlightPriority(item) {
  if (item.id === 'item:baijinbi') return 0
  if (item.spent) return 1
  if (item.id === 'item:zhuyu') return 2
  return item.agent ? 4 : 3
}

function summarizeGroup(rows) {
  const acc = new Map()
  let snapshotChangedTotal = 0
  for (const row of rows) {
    if (row.undone || row.kind === 'restore' || deletedSet.value.has(row.id)) continue
    if (row.snapshot) snapshotChangedTotal += (snapCache.value[row.id] || parseSnapshot(row)).changedItems.length
    const spendsHeartPaper = row.agent && (row.kind === 'spend' || row.kind === 'exchange')
    for (const [id, name, count] of row.lines || []) {
      const key = row.entityType + ':' + id
      const item = acc.get(key) || { id: key, name, agent: row.agent, rarity: row.agent ? heartPaperPriority(id) : 0, v: 0, spent: 0 }
      item.v += count
      if (spendsHeartPaper && count < 0) item.spent += count
      acc.set(key, item)
    }
  }

  const topChanges = [...acc.values()]
    .map(item => ({ ...item, v: item.spent || item.v }))
    .filter(item => item.v !== 0)
    .sort((a, b) => dailyHighlightPriority(a) - dailyHighlightPriority(b)
      || a.rarity - b.rarity
      || Math.abs(b.v) - Math.abs(a.v))
    .slice(0, 2)

  return { snapshotChangedTotal, topChanges }
}
const groupedRecords = computed(() => {
  const groups = new Map()
  for (const row of rows.value) {
    if (!groups.has(row.date)) groups.set(row.date, { date: row.date, dateLabel: row.dateLabel, dow: row.dow, items: [] })
    groups.get(row.date).items.push(row)
  }
  return [...groups.values()].map(group => ({
    ...group, ...(boundarySummary.value?.date === group.date ? boundarySummary.value : summarizeGroup(group.items))
  }))
})
const boundaryDay = computed(() => nextCursor.value && localDayKey(raw.value.at(-1)?.effective_at))
async function loadBoundary() {
  const seq = ++boundarySeq
  const day = boundaryDay.value
  boundarySummary.value = null
  if (!day || !props.active || appliedKey.value !== filterKey.value) return
  const collected = []
  try {
    const done = await eachPage({ ...filters.value, from: businessDayStartIso(day), to: nextBusinessDayStartIso(day), details: true },
      () => seq === boundarySeq, row => collected.push(recordRow(row)))
    if (done) boundarySummary.value = { date: day, ...summarizeGroup(collected) }
  } catch {
    // Loaded rows still have a usable summary if the boundary read fails.
  }
}
async function reload() {
  clearTimeout(timer)
  if (!props.active) return
  const windowKey = snapshotWindowKey.value, seq = snapSeq
  void loadQuick()
  await loadPage()
  if (windowKey && windowKey === snapshotWindowKey.value && seq === snapSeq) await loadSnapshotNet()
}
watch([raw, appliedKey, deletedSet], loadBoundary)
watch([filterKey, () => props.active], ([key, active], [previousKey, wasActive]) => {
  clearTimeout(timer)
  loadSeq++
  boundarySeq++
  boundarySummary.value = null
  if (!active) return
  if (!wasActive || key === previousKey) reload()
  else timer = setTimeout(() => loadPage(), 180)
})
watch(dates, () => { if (props.active) void loadQuick() })
watch(() => props.deleted, () => { if (props.active) void loadQuick() }, { deep: true })
watch(() => props.active, active => { if (!active) { summarySeq++; calSeq++; pairSeq++; calOpen.value = false; menuOpen.value = false } })
onBeforeUnmount(() => { clearTimeout(timer); loadSeq++; summarySeq++; calSeq++; pairSeq++; boundarySeq++; snapSeq++ })
if (props.active) reload()
defineExpose({ applyExternalFilter, reload, finishSnapBackfill, leaveCountEdit, applySavedCounts })
</script>
