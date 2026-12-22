<template>
  <section class="growth-tracker" aria-labelledby="growth-tracker-title">
    <h2 id="growth-tracker-title" class="gp-page-heading">养成规划</h2>
    <div>
    <div v-if="!isLoggedIn || !accountId" class="planner-state">
      <Info :size="18" aria-hidden="true" />
      <span>登录并选择子账号后，才能读取当前库存和培养目标。</span>
    </div>
    <div v-else-if="error && activePlan && !fixedSchedule && !scheduledPlan && plannerView !== 'reserve'" class="planner-state is-error" role="alert">
      <CircleAlert :size="18" aria-hidden="true" />
      <span>{{ error }}</span>
      <button type="button" @click="refreshSnapshot()">重试</button>
    </div>
    <template v-else>
      <p v-if="error" class="planner-error" role="alert">库存同步失败：{{ error }}。{{ fixedSchedule ? '已保存日程仍可查看。' : '' }}</p>
      <p v-if="planError" class="planner-error" role="alert">{{ planError }}</p>
      <p v-if="targetError" class="planner-error" role="alert">{{ targetError }}</p>

      <section v-if="migration" class="cloud-migration" aria-label="本机计划导入">
        <h3>发现本机培养计划</h3>
        <p>{{ migration.existingCloud ? '云端已有计划，本机清单将作为独立计划新增，原有云端清单保持当前设置。' : '可将本机清单和日程导入当前子账号，之后在其他设备继续使用。' }}本机原始数据会保留。</p>
        <p v-if="migration.localError" role="alert">本机数据无法导入：{{ migration.localError }}</p>
        <ul v-if="migration.local"><li v-for="plan in migration.local.workspace.plans" :key="plan.id">{{ plan.name }} · {{ plan.operatorIds.length }} 位手动成员<span v-if="migration.local.schedules[plan.id]?.schedule"> · 固定日程始于 {{ migration.local.schedules[plan.id].schedule.startDate }}</span></li></ul>
        <template v-if="migration.request">
          <p>{{ migration.resume ? '上次导入尚未确认完成，重试会核对同一份导入回执。' : '确认后将一次性保存以下清单及关联日程：' }}</p>
          <ul><li v-for="plan in migration.request.workspace.plans" :key="plan.id">{{ plan.name }} · {{ plan.operator_ids.length }} 位手动成员<span v-if="migration.request.schedules[plan.id]"> · 含体力日程</span></li></ul>
        </template>
        <div class="cloud-actions"><button v-if="!migration.request && !migration.localError" type="button" :disabled="targetLoading || migrationBusy" @click="prepareMigration">预览导入结果</button><button v-else-if="migration.request" type="button" :disabled="migrationBusy" @click="importLocal">{{ migrationBusy ? '正在导入…' : migration.resume ? '重试本次导入' : '确认导入' }}</button><button v-if="migration.conflict" type="button" :disabled="migrationBusy" @click="compareMigrationAgain">重新比较本机与云端</button><button type="button" :disabled="migrationBusy" @click="keepCloud">使用云端，保留本机备份</button></div>
      </section>
      <div class="gp-head" :class="{ 'gp-head-account': !activePlan, 'gp-head-no-summary': activePlan && !planRows.length, 'gp-head-editing': inlineDraft }">
        <div class="gp-picker">
            <OperatorTrainingPlanPicker
              ref="trainingPlanPickerRef"
              :plans="workspace.plans"
              :active-plan="activePlan"
              :can-edit-start="!pausedPlan && !fixedSchedule && Boolean(cloudSnapshot) && !scheduleLoading"
              :today="plannerToday"
              :member-ids="activeMemberIds"
              :favorite-ids="favoriteIds"
              :catalog-entries="catalogEntries"
              :current-entries="currentEntries"
              :growth-states="growthStates"
              :account-id="accountId"
              :game="game"
              :error="planError"
              :disabled="planPickerDisabled || Boolean(inlineDraft)"
              @select="selectPlan"
              @save="savePlan"
              @save-start="savePlanStart"
              @remove="removePlan"
              external-actions
            />
        </div>
        <div v-if="activePlan" class="gp-status-strip">
          <PlannerPlanStatus class="gp-state" :plan="activePlan" :has-members="Boolean(activeMemberIds.size)" />
          <button v-if="pausedPlan" type="button" class="gp-btn gp-primary gp-lifecycle" :disabled="cloudBlocked || plannerNextAction.disabled" @click="changePlanLifecycle('resume')">继续清单</button>
          <button v-else-if="scheduledPlan" type="button" class="gp-btn gp-lifecycle" :disabled="planPickerDisabled || !cloudSnapshot || Boolean(fixedSchedule)"
            @click="trainingPlanPickerRef?.openStartEditor()">改开始日期</button>
        </div>
        <div v-if="activePlan && planRows.length" class="gp-summary" :class="{ 'gp-summary-paused': pausedPlan }">
          <div class="gp-summary-days">
            <span>{{ scheduledPlan ? '开始后预计' : '预计还需' }}</span>
            <strong>{{ summaryDays ?? '—' }}<small v-if="summaryDays != null">天</small></strong>
            <span v-if="summaryDate" class="gp-summary-date" :title="summaryDate"><span v-if="summaryDays > 0" class="gp-summary-sep" aria-hidden="true">· </span>{{ summaryDate }}</span>
          </div>
          <div class="gp-summary-ready">
            <span>材料备齐</span><strong>{{ summaryReadiness ?? '—' }}<small v-if="summaryReadiness != null">%</small></strong>
            <span class="gp-readiness-track" aria-hidden="true"><i :style="{ width: (summaryReadiness ?? 0) + '%' }"></i></span>
          </div>
        </div>
        <div v-if="activePlan" class="gp-bar-actions">
          <button type="button" class="gp-btn" aria-haspopup="dialog" aria-controls="reward-entry-panel"
            :disabled="Boolean(inventoryRecordUnavailableReason || recordBusy)" :title="inventoryRecordUnavailableReason"
            @click="emit('record', $event.currentTarget)"><Plus :size="15" aria-hidden="true" />记一笔</button>
          <div class="gp-more" @focusout="!$event.currentTarget.contains($event.relatedTarget) && (plannerToolsOpen = false)" @keydown.esc="closePlannerTools">
            <button ref="plannerToolsTrigger" type="button" class="gp-btn gp-icon" aria-label="更多" :aria-expanded="plannerToolsOpen" aria-controls="planner-tools-actions" @click="plannerToolsOpen = !plannerToolsOpen"><Ellipsis :size="18" aria-hidden="true" /></button>
            <div v-if="plannerToolsOpen" id="planner-tools-actions" class="gp-more-menu" @click="plannerToolsOpen = false">
              <button v-if="activePlan" type="button" :disabled="cloudBlocked || !planRows.length" @click="toggleSettings"><SlidersHorizontal :size="15" aria-hidden="true" />排期策略</button>
              <button v-if="canPausePlan" type="button" :disabled="cloudBlocked || schedulePending || Boolean(inlineDraft)" @click="openScheduleAction('pause')"><Pause :size="15" aria-hidden="true" />暂停清单</button>
              <button v-if="scheduledPlan" type="button" :disabled="cloudBlocked || plannerNextAction.disabled" :title="plannerNextAction.disabledReason" @click="changePlanLifecycle('start')">开始清单</button>
              <button type="button" :disabled="loading || !accountId" @click="refreshSnapshot()"><RefreshCw :size="15" aria-hidden="true" />刷新库存</button>
              <button v-if="undoWorkspace" type="button" @click="undoPlanChange"><RotateCcw :size="15" aria-hidden="true" />撤销上次清单操作</button>
            </div>
          </div>
        </div>
      </div>
      <div :class="{ 'gp-onboarding-nav': !activePlan }">
      <nav class="gp-tabs" role="group" aria-label="养成规划视图">
        <template v-if="activePlan">
          <button type="button" :aria-pressed="plannerView === 'today'" aria-controls="planner-daily-view" @click="setPlannerView('today')">{{ scheduledPlan && activePlan.startDate ? '每日安排' : '今日' }}</button>
          <button type="button" :aria-pressed="plannerView === 'roster'" aria-controls="planner-roster-view" @click="setPlannerView('roster')">密探 <small>{{ planRows.length }}</small></button>
          <button type="button" :aria-pressed="plannerView === 'overall'" aria-controls="planner-overall-view" @click="setPlannerView('overall')">总体</button>
        </template>
        <button v-else type="button" class="gp-onboarding-tab" :aria-pressed="plannerView !== 'reserve'" aria-controls="planner-empty-view" @click="setPlannerView('today')"><span>养成清单</span><span>清单</span></button>
        <button v-if="reserveAllowed" type="button" class="gp-trial-tab" :aria-pressed="plannerView === 'reserve'" aria-controls="planner-reserve-view" @click="setPlannerView('reserve')"><span>储备试算</span><span>试算</span></button>
      </nav>
      <button v-if="!activePlan" type="button" class="gp-btn gp-record" aria-haspopup="dialog" aria-controls="reward-entry-panel"
        :disabled="Boolean(inventoryRecordUnavailableReason || recordBusy)" :title="inventoryRecordUnavailableReason"
        @click="emit('record', $event.currentTarget)"><Plus :size="15" aria-hidden="true" />记一笔</button>
      </div>
      <section v-if="reserveAllowed && reserveVisited" v-show="plannerView === 'reserve'" id="planner-reserve-view" class="gp-view" aria-label="储备试算">
        <OperatorReserveTab :key="reserveSession" ref="reserveTab" :account-id="accountId" :game="game"
          :active="active && plannerView === 'reserve'" :stock="inventoryReady && !error ? currentItems : null"
          :reserved-balance="reservedBalance" :plans="reservingPlans" :no-plans="!activePlan" :training-levels="plannerLevels" :daily-limit="todayTrainingLimit"
          :levels-ready="!cloudLoading && !cloudError" :loading="loading" :error="error"
          :can-pick-members="!planPickerDisabled && !inlineDraft" @refresh="refreshSnapshot"
          @pick-members="trainingPlanPickerRef?.openReservePicker($event)" @saved="showScheduleSaved" />
      </section>
      <fieldset v-if="activePlan" class="planner-cloud-fields" :disabled="cloudBlocked" :aria-busy="cloudLoading || workspaceState.saving || scheduleLoading">
      <section v-show="plannerView === 'roster'" id="planner-roster-view" class="planner-status" aria-label="密探进度">
        <div class="roster-heading gp-member-head">
          <p class="gp-member-meta">{{ planRows.length - completedCount }} 位待处理 · {{ completedCount }} 位已达目标
            <span>心纸库存 <b>{{ inventoryReady && !error ? formatNumber(totalHeartStock) + ' 张' : '—' }}</b></span>
          </p>
          <div class="roster-actions">
            <button type="button" class="gp-btn" :class="{ 'gp-primary': !planRows.length }" :disabled="planPickerDisabled" aria-haspopup="dialog" @click="trainingPlanPickerRef?.openMemberPicker()"><Plus :size="15" aria-hidden="true" />添加密探</button>
          </div>
        </div>
        <div v-if="!planRows.length" class="gp-card gp-empty gp-empty-plan">
          <h3>这份清单还没有密探</h3>
          <p>选好密探和目标后，就能跟踪等级、修为和化极进度。</p>
        </div>
        <div v-else class="status-roster gp-card">
          <div v-if="planRows.length" class="growth-roster-columns" aria-hidden="true">
            <span>密探</span><div class="growth-column-progress"><div><span>等级</span><span>修为</span><span>化极</span></div></div><span>下一步</span><span></span>
          </div>
          <div class="growth-card-grid">
            <template v-for="({ row, nextStep, levelSync, eliteSync }, index) in rosterRows" :key="row.id">
              <button v-if="index === rosterRows.length - completedCount && completedCount" type="button" class="gp-done-fold" :aria-expanded="showCompleted" @click="showCompleted = !showCompleted">
                <Check :size="16" aria-hidden="true" />已达目标 {{ completedCount }} 位
                <span>{{ completedNames }}</span><ChevronDown :size="16" aria-hidden="true" />
              </button>
              <article v-show="!row.completed || showCompleted || expandedRosterIds.has(row.id) || Boolean(growthActionNotice(row))"
                class="growth-card" :class="{ complete: row.completed, 'is-syncing': growthActionPopoverKey === row.id + ':level' }">
                <div class="growth-card-head">
                  <div class="growth-identity">
                    <OperatorAvatar batch :operator-id="row.id" :avatar="row.avatar || ''" :name="row.name || row.id" :rarity="Number(row.rarity) || 3" />
                    <div>
                      <h3>{{ row.name || row.id }}</h3>
                      <p class="growth-identity-meta">
                        <span v-if="profList(row.prof).length" class="growth-prof-list"><span v-for="prof in profList(row.prof)" :key="prof" class="growth-prof"><img :src="profIcon(prof)" alt="" aria-hidden="true" /><span>{{ prof }}</span></span></span>
                        <span v-else class="growth-prof-fallback">未知属性</span>
                        <span class="growth-identity-separator" aria-hidden="true">·</span>
                        <span>{{ firstSubProf(row) || '未标注职业' }}</span>
                        <span v-if="game && row.games?.length && !row.games.includes(game)" class="plan-badge">{{ game }}未上线</span>
                      </p>
                    </div>
                  </div>
                </div>
                <div class="growth-overview-progress" :aria-label="row.name + '的养成进度'">
                  <div class="growth-overview-stat">
                    <span class="growth-overview-label">等级</span>
                    <p><b>{{ row.owned ? 'Lv' + row.level : '—' }}</b><template v-if="!row.owned || row.level < targetFor(row).level"><span>→</span><span>{{ targetFor(row).level }}</span></template></p>
                    <div class="growth-track" aria-hidden="true"><i :style="{ width: (row.owned ? progress(row.level, targetFor(row).level) : 0) + '%' }"></i></div>
                  </div>
                  <div class="growth-overview-stat">
                    <span class="growth-overview-label">修为</span>
                    <p><b>{{ row.owned ? row.elite : '—' }}</b><template v-if="!row.owned || row.elite < targetFor(row).elite"><span>→</span><span>{{ targetFor(row).elite }}</span></template></p>
                    <div class="growth-track mint" aria-hidden="true"><i :style="{ width: (row.owned ? progress(row.elite, targetFor(row).elite) : 0) + '%' }"></i></div>
                  </div>
                  <div class="growth-overview-stat growth-overview-huaji">
                    <span class="growth-overview-label">化极</span>
                    <p class="growth-huaji-values" :class="{ 'is-unowned': !row.owned }"><b>{{ currentStarLabel(row) }}</b><span v-if="growthHuajiProgress(row, targetFor(row)) < 100" class="growth-huaji-target">→ {{ targetStarLabel(row) }}</span></p>
                    <div class="growth-track rose" aria-hidden="true"><i :style="{ width: growthHuajiProgress(row, targetFor(row)) + '%' }"></i></div>
                  </div>
                </div>
                <div class="growth-next-step" :class="{ 'is-ready': nextStep.field && !nextStep.blocked, 'is-complete': row.completed }">
                  <strong>{{ nextStep.field === 'level' ? nextStep.title : nextStep.gapLabel || nextStep.title }}</strong>
                  <p v-if="nextStep.field === 'level' && nextStep.gapLabel">{{ nextStep.gapLabel }}</p>
                  <span class="sr-only">{{ nextStep.description }}</span>
                </div>
                <div class="growth-overview-actions">
                  <button type="button" class="gp-btn gp-small ledger-popover-trigger" :class="{ 'gp-soft': nextStep.field === 'level' }" :aria-expanded="nextStep.field === 'level' ? growthActionPopoverKey === row.id + ':level' : undefined" :disabled="nextStep.disabled" :aria-label="row.name + '：' + (nextStep.titleText ? nextStep.title + '，' : '') + (nextStep.ariaLabel || nextStep.label)" :title="nextStep.titleText" @click="openRosterAction(row, nextStep, $event.currentTarget)">{{ nextStep.label }}</button>
                  <button type="button" class="growth-details-toggle" :aria-label="row.name + '详情与编辑' + (isRemarkEditing(row) ? '，备注未保存' : '')" :aria-expanded="expandedRosterIds.has(row.id)" :aria-controls="'growth-details-' + row.id" :disabled="targetBusyIds.has(row.id) || isRemarkSaving(row) || isRosterUpgradeBusy(row)" @click="toggleRosterDetails(row)"><ChevronRight :size="16" aria-hidden="true" /><span v-if="isRemarkEditing(row)" class="growth-detail-draft-dot" aria-hidden="true"></span></button>
                </div>
                <PlannerLevelSync v-if="active && plannerView === 'roster' && growthActionPopoverKey === row.id + ':level'"
                  v-bind="growthActionPopoverProps(row, 'level')" :name="row.name || row.id" :suggested-level="levelSync.affordable"
                  :resource-icon="resourceIcon" @retry="callGrowthAction('growthActionRefresh', growthActionEntry(row), 'level')"
                  @execute="executeGrowthAction(row, 'level')" @target-change="callGrowthAction('growthActionTargetChange', growthActionEntry(row), 'level', $event)"
                  @close="closeRosterUpgrade(row, 'level')" @breakthrough-change="changeGrowthBreakthrough(row, $event)" />
                <p v-if="growthActionNotice(row)" class="growth-action-notice" role="status">{{ growthActionNotice(row) }} <slot name="upgrade-undo" :row="row" /></p>
                <p v-if="row.calculation.sharedUnsupported" class="growth-action-notice">本体目录缺失，暂不估算共享养成需求</p>
                <p v-else-if="row.calculation.sharedGrowth" class="growth-action-notice">共享目标 {{ row.calculation.sharedTarget.level }} 级 / 修为 {{ row.calculation.sharedTarget.elite }}，按本体路径计入「{{ row.calculation.sharedCostOwner }}」一次</p>
                <div v-show="expandedRosterIds.has(row.id)" :id="'growth-details-' + row.id" class="growth-row-detail">
                  <div class="growth-detail-heading"><b>目标与材料</b><span class="growth-percent"><span class="growth-progress-status">{{ row.completed ? '已达目标' : '练度参考' }}</span>{{ rowProgress(row) }}<small>%</small></span></div>
                <div class="growth-progress-list">
                  <div class="growth-progress-row">
                    <div class="growth-progress-label"><span>等级</span><div class="progress-values"><span class="growth-progress-side-label">当前</span><b>{{ row.owned ? 'Lv' + row.level : '—' }}</b><span class="growth-value-divider" aria-hidden="true">→</span><span class="growth-progress-side-label">目标</span><input class="tracker-editable tracker-number-input" type="number" inputmode="numeric" :min="row.level" max="100" step="1" :value="targetFor(row).level" :aria-label="row.name + '的目标等级'" title="点击修改目标等级" :disabled="cloudBlocked || schedulePending || targetLoading || targetBusyIds.has(row.id)" @focus="$event.target.select()" @change="setTarget(row, 'level', $event)" @keydown.enter.prevent="$event.target.blur()" @keydown.esc.prevent="resetTargetInput(row, 'level', $event)" />
                      <button
                        v-if="levelSync.visible"
                        type="button"
                        class="growth-quick-action ledger-popover-trigger"
                        :class="levelSync.className"
                        :disabled="levelSync.disabled"
                        :aria-label="row.name + '等级：' + levelSync.ariaLabel"
                        :title="levelSync.title"
                        @click="openRosterUpgrade(row, 'level', levelSync.target, $event.currentTarget)"
                      >
                        <ChevronUp v-if="levelSync.icon === 'up'" :size="13" aria-hidden="true" />
                        <CircleAlert v-else-if="levelSync.icon === 'alert'" :size="13" aria-hidden="true" />
                        <Check v-else :size="13" aria-hidden="true" />
                        <span class="growth-quick-label">{{ levelSync.label }}</span>
                      </button>
                    </div></div>
                    <small v-if="row.level < targetFor(row).level" class="growth-level-meta" :title="experienceEtaLabel(row.calculation.experienceGap)">{{ experienceSummary(row.calculation.experienceGap) }}</small>
                  </div>
                  <div class="growth-progress-row">
                    <div class="growth-progress-label"><span>修为</span><div class="progress-values"><span class="growth-progress-side-label">当前</span><b>{{ row.owned ? row.elite : '—' }}</b><span class="growth-value-divider" aria-hidden="true">→</span><span class="growth-progress-side-label">目标</span><input class="tracker-editable tracker-number-input" type="number" inputmode="numeric" :min="row.elite" :max="targetEliteMax(row)" step="1" :value="targetFor(row).elite" :aria-label="row.name + '的目标修为'" title="点击修改目标修为，上限随目标等级调整" :disabled="cloudBlocked || schedulePending || targetLoading || targetBusyIds.has(row.id)" @focus="$event.target.select()" @change="setTarget(row, 'elite', $event)" @keydown.enter.prevent="$event.target.blur()" @keydown.esc.prevent="resetTargetInput(row, 'elite', $event)" />
                      <button
                        v-if="eliteSync.visible"
                        type="button"
                        class="growth-quick-action ledger-popover-trigger"
                        :class="eliteSync.className"
                        :disabled="eliteSync.disabled"
                        :aria-label="row.name + '修为：' + eliteSync.ariaLabel"
                        :title="eliteSync.title"
                        @click="openRosterUpgrade(row, 'elite', eliteSync.target, $event.currentTarget)"
                      >
                        <ChevronUp v-if="eliteSync.icon === 'up'" :size="13" aria-hidden="true" />
                        <CircleAlert v-else-if="eliteSync.icon === 'alert'" :size="13" aria-hidden="true" />
                        <Check v-else :size="13" aria-hidden="true" />
                        <span class="growth-quick-label">{{ eliteSync.label }}</span>
                      </button>
                    </div></div>
                    <PlannerGrowthOverlay v-if="active && plannerView === 'roster' && growthActionPopoverKey === row.id + ':elite'"
                      :title="row.name + ' · 修为提升'" :anchor="growthUpgradeAnchor" :busy="isRosterUpgradeBusy(row)" @close="closeRosterUpgrade(row, 'elite')">
                      <OperatorGrowthActionPopover planner v-bind="growthActionPopoverProps(row, 'elite')"
                        @retry="callGrowthAction('growthActionRefresh', growthActionEntry(row), 'elite')"
                        @execute="executeGrowthAction(row, 'elite')"
                        @target-change="callGrowthAction('growthActionTargetChange', growthActionEntry(row), 'elite', $event)" />
                    </PlannerGrowthOverlay>
                    <small v-if="row.elite >= getMaxEliteForLevel(row.level) && row.elite < targetFor(row).elite" class="growth-limit-note">先提升等级</small>
                  </div>
                  <div class="growth-progress-row">
                    <div class="growth-progress-label tracker-star-anchor" @keydown.esc.prevent.stop="closeStarTarget(true)"><span>化极</span><div class="progress-values"><span class="growth-progress-side-label">当前</span><b class="growth-current-star"><template v-for="(part, index) in currentStarLabel(row).split(' · ')" :key="index"><span v-if="index" aria-hidden="true"> · </span><span :class="{ 'growth-stage-unit': part.endsWith(' 星') || part.endsWith(' 节点') }">{{ part }}</span></template></b><span class="growth-value-divider" aria-hidden="true">→</span><span class="growth-progress-side-label">目标</span><input v-if="isMovieOperator(row)" class="tracker-editable tracker-number-input" type="number" inputmode="numeric" :min="row.starLevel" max="5" step="1" :value="targetFor(row).starLevel" :aria-label="row.name + '的目标星级'" :disabled="cloudBlocked || schedulePending || targetLoading || targetBusyIds.has(row.id)" @change="setTarget(row, 'starLevel', $event)" /><button v-else class="tracker-editable tracker-star-trigger" type="button" :aria-label="row.name + '的目标化极：' + targetStarLabel(row)" aria-haspopup="dialog" :aria-expanded="starTargetId === row.id" :aria-controls="starTargetId === row.id ? 'tracker-star-target-' + row.id : undefined" title="点击修改目标星级与节点" :disabled="cloudBlocked || schedulePending || targetLoading || targetBusyIds.has(row.id)" @click="openStarTarget(row, $event)"><template v-for="(part, index) in targetStarLabel(row).split(' · ')" :key="index"><span v-if="index" aria-hidden="true"> · </span><span :class="{ 'growth-stage-unit': part.endsWith(' 星') || part.endsWith(' 节点') }">{{ part }}</span></template></button><button v-if="operatorHuajiAction(row).kind !== 'complete' && quickUpgradeState(row, 'star', 1, '提升至下一节点').visible" type="button" class="growth-quick-action ledger-popover-trigger" :class="[quickUpgradeState(row, 'star', 1, '提升至下一节点').className, { 'is-follow-up': growthHuajiProgress(row, targetFor(row)) >= 100 }]" :disabled="quickUpgradeState(row, 'star', 1, '提升至下一节点').disabled" :aria-label="row.name + (growthHuajiProgress(row, targetFor(row)) >= 100 ? '的后续觉醒：' : '快捷提升化极：') + quickUpgradeState(row, 'star', 1, '提升至下一节点').label" :title="quickUpgradeState(row, 'star', 1, '提升至下一节点').title" @click="openRosterUpgrade(row, 'star', 1, $event.currentTarget)"><ChevronUp v-if="quickUpgradeState(row, 'star', 1, '提升至下一节点').icon === 'up'" :size="13" aria-hidden="true" /><CircleAlert v-else-if="quickUpgradeState(row, 'star', 1, '提升至下一节点').icon === 'alert'" :size="13" aria-hidden="true" /><Check v-else :size="13" aria-hidden="true" /><span v-if="growthHuajiProgress(row, targetFor(row)) >= 100" class="growth-follow-up-label">后续觉醒 · </span><span class="growth-quick-label">{{ growthHuajiProgress(row, targetFor(row)) >= 100 && ['觉醒', '查看觉醒材料'].includes(quickUpgradeState(row, 'star', 1, '提升至下一节点').label) ? '查看材料' : quickUpgradeState(row, 'star', 1, '提升至下一节点').label }}</span></button></div>
                      <PlannerGrowthOverlay v-if="active && plannerView === 'roster' && starTargetId === row.id" :id="'tracker-star-target-' + row.id" :title="row.name + '的目标化极'" :anchor="starTargetTrigger" :busy="targetBusyIds.has(row.id)" @close="closeStarTarget(true)"><div class="tracker-star-controls"><select :value="starTargetGroup" aria-label="目标星级" :disabled="cloudBlocked || schedulePending || targetBusyIds.has(row.id)" @change="setStarTargetGroup(row, $event)"><option v-if="starTargetDraft == null" value="-1" disabled>历史目标阶段待确认</option><option v-for="group in starGroupsFor(row)" :key="group" :value="group">{{ group === 0 ? '未拥有' : group === 'awakening' ? '觉醒' : group + ' 星' }}</option></select><select v-if="starTargetGroup > 0 && starTargetGroup < 5" v-model.number="starTargetDraft" aria-label="目标节点" :disabled="cloudBlocked || schedulePending || targetBusyIds.has(row.id)"><option v-for="stage in starNodesFor(row, starTargetGroup)" :key="stage.value" :value="stage.value">节点 {{ (stage.value - 1) % 6 }}</option></select></div><p v-if="starTargetDraft === 'awakening' && operatorHuaji(row).awakened !== true" class="setting-help">规划会计入觉醒所需的心纸和装金玻璃，五铢钱为估算。</p><div class="tracker-popover-actions"><button type="button" class="cancel" :disabled="cloudBlocked || schedulePending || targetBusyIds.has(row.id)" @click="closeStarTarget(true)">取消</button><button type="button" :disabled="cloudBlocked || schedulePending || targetBusyIds.has(row.id)" @click="saveStarTarget(row)">{{ targetBusyIds.has(row.id) ? '保存中…' : '保存目标' }}</button></div></PlannerGrowthOverlay>
                    </div>
                    <PlannerGrowthOverlay v-if="active && plannerView === 'roster' && growthActionPopoverKey === row.id + ':star'"
                      :title="row.name + ' · 化极提升'" :anchor="growthUpgradeAnchor" :busy="isRosterUpgradeBusy(row)" @close="closeRosterUpgrade(row, 'star')">
                      <OperatorGrowthActionPopover planner v-bind="growthActionPopoverProps(row, 'star')"
                        @retry="callGrowthAction('growthActionRefresh', growthActionEntry(row), 'star')" @execute="executeGrowthAction(row, 'star')" />
                    </PlannerGrowthOverlay>
                    <small v-if="row.calculation.star.awakening" class="heart-progress-note">觉醒需心纸 {{ formatNumber(row.calculation.star.awakening.heart) }}、装金玻璃 {{ row.calculation.star.awakening.items.zhuangjinboli }}，估算五铢钱 {{ formatNumber(row.calculation.star.awakening.money) }}</small><small v-if="isMovieOperator(row)" class="heart-progress-note">SP 化极材料待确认，暂不估算</small><small v-else-if="row.calculation.star.unsupported && !row.calculation.heartRequired" class="heart-progress-note is-unknown">化极需求待确认，暂无法完整估算</small><small v-else-if="row.calculation.heartRequired" class="heart-progress-note">{{ row.calculation.star.unsupported ? '已知化极心纸' : '心纸' }} {{ formatNumber(row.calculation.heartOwned) }} / {{ formatNumber(row.calculation.heartRequired) }} · <span class="heart-gap">缺 <span class="heart-gap-number">{{ formatNumber(row.calculation.heartGap) }}</span></span></small>
                  </div>
                </div>
                <div class="growth-row-actions" :class="{ 'is-editing': isRemarkEditing(row) }">
                <PlannerMemberMaterials v-if="!row.completed" :materials="memberMaterialRows(row)" :ready="inventoryReady && !error" :loading="loading" :incomplete="row.calculation.star.unsupported || row.calculation.sharedUnsupported">
                  <span v-if="row.calculation.heartGap" class="heart-history" role="img" :aria-label="heartHistorySummary(row)"><span class="heart-history-label" aria-hidden="true"><span>近 30 日获取</span><small v-if="heartHistoryError">暂不可用</small><small v-else-if="!heartHistoryReady">同步中…</small></span><span v-if="heartHistoryReady && !heartHistoryError && heartHasRecentAcquisition(row)" class="heart-history-bars" aria-hidden="true"><i v-for="point in heartSeries(row)" :key="point.date" class="heart-history-bar" :style="{ height: heartBarHeight(row, point) }"></i></span><span v-else-if="heartHistoryReady && !heartHistoryError" class="heart-history-empty" aria-hidden="true">暂无心纸获取记录</span></span>
                </PlannerMemberMaterials>
                <div v-show="!isRemarkEditing(row)" class="growth-remove-row">
                  <button type="button" class="gp-btn gp-small" :disabled="cloudBlocked || schedulePending || targetLoading || targetBusyIds.size > 0" @click="removePlanMember(row)"><X :size="14" aria-hidden="true" />从清单中移除</button>
                </div>
                <slot name="remark" :row="row" />
                </div>
                </div>
              </article>
            </template>
          </div>
        </div>
      </section>

      </fieldset>
      <section ref="plannerWorkspaceRef" tabindex="-1" class="planner-workspace" aria-label="体力日程工作区">
        <div class="workspace-feedback">
          <div v-if="cloudStatusLabel && (!fixedSchedule || cloudError || workspaceState.error) && plannerView !== 'reserve'" class="cloud-status" role="status" aria-live="polite">{{ cloudStatusLabel }}</div>
          <p v-if="viewMode === 'edit' && !fixedSchedule && firstScheduleSaveReason" id="first-schedule-save-hint" class="planner-footnote">{{ firstScheduleSaveReason }}</p>
          <div v-if="cloudError" class="cloud-recovery" role="alert"><p>{{ cloudError }}</p><button v-if="!migration" type="button" @click="loadCloud">重新读取</button></div>
          <template v-for="kind in ['workspace', 'schedule']" :key="kind">
            <div v-if="(kind === 'workspace' ? workspaceState : scheduleState).error" :id="'planner-cloud-recovery-' + kind" class="cloud-recovery" role="alert" tabindex="-1">
              <p>{{ kind === 'workspace' ? '清单' : '日程' }}尚未确认保存：{{ (kind === 'workspace' ? workspaceState : scheduleState).error.message }}</p>
              <p v-if="(kind === 'workspace' ? workspaceState : scheduleState).latest">云端版本 {{ (kind === 'workspace' ? workspaceState : scheduleState).latest.revision }} · {{ (kind === 'workspace' ? workspaceState : scheduleState).latest.updatedAt }}</p>
              <div class="cloud-actions"><button type="button" :disabled="(kind === 'workspace' ? workspaceState : scheduleState).saving" @click="recover(kind)">重试保存</button><button type="button" @click="downloadPending(kind)">导出未保存内容</button><button type="button" :disabled="(kind === 'workspace' ? workspaceState : scheduleState).saving" @click="discardCloudChanges(kind); planError = ''">放弃本次修改并读取云端</button></div>
            </div>
          </template>
        </div>
        <div v-if="!activePlan" v-show="plannerView !== 'reserve'" id="planner-empty-view">
          <div v-if="!cloudLoading && !cloudError" class="gp-view gp-onboarding-cards" :class="{ 'has-reserve': reserveAllowed }">
            <section class="gp-card gp-empty gp-empty-flow">
              <div class="gp-onboarding-copy">
                <h3>还没有养成清单</h3>
                <p>选好想养的密探和目标，就会按你的库存排出每天刷什么、大概哪天备齐。</p>
              </div>
              <button type="button" class="gp-btn gp-primary" :disabled="planPickerDisabled" aria-haspopup="dialog" @click="trainingPlanPickerRef?.openEditor(true)">新建清单</button>
              <p class="gp-onboarding-steps">选密探 → 定目标 → 生成每日安排</p>
            </section>
            <section v-if="reserveAllowed" class="gp-card gp-empty gp-empty-flow">
              <div class="gp-onboarding-copy">
              <h3>先看看库存够养几人</h3>
              <p v-if="capacityPreview === null" role="status">{{ loading ? '正在读取库存…' : '库存暂不可用，可前往储备试算查看。' }}</p>
              <p v-else-if="!capacityPreview.length">还没有库存记录，可以先记一笔或导入库存。</p>
              <template v-else>
                <p>按全部库存估算 · 修为 1 → {{ OPERATOR_ELITE_MAX }}</p>
                <dl class="gp-onboarding-counts">
                  <div v-for="group in capacityPreview" :key="group.id"><dt>{{ [...group.name].join(' / ') }}</dt><dd><b>{{ formatNumber(group.count) }}</b> 人</dd></div>
                </dl>
              </template>
              </div>
              <button type="button" class="gp-btn" @click="setPlannerView('reserve')">去储备试算</button>
            </section>
          </div>
        </div>
        <div v-if="activePlan" v-show="plannerView === 'overall'" id="planner-overall-view" class="gp-view">
          <PlannerOverallSummary :today="plannerToday" :timeline="plannerTimeline" :status="plannerSimulation.status"
            :estimated="scheduledPlan" :preview="!fixedSchedule && !pausedPlan && !scheduleLoading" :awaiting-recalculation="!pausedPlan && plannerSimulation.awaitingRecalculation"
            :loading="!inventoryReady && (loading || targetLoading || cloudLoading || scheduleLoading)"
            :unavailable="Boolean(error || targetError || cloudError) || !inventoryReady" :money="aggregateMoney" :money-note="aggregateMoneyLabel"
            :cycle-note="plannerCycleNotice" :condition-summary="plannerConditionSummary"
            :strategy-disabled="cloudBlocked || !planRows.length" @strategy="toggleSettings" />
        </div>
        <div v-if="activePlan" v-show="plannerView === 'today'" id="planner-daily-view" class="gp-view">
          <div v-if="!pausedPlan && !planRows.length && !fixedSchedule" class="gp-card gp-empty gp-empty-flow gp-empty-plan">
            <h3>{{ cloudLoading ? '正在读取养成清单…' : '这份清单还没有密探' }}</h3>
            <p v-if="!cloudLoading">选好要养的密探和目标，就能排出每天刷什么。</p>
            <div v-if="!cloudLoading" class="gp-bar-actions">
              <button type="button" class="gp-btn gp-primary" :disabled="planPickerDisabled" @click="trainingPlanPickerRef?.openMemberPicker()"><Plus :size="15" aria-hidden="true" />添加密探</button>
              <button v-if="reserveAllowed" type="button" class="gp-btn" @click="setPlannerView('reserve')">去试算挑人</button>
            </div>
          </div>
          <template v-else>
            <PlannerNextStep v-if="!pausedPlan && !scheduledPlan && plannerNextAction.label && !inlineDraft" :action="plannerNextAction" :action-disabled="cloudBlocked" @action="plannerNextAction.run()">
              <details v-if="scheduleNeedsUpdate && scheduleDifferenceLabel" class="schedule-difference-details"><summary>查看库存差异</summary><p>{{ scheduleDifferenceLabel }}</p></details>
            </PlannerNextStep>
            <template v-if="!pausedPlan">
              <p v-if="!inlineDraft && currentDay.errors?.length" class="balance-warning" role="alert">{{ reviewingHistory ? '这一天的安排超出了体力。已过的日期不能修改，可以用上方按钮从今天重新安排。' : currentDay.errors.join('；') + '。当日与后续推进暂停，修正后重算。' }}</p>
              <p v-else-if="!inlineDraft && currentDay.paused" class="balance-warning" role="status">前面的日期有无效日程，修正后继续推进。</p>
              <p v-if="currentDay.legacy" class="planner-footnote">此日来自旧版手工日程，未记录历史库存，仅保留原安排。</p>
              <p v-if="reviewingHistory" class="planner-footnote">正在回顾已过日期的已保存安排与预测产出；「已过」不代表实际执行完成。</p>
              <p v-if="outsideManualDates.length" class="planner-footnote">周期外固定日仍保留，可查看或恢复推荐：<span v-for="date in outsideManualDates" :key="date" class="outside-manual-date"><time :datetime="date">{{ formatLongDate(date) }}</time><button type="button" class="workspace-link" :aria-label="'查看 ' + formatLongDate(date) + ' 日程'" :title="'查看 ' + formatLongDate(date) + ' 日程'" @click="selectDate(date)"><CalendarDays :size="18" aria-hidden="true" /></button></span></p>
              <p v-if="!reviewingHistory && currentDay.warnings?.length" class="planner-footnote">{{ currentDay.warnings.join('；') }}</p>
              <PlannerRecalculateNotice v-if="!inlineDraft && !scheduleLocked && pendingRecalculation" :date-label="currentDateLabel" :busy="schedulePending" :disabled="cloudBlocked || loading || targetLoading || Boolean(error) || scheduleDifferences.goalsChanged || currentDay.paused" @recalculate="recalculateFromCurrentDay" />
            </template>

            <div class="gp-today-grid">
              <section ref="dayPlanRef" class="gp-card gp-run-card" tabindex="-1" aria-label="当日安排">
                <p v-if="pausedPlan" class="gp-paused-note"><Pause :size="17" aria-hidden="true" />清单已暂停，暂停期间不排日程，继续后从当天重新安排。</p>
                <PlannerDateTabs v-else-if="plannerDates.length || pastScheduleCount" :dates="plannerDates" :pause-gaps="pauseGaps" :selected="selectedDate" :manual-plans="manuallyEditedDates" :preview-dates="derivedPreviewDates" :today="plannerToday" :fixed="Boolean(fixedSchedule)" :past-count="pastScheduleCount" :hide-past="hidePastSchedule" :reset-disabled="scheduleActionBlocked || scheduleLocked || Boolean(inlineDraft)" compact :start-date="scheduledPlan ? activePlan.startDate : ''" @reset="openScheduleAction('reset')" @toggle-history="openScheduleAction('history')" @select="selectDate" />
                <div v-if="!pausedPlan" class="gp-run-head">
                  <h3>{{ selectedDate === plannerToday && !scheduledPlan ? '今天刷这些' : shortDay(selectedDate) + ' 的安排' }}</h3>
                  <span v-if="manuallyEditedDates[selectedDate] && !inlineDraft" class="gp-manual-badge">手动改过</span>
                  <button v-if="!inlineDraft && !reviewingHistory" ref="dayEditRef" type="button" class="gp-btn gp-small"
                    :disabled="scheduleActionBlocked || scheduleLocked" :aria-describedby="scheduledPlan ? 'planner-start-edit-hint' : undefined" :title="scheduleLockMessage" @click="beginInlineEdit"><Pencil :size="14" aria-hidden="true" />{{ selectedDate === plannerToday ? '改今天' : '改这天' }}</button>
                </div>
                <p v-if="scheduledPlan" id="planner-start-edit-hint" class="gp-muted gp-start-edit-hint">开始清单后可修改每日安排。</p>
                <template v-if="!pausedPlan">
                  <ul class="gp-run-list" :class="{ 'is-editing': inlineDraft }">
                    <li v-for="{ spend, index } in shownDaySpends" :key="spend.id" :style="channelStyle(spend.colorKey)">
                      <span class="gp-run-identity"><span class="gp-run-name">{{ spendChannelName(spend) }}</span>
                        <span v-if="spendStageName(spend)" class="gp-run-stage">{{ spendStageName(spend) }}</span>
                      </span>
                      <div v-if="inlineDraft" class="gp-run-value">
                        <span class="gp-stepper">
                          <button type="button" :aria-label="'减少' + spendChannelName(spend)" :disabled="!spend.value || schedulePending" @click="stepRun(index, -1)"><Minus :size="14" aria-hidden="true" /></button>
                          <b>{{ spend.value }}</b>
                          <button type="button" :aria-label="'增加' + spendChannelName(spend)" :disabled="schedulePending" @click="stepRun(index, 1)"><Plus :size="14" aria-hidden="true" /></button>
                        </span>
                        <small>推荐 {{ recommendedValue('spends', spend) }}</small>
                      </div>
                      <span v-else class="gp-run-value">×{{ formatStamina(spend.value) }}</span>
                      <strong class="gp-run-cost">−{{ formatStamina(spend.value * spend.costPer) }}</strong>
                    </li>
                  </ul>
                  <p v-if="!shownDaySpends.length" class="gp-muted">这一天没有体力支出。</p>
                  <div v-if="inlineDraft" class="gp-quick-adds">
                    <span>常用</span>
                    <button type="button" class="gp-chip" :aria-pressed="draftHasMonthlyCard" @click="toggleDailyMonthlyCard">
                      <component :is="draftHasMonthlyCard ? Check : Plus" :size="14" aria-hidden="true" />每日月卡 +{{ monthlyChipAmount }}
                    </button>
                    <button type="button" class="gp-chip" :aria-pressed="draftHasDispatch" @click="toggleDailyDispatch">
                      <component :is="draftHasDispatch ? Check : Plus" :size="14" aria-hidden="true" />据点游历
                    </button>
                    <button type="button" class="gp-chip" @click="openEditOverlay('daily')"><Plus :size="14" aria-hidden="true" />其他支出或获取</button>
                    <button type="button" class="gp-link gp-daily-default gp-daily-default-inline" :disabled="scheduleActionBlocked || scheduleLocked" aria-haspopup="dialog" @click="inlineRoutineSettingsRef?.open('preferences')">设置每日默认</button>
                  </div>
                  <div class="gp-stamina-row">
                    <details class="gp-stamina">
                      <summary><b>体力</b><span>获取 {{ formatStamina(shownTotals.gains) }}</span><span>支出 {{ formatStamina(shownTotals.spends) }}</span><strong>结余 {{ signedNumber(shownTotals.balance) }}</strong><ChevronDown :size="15" aria-hidden="true" /></summary>
                      <div class="gp-stamina-items">
                        <span v-for="gain in shownDay.planned.gains.filter(item => item.value > 0)" :key="gain.id" :style="channelStyle(gain.colorKey)">{{ gain.label }} <b>+{{ formatStamina(energyFromGain(gain)) }}</b></span>
                        <span v-if="shownTotals.coinsSpent">白金币支出 <b>{{ formatNumber(shownTotals.coinsSpent) }}</b></span>
                        <button type="button" class="gp-link" @click="toggleSettings">月卡与常用支出</button>
                      </div>
                    </details>
                    <PlannerRoutineSettings v-if="inlineDraft" ref="inlineRoutineSettingsRef" editor-only :today="plannerToday" :last-date="customDailyLastDate" :preferences="plannerPreferences"
                      :levels="workspace.trainingLevels" :account-id="accountId" :plan-id="workspace.activePlanId"
                      :revision="workspace.revision" :disabled="scheduleActionBlocked || scheduleLocked" @save-preferences="saveRoutinePreferences">
                      <template #trigger="{ open }">
                        <button type="button" class="gp-link gp-daily-default" :disabled="scheduleActionBlocked || scheduleLocked" aria-haspopup="dialog"
                          @click="open">设置每日默认</button>
                      </template>
                    </PlannerRoutineSettings>
                  </div>
                </template>
                <p v-if="draftOutdated && !awaitingInlineSave" class="balance-warning" role="alert">当天的安排已更新。请取消这次草稿，再按最新安排修改。</p>
                <p v-if="inlineDraft && shownDay.errors.length" class="balance-warning" role="status">{{ shownDay.errors.join('；') }}</p>
                <div v-if="inlineDraft" class="gp-edit-foot">
                  <button type="button" class="gp-btn gp-ghost" :disabled="schedulePending" @click="restoreDraftRecommendation"><RotateCcw :size="14" aria-hidden="true" />恢复推荐</button>
                  <button type="button" class="gp-btn" :disabled="schedulePending" @click="cancelInlineEdit">取消</button>
                  <button type="button" class="gp-btn gp-primary" :disabled="inlineSaveDisabled" @click="saveInlineEdit">{{ selectedDate === plannerToday ? '保存今天' : '保存这天' }}</button>
                </div>
              </section>
              <section class="gp-card gp-mat-card" aria-label="材料进度">
                <div class="gp-mat-head">
                  <h3>{{ pausedPlan ? '材料进度' : selectedDate === plannerToday ? '今天刷完后' : '这天刷完后' }}</h3>
                  <span v-if="inlineDraft" class="gp-manual-badge gp-draft-badge">按改后的次数</span>
                  <span class="gp-material-legend"><i></i>已有<template v-if="!pausedPlan"><i></i>{{ selectedDate === plannerToday ? '今天新增' : '当日新增' }}</template></span>
                </div>
                <p v-if="!shownMaterials.length" class="gp-muted">{{ inventoryReady ? '暂无可展示的材料进度。' : '库存未确认，暂不能计算进度。' }}</p>
                <ul class="gp-mat-list">
                  <li v-for="row in (showAllMaterials ? shownMaterials : shownMaterials.slice(0, 6))" :key="row.id">
                    <img v-if="row.icon" :src="row.icon" alt="" width="40" height="40" @load="showItemIcon" @error="hideFailedItemIcon">
                    <div>
                      <div class="gp-mat-line"><b>{{ row.name }}</b><span>{{ row.percent == null ? '—' : row.percent + '%' }}</span></div>
                      <p><b v-if="!pausedPlan" :class="{ 'gp-muted': !row.produced }">+{{ formatResource(row.produced) }}</b><span>还差 <strong>{{ formatResource(row.remaining) }}</strong></span><span v-if="row.surplus > 0">富余 {{ formatResource(row.surplus) }}</span></p>
                      <span class="gp-mat-track" aria-hidden="true"><i :style="{ width: row.beforePercent + '%' }"></i><i v-if="!pausedPlan" :style="{ left: row.beforePercent + '%', width: row.todayPercent + '%' }"></i></span>
                    </div>
                  </li>
                </ul>
                <button v-if="shownMaterials.length > 6" type="button" class="gp-link" :aria-expanded="showAllMaterials" @click="showAllMaterials = !showAllMaterials">{{ showAllMaterials ? '收起材料' : '查看全部 ' + shownMaterials.length + ' 项材料' }}</button>
              </section>
            </div>
          </template>
        </div>
      </section>
      <Teleport to="body">
        <div v-if="viewMode === 'edit'" class="gp-overlay-mask" :class="{ 'is-short-viewport': shortViewport }" :style="viewportStyle" @focusin="revealFocusedControl" v-on="strategyBackdrop">
          <section ref="strategyPanel" class="growth-tracker gp-overlay-panel" role="dialog" aria-modal="true" aria-labelledby="gp-strategy-title" tabindex="-1">
            <header class="gp-overlay-head"><div><h3 id="gp-strategy-title">{{ plannerStep === 'daily' ? '其他支出或获取' : '排期策略' }}</h3><p v-if="plannerStep === 'daily'">{{ currentDateLabel }}</p></div><button type="button" class="gp-btn gp-icon touch-target" aria-label="关闭" :disabled="overlayBusy" @click="requestOverlayClose"><X :size="18" aria-hidden="true" /></button></header>
            <p v-if="planError && plannerStep !== 'daily'" class="planner-error" role="alert">{{ planError }}</p>
            <fieldset class="planner-cloud-fields" :disabled="cloudBlocked || (plannerStep === 'daily' && schedulePending)" :aria-busy="cloudLoading || schedulePending">
        <section v-if="viewMode === 'edit'" class="planner-view planner-edit" aria-label="体力规划编辑">
          <nav v-if="plannerStep !== 'daily'" class="planner-steps" aria-label="日程编辑步骤">
            <ol>
              <li v-for="(step, index) in plannerSteps" :key="step.id">
                <button type="button" :aria-current="plannerStep === step.id ? 'step' : undefined" :aria-controls="'planner-step-' + step.id" :disabled="scheduleLocked && step.id !== 'conditions'" @click="setPlannerStep(step.id)">
                  <span class="step-number" aria-hidden="true">{{ index + 1 }}</span><span>{{ step.label }}</span>
                </button>
              </li>
            </ol>
          </nav>
          <div ref="overlayBody" class="edit-grid" :class="{ 'has-roster': plannerStep === 'conditions' }" :tabindex="isPhone && plannerStep === 'conditions' ? -1 : null">
            <aside v-show="plannerStep === 'conditions'" class="planner-sidebar panel" :class="{ 'roster-expanded': mobileRosterOpen }">
              <button class="roster-toggle" type="button" :aria-expanded="mobileRosterOpen" aria-controls="planner-roster-content" @click="mobileRosterOpen = !mobileRosterOpen">
                <span class="roster-toggle-label">培养清单 <small>{{ orderedPlanRows.length }} 位</small></span>
                <span class="roster-toggle-action">{{ mobileRosterOpen ? '收起' : '管理' }}<ChevronDown :size="16" aria-hidden="true" /></span>
              </button>
              <div class="roster-preview" role="list" aria-label="清单成员">
                <span v-for="row in orderedPlanRows" :key="row.id" role="listitem" :aria-label="row.name || row.id" :title="row.name || row.id"><OperatorAvatar batch :operator-id="row.id" :avatar="row.avatar || ''" :name="row.name || row.id" :rarity="Number(row.rarity) || 3" aria-hidden="true" /></span>
              </div>
              <section id="planner-roster-content" class="side-section">
                <div class="side-title"><span>培养清单 <small>{{ orderedPlanRows.length }} 位</small></span><span class="side-hint">当前 → 目标</span></div>
                <div ref="rosterList" class="edit-roster">
                  <div v-for="(row, rowIndex) in orderedPlanRows" :key="row.id" :data-roster-id="row.id" class="edit-roster-item">
                    <div class="drag-handle" aria-hidden="true"><GripVertical :size="15" /></div>
                    <OperatorAvatar batch :operator-id="row.id" :avatar="row.avatar || ''" :name="row.name || row.id" :rarity="Number(row.rarity) || 3" />
                    <div class="edit-roster-name"><b>{{ row.name || row.id }}</b></div>
                    <div class="roster-move-actions" role="group" :aria-label="row.name + '排序'">
                      <button type="button" :disabled="cloudBlocked || schedulePending || rowIndex === 0" :aria-label="'上移' + row.name" title="上移" @click="moveRosterMember(row.id, -1)"><ChevronUp :size="16" aria-hidden="true" /></button>
                      <button type="button" :disabled="cloudBlocked || schedulePending || rowIndex === orderedPlanRows.length - 1" :aria-label="'下移' + row.name" title="下移" @click="moveRosterMember(row.id, 1)"><ChevronDown :size="16" aria-hidden="true" /></button>
                    </div>
                    <button type="button" class="roster-remove" :aria-label="'将 ' + (row.name || row.id) + ' 移出养成清单'" @click="closeEditOverlay(); removePlanMember(row)"><X :size="15" aria-hidden="true" /></button>
                    <div class="target-fields">
                      <label><span class="target-field-label">等级 <small>{{ row.level }} →</small></span><span class="progress-values"><input class="tracker-editable tracker-number-input" type="number" :min="row.level" max="100" step="1" :value="targetFor(row).level" :aria-label="row.name + '目标等级'" :disabled="cloudBlocked || schedulePending || targetLoading || targetBusyIds.has(row.id)" @change="setTarget(row, 'level', $event)" /></span></label>
                      <label><span class="target-field-label">修为 <small>{{ row.elite }} →</small></span><span class="progress-values"><input class="tracker-editable tracker-number-input" type="number" :min="row.elite" :max="targetEliteMax(row)" step="1" :value="targetFor(row).elite" :aria-label="row.name + '目标修为'" :disabled="cloudBlocked || schedulePending || targetLoading || targetBusyIds.has(row.id)" @change="setTarget(row, 'elite', $event)" /></span></label>
                      <label class="target-star"><span class="target-field-label">化极 <small>{{ starLabel(row.starLevel, row) }} →</small></span><span class="progress-values"><PlannerSelect class="target-star-select" compact :model-value="targetFor(row).starLevel" :options="starStagesFor(row).map(stage => ({ value: stage.value, label: starLabel(stage.value, row) }))" :label="row.name + '目标化极'" :disabled="cloudBlocked || schedulePending || targetLoading || targetBusyIds.has(row.id)" @update:model-value="setTarget(row, 'starLevel', $event)" /></span></label>
                    </div>
                  </div>
                </div>
                <button type="button" class="roster-add" aria-haspopup="dialog" :disabled="!activePlan || planPickerDisabled" @click="closeEditOverlay(); trainingPlanPickerRef?.openMemberPicker()"><Plus :size="18" aria-hidden="true" />新增密探</button>
              </section>
            </aside>
            <div class="editor-main">
              <section v-show="plannerStep === 'conditions'" id="planner-step-conditions" ref="plannerConditionsRef" class="planning-panel conditions-workspace" tabindex="-1" aria-label="规划条件">
  <div class="planning-mode" role="group" aria-label="规划模式"><button type="button" :class="{ active: !goalMode }" :aria-pressed="!goalMode" @click="goalMode = false"><CalendarDays :size="17" aria-hidden="true" />常规日程规划</button><button type="button" :class="{ active: goalMode }" :aria-pressed="goalMode" :disabled="scheduleLocked" @click="goalMode = true"><Target :size="17" aria-hidden="true" />按目标天数规划</button></div>
<section id="planning-conditions" class="conditions-content">
  <section class="condition-module strategy-conditions" aria-labelledby="core-conditions-title">
    <header class="condition-module-heading"><h3 id="core-conditions-title">{{ goalMode ? '你想多久养成？' : '你想怎么养？' }}</h3></header>
    <div v-if="!goalMode" class="strategy-cards" role="group" aria-label="培养策略">
      <button type="button" :class="{ active: strategy === 'overall' }" :aria-pressed="strategy === 'overall'" :disabled="scheduleActionBlocked || pausedPlan" @click="setStrategy('overall')"><Users :size="22" aria-hidden="true" /><span><b>整体完成</b><small>以整个清单尽早备齐材料为目标</small></span><Check v-if="strategy === 'overall'" :size="18" aria-hidden="true" /></button>
      <button type="button" :class="{ active: strategy === 'priority' }" :aria-pressed="strategy === 'priority'" :disabled="scheduleActionBlocked || pausedPlan" @click="setStrategy('priority')"><ListOrdered :size="22" aria-hidden="true" /><span><b>优先完成密探</b><small>按清单顺序优先备齐各密探材料</small></span><Check v-if="strategy === 'priority'" :size="18" aria-hidden="true" /></button>
    </div>
<div v-if="goalMode" class="goal-conditions">
  <div class="settings-block-head"><h3>目标天数</h3><span>独立试算</span></div>
  <div class="goal-days-field"><label for="goal-days">从今天起的目标天数</label><div ref="goalDatePickerWrap" class="goal-days-input-wrap" @keydown.esc.prevent.stop="closeGoalDatePicker()"><input id="goal-days" type="number" min="1" max="90" step="1" v-model.number.lazy="goalDays" /><button ref="goalDateTrigger" type="button" class="goal-date-trigger" aria-label="选择养成截止日期" :aria-expanded="goalDatePickerOpen" aria-controls="goal-date-picker" @click="toggleGoalDatePicker"><CalendarDays :size="17" aria-hidden="true" /></button><div v-if="goalDatePickerOpen" id="goal-date-picker" ref="goalDatePickerRef" class="goal-date-popover" role="dialog" aria-labelledby="goal-date-picker-title">
    <header class="goal-calendar-context"><h4 id="goal-date-picker-title">选择养成截止日期</h4></header>
    <div class="goal-calendar-heading"><button type="button" aria-label="上个月" :disabled="!goalDatePickerCanPrevious" @click="changeGoalDatePickerMonth(-1)"><ChevronLeft :size="18" aria-hidden="true" /></button><strong aria-live="polite">{{ goalDatePickerYear }} 年 {{ goalDatePickerMonth + 1 }} 月</strong><button type="button" aria-label="下个月" :disabled="!goalDatePickerCanNext" @click="changeGoalDatePickerMonth(1)"><ChevronRight :size="18" aria-hidden="true" /></button></div>
    <div class="goal-calendar-week" aria-hidden="true"><span v-for="day in ['一', '二', '三', '四', '五', '六', '日']" :key="day">{{ day }}</span></div>
    <div class="goal-calendar-days"><span v-for="blank in goalDatePickerOffset" :key="`goal-blank-${blank}`" /><button v-for="day in goalDatePickerDays" :key="day" :data-goal-day="day" :tabindex="day === goalDatePickerFocusedDay ? 0 : -1" :class="{ selected: goalDatePickerKey(day) === goalCompletionDate, today: goalDatePickerKey(day) === plannerToday }" :disabled="!isGoalDateSelectable(day)" :aria-label="`${goalDatePickerYear} 年 ${goalDatePickerMonth + 1} 月 ${day} 日`" :aria-pressed="goalDatePickerKey(day) === goalCompletionDate" :aria-current="goalDatePickerKey(day) === plannerToday ? 'date' : undefined" @keydown="moveGoalDatePickerDay($event, day)" @click="selectGoalDatePickerDay(day)">{{ day }}</button></div>
    <button type="button" class="goal-today-button" @click="selectGoalDatePickerToday">回到今天</button>
  </div></div></div>
  <p class="goal-completion-date">截止日期：<time :datetime="goalCompletionDate">{{ goalCompletionDate }}</time></p>
  <p class="goal-date-help">日期按“含今天”换算，最多支持 90 天。试算计入持续每日安排，不套用逐日手工修改。</p>
  <div class="goal-shortcuts"><button v-for="days in [7, 10, 14, 21]" :key="days" type="button" :class="{ active: Number(goalDays) === days }" @click="goalDays = days">{{ days }} 天</button></div>
</div>
    <details v-if="goalMode" class="reserve-details" @invalid.capture="$event.currentTarget.open = true"><summary>体力储备 <span>额外体力 {{ goalInitialExtra }} · 待领取 {{ goalReserveSources.length }} 笔</span></summary>
<section class="reserve-management" aria-labelledby="reserve-management-title">
  <div class="reserve-management-heading"><div><h3 id="reserve-management-title">体力储备</h3><p>已到账体力用于第一天；未领取储备会安排到需要的日期，每笔一次领完。</p></div><span class="reserve-total">待领取 {{ goalReserveSources.length }} 笔 · {{ goalReserveSources.reduce((sum, source) => sum + Math.max(0, Number(source.amount) || 0), 0) }} 体力</span></div>
  <div class="reserve-management-body">
    <div class="reserve-initial"><label for="goal-initial-extra">起始日额外体力</label><div class="reserve-amount"><input id="goal-initial-extra" type="number" min="0" max="99999" step="1" v-model.number.lazy="goalInitialExtra" /><span>体力</span></div><p>已经到账，仅第一天可用，不跨日结转。</p></div>
    <div class="reserve-packs"><div class="reserve-packs-heading"><h4>待领取储备</h4><button type="button" class="workspace-link" aria-label="添加储备" title="添加储备" @click="addGoalReserve"><Plus :size="18" aria-hidden="true" /></button></div>
      <p v-if="!goalReserveSources.length" class="reserve-empty">可添加礼包、邮件或道具，每条代表一次可独立领取的整笔体力。</p>
      <div class="reserve-pack-list"><div v-for="(source, index) in goalReserveSources" :key="source.id" class="reserve-pack-row">
        <input v-model.lazy="source.name" maxlength="32" class="reserve-pack-name" :aria-label="'第 ' + (index + 1) + ' 条储备名称'" />
        <div class="reserve-amount"><input type="number" min="1" max="99999" step="1" v-model.number.lazy="source.amount" :aria-label="'第 ' + (index + 1) + ' 条储备体力数量'" /><span>体力</span></div>
        <button type="button" class="workspace-link reserve-remove" :aria-label="'删除第 ' + (index + 1) + ' 条储备'" :title="'删除第 ' + (index + 1) + ' 条储备'" @click="goalReserveSources.splice(index, 1)"><X :size="18" aria-hidden="true" /></button>
      </div></div>
    </div>
  </div>
</section>
    </details>
  </section>
  <PlannerRoutineSettings ref="routineSettingsRef" :today="plannerToday" :last-date="customDailyLastDate" :preferences="plannerPreferences" :levels="workspace.trainingLevels" :account-id="accountId" :plan-id="workspace.activePlanId" :revision="workspace.revision" :disabled="scheduleActionBlocked || pausedPlan" @save-preferences="saveRoutinePreferences" @save-levels="saveTrainingLevels">
    <template #cards>
      <button type="button" class="condition-summary-card" aria-haspopup="dialog" :disabled="scheduleActionBlocked || scheduleLocked || goalMode" @click="customDailyRef?.open()">
        <span class="condition-summary-icon"><CircleMinus :size="22" aria-hidden="true" /></span>
        <span class="condition-summary-copy"><b>持续每日支出</b><span>{{ customRuleEntries.length ? customRuleEntries.length + ' 项安排' : '暂无' }}</span></span>
        <ChevronRight :size="18" aria-hidden="true" />
      </button>
      <button type="button" class="condition-summary-card" aria-haspopup="dialog" :disabled="templatesLoading || !templateOwner" @click="templateManagerRef?.open()">
        <span class="condition-summary-icon"><Bookmark :size="22" aria-hidden="true" /></span>
        <span class="condition-summary-copy"><b>常用支出</b><span>{{ templatesLoading ? '正在读取…' : templateError ? '读取失败，点击恢复' : commonSpendTemplates.length + ' 项模板' }}</span></span>
        <ChevronRight :size="18" aria-hidden="true" />
      </button>
    </template>
  <div v-if="customRuleEntries.length" class="custom-rule-list"><span>持续每日安排</span><button v-for="item in customRuleEntries" :key="item.id" type="button" class="workspace-link workspace-text" :disabled="scheduleActionBlocked || scheduleLocked || goalMode" @click="customDailyRef?.open(item)">{{ item.label }} · {{ item.dailyStatus }} · 管理每日安排</button></div>
  </PlannerRoutineSettings>
  <PlannerDailySources ref="dailySourcesRef" :retry-scope="sourceSyncRetry" :sources="workspace.staminaSources" :account-id="accountId" :plan-id="workspace.activePlanId" :revision="workspace.revision" :game="game" :today="plannerToday" :selected-date="selectedDate" :gains="currentDay?.planned.gains || []" :disabled="scheduleActionBlocked || pausedPlan" :allow-application="!goalMode && !scheduleLocked" :preview-only="scheduledPlan" :preview="visibleDailySourcePreview" @save="saveDailySources" @preview="previewDailySources" @apply="applyDailySources" @clear-preview="dailySourcePreview = null" />
</section>
              </section>
              <section v-show="plannerStep === 'comparison'" id="planner-step-comparison" ref="plannerComparisonRef" class="planning-panel planner-comparison-step" tabindex="-1" aria-label="方案对比">
                <div class="planning-condition-summary"><p>{{ inlineChanged ? '先保存或取消当天修改，再比较和采用方案。' : plannerConditionSummary }}</p><button type="button" class="gp-link" @click="setPlannerStep('conditions')">修改条件</button></div>
          <PlannerExactOptimizer ref="optimizer" embedded @keep="closeEditOverlay" date-selection-hint="可在「今日」日期条切换对比起点。" :input="exactPlannerInput" :agent-names="exactAgentNames" :date-label="goalMode ? formatLongDate(plannerToday) : currentDateLabel" :disabled="scheduleLocked || cloudBlocked || schedulePending || inlineChanged || loading || targetLoading || Boolean(error) || (!goalMode && (currentDay.paused || scheduleDifferences.goalsChanged))" @apply="adoptExactPlan" @apply-alternative="adoptDeadlineAlternative">
            <template v-if="showMonthlyCardHint" #calculation-note>
              历练按每类每日 5 次推荐。昭阳生效当天每类可刷 6 次。
              <button type="button" class="monthly-card-hint-action" :disabled="scheduleActionBlocked || reviewingHistory" @click="openDailySettings('monthly')">设置月卡</button>
              <button type="button" class="monthly-card-hint-action" @click="dismissMonthlyCardHint">不再提示</button>
            </template>
          </PlannerExactOptimizer>
              </section>
              <section v-show="plannerStep === 'daily'" id="planner-step-daily" ref="plannerDailyRef" class="planner-daily-step" tabindex="-1" aria-label="编辑每日">
          <details ref="fixedLedgerRef" class="fixed-ledger">
            <summary><strong>固定收支</strong><span>获取 {{ formatStamina(fixedLedgerTotals.gains) }} · 支出 {{ formatStamina(fixedLedgerTotals.spends) }}</span><ChevronDown :size="16" aria-hidden="true" /></summary>
            <p class="ledger-scope-note">已计入当日合计。这里只调整选中日期，不改变每日规则；过去记录只读。</p>
            <div v-for="row in fixedLedgerRows" :key="row.kind + row.entry.id" class="fixed-ledger-row" :class="{ 'spend-added': row.kind === 'spends' && highlightedSpendId === row.entry.id }">
              <span>{{ row.entry.label }}<small v-if="row.kind === 'spends'"> · {{ formatStamina(row.entry.value * row.entry.costPer) }} 体力</small><small v-for="(amount, id) in row.entry.yield" :key="id"> · {{ resourceName(id) }} {{ amount * row.entry.value }}</small><small v-if="row.entry.value !== row.entry.rec"> · 当天已调整</small></span>
              <div class="fixed-day-count">仅当天<PlannerLedgerStepper :id="(row.kind === 'gains' ? 'gain' : 'spend') + '-value-' + row.index" :label="row.entry.label + '当天数量'" :value="row.entry.value" :disabled="scheduleActionBlocked || reviewingHistory" @change="setLedgerValue(row.kind, row.index, $event)" />{{ row.kind === 'spends' || row.entry.kind === 'count' ? '次' : '体力' }}</div>
              <button type="button" class="action-button" :disabled="scheduleActionBlocked || reviewingHistory" @click="skipFixedDayRow(row)">当天跳过</button>
              <button type="button" class="action-button" :disabled="scheduleActionBlocked || reviewingHistory" @click="openDailySettings(row.kind === 'spends' ? row.entry.custom ? 'custom' : 'routine' : ['monthly-card-daily', 'monthly-card-shop'].includes(row.entry.id) ? 'monthly' : row.entry.id === 'buy' ? 'routine' : 'sources', row.entry)">修改每日规则</button>
            </div>
            <p v-if="!fixedLedgerRows.length" class="ledger-scope-note">当天没有固定收支。</p>
          </details>
          <div class="edit-simulation"><div class="ledger-grid">
<section class="planner-card ledger-card">
  <div class="ledger-heading"><h3>当天额外获取</h3><button type="button" class="gp-link" :disabled="scheduleActionBlocked || reviewingHistory" @click="openDailySettings('monthly')">设置每日月卡</button></div>
  <template v-for="(gain, index) in shownDay.planned.gains" :key="gain.id"><template v-if="!isFixedLedgerEntry('gains', gain)">
  <PlannerCustomEntry v-if="gain.custom" :entry="gain" kind="gain" :index="index" :total="energyFromGain(gain)" :disabled="cloudBlocked || loading || targetLoading || Boolean(error) || reviewingHistory"
    @change-name="updateCustomName('gains', index, $event)" @change-value="setLedgerValue('gains', index, $event)" @remove="removePlanRow('gains', index)" />
  <div v-else class="ledger-row">
    <div class="ledger-label-wrap"><span class="channel-label" :class="gain.colorKey" :style="channelStyle(gain.colorKey)"><i></i>{{ gain.label }}</span></div>
    <PlannerLedgerStepper :id="'gain-value-' + index" :label="gain.label + '数量'" :value="gain.value" :step="gain.kind === 'count' ? 1 : 10" :disabled="scheduleActionBlocked || reviewingHistory" @change="setLedgerValue('gains', index, $event)" />
    <span class="ledger-unit">{{ gain.kind === 'count' ? '次' : '体力' }}</span>
    <span class="recommendation" :class="{ 'matches-plan': gain.value === recommendedValue('gains', gain) }">推荐 {{ recommendedValue('gains', gain) }}</span>
    <button type="button" class="row-remove" :aria-label="'移除 ' + gain.label" @click="removePlanRow('gains', index)"><X :size="14" aria-hidden="true" /></button>
  </div>
</template></template>
  <div class="add-wrap">
    <button type="button" class="add-button" :aria-expanded="addMenu === 'gain'" @click="toggleAddMenu('gain')"><component :is="addMenu === 'gain' ? ChevronUp : Plus" :size="15" aria-hidden="true" />{{ addMenu === 'gain' ? '收起' : '添加获取' }}</button>
    <div v-if="addMenu === 'gain'" ref="gainPanelRef" class="spend-add-panel spend-channel-grid" role="group" aria-label="选择获取项目">
      <button v-for="channel in GAIN_CHANNELS" :key="channel.id" type="button" :class="{ 'temporary-entry': channel.id === 'custom' }" :style="channelStyle(channel.colorKey)" @click="addGain(channel.id)">
        <template v-if="channel.id === 'custom'"><Plus :size="14" aria-hidden="true" />新建自定义来源</template>
        <template v-else><span class="channel-label"><i></i>{{ channel.label }}</span><small v-if="shownDay.planned.gains.some(item => item.id === channel.id)">已加</small></template>
      </button>
    </div>
  </div>
</section>
<section class="planner-card ledger-card">
  <div class="ledger-heading"><h3>当天支出与历练</h3><button type="button" class="gp-link" :disabled="scheduleActionBlocked || templatesLoading || !templateOwner" @click="openDailySettings('templates')">管理常用支出</button></div>
  <template v-for="(spend, index) in shownDay.planned.spends" :key="spend.id"><template v-if="!isFixedLedgerEntry('spends', spend)">
  <PlannerCustomEntry v-if="spend.custom" :class="{ 'spend-added': highlightedSpendId === spend.id }" :entry="spend" kind="spend" :index="index" :total="spend.value * spend.costPer" :resources="yieldResourceOptions" :resource-name="resourceName" :disabled="cloudBlocked || schedulePending || loading || targetLoading || Boolean(error) || reviewingHistory"
    @change-name="updateCustomName('spends', index, $event)" @change-value="setLedgerValue('spends', index, $event)" @change-cost="updateSpendCost(index, $event)"
    @change-yield="(id, event) => updateSpendYield(index, id, event)" @add-yield="addSpendYield(index, $event)" @remove-yield="removeSpendYield(index, $event)" @remove="removePlanRow('spends', index)">
    <button type="button" class="workspace-link workspace-text" :disabled="templatesBlocked || reviewingHistory" @click="pinCustomSpend(spend)">固定到支出列表</button>
    <button type="button" class="workspace-link workspace-text" :disabled="scheduleActionBlocked || reviewingHistory || goalMode" @click="openDailySettings('custom', spend)">设为持续每日安排</button>
    <PlannerRepeatedSpend :entry="spend" :date="selectedDate" :today="plannerToday" :last-date="repeatLastDate" :account-id="accountId" :plan-id="workspace.activePlanId" :schedule="fixedSchedule" :resource-name="resourceName" :disabled="scheduleActionBlocked || reviewingHistory || goalMode || scheduleDifferences.goalsChanged" :blocked-reason="reviewingHistory ? '已过日期不能修改' : goalMode ? '请先切换至常规日程规划' : scheduleDifferences.goalsChanged ? '请先更新当前日程' : ''" @apply="(request, context, done) => applyRepeatedSpend(request, context, done, spend)" />
  </PlannerCustomEntry>
  <div v-else class="ledger-row spend-ledger-row" :class="{ 'spend-added': highlightedSpendId === spend.id }">
    <div class="ledger-label-wrap"><span class="channel-label" :class="spend.colorKey" :style="channelStyle(spend.colorKey)"><i></i><span class="spend-name"><b>{{ spendChannelName(spend) }}</b><span v-if="spendStageName(spend)" class="spend-stage">{{ spendStageName(spend) }}</span></span></span><PlannerRepeatedSpend v-if="spend.kind === 'stage624'" :entry="spend" :date="selectedDate" :today="plannerToday" :last-date="repeatLastDate" :account-id="accountId" :plan-id="workspace.activePlanId" :schedule="fixedSchedule" :disabled="scheduleActionBlocked || reviewingHistory || goalMode || scheduleDifferences.goalsChanged" @apply="applyRepeatedSpend" @release="releaseFixedSpend(index)" /></div>
    <PlannerLedgerStepper :id="'spend-value-' + index" :label="spend.label + '次数'" :value="spend.value" :disabled="scheduleActionBlocked || reviewingHistory" @change="setLedgerValue('spends', index, $event)" />
    <span class="ledger-unit">次</span>
    <span class="recommendation" :class="{ 'matches-plan': spend.value === recommendedValue('spends', spend) }">推荐 {{ recommendedValue('spends', spend) }}</span>
    <button type="button" class="row-remove" :aria-label="'移除 ' + spend.label" :disabled="schedulePending" @click="removePlanRow('spends', index)"><X :size="14" aria-hidden="true" /></button>
  </div>
</template></template>
<div class="spend-add-area" @keydown.esc.prevent.stop="closeSpendMenu">
  <p v-for="item in dayRuleOverrides" :key="item.id" class="ledger-scope-note">{{ shownDay.planned.spends.some(spend => spend.id === item.id) ? '当天已单独修改：' : '当天已跳过：' }}{{ item.label }} <button type="button" class="workspace-link workspace-text" :disabled="scheduleActionBlocked || reviewingHistory" @click="restoreDailyRule(item.id)">恢复每日安排</button></p>
  <button ref="spendAddRef" type="button" class="add-button" aria-controls="planner-spend-menu" :aria-expanded="addMenu === 'spend'" @click="toggleAddMenu('spend')"><component :is="addMenu === 'spend' ? ChevronUp : Plus" :size="15" aria-hidden="true" />{{ addMenu === 'spend' ? '收起' : '添加支出' }}</button>
  <section v-if="addMenu === 'spend'" id="planner-spend-menu" ref="spendPanelRef" class="spend-add-panel" aria-label="选择支出项目" :aria-labelledby="pendingSpendChannel ? 'spend-panel-title' : undefined" :aria-busy="schedulePending">
    <div v-if="pendingSpendChannel" class="spend-panel-heading">
      <button type="button" class="spend-back" :disabled="schedulePending" @click="backToSpendChannels"><ChevronLeft :size="16" aria-hidden="true" />返回渠道</button>
      <h4 id="spend-panel-title">{{ pendingTrainingGroup ? pendingTrainingGroup.name + '历练 · 选择层数' : '临时支出' }}</h4>
    </div>
    <template v-if="pendingTrainingGroup">
      <div v-if="addTrainingStages.length" class="spend-stage-grid" role="group" :aria-label="pendingTrainingGroup.name + '历练层数'">
        <button v-for="stage in addTrainingStages" :key="stage.level" type="button" :aria-pressed="selectedSpendStage === stage.level" :disabled="schedulePending" @click="selectedSpendStage = stage.level">{{ stage.name.replace(/第\s*(\d+)\s*层/, '$1 层') }}</button>
      </div>
      <p v-else class="spend-inline-error" role="alert">当前没有可选择的层数，请先在「规划条件」核实目前能刷的关卡。</p>
      <div class="spend-panel-actions"><span v-if="selectedTrainingSpend">预计消耗 <b>{{ formatStamina(selectedTrainingSpend.costPer) }}</b> 体力 / 次</span><span v-else>请选择层数后添加</span><button type="button" class="action-button primary" :disabled="schedulePending || !selectedTrainingSpend" @click="addTrainingSpend(selectedSpendStage)">添加到支出</button></div>
    </template>
    <form v-else-if="spendDraft" class="spend-draft-form" aria-label="添加自定义支出" :aria-describedby="spendAddError ? 'planner-spend-add-error' : undefined" @submit.prevent="addCustomSpend">
      <PlannerCustomEntry :entry="spendDraft" kind="spend" :index="shownDay.planned.spends.length" :total="spendDraft.value * spendDraft.costPer" :resources="yieldResourceOptions" :resource-name="resourceName" :disabled="schedulePending" draft
        @change-name="spendDraft.name = spendDraft.label = $event.target.value"
        @change-value="spendDraft.value = draftNumber($event)" @change-cost="spendDraft.costPer = draftNumber($event)"
        @change-yield="(id, event) => spendDraft.yield[id] = draftNumber(event)" @add-yield="spendDraft.yield[$event] = 1" @remove-yield="delete spendDraft.yield[$event]" />
      <div class="spend-panel-actions"><button type="button" class="action-button" :disabled="schedulePending" @click="backToSpendChannels">取消</button><button type="submit" class="action-button primary" :disabled="schedulePending">添加到支出</button></div>
    </form>
    <div v-else class="spend-channel-grid">
      <button v-for="channel in SPEND_CHANNELS.filter(item => item.id !== 'custom')" :key="channel.id" type="button" :style="channelStyle(channel.colorKey)" :disabled="schedulePending" @click="addSpend(channel.id)"><span class="channel-label" :class="channel.colorKey" :style="channelStyle(channel.colorKey)"><i></i>{{ channel.label }}</span><ChevronRight v-if="channel.kind === 'training'" :size="14" aria-hidden="true" /><span v-if="channel.kind === 'training'" class="spend-next-label">选层数</span></button>
      <button v-for="item in commonSpendTemplates" :key="item.id" type="button" :disabled="schedulePending || templatesBlocked" :style="channelStyle('custom')" @click="addCommonSpend(item)"><span class="channel-label custom common-spend-label"><i></i>{{ item.label }}</span><small>常用</small></button>
      <button type="button" class="temporary-entry" :disabled="schedulePending" @click="addSpend('custom')"><Plus :size="14" aria-hidden="true" />临时支出（只记{{ selectedDate === plannerToday ? '今天' : '这天' }}）</button>
    </div>
    <p v-if="templatesLoading" role="status">正在读取常用支出…</p>
    <p v-if="templateError" class="spend-inline-error" role="alert">{{ templateError }} <button type="button" class="workspace-link workspace-text" @click="templateManagerRef?.open()">恢复常用支出</button></p>
  </section>
  <p v-if="spendAddError || (addMenu === 'spend' && spendBlockedReason)" id="planner-spend-add-error" class="spend-inline-error" role="alert">{{ spendAddError || spendBlockedReason }}</p>
  <p v-else-if="spendFeedback" class="spend-save-status" role="status">{{ spendFeedback }}</p>
</div>
</section>
<button v-if="futureManualCount" type="button" class="gp-link" :disabled="inlineChanged || schedulePending" @click="clearFutureManualPlans"><RotateCcw :size="14" aria-hidden="true" />清除后续 {{ futureManualCount }} 个固定日</button>
</div>
<CultivationProgress :rows="shownMaterials" :today="selectedDate === plannerToday" :inventory-ready="inventoryReady" />
          </div>
              </section>
            </div>
          </div>
        </section>
            </fieldset>
            <template v-if="plannerStep === 'daily'">
              <div v-if="scheduleState.error" class="overlay-error" role="alert">
                <span>日程尚未确认保存，修改还在。{{ scheduleState.error.message }}</span>
                <button type="button" class="gp-link" :disabled="overlayBusy" @click="recover('schedule')">重试</button>
                <button type="button" class="gp-link" :disabled="overlayBusy" @click="focusScheduleRecovery">查看云端同步</button>
              </div>
              <div v-else-if="!overlayBusy && (inlineSaveError || draftOutdated || shownDay.errors.length)" class="overlay-error" role="alert">
                {{ draftOutdated ? '当天安排已更新，请返回当天并取消旧草稿后再修改。' : shownDay.errors.join('；') || inlineSaveError }}
                <button v-if="inlineSaveError" type="button" class="gp-link" :disabled="inlineSaveDisabled" @click="saveInlineEdit">重试</button>
              </div>
              <footer class="overlay-footer">
                <p role="status"><i v-if="inlineChanged" class="dirty-dot" aria-label="有未保存的修改" />获取 <b class="gain">{{ formatStamina(todayTotals.gains) }}</b> · 支出 <b class="spend">{{ formatStamina(todayTotals.spends) }}</b> ·
                  <span :class="{ spend: todayTotals.balance < 0 }">{{ todayTotals.balance < 0 ? '超出可用' : '结余' }} {{ formatStamina(Math.abs(todayTotals.balance)) }}</span>
                </p>
                <button type="button" class="gp-btn" :disabled="overlayBusy" @click="closeEditOverlay">返回当天</button>
                <button type="button" class="gp-btn gp-primary" :aria-busy="overlayBusy" :disabled="inlineSaveDisabled" @click="saveInlineEdit">{{ overlayBusy ? '保存中…' : selectedDate === plannerToday ? '保存今天' : '保存这天' }}</button>
              </footer>
            </template>
            <footer v-else-if="plannerStep === 'conditions'" class="overlay-footer">
              <p>{{ scheduleLockMessage || (goalMode ? '目标截止日期 ' + goalCompletionDate : estimateDateLabel ? '预计 ' + estimateDaysLabel + ' · ' + addDays(estimateStartDate, plannerSimulation.etaDays - 1) : estimateDaysLabel) }}</p>
              <button v-if="dailySettingsOrigin" type="button" class="gp-btn" :disabled="overlayBusy" @click="returnToDaily">返回每日记录</button>
              <button v-else type="button" class="gp-btn" :disabled="overlayBusy" @click="closeEditOverlay">取消</button>
              <button type="button" class="gp-btn gp-primary" :disabled="scheduleLocked || cloudBlocked || overlayBusy" @click="setPlannerStep('comparison')">下一步：方案对比<ChevronRight :size="16" aria-hidden="true" /></button>
            </footer>
            <footer v-else class="overlay-footer comparison-footer">
              <button type="button" class="gp-btn" @click="setPlannerStep('conditions')"><ChevronLeft :size="16" aria-hidden="true" />上一步</button>
              <button type="button" class="gp-btn gp-primary" :disabled="!optimizer?.canAdopt" @click="optimizer.adopt()">{{ optimizer?.adoptLabel }}</button>
            </footer>
          </section>
        </div>
      </Teleport>
    </template>

    </div>
    <PlannerCustomSpendManager ref="templateManagerRef" :templates="commonSpendTemplates" :owner="templateOwner" :busy="templateState.saving || templatesLoading" :error="templateError" :resources="yieldResourceOptions" :resource-name="resourceName" @save="saveCommonSpends" @retry="recoverCommonSpends('retry', $event)" @discard="recoverCommonSpends('discard', $event)" />
    <PlannerCustomDailySpend ref="customDailyRef" :rules="customRules" :templates="commonSpendTemplates" :today="plannerToday" :date="selectedDate" :last-date="customDailyLastDate" :context-key="customDailyContext" :disabled="scheduleActionBlocked || scheduleLocked || goalMode" :resource-name="resourceName" :resources="yieldResourceOptions" @preview="previewCustomDaily" @apply="applyCustomDaily" />
    <Teleport to="body">
      <div v-if="props.active && props.isLoggedIn && props.accountId && scheduleSaveStatus && !(viewMode === 'edit' && plannerStep === 'daily')" v-planner-save-toast-body class="planner-save-toast" :class="'is-' + scheduleSaveStatus">
        <RefreshCw v-if="scheduleSaveStatus === 'saving'" class="planner-save-icon spin" :size="22" aria-hidden="true" />
        <Check v-else-if="scheduleSaveStatus === 'saved'" class="planner-save-icon is-success" :size="22" aria-hidden="true" />
        <CircleAlert v-else class="planner-save-icon is-error" :size="22" aria-hidden="true" />
        <div class="planner-save-copy" :role="scheduleSaveStatus === 'error' ? 'alert' : 'status'" aria-live="polite">
          <strong>{{ scheduleSaveStatus === 'saving' ? (fixedSchedule ? '正在保存日程…' : '正在保存规划条件…') : scheduleSaveStatus === 'saved' ? scheduleSavedMessage : (fixedSchedule ? '日程尚未确认保存' : '规划条件尚未确认保存') }}</strong>
          <span v-if="scheduleSaveStatus === 'saving'">请稍候</span>
          <span v-else-if="scheduleSaveStatus === 'error'">请重试或查看云端同步提示</span>
        </div>
        <button v-if="scheduleSaveStatus === 'saved' && undoWorkspace" type="button" class="planner-save-retry" @click="undoPlanChange">撤销</button>
        <button v-if="scheduleSaveStatus === 'error'" type="button" class="planner-save-retry" @click="recover('schedule')">重试</button>
      </div>
      <dialog ref="scheduleActionDialog" class="tracker-remove-dialog schedule-action-dialog" aria-labelledby="schedule-action-title" aria-describedby="schedule-action-description" @cancel.prevent="closeScheduleAction">
        <div class="tracker-remove-dialog-head"><div><span class="section-kicker">日程操作</span><h3 id="schedule-action-title">{{ scheduleActionTitle }}</h3></div><button type="button" class="tracker-dialog-close" aria-label="关闭" @click="closeScheduleAction"><X :size="17" aria-hidden="true" /></button></div>
        <div class="tracker-remove-dialog-body"><Info :size="18" aria-hidden="true" /><p id="schedule-action-description">{{ scheduleActionDescription }}</p></div>
        <p v-if="scheduleAction === 'reset' && planError" class="tracker-remove-dialog-error" role="alert">{{ planError }}</p>
        <div class="tracker-remove-dialog-actions"><button type="button" class="tracker-dialog-button ghost" autofocus @click="closeScheduleAction">取消</button><button type="button" class="tracker-dialog-button primary" :class="{ danger: scheduleAction === 'reset' }" :disabled="scheduleAction === 'reset' && scheduleActionBlocked" @click="confirmScheduleAction">{{ scheduleAction === 'reset' ? '从今天重新安排' : scheduleActionTitle }}</button></div>
      </dialog>
      <Transition name="tracker-dialog">
        <div v-if="removePromptRow" class="tracker-remove-dialog-mask">
          <div class="tracker-remove-dialog" role="dialog" aria-modal="true" aria-labelledby="tracker-remove-dialog-title" @keydown.esc.prevent="closeRemovePrompt">
            <div class="tracker-remove-dialog-head">
              <div>
                <span class="section-kicker">清单操作</span>
                <h3 id="tracker-remove-dialog-title">移出养成清单</h3>
              </div>
              <button type="button" class="tracker-dialog-close" aria-label="关闭" :disabled="removePromptBusy" @click="closeRemovePrompt"><X :size="17" aria-hidden="true" /></button>
            </div>
            <div class="tracker-remove-dialog-body">
              <CircleAlert :size="18" aria-hidden="true" />
              <div>
                <p>要同时将「{{ removePromptRow.name || removePromptRow.id }}」的养成状态改为已毕业吗？</p>
              </div>
            </div>
            <p v-if="removePromptError" class="tracker-remove-dialog-error" role="alert">{{ removePromptError }}</p>
            <div class="tracker-remove-dialog-actions">
              <button type="button" class="tracker-dialog-button ghost" :disabled="removePromptBusy" @click="closeRemovePrompt">取消</button>
              <button type="button" class="tracker-dialog-button discard" :disabled="removePromptBusy" @click="confirmRemove(false)">仅从清单中移除</button>
              <button ref="removePromptConfirm" type="button" class="tracker-dialog-button primary" :disabled="removePromptBusy" @click="confirmRemove(true)">{{ removePromptBusy ? '保存中…' : '标记已毕业并移除' }}</button>
            </div>
          </div>
        </div>
      </Transition>
    </Teleport>
  </section>
</template>

<script setup>
import { createUuid } from '../../utils/createUuid.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'
import { downloadJson } from '../../utils/downloadFile.js'
import { operatorHuaji, operatorHuajiMax, operatorHuajiDisplayLabel, operatorHuajiAction, operatorAwakeningSupported } from '../../utils/operatorHuaji.js'
import { isMovieOperator } from '../../utils/operatorForms.js'
import { normalizeGrowthTarget, sharedPlanCalculations, growthHuajiProgress } from '../../data/operatorPlanGrowth.js'

import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import Sortable from 'sortablejs'
import { Bookmark, CircleMinus, GripVertical, CalendarDays, Check, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, CircleAlert, Ellipsis, Info, ListOrdered, Minus, Pause, Pencil, Plus, RefreshCw, RotateCcw, SlidersHorizontal, Trash2, Users, Target, X } from '@lucide/vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import OperatorAvatar from './OperatorAvatar.vue'
import OperatorGrowthActionPopover from './OperatorGrowthActionPopover.vue'
import OperatorReserveTab from './OperatorReserveTab.vue'
import { dialog } from '../../utils/dialog.js'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { onBeforeRouteLeave } from 'vue-router'
import { reserveStockAfterPlans } from '../../utils/operatorPlannerReserveStock.js'
import { useOperatorPlannerCloud } from '../../composables/useOperatorPlannerCloud.js'
import { plannerDateInZone } from '../../data/operatorPlannerRemote.js'
import { addCalendarDays, businessDayStartIso, BUSINESS_DAY_START_HOUR, BUSINESS_TIMEZONE } from '../../utils/businessDay.js'
import OperatorTrainingPlanPicker from './OperatorTrainingPlanPicker.vue'
import PlannerPlanStatus from './PlannerPlanStatus.vue'
import { isOperatorOwned } from '../../utils/operatorFilters.js'
import { TRAINING_GROUPS, bookExperience, experienceTrainingDays, normalizeTrainingLevels, trainingMaterialEtas, trainingRate, growthTargetReached } from '../../data/operatorTraining.js'
import { FAVORITES_PLAN_ID, sanitizeTrainingWorkspaceOperators, trainingPlanMemberIds, trainingStartDateLabel } from '../../data/operatorTrainingPlans.js'
import { getCurrent, listRecords } from '../../api/inventory.js'
import { avatarUrl, onXinzhiLoad, fallbackXinzhiIcon } from '../../api/images.js'
import { xinzhiIconUrl } from '../../store/operatorCatalog.js'
import { subscribeAccountEvents } from '../../store/accountEvents.js'
import { getOperatorGrowthTargets, putOperatorGrowthTarget } from '../../api/operator.js'
import { getItem, hideFailedItemIcon, itemIconUrl, useItemCatalog, showItemIcon } from '../../store/itemCatalog.js'
import { calculateLevelRequirements, mergeRequirements, netRequirement, starLabelForStage, starStageFromLevel } from '../../data/operatorRequirements.js'
import { defaultOperatorUpgradeTarget, getMaxEliteForLevel, OPERATOR_ELITE_MAX, operatorLevelBreakthroughStage } from '../../utils/operatorGrowthRules.js'
import { calculateXiuweiCapacity } from '../../data/operatorXiuweiCapacity.js'
import { buildRecentAcquisitionHistory, recentBusinessDayKeys } from '../../data/inventory/acquiredStats.js'
import PlannerDateTabs from './PlannerDateTabs.vue'
import PlannerSelect from './PlannerSelect.vue'
import PlannerLevelSync from './PlannerLevelSync.vue'
import PlannerMemberMaterials from './PlannerMemberMaterials.vue'
import PlannerGrowthOverlay from './PlannerGrowthOverlay.vue'
import PlannerLedgerStepper from './PlannerLedgerStepper.vue'
import { useModalViewport } from '../../composables/useModalViewport.js'
import PlannerCustomEntry from './PlannerCustomEntry.vue'
import PlannerCustomSpendManager from './PlannerCustomSpendManager.vue'
import PlannerCustomDailySpend from './PlannerCustomDailySpend.vue'
import { useCustomSpendTemplates } from '../../composables/useCustomSpendTemplates.js'
import { customSpendTemplate, customSpendFromTemplate, customSpendRuleAt, replaceCustomSpendRule, mergeCustomSpendRules, markCustomSpendOverride } from '../../data/customPlannerSpends.js'
import { applyCustomSpendRulesToSchedule } from '../../data/fixedPlannerSchedule.js'
import PlannerDailySources from './PlannerDailySources.vue'
import PlannerRepeatedSpend from './PlannerRepeatedSpend.vue'
import { DISPATCH_LOCATIONS, routineForDate } from '../../data/plannerRoutinePeriods.js'
import PlannerRoutineSettings from './PlannerRoutineSettings.vue'
import { monthlyCardTrainingLimit, withSourcePeriod, sourcesForDate } from '../../data/dailyStaminaSources.js'
import { applyDailySourcesToSchedule, applyFixedCustomSpendToSchedule, applyFixedStage624ToSchedule, plannerDateAfter } from '../../data/fixedPlannerSchedule.js'
import PlannerRecalculateNotice from './PlannerRecalculateNotice.vue'
import PlannerExactOptimizer from './PlannerExactOptimizer.vue'
import CultivationProgress from './CultivationProgress.vue'
import PlannerOverallSummary from './PlannerOverallSummary.vue'
import PlannerNextStep from './PlannerNextStep.vue'
import { applyDeadlineAlternative, applyExactComparisonResult, createFixedSchedule, fixedScheduleDifferences, pendingScheduleEdits, plannerBasePlan, plannerBaseValue, plannerTiming, resetFixedSchedule, restoreFixedScheduleDay, visibleFixedScheduleTimeline, recalculateFixedScheduleFrom, reviseFixedSchedule, updateFixedSchedulePlan } from '../../data/fixedPlannerSchedule.js'
import { GAIN_CHANNELS, PLANNER_RESOURCE_LABELS, PLANNER_RULES, SPEND_CHANNELS, aggregatePlannerState, allocateSharedPlannerStock, applyPlannerYield, buildRecommendedPlan, simulatePlanner, settlePlannerDay, plannerProgressRows, plannerResourcesFromCalculation, clonePlannerValue, createGain, createInitialPlannerState, createSpend, energyFromGain, normalizePlannerPlan, normalizePlannerPreferences, normalizePlannerRoutineSettings, planTotals } from '../../data/cultivationPlanner.js'

const props = defineProps({ reserveAllowed: Boolean, reserveRequest: Number, reserveSession: String, rosterReady: Boolean, favoritesReady: Boolean, recordBusy: { type: Boolean, default: false }, game: { type: String, default: '代号鸢' }, accountId: { type: String, default: '' }, currentEntries: { type: Array, default: () => [] }, catalogEntries: { type: Array, default: () => [] }, favoriteIds: { type: Object, default: () => new Set() }, growthStates: { type: Object, default: () => ({}) }, isLoggedIn: { type: Boolean, default: false }, refreshKey: { type: Number, default: 0 }, active: { type: Boolean, default: true }, annotationRevisions: { type: Object, default: () => ({}) }, isRemarkEditing: { type: Function, default: () => false }, isRemarkSaving: { type: Function, default: () => false }, quickUpgrade: { type: Function, default: null }, quickUpgradeState: { type: Function, default: null }, growthActionPopoverKey: { type: String, default: '' }, growthActionEntry: { type: Function, default: null }, growthActionTargetLabel: { type: Function, default: null }, growthActionTargetInput: { type: Function, default: null }, growthActionTargetChange: { type: Function, default: null }, growthActionClose: { type: Function, default: null }, growthActionRefresh: { type: Function, default: null }, growthActionShowBreakthrough: { type: Function, default: null }, growthActionBreakthrough: { type: Function, default: null }, growthActionPreviewBusy: { type: Function, default: null }, growthActionPreviewError: { type: Function, default: null }, growthActionPreview: { type: Function, default: null }, growthActionDisplayRequirements: { type: Function, default: null }, growthActionBlockingReasons: { type: Function, default: null }, growthActionAvailable: { type: Function, default: null }, growthActionHasMaterialGap: { type: Function, default: null }, growthActionExecuteBusy: { type: Function, default: null }, growthActionRequirementName: { type: Function, default: null }, growthActionRequirementValue: { type: Function, default: null }, growthActionRequirementBalanceLabel: { type: Function, default: null }, growthActionReasonMessage: { type: Function, default: null }, growthActionExecute: { type: Function, default: null }, growthActionBreakthroughChange: { type: Function, default: null }, growthActionNotice: { type: Function, default: null } })

const emit = defineEmits(['refresh-operators', 'refresh-annotations', 'annotation-updated', 'record'])
const workspaceSession = ref(0)
watch(() => [props.accountId, props.isLoggedIn], () => { workspaceSession.value++ }, { flush: 'sync' })
const dailySourcePreview = ref(null)
const sourceSyncRetry = ref('')
const dailySourcePreviewKey = () => JSON.stringify([props.accountId, workspace.value.activePlanId, workspace.value.revision, fixedSchedule.value, manualPlans.value, plannerPreferences.value, plannerToday.value])
const visibleDailySourcePreview = computed(() => dailySourcePreview.value && dailySourcePreview.value.key === dailySourcePreviewKey() ? dailySourcePreview.value : null)
const plannerRules = PLANNER_RULES
const loading = ref(false)
const error = ref('')
const currentItems = ref({})
const inventoryReady = ref(false)
const inventoryRecordUnavailableReason = computed(() => {
  if (loading.value) return '正在读取库存状态…'
  if (error.value) return '库存读取失败，请先重试'
  return inventoryReady.value ? '' : '库存状态未确认，请先同步库存'
})
const currentAgents = ref({})
const heartHistory = ref({})
const heartHistoryReady = ref(false)
const heartHistoryError = ref(false)
const targets = ref({})
const targetLoading = ref(false)
const targetError = ref('')
const targetNotice = ref('')
const targetBusyIds = ref(new Set())
const trainingPlanPickerRef = ref(null)
const { workspace, snapshot: cloudSnapshot, workspaceState, scheduleState, cloudLoading, scheduleLoading, cloudError,
  migration, migrationBusy, cloudBlocked, workspacePending, schedulePending, loadCloud, saveWorkspace, saveSchedule,
  lifecycleBusy, transitionPlan, removeMember, prepareMigration, importLocal, keepCloud, compareMigrationAgain, recover, refreshCloud } = useOperatorPlannerCloud(props, targets, emit)
watch([workspaceSession, () => workspace.value.activePlanId, () => workspace.value.revision], () => { sourceSyncRetry.value = '' }, { flush: 'sync' })
const vPlannerSaveToastBody = {
  mounted() { document.body.classList.add('has-planner-save-toast') },
  unmounted() { document.body.classList.toggle('has-planner-save-toast', Boolean(document.querySelector('.planner-save-toast'))) },
}

const scheduleSavedMessage = ref('')
watch(targetNotice, message => { if (message) showScheduleSaved(message) })
let scheduleSavedTimer = null
let discardingSchedule = false
let scheduleHadDraft = false
function showScheduleSaved(message) {
  scheduleSavedMessage.value = message
  clearTimeout(scheduleSavedTimer)
  scheduleSavedTimer = setTimeout(() => { scheduleSavedMessage.value = '' }, 2400)
}
const scheduleSaveStatus = computed(() => {
  if (scheduleState.value.saving || (schedulePending.value && !scheduleState.value.error)) return 'saving'
  if (scheduleState.value.error) return 'error'
  return scheduleSavedMessage.value ? 'saved' : ''
})
watch(() => [schedulePending.value, scheduleState.value.error, props.accountId, props.isLoggedIn, workspace.value.activePlanId],
  ([pending, failure, account, loggedIn, plan], [wasPending, , oldAccount, oldLoggedIn, oldPlan]) => {
    if (account !== oldAccount || loggedIn !== oldLoggedIn || plan !== oldPlan) {
      scheduleHadDraft = false
      clearTimeout(scheduleSavedTimer)
      scheduleSavedMessage.value = ''
      return
    }
    if (pending || failure) {
      if (scheduleState.value.pending?.schedule) scheduleHadDraft = true
      clearTimeout(scheduleSavedTimer)
      scheduleSavedMessage.value = ''
      return
    }
    if (wasPending && scheduleHadDraft && !discardingSchedule && cloudSnapshot.value?.schedule) {
      showScheduleSaved('日程已保存到云端')
    }
    scheduleHadDraft = false
  }, { flush: 'sync' })
async function discardCloudChanges(kind) {
  if (kind === 'schedule') discardingSchedule = true
  try { await recover(kind, true) } finally { discardingSchedule = false }
}
onBeforeUnmount(() => clearTimeout(scheduleSavedTimer))
const planPickerDisabled = computed(() => cloudBlocked.value || schedulePending.value || targetBusyIds.value.size > 0 || targetLoading.value)
const scheduleTimezone = ref(BUSINESS_TIMEZONE)
const commonSpends = useCustomSpendTemplates()
const { templates: commonSpendTemplates, owner: templateOwner, error: templateError, loading: templatesLoading, state: templateState, blocked: templatesBlocked } = commonSpends
const monthlyCardHintKey = computed(() => templateOwner.value && props.accountId
  ? `yuanhub:planner:monthly-card-hint-dismissed:v1:${encodeURIComponent(templateOwner.value)}:${encodeURIComponent(props.accountId)}` : '')
const monthlyCardHintDismissed = ref(false)
watch(monthlyCardHintKey, key => {
  try { monthlyCardHintDismissed.value = Boolean(key) && localStorage.getItem(key) === 'true' }
  catch (_) { monthlyCardHintDismissed.value = false }
}, { immediate: true, flush: 'sync' })
const showMonthlyCardHint = computed(() => Boolean(monthlyCardHintKey.value) && !cloudLoading.value && !cloudError.value &&
  !monthlyCardHintDismissed.value && (workspace.value.staminaSources?.monthlyCard?.tier ?? 'none') === 'none')
async function dismissMonthlyCardHint() {
  const key = monthlyCardHintKey.value
  if (!key) return
  try { localStorage.setItem(key, 'true') } catch (_) {}
  monthlyCardHintDismissed.value = true
  await nextTick()
  if (monthlyCardHintKey.value === key) plannerComparisonRef.value?.focus({ preventScroll: true })
}
const templateManagerRef = ref(null), customDailyRef = ref(null)
const customRules = computed(() => plannerPreferences.value.customSpendRules || [])
const customDailyContext = computed(() => JSON.stringify([templateOwner.value, props.accountId, workspace.value.activePlanId, workspaceSession.value]))
const hasDailyRules = computed(() => Boolean(customRules.value.length || plannerPreferences.value.routinePeriods?.length || plannerPreferences.value.sourcePeriods?.some(period => period.sources.fixedSources.some(source => source.startDate || source.endDate))))
const customDailyLastDate = computed(() => plannerDateAfter(plannerToday.value, 89))
const customRuleEntries = computed(() => customRules.value.map(rule => {
  const snapshot = [...rule.versions].reverse().find(version => version.item)
  const current = customSpendRuleAt(rule, plannerToday.value)
  return { id: rule.id, ...(snapshot?.item || commonSpendTemplates.value.find(item => item.id === rule.id) || { label: '已停用项目', costPer: 0, yield: {} }),
    value: snapshot?.count ?? 1, dailyStatus: current ? current.enabled ? `每天${current.count}次` : '已停用' : '尚未生效' }
}))
const dayRuleOverrides = computed(() => customRuleEntries.value.filter(item => shownDay.value.planned.customSpendOverrides?.includes(item.id)))
const planError = ref('')
const planNotice = ref('')
watch(planNotice, message => { if (message) showScheduleSaved(message) })
const scheduleAction = ref('')
const scheduleActionDialog = ref(null)
const scheduleActionBlocked = computed(() => cloudBlocked.value || schedulePending.value || loading.value || targetLoading.value || Boolean(error.value))
const scheduleActionTitle = computed(() => scheduleAction.value === 'pause' ? '暂停清单' : scheduleAction.value === 'reset' ? '重设日程起始日期' : hidePastSchedule.value ? '展开已过日程' : '收起已过日程')
const scheduleActionDescription = computed(() => scheduleAction.value === 'pause'
  ? '暂停生效后的日程将清除，继续时按最新库存重新安排。'
  : scheduleAction.value === 'reset'
  ? '按现在的库存从今天重新排。今天及以后的手工安排会清除，每天的固定规则会保留；日期栏不再显示之前的安排。'
  : hidePastSchedule.value ? `重新显示当前阶段的 ${pastScheduleCount.value} 条已过日程，供回顾原有安排。`
      : `收起当前阶段的 ${pastScheduleCount.value} 条已过日程，仅改变显示。今天及未来安排保持不变，可随时展开；本机会记住选择。`)
async function openScheduleAction(action) {
  if (action === 'reset' && (scheduleActionBlocked.value || scheduleLocked.value)) return
  if (action === 'pause' && (!canPausePlan.value || cloudBlocked.value || schedulePending.value)) return
  scheduleAction.value = action
  if (action === 'reset') planError.value = ''
  await nextTick()
  scheduleActionDialog.value?.showModal()
}
function closeScheduleAction() {
  const restoreMoreFocus = scheduleAction.value === 'pause' && scheduleActionDialog.value?.open
  scheduleActionDialog.value?.close()
  scheduleAction.value = ''
  if (restoreMoreFocus) plannerToolsTrigger.value?.focus()
}
function confirmScheduleAction() {
  if (scheduleAction.value === 'pause') { closeScheduleAction(); changePlanLifecycle('pause'); return }
  if (scheduleAction.value === 'reset') { resetSavedSchedule(); return }
  if (scheduleAction.value === 'history') togglePastSchedule()
  closeScheduleAction()
}
const undoWorkspace = ref(null)
const viewMode = ref('display')
const plannerView = ref('today')
const inlineDraft = ref(null)
const draftStartPlan = shallowRef(null)
const strategyPanel = ref(null)
const showAllMaterials = ref(false)
const overlayBody = ref(null), optimizer = ref(null)
const overlayBusy = computed(() => workspaceState.value.saving || scheduleState.value.saving || (schedulePending.value && !scheduleState.value.error))
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(() => viewMode.value === 'edit', overlayBody, strategyPanel)
const strategyBackdrop = useBackdropClose(requestOverlayClose, { busy: () => overlayBusy.value })
useModalFocus(() => viewMode.value === 'edit', strategyPanel, {
  initialFocus: () => strategyPanel.value?.querySelector('.gp-overlay-head button'),
  onEscape: () => {
    const confirmation = strategyPanel.value?.querySelector('dialog[open]')
    if (confirmation) { confirmation.close(); return }
    const select = strategyPanel.value?.querySelector('[role="combobox"][aria-expanded="true"]')
    if (select) document.getElementById(select.getAttribute('aria-controls'))?.hidePopover?.()
    else if (addMenu.value === 'spend') closeSpendMenu()
    else if (addMenu.value === 'gain') closeGainMenu()
    else if (goalDatePickerOpen.value) closeGoalDatePicker()
    else if (rosterDrag) cancelRosterDrag()
    else requestOverlayClose()
  },
  preventScroll: true, preventRestoreScroll: true,
})
watch(viewMode, (mode, _, onCleanup) => {
  if (mode !== 'edit') return
  const previous = document.body.style.overflow
  document.body.style.overflow = 'hidden'
  onCleanup(() => { document.body.style.overflow = previous })
})
const plannerToolsOpen = ref(false)
const plannerToolsTrigger = ref(null)
const { isPhone } = useViewportTier()
function closePlannerTools(event) {
  if (!plannerToolsOpen.value) return
  event.preventDefault()
  event.stopPropagation()
  plannerToolsOpen.value = false
  plannerToolsTrigger.value?.focus()
}
const plannerSteps = [{ id: 'conditions', label: '规划条件' }, { id: 'comparison', label: '方案对比' }]
const plannerStep = ref('conditions')
const plannerConditionsRef = ref(null)
const plannerComparisonRef = ref(null)
const plannerDailyRef = ref(null)
const mobileRosterOpen = ref(false)
const routineGainsOpen = ref(false)
const goalMode = ref(false)
const goalDays = ref(10)
const goalDatePickerOpen = ref(false)
const goalDatePickerWrap = ref(null)
const goalDateTrigger = ref(null)
const goalDatePickerRef = ref(null)
const goalDatePickerYear = ref(new Date().getFullYear())
const goalDatePickerMonth = ref(new Date().getMonth())
const goalDatePickerFocusedDay = ref(1)
const goalInitialExtra = ref(0)
const goalReserveSources = ref([])
let goalReserveSequence = 0
function addGoalReserve() { goalReserveSources.value.push({ id: 'goal-reserve-' + (++goalReserveSequence), name: '体力储备 ' + goalReserveSequence, amount: 120 }) }
const addMenu = ref('')
const pendingSpendChannel = ref('')
const spendAddRef = ref(null)
const spendPanelRef = ref(null), gainPanelRef = ref(null)
const selectedSpendStage = ref(null)
const spendDraft = ref(null)
const spendAddError = ref('')
const spendFeedback = ref('')
const pendingSpendAddition = ref(null)
const highlightedSpendId = ref('')
let spendHighlightTimer
const spendBlockedReason = computed(() => {
  if (reviewingHistory.value) return '历史日程仅供查看，不能添加支出。'
  if (scheduleState.value.error || workspaceState.value.error) return '请先处理上方云端同步提示，再添加支出。'
  if (cloudError.value) return cloudError.value
  if (error.value) return error.value
  if (loading.value || targetLoading.value || cloudLoading.value || scheduleLoading.value) return '数据正在读取，请稍后再试。'
  if (schedulePending.value) return '正在保存日程，请等待本次保存完成。'
  if (cloudBlocked.value) return '当前无法保存，请先完成登录、选择清单或处理上方云端提示。'
  return ''
})
const pendingTrainingGroup = computed(() => trainingGroupForSpend({ id: pendingSpendChannel.value }))
const addTrainingStages = computed(() => pendingTrainingGroup.value?.stages.filter(stage => stage.level <= plannerLevels.value[pendingTrainingGroup.value.id]) || [])
const selectedTrainingSpend = computed(() => addTrainingStages.value.some(stage => stage.level === selectedSpendStage.value) ? createSpend(pendingSpendChannel.value, { stageLevel: selectedSpendStage.value }) : null)
const plannerPreferences = ref(normalizePlannerPreferences())
const strategy = ref('overall')
const plannerConditionSummary = computed(() => {
  const routine = routineForDate(plannerPreferences.value, plannerToday.value)
  return [
    goalMode.value ? `${goalDays.value} 天内完成 · 最低白金币` : strategy.value === 'priority' ? '按清单顺序优先完成' : '整体最早完成',
    `每日购买 ${routine.purchaseCount} 次`,
    `洛阳 ${routine.luoyang} 次×${routine.luoyangHours}h · 寿春 ${routine.shouchun} 次×${routine.shouchunHours}h`
  ].join(' · ')
})
const plannerOrder = ref([])
const manualPlans = shallowRef({})
const fixedSchedule = shallowRef(null)
const plannerToday = ref(plannerDateInZone(BUSINESS_TIMEZONE, new Date(), BUSINESS_DAY_START_HOUR))
const todayTrainingLimit = computed(() => monthlyCardTrainingLimit(workspace.value.staminaSources?.monthlyCard, plannerToday.value))
const plannerWorkspaceRef = ref(null)
const dayPlanRef = ref(null)
const dayEditRef = ref(null)
const plannerStartDate = ref(plannerToday.value)
const selectedDate = ref(plannerStartDate.value)
const hidePastSchedule = ref(readHidePastSchedule())
function readHidePastSchedule() { try { return localStorage.getItem('yuanhub:planner:hide-past') === 'true' } catch (_) { return false } }
function togglePastSchedule() {
  hidePastSchedule.value = !hidePastSchedule.value
  try { localStorage.setItem('yuanhub:planner:hide-past', String(hidePastSchedule.value)) } catch (_) {}
  if (hidePastSchedule.value && selectedDate.value < plannerToday.value) selectedDate.value = plannerDates.value[0] || plannerToday.value
}
const rosterList = ref(null)
const starTargetId = ref('')
const starTargetDraft = ref(0)
const starTargetGroup = computed(() => starTargetDraft.value === 'awakening' ? 'awakening' : starTargetDraft.value == null ? -1 : starGroup(starTargetDraft.value))
const removePromptRow = ref(null)
const removePromptError = ref('')
const removePromptBusy = ref(false)
const removePromptConfirm = ref(null)
let starTargetTrigger = null
let targetLoadSeq = 0
let targetNoticeTimer = null
let inventoryLoadSeq = 0
let inventoryEventRefreshTimer = null
let targetEventRefreshTimer = null
let unsubscribeAccountEvents = null
let plannerClockTimer = null

const EXPERIENCE_BOOK_IDS = new Set(['bingshucanjuan', 'bingshuquanjuan', 'liutaobingshu'])
const channelColors = Object.freeze({ natural: '#6F9A74', meal: '#678E91', buy: '#6E8FB6', mail: '#6B9D99', event: '#9978AD', gift: '#B47F67', custom: '#887E8F', luoyang: '#7089A2', shouchun: '#eb9685', yinyang: '#8E72A4', exp: '#C58B43', stage624: '#789569', feng: '#B76D58', dishui: '#668FA7' })

const reserveTab = ref(null)
const reserveVisited = ref(false)
const reservingPlans = computed(() => workspace.value.plans.filter(plan => plan.status === 'active' || (plan.status === 'scheduled' && plan.startDate)))
const reservedBalance = computed(() => {
  if (!reserveVisited.value || !inventoryReady.value || error.value) return null
  if (cloudLoading.value || cloudError.value || workspacePending.value || migrationBusy.value) return null
  if (!reservingPlans.value.length) return currentItems.value
  if (!props.rosterReady || targetLoading.value || targetError.value) return null
  if (reservingPlans.value.some(plan => plan.source === 'favorites') && !props.favoritesReady) return null
  return reserveStockAfterPlans({
    plans: reservingPlans.value, catalog: props.catalogEntries, current: currentMap.value,
    favorites: props.favoriteIds, stock: currentItems.value, targetFor,
  })
})
const activePlan = computed(() => workspace.value.plans.find(plan => plan.id === workspace.value.activePlanId) || workspace.value.plans[0])
const capacityPreview = computed(() => {
  if (!inventoryReady.value || error.value) return null
  if (!Object.values(currentItems.value).some(amount => amount > 0)) return []
  const result = calculateXiuweiCapacity(1, OPERATOR_ELITE_MAX, currentItems.value)
  return result.error ? null : result.groups
})
const scheduledPlan = computed(() => activePlan.value?.status === 'scheduled')
const pausedPlan = computed(() => activePlan.value?.status === 'paused')
const scheduleLocked = computed(() => scheduledPlan.value || pausedPlan.value)
const scheduleLockMessage = computed(() => scheduledPlan.value ? '开始清单后可用' : pausedPlan.value ? '继续清单后可用' : '')
function shortDay(date) { const [, month, day] = date.split('-'); return Number(month) + '/' + Number(day) }
function summaryDay(date, reference) { return (date.slice(0, 4) === reference.slice(0, 4) ? '' : date.slice(0, 4) + '/') + shortDay(date) }
const canPausePlan = computed(() => Boolean(activePlan.value && !scheduleLocked.value && cloudSnapshot.value?.schedule && !scheduleLoading.value))
const activeMemberIds = computed(() => {
  const members = trainingPlanMemberIds(activePlan.value, props.favoriteIds)
  if (activePlan.value?.source !== 'favorites') return members
  const known = new Set(props.catalogEntries.map(entry => entry.id).filter(Boolean))
  return new Set([...members].filter(id => known.has(id)))
})
const currentMap = computed(() => Object.fromEntries(props.currentEntries.map(entry => [entry.id, entry])))
const { items: catalogItems } = useItemCatalog()
const itemMap = computed(() => Object.fromEntries([...props.catalogEntries, ...catalogItems.value].filter(item => item.id && item.name).map(item => [item.id, item.name])))
const starStages = [{ value: 0, label: '未拥有' }].concat(Array.from({ length: 24 }, (_, index) => { const value = index + 1; return { value, label: starLabelForStage(starStageFromLevel(value)).replace(/^.+星升/, '升') } }), [{ value: 25, label: '五星' }])

function defaultTarget() { return { level: 100, elite: 17, starLevel: 7, revision: 0 } }
function savedTarget(id, plan = activePlan.value) {
  return plan?.source === 'custom' ? plan.targets[id] : targets.value[id]
}
function targetFor(row, plan = activePlan.value) {
  if (!row?.id) return defaultTarget()
  const catalog = props.catalogEntries.find(entry => entry.id === row.id)
  return normalizeGrowthTarget({ ...catalog, ...row }, savedTarget(row.id, plan))
}
function currentStarLabel(row) { if (!row.owned) return '—'; const huaji = operatorHuaji(row); return huaji.stage === 25 ? huaji.awakened === true ? '觉醒' : '5 星' : operatorHuajiDisplayLabel(row) }
function targetStarLabel(row) { const huaji = targetFor(row).huaji; return huaji.stage === 25 && operatorAwakeningSupported(row) ? huaji.awakened === true ? '觉醒' : '5 星' : operatorHuajiDisplayLabel({ ...row, huaji }) }
function targetEliteMax(row) { return Math.max(Number(row?.elite) || 0, getMaxEliteForLevel(targetFor(row).level)) }
function firstSubProf(row) { return Array.isArray(row?.subProf) ? row.subProf[0] : String(row?.subProf || '').split('、')[0] }
const PROF_ICON_FILES = Object.freeze({ 阳: 'yang.webp', 阴: 'yin.webp', 火: 'fire.webp', 风: 'wind.webp', 水: 'water.webp', 地: 'earth.webp', 混沌: 'chaos.webp' })
function profList(value) {
  const values = (Array.isArray(value) ? value : [value]).flatMap(item => String(item || '').split(/[、，,\/／+＋]/))
  const result = []
  values.forEach(item => {
    const text = String(item || '').trim()
    if (!text) return
    if (PROF_ICON_FILES[text]) {
      if (!result.includes(text)) result.push(text)
      return
    }
    Array.from(text.replace(/\s/g, '')).forEach(char => {
      if (PROF_ICON_FILES[char] && !result.includes(char)) result.push(char)
    })
  })
  return result
}
function profIcon(prof) { const file = PROF_ICON_FILES[String(prof || '').trim()]; return file ? (import.meta.env.BASE_URL || '/') + 'assets/prof-icons/' + file : '' }
function starLabel(value, row) { const number = Number(value) || 0; if (isMovieOperator(row)) return number > 0 ? number + '星' : '未拥有'; if (number <= 0) return '未拥有'; if (number >= 31) return '觉醒'; if (number >= 25) return '5星'; return Math.min(5, Math.floor((number - 1) / 6) + 1) + '星·节点' + ((number - 1) % 6) }
function starStagesFor(row) { if (isMovieOperator(row)) return Array.from({ length: 6 }, (_, value) => ({ value, label: value ? value + ' 星' : '未拥有' })).filter(stage => stage.value >= (Number(row.starLevel) || 0)); return starStages.filter(stage => stage.value <= operatorHuajiMax(row) && stage.value >= (operatorHuaji(row).stage || 0)) }
function starGroup(value) { const number = Number(value) || 0; if (number === 0 || number === 31) return number; return Math.min(5, Math.floor((number - 1) / 6) + 1) }
function starGroupsFor(row) { return [...new Set(starStagesFor(row).map(stage => starGroup(stage.value))), ...(operatorAwakeningSupported(row) ? ['awakening'] : [])] }
function starNodesFor(row, group) { return starStagesFor(row).filter(stage => starGroup(stage.value) === Number(group)) }
function setStarTargetGroup(row, event) { if (event.target.value === 'awakening' && operatorAwakeningSupported(row)) { starTargetDraft.value = 'awakening'; return }; const stages = starNodesFor(row, Number(event.target.value)); const node = (starTargetDraft.value - 1) % 6; const matching = stages.find(stage => (stage.value - 1) % 6 === node); if (stages.length) starTargetDraft.value = (matching || stages[0]).value }
async function openStarTarget(row, event) { if (starTargetId.value === row.id) return closeStarTarget(); starTargetTrigger = event.currentTarget; const target = targetFor(row); starTargetDraft.value = target.huaji?.awakened === true && operatorAwakeningSupported(row) ? 'awakening' : target.huaji?.stage ?? null; starTargetId.value = row.id; await nextTick(); document.getElementById('tracker-star-target-' + row.id)?.querySelector('select')?.focus() }
function closeStarTarget(restoreFocus = false) { starTargetId.value = ''; if (restoreFocus) starTargetTrigger?.focus(); starTargetTrigger = null }
async function saveStarTarget(row) {
  const draft = starTargetDraft.value
  if (draft == null) return closeStarTarget(true)
  const prior = targetFor(row).huaji
  const huaji = draft === 'awakening' ? { owned: true, stage: 25, awakened: true }
    : { owned: draft > 0, stage: draft, awakened: prior.awakened === true ? null : prior.awakened }
  const saved = await setTarget(row, 'huaji', huaji)
  if (saved && starTargetId.value === row.id) { await nextTick(); closeStarTarget(true) }
}
function dismissStarTarget(event) {
  if (addMenu.value === 'gain' && !event.target.closest('.add-wrap')) addMenu.value = ''
  if (starTargetId.value && !isPhone.value && !targetBusyIds.value.has(starTargetId.value) &&
    !event.target.closest('.tracker-star-anchor, .planner-growth-overlay')) closeStarTarget()
  if (goalDatePickerOpen.value && !goalDatePickerWrap.value?.contains(event.target)) closeGoalDatePicker(false)
}
function quickUpgradeState(row, field, target, readyLabel) {
  if (field === 'star' && isMovieOperator(row)) return { visible: false }
  if (field === 'star' && operatorHuajiAction(row).disabled) { const action = operatorHuajiAction(row); return { visible: Boolean(row.owned), disabled: true, className: action.kind === 'complete' ? 'is-complete' : '', icon: 'check', label: action.label, title: action.label } }
  const fallback = { visible: Boolean(props.quickUpgrade && row?.owned), disabled: false, className: '', icon: 'up', label: readyLabel, title: '在养成规划中查看快捷提升' }
  if (typeof props.quickUpgradeState !== 'function') return field === 'star' && operatorHuajiAction(row).kind === 'awakening' ? { ...fallback, label: operatorHuajiAction(row).label, title: operatorHuajiAction(row).label } : fallback
  return Object.assign(fallback, props.quickUpgradeState(row, field, target, readyLabel) || {})
}
function quickSyncState(row, field) {
  const goal = targetFor(row)
  let target = defaultOperatorUpgradeTarget(row, field, goal)
  let affordable = 0
  let nextLevelGap = ''
  const checkLevel = field === 'level' && inventoryReady.value && !error.value && row.owned && row.level < goal.level
  if (checkLevel) {
    const experience = experienceStock(currentItems.value)
    const profession = firstSubProf(row)
    const entry = growthActionEntry(row)
    const stage = operatorLevelBreakthroughStage(entry)
    const skip = Boolean(callGrowthAction('growthActionBreakthrough', entry))
    const requirements = level => calculateLevelRequirements(row.level, level, profession, skip, stage)
    const materialGaps = cost => Object.entries(cost.items).filter(([id, required]) => (currentItems.value[id] ?? 0) < required)
    let low = row.level, high = goal.level
    while (low < high) {
      const level = Math.ceil((low + high) / 2)
      const cost = requirements(level)
      if (cost.experience <= experience && !materialGaps(cost).length) low = level
      else high = level - 1
    }
    affordable = low > row.level ? low : 0
    target = affordable || row.level + 1
    if (low < goal.level) {
      const cost = requirements(low + 1)
      nextLevelGap = [
        ...materialGaps(cost).map(([id, required]) => itemName(id) + ' ' + formatNumber(required - (currentItems.value[id] ?? 0))),
        ...(cost.experience > experience ? ['经验 ' + formatNumber(cost.experience - experience)] : []),
      ].join(' · ')
    }
  }
  const state = quickUpgradeState(row, field, target, '可升级')
  if (checkLevel && state.visible && !state.disabled) {
    const label = affordable ? '可升到 Lv' + affordable : '缺材料'
    const title = affordable ? label + (nextLevelGap ? '，再升缺 ' + nextLevelGap : '') : '升到 Lv' + target + ' 缺 ' + nextLevelGap
    return { ...state, label, title, ariaLabel: title, className: affordable ? 'is-ready' : 'is-lack',
      icon: affordable ? 'up' : 'alert', target, affordable, nextLevelGap }
  }
  return { ...state, ariaLabel: state.className === 'is-ready' ? state.title : state.label, target, affordable }
}
function requestQuickUpgrade(row, field, target) {
  return props.quickUpgrade?.(row, field, target)
}
function growthActionEntry(row) {
  if (typeof props.growthActionEntry === 'function') return props.growthActionEntry(row) || row
  return row
}
function growthActionNotice(row) {
  return typeof props.growthActionNotice === 'function' ? props.growthActionNotice(growthActionEntry(row)) : ''
}
function callGrowthAction(name, ...args) {
  const handler = props[name]
  return typeof handler === 'function' ? handler(...args) : null
}
function growthActionPopoverProps(row, field) {
  const entry = growthActionEntry(row)
  const previewBusy = Boolean(callGrowthAction('growthActionPreviewBusy', entry, field))
  const executeBusy = Boolean(callGrowthAction('growthActionExecuteBusy', entry, field))
  return {
    open: Boolean(entry?.id && props.growthActionPopoverKey === entry.id + ':' + field),
    targetLabel: callGrowthAction('growthActionTargetLabel', entry, field) || '',
    targetField: field,
    targetInput: field === 'star' ? null : callGrowthAction('growthActionTargetInput', entry, field),
    showBreakthrough: field === 'level' && Boolean(callGrowthAction('growthActionShowBreakthrough', entry)),
    breakthrough: Boolean(callGrowthAction('growthActionBreakthrough', entry)),
    breakthroughDisabled: previewBusy || executeBusy,
    previewBusy,
    previewError: callGrowthAction('growthActionPreviewError', entry, field) || '',
    preview: callGrowthAction('growthActionPreview', entry, field),
    displayRequirements: callGrowthAction('growthActionDisplayRequirements', entry, field) || [],
    blockingReasons: callGrowthAction('growthActionBlockingReasons', entry, field) || [],
    available: Boolean(callGrowthAction('growthActionAvailable', entry, field)),
    hasMaterialGap: Boolean(callGrowthAction('growthActionHasMaterialGap', entry, field)),
    executeBusy,
    requirementName: item => callGrowthAction('growthActionRequirementName', item, entry) || item.name || item.id,
    requirementValue: (item, key) => callGrowthAction('growthActionRequirementValue', item, key) ?? item[key] ?? 0,
    requirementBalanceLabel: item => callGrowthAction('growthActionRequirementBalanceLabel', item) || '',
    reasonMessage: reason => callGrowthAction('growthActionReasonMessage', reason) || reason.message || reason.code || '当前状态无法提升',
  }
}
async function executeGrowthAction(row, field) {
  const handler = props.growthActionExecute
  if (typeof handler === 'function' && await handler(growthActionEntry(row), field)) await loadInventory()
}
function changeGrowthBreakthrough(row, event) {
  const handler = props.growthActionBreakthroughChange
  if (typeof handler === 'function') handler(growthActionEntry(row), event)
}

const sharedCalculations = computed(() => sharedPlanCalculations(props.catalogEntries, currentMap.value, activeMemberIds.value, targetFor))
const requirementPlanRows = computed(() => activeMemberIds.value.size ? props.catalogEntries.filter(entry => activeMemberIds.value.has(entry.id)).map(entry => { const current = currentMap.value[entry.id] || {}; const target = targetFor({ ...entry, ...current }); const shared = sharedCalculations.value[entry.id]; const { level, xiuwei, star } = shared; const total = mergeRequirements(level, xiuwei, star); const net = netRequirement(total, currentItems.value); const ownedExperience = experienceStock(currentItems.value); const experienceGap = Math.max(level.experience - ownedExperience, 0); const heartOwned = isMovieOperator(entry) ? 0 : Number(currentAgents.value[entry.id]) || 0; const heartRequired = Number(star.heart) || 0; const heartGap = Math.max(heartRequired - heartOwned, 0); const gaps = net.gaps.filter(gap => !EXPERIENCE_BOOK_IDS.has(gap.id)); return { ...entry, ...current, avatar: entry.avatar || '', level: Number(current.level) || 0, elite: Number(current.elite) || 0, starLevel: Number(current.starLevel) || 0, owned: isOperatorOwned(current), completed: !shared.sharedUnsupported && growthTargetReached(current, { ...target, ...shared.sharedTarget }), calculation: { ...shared, level, xiuwei, star, total, net, experienceGap, heartOwned, heartRequired, heartGap, gaps, materialEtas: trainingMaterialEtas(gaps, workspace.value.trainingLevels, todayTrainingLimit.value) } } }) : [])
const completedCount = computed(() => planRows.value.filter(row => row.completed).length)
const totalHeartStock = computed(() => planRows.value.reduce((sum, row) => sum + Number(row.calculation.heartOwned || 0), 0))
const baseRosterIds = computed(() => requirementPlanRows.value.map(row => row.id))
const orderedRosterIds = computed(() => { const known = new Set(baseRosterIds.value); const saved = plannerOrder.value.filter(id => known.has(id)); return [...saved, ...baseRosterIds.value.filter(id => !saved.includes(id))] })
const orderedPlanRows = computed(() => orderedRosterIds.value.map(id => planRows.value.find(row => row.id === id)).filter(Boolean))
const expandedRosterIds = ref(new Set())
const showCompleted = ref(false)
const completedNames = computed(() => orderedPlanRows.value.filter(row => row.completed).map(row => row.name || row.id).join('、'))
const rosterRows = computed(() => [...orderedPlanRows.value].sort((a, b) => Number(a.completed) - Number(b.completed)).map(row => {
  const levelSync = quickSyncState(row, 'level')
  const eliteSync = quickSyncState(row, 'elite')
  return { row, levelSync, eliteSync, nextStep: nextGrowthStep(row, levelSync, eliteSync) }
}))
watch([() => props.accountId, () => props.game, () => props.isLoggedIn, () => workspace.value.activePlanId], () => {
  expandedRosterIds.value = new Set()
  showCompleted.value = false
})
function isRosterUpgradeBusy(row) { return ['level', 'elite', 'star'].some(field => callGrowthAction('growthActionExecuteBusy', growthActionEntry(row), field)) }
function toggleRosterDetails(row) {
  if (props.isRemarkSaving(row) || isRosterUpgradeBusy(row) || targetBusyIds.value.has(row.id)) return
  const expanded = new Set(expandedRosterIds.value)
  if (expanded.has(row.id)) { expanded.delete(row.id); closeStarTarget() }
  else expanded.add(row.id)
  expandedRosterIds.value = expanded
}
const growthUpgradeAnchor = shallowRef(null)
function closeRosterUpgrade(row, field) {
  callGrowthAction('growthActionClose', growthActionEntry(row), field)
  growthUpgradeAnchor.value?.focus({ preventScroll: true })
}
function openRosterUpgrade(row, field, target, anchor) {
  if (props.growthActionPopoverKey === row.id + ':' + field) return closeRosterUpgrade(row, field)
  closeStarTarget()
  growthUpgradeAnchor.value = anchor
  return requestQuickUpgrade(row, field, target)
}
async function openRosterAction(row, action, anchor) {
  if (action.field === 'level') return openRosterUpgrade(row, 'level', action.target, anchor)
  expandedRosterIds.value = new Set([...expandedRosterIds.value, row.id])
  await nextTick()
  const panel = document.getElementById('growth-details-' + row.id)
  if (action.field) {
    openRosterUpgrade(row, action.field, action.target, anchor)
  } else {
    const materials = panel?.querySelector('.growth-row-materials')
    if (materials) materials.open = true
    const focusTarget = materials?.querySelector('summary') || panel?.querySelector('input')
    focusTarget?.focus()
  }
}
function nextGrowthStep(row, levelSync, eliteSync) {
  const detail = { label: '查看材料', disabled: false }
  if (targetLoading.value || targetError.value) return { ...detail, title: targetLoading.value ? '目标同步中' : '目标未同步', description: '同步目标后查看下一步建议', label: '查看详情', disabled: targetLoading.value }
  if (row.completed) return { ...detail, title: '已达目标', label: '提高目标' }
  if (!currentMap.value[row.id]) return { ...detail, title: isPhone.value ? '招募心纸未计入' : '未拥有，招募心纸未计入' }
  if (!row.owned) return { ...detail, title: '当前养成待录入', description: '请先录入实际进度，再核对材料', label: '查看详情' }
  if (!inventoryReady.value || error.value) return { ...detail, title: loading.value ? '库存同步中' : '库存未同步', description: '同步库存后核对养成材料', label: '查看详情', disabled: loading.value }
  const target = targetFor(row)
  if (levelSync.visible && !levelSync.disabled && (levelSync.affordable || levelSync.nextLevelGap) && !row.calculation.sharedUnsupported) {
    return { field: 'level', target: levelSync.target,
      title: levelSync.affordable ? '可升到 Lv' + levelSync.affordable : '升到 Lv' + levelSync.target + ' 缺材料',
      gapLabel: levelSync.nextLevelGap ? (levelSync.affordable ? '再升缺 ' : '缺 ') + levelSync.nextLevelGap : '',
      label: levelSync.affordable ? '同步等级' : '查看缺料', blocked: !levelSync.affordable,
      disabled: cloudBlocked.value || schedulePending.value || targetBusyIds.value.has(row.id) }
  }
  const gapLabel = [
    row.calculation.experienceGap > 0 ? '经验 ' + formatNumber(row.calculation.experienceGap) : '',
    ...row.calculation.gaps.slice(0, 2).map(gap => itemName(gap.id) + ' ' + formatNumber(gap.gap)),
    row.calculation.heartGap > 0 ? '心纸 ' + formatNumber(row.calculation.heartGap) : '',
  ].filter(Boolean).slice(0, 2).join(' · ')
  if (gapLabel) {
    return { ...detail, title: '补齐养成材料', gapLabel: '缺' + gapLabel, label: '看缺口' }
  }
  const candidates = [
    { field: 'elite', state: eliteSync, needed: row.elite < target.elite && row.elite < getMaxEliteForLevel(row.level), title: '可提升修为', description: '在游戏里提升修为后，填写实际修为并按消耗扣除库存' },
    { field: 'level', state: levelSync, needed: row.level < target.level, title: '可提升等级', description: '在游戏里升级后，填写实际等级并按消耗扣除库存' },
    { field: 'star', needed: growthHuajiProgress(row, target) < 100 && !row.calculation.star.unsupported, title: '可提升化极', label: operatorHuajiAction(row).kind === 'awakening' ? '觉醒' : '提升化极' },
  ]
  for (const candidate of candidates) {
    if (!candidate.needed || (row.calculation.sharedUnsupported && candidate.field !== 'star') || typeof props.quickUpgrade !== 'function') continue
    const state = candidate.state || quickUpgradeState(row, 'star', 1, candidate.label)
    if (state.visible && !state.disabled && state.className === 'is-ready') return {
      field: candidate.field,
      target: state.target ?? 1,
      title: candidate.title,
      label: candidate.label ?? state.label,
      ariaLabel: candidate.state?.ariaLabel,
      description: candidate.description ?? '本次提升材料已备齐，点击核对',
      titleText: candidate.state ? state.title : undefined,
      disabled: cloudBlocked.value || schedulePending.value || targetBusyIds.value.has(row.id),
    }
  }
  if (row.elite < target.elite && row.elite >= getMaxEliteForLevel(row.level)) return { ...detail, title: '先提升等级',
    description: row.calculation.experienceGap ? '经验不足，修为暂受限' : '等级未达修为要求，先完成升级',
    gapLabel: row.calculation.experienceGap > 0 ? '还差 ' + formatNumber(row.calculation.experienceGap) + ' 经验' : undefined,
  }
  if (row.calculation.star.unsupported || row.calculation.sharedUnsupported) return { ...detail, title: '部分养成需求待确认', description: '材料规则未完整，查看已知需求' }
  return { ...detail, title: '目标材料已备齐', description: '完成养成后请同步实际进度', label: '详情与编辑' }
}

const plannerRequirementRows = computed(() => requirementPlanRows.value.map(row => ({ id: row.id, resources: plannerResourcesFromCalculation(row.calculation) })))
const plannerRequirementState = computed(() => createInitialPlannerState(plannerRequirementRows.value))
const plannerRows = computed(() => {
  const rows = plannerRequirementRows.value
  const order = (strategy.value === 'priority' ? orderedRosterIds.value : baseRosterIds.value)
  const allocated = allocateSharedPlannerStock(createInitialPlannerState(rows), { ...currentItems.value, __xp__: experienceStock(currentItems.value) }, order, strategy.value)
  return rows.map(row => ({ id: row.id, resources: allocated[row.id] || {} }))
})
const plannerInitialState = computed(() => createInitialPlannerState(plannerRows.value))
// Use the same single allocation in operator cards and the simulator.
const planRows = computed(() => {
  const fullState = createInitialPlannerState(requirementPlanRows.value.map(row => ({ id: row.id,
    resources: { ...row.calculation.total.items, __xp__: row.calculation.level.experience } })))
  const allocated = allocateSharedPlannerStock(fullState, { ...currentItems.value, __xp__: experienceStock(currentItems.value) },
    strategy.value === 'priority' ? orderedRosterIds.value : baseRosterIds.value, strategy.value)
  return requirementPlanRows.value.map(row => {
    const remaining = allocated[row.id] || {}
    const gaps = Object.entries(remaining).filter(([id, gap]) => id !== '__xp__' && gap > 0).map(([id, gap]) => ({ id, gap }))
    return { ...row, calculation: { ...row.calculation, gaps, experienceGap: remaining.__xp__ || 0,
      materialEtas: trainingMaterialEtas(gaps, workspace.value.trainingLevels, todayTrainingLimit.value) } }
  })
})
const plannerLevels = computed(() => normalizeTrainingLevels(workspace.value.trainingLevels))
const plannerOrderForOptimization = computed(() => strategy.value === 'priority' ? orderedRosterIds.value : baseRosterIds.value)
const estimateStartDate = computed(() => activePlan.value?.startDate || plannerToday.value)
const estimatePreferences = computed(() => {
  const preferences = plannerPreferences.value
  const sources = workspace.value.staminaSources
  const start = estimateStartDate.value
  if (!scheduledPlan.value || !sources || sourcesForDate(preferences, start)) return preferences
  return { ...preferences, sourcePeriods: [{ fromDate: start, sources }, ...(preferences.sourcePeriods || [])] }
})
const plannerHorizonDates = computed(() => Array.from({ length: plannerRules.maxEtaDays }, (_, index) =>
  addDays(scheduledPlan.value ? estimateStartDate.value : plannerStartDate.value, index)))
const livePlannerSimulation = computed(() => simulatePlanner({
  initialState: plannerInitialState.value, groups: TRAINING_GROUPS, levels: plannerLevels.value,
  strategy: strategy.value, agentOrder: plannerOrderForOptimization.value, preferences: estimatePreferences.value,
  manualPlans: manualPlans.value, dates: plannerHorizonDates.value
}))
const plannerSimulation = computed(() => scheduledPlan.value ? livePlannerSimulation.value : (fixedSchedule.value?.result || livePlannerSimulation.value))
const estimateReady = computed(() => inventoryReady.value && !loading.value && !targetLoading.value && !targetError.value && !error.value)
const estimateDaysLabel = computed(() => !estimateReady.value ? '—' : hasUnknownRequirements.value ? '仅估算已知材料'
  : plannerSimulation.value.etaDays == null ? simulationLabel(plannerSimulation.value) : formatEta(plannerSimulation.value.etaDays))
const estimateDateLabel = computed(() => estimateReady.value && !hasUnknownRequirements.value && plannerSimulation.value.etaDays > 0
  ? `${summaryDay(addDays(estimateStartDate.value, plannerSimulation.value.etaDays - 1), estimateStartDate.value)} 备齐` : '')
const liveScheduleContext = computed(() => ({ date: plannerToday.value, initialState: plannerInitialState.value,
  requiredState: plannerRequirementState.value, stock: { ...currentItems.value, __xp__: experienceStock(currentItems.value) },
  goals: Object.fromEntries(requirementPlanRows.value.map(row => {
    const target = targetFor(row)
    const awakening = target.huaji?.awakened === true && !isMovieOperator(row) && operatorAwakeningSupported(row)
    // Keep the scalar schedule format while distinguishing awakening from five stars.
    return [row.id, [target.level, target.elite, awakening ? 31 : target.starLevel]]
  })),
  levels: plannerLevels.value, strategy: strategy.value, agentOrder: plannerOrderForOptimization.value, preferences: plannerPreferences.value }))
const scheduleDifferences = computed(() => fixedScheduleDifferences(fixedSchedule.value, liveScheduleContext.value))
const scheduleNeedsUpdate = computed(() => !scheduleLocked.value && !loading.value && !targetLoading.value && !error.value &&
  (scheduleDifferences.value.goalsChanged || scheduleDifferences.value.resources.length > 0))
const scheduleDifferenceLabel = computed(() => {
  const resources = scheduleDifferences.value.resources
  return resources.slice(0, 3).map(item => `${resourceName(item.id)}：计划 ${formatNumber(item.planned)} / 当前 ${formatNumber(item.actual)}`).join('；') + (resources.length > 3 ? ` 等 ${resources.length} 项。` : resources.length ? '。' : '')
})
const reviewingHistory = computed(() => Boolean(fixedSchedule.value && selectedDate.value < plannerToday.value))
const globalShortestPlanAdopted = computed(() => {
  if (scheduleDifferences.value.goalsChanged) return false
  const optimization = fixedSchedule.value?.result?.optimization
  return optimization?.status === 'optimal' && optimization?.objective === 'overall'
})
const deadlineAlternativePlanAdopted = computed(() => !scheduleDifferences.value.goalsChanged && fixedSchedule.value?.result?.planSource === 'deadline-alternative')
const manuallyEditedDates = computed(() => Object.fromEntries(Object.keys(manualPlans.value)
  .filter(date => fixedSchedule.value?.context.planBaselines?.[date]
    ? pendingScheduleEdits(fixedSchedule.value, date)
    : !deadlineAlternativePlanAdopted.value)
  .map(date => [date, true])))
const pendingRecalculation = computed(() => reviewingHistory.value ? false : pendingScheduleEdits(fixedSchedule.value, selectedDate.value))
const scheduleTiming = computed(() => plannerTiming(plannerSimulation.value, fixedSchedule.value?.baselineDate || plannerStartDate.value, plannerToday.value))
const plannerTimeline = computed(() => fixedSchedule.value ? visibleFixedScheduleTimeline(fixedSchedule.value) : plannerSimulation.value.timeline)
const selectedSavedDay = computed(() => plannerTimeline.value.find(day => day.date === selectedDate.value))
const pauseGaps = computed(() => (fixedSchedule.value?.pausePeriods || []).flatMap(({ fromDate, endDate }) => {
  if (!endDate || (hidePastSchedule.value && endDate < plannerToday.value) ||
      (fixedSchedule.value.context.displayStartDate && endDate < fixedSchedule.value.context.displayStartDate)) return []
  const before = plannerDates.value.find(date => date >= endDate)
  const days = calendarDayOffset(fromDate, endDate)
  return before && days > 0 ? [{ before, days, fromDate }] : []
}))
const plannerCycleDays = computed(() => Math.min(plannerRules.maxEtaDays, Math.max(1, plannerTimeline.value.length, dateOffset(selectedDate.value) + 1)))
const allPlannerDates = computed(() => pausedPlan.value ? plannerTimeline.value.map(day => day.date)
  : scheduledPlan.value ? (plannerSimulation.value.timeline.length ? plannerSimulation.value.timeline.map(day => day.date) : [estimateStartDate.value])
  : [...new Set([
  ...(fixedSchedule.value ? plannerTimeline.value.map(day => day.date) : Array.from({ length: plannerCycleDays.value }, (_, index) => addDays(plannerStartDate.value, index))),
  ...(hasDailyRules.value ? Array.from({ length: 90 }, (_, index) => addDays(plannerToday.value, index)) : []),
  ...Object.keys(manualPlans.value).filter(date => !fixedSchedule.value?.context.displayStartDate || date >= fixedSchedule.value.context.displayStartDate)
])].sort())
const pastScheduleCount = computed(() => allPlannerDates.value.filter(date => date < plannerToday.value).length)
const plannerDates = computed(() => {
  if (pausedPlan.value && hidePastSchedule.value && !allPlannerDates.value.some(date => date >= plannerToday.value)) return allPlannerDates.value.slice(-1)
  if (!hidePastSchedule.value || scheduledPlan.value) return allPlannerDates.value
  const future = allPlannerDates.value.filter(date => date >= plannerToday.value)
  return future.length || pausedPlan.value ? future : [plannerToday.value]
})
const derivedPreviewDates = computed(() => !scheduleLocked.value && hasDailyRules.value ? allPlannerDates.value.filter(date => date >= plannerToday.value && !manualPlans.value[date] && !plannerTimeline.value.some(day => day.date === date)) : [])
const firstScheduleSaveReason = computed(() => {
  if (!props.isLoggedIn || !props.accountId) return '请先登录并选择子账号'
  if (cloudLoading.value || scheduleLoading.value) return '正在读取养成清单与日程，请稍候'
  if (cloudBlocked.value) return '请先处理云端同步或本机计划提示'
  if (schedulePending.value) return '正在保存，请稍候'
  if (!workspace.value.activePlanId) return '请先选择养成清单'
  if (loading.value || targetLoading.value || targetBusyIds.value.size) return '正在读取库存与培养目标，请稍候'
  if (!inventoryReady.value || error.value) return '库存尚未准备好，请重新读取库存'
  if (targetError.value) return '培养目标尚未准备好，请重新读取目标'
  if (!requirementPlanRows.value.length) return '请先将密探加入养成清单并设置目标'
  if (hasUnknownRequirements.value) return '部分培养目标暂无法计算，请先调整目标'
  if (!scheduledPlan.value && (!livePlannerSimulation.value.timeline?.length || livePlannerSimulation.value.status === 'invalid')) return '当前推荐暂不可用，请检查每日安排与规划条件'
  return ''
})
const plannerNextAction = computed(() => {
  if (scheduledPlan.value) {
    const start = activePlan.value.startDate
    const due = start && start <= plannerToday.value
    return { message: !start ? '尚未开始 · 按当前库存估算' : due ? '已到计划开始日' : trainingStartDateLabel(start),
      label: '开始清单', disabled: Boolean(firstScheduleSaveReason.value), disabledReason: firstScheduleSaveReason.value,
      run: () => changePlanLifecycle('start') }
  }
  if (pausedPlan.value) return { message: activePlan.value.pausedAt > plannerToday.value ? '今日进度保留，可照常勾完' : '清单已暂停',
    label: '继续清单', disabled: !estimateReady.value || schedulePending.value || targetBusyIds.value.size > 0,
    run: () => changePlanLifecycle('resume') }
  if (!planRows.value.length) return { message: '添加想养成的密探并设定目标', label: '添加密探', disabled: planPickerDisabled.value, run: () => trainingPlanPickerRef.value.openMemberPicker() }
  if (scheduleNeedsUpdate.value) return {
    message: scheduleDifferences.value.goalsChanged ? '清单或养成目标已变更，日程需要更新' : '库存有变化，可更新日程', label: '更新日程',
    disabled: cloudBlocked.value || schedulePending.value || loading.value || targetLoading.value || Boolean(error.value), run: updateSavedSchedule,
  }
  if (plannerSimulation.value.status === 'invalid') {
    const day = plannerTimeline.value.find(day => day.errors?.length)
    if (day && day.date >= plannerToday.value) return {
      message: `${Number(day.date.slice(5, 7))}月${Number(day.date.slice(8))}日的安排有问题：${day.errors.join('；')}`,
      detail: '修正后，这一天和之后的日程会继续推算。', label: '去修正', disabled: scheduleActionBlocked.value,
      run: async () => { await selectDate(day.date); if (selectedDate.value === day.date) beginInlineEdit() },
    }
    return {
      message: `${day ? Number(day.date.slice(5, 7)) + '月' + Number(day.date.slice(8)) + '日' : '有一天'}的安排超出了体力，之后的日程没有继续推算。`,
      detail: fixedSchedule.value ? '过去的记录会保留，未来手动改过的安排也不会丢。' : undefined,
      label: fixedSchedule.value ? '从今天重新安排' : '规划设置',
      disabled: cloudBlocked.value || schedulePending.value || loading.value || targetLoading.value || Boolean(error.value),
      run: fixedSchedule.value ? updateSavedSchedule : toggleSettings,
    }
  }
  if (plannerSimulation.value.awaitingRecalculation) return { message: '体力收支已改，需要重新计算', label: plannerView.value === 'today' ? undefined : '切到今日安排', run: () => { plannerView.value = 'today' } }
  if (plannerSimulation.value.status === 'blocked') return { message: '当前渠道补不齐剩余材料', label: '规划设置', run: toggleSettings }
  if (!fixedSchedule.value) return { message: firstScheduleSaveReason.value || '下面是按当前库存推荐的安排，还没保存。', label: '生成并保存日程', compact: true,
    disabled: Boolean(firstScheduleSaveReason.value), descriptionId: firstScheduleSaveReason.value ? 'first-schedule-save-hint' : undefined, run: generateAndSaveSchedule }
  return { message: '今天按日程刷取即可' }
})
const cloudStatusLabel = computed(() => {
  if (cloudLoading.value || scheduleLoading.value) return '正在读取云端计划…'
  if (lifecycleBusy.value) return '正在保存清单与日程…'
  if (scheduleState.value.error) return fixedSchedule.value ? '日程尚未确认保存，可重试' : '规划条件尚未确认保存，日程尚未保存'
  if (cloudError.value || workspaceState.value.error) return '云端同步未完成，请处理下方提示'
  if (schedulePending.value) return fixedSchedule.value ? '正在保存日程…' : '正在保存规划条件，日程尚未保存'
  if (workspacePending.value) return '正在保存养成清单与设置…'
  if (!planRows.value.length || scheduleLocked.value) return ''
  if (!cloudSnapshot.value?.schedule) return ''
  if (scheduleNeedsUpdate.value || fixedSchedule.value?.result?.awaitingRecalculation) return '已保存日程需要更新或重新计算'
  if (derivedPreviewDates.value.includes(selectedDate.value)) return '每日规则已保存；当前日期为推荐预览，尚未保存该日日程'
  return '日程已保存到云端'
})
const plannerCycleNotice = computed(() => {
  if (scheduleLocked.value || scheduleNeedsUpdate.value || plannerSimulation.value.awaitingRecalculation || ['invalid', 'blocked'].includes(plannerSimulation.value.status)) return ''
  if (scheduleDifferences.value.goalsChanged) return '清单或培养目标已变更，当前显示的是更新前的日程。'
  if (deadlineAlternativePlanAdopted.value) return '已采用期限补足方案；当前日程按所选期限固定，具体补体力、购买与派遣安排请以每日方案为准。'
  const result = plannerSimulation.value
  if (result.optimization) {
    const proof = result.optimization
    return proof.status === 'optimal'
      ? `已采用从 ${formatLongDate(proof.fromDate)} 起的${proof.objective === 'priority' ? '按清单顺序全局最优' : '全局最短'}方案；结论基于当前规则与固定安排。`
      : '当前方案可完成培养目标，但不保证耗时最短。'
  }
  if (result.status === 'horizon') return '快速估算未能在起算日起 90 天内备齐材料，可调整条件或计算更优方案；这不表示目标无法完成。'
  return '材料备齐即停止推荐；当前推荐为快速估算。'
})
const futureManualCount = computed(() => Object.keys(manualPlans.value).filter(date => date > selectedDate.value).length)
const outsideManualDates = computed(() => scheduleLocked.value ? [] : Object.keys(manualPlans.value).filter(date => date >= (fixedSchedule.value?.context.displayStartDate || plannerStartDate.value) && !plannerTimeline.value.some(day => day.date === date)).sort())
const currentDay = computed(() => {
  if (selectedSavedDay.value) return selectedSavedDay.value
  if (pausedPlan.value) {
    const empty = { gains: [], spends: [] }
    return { date: selectedDate.value, planned: empty, recommended: empty, start: {}, end: {}, errors: [], warnings: [], progressRows: [] }
  }
  const start = plannerTimeline.value.at(-1)?.end || plannerInitialState.value
  const options = { groups: TRAINING_GROUPS, levels: plannerLevels.value, strategy: strategy.value, agentOrder: plannerOrderForOptimization.value,
    preferences: plannerPreferences.value, date: selectedDate.value }
  const recommended = buildRecommendedPlan({ ...options, state: start })
  const planned = manualPlans.value[selectedDate.value] ? mergeCustomSpendRules(manualPlans.value[selectedDate.value], customRules.value, selectedDate.value) : recommended
  const settled = settlePlannerDay(start, planned, options)
  const paused = plannerSimulation.value.status === 'invalid'
  return { date: selectedDate.value, start, recommended, manual: Boolean(manualPlans.value[selectedDate.value]), ...settled,
    ...(paused ? { paused: true, end: start, yield: {}, used: {}, surplus: {} } : {}) }
})
const currentDateLabel = computed(() => formatLongDate(currentDay.value.date))
const shownDay = computed(() => {
  if (!inlineDraft.value) return currentDay.value
  const options = { groups: TRAINING_GROUPS, levels: plannerLevels.value, strategy: strategy.value,
    agentOrder: plannerOrderForOptimization.value, preferences: plannerPreferences.value, date: selectedDate.value }
  const day = currentDay.value
  const settled = settlePlannerDay(day.start, inlineDraft.value, options)
  // Invalid drafts remain previews; show the proposed yields while blocking saves.
  if (settled.errors.length) {
    settled.yield = settled.plannedYield
    settled.end = applyPlannerYield(day.start, settled.plannedYield, options.agentOrder, options.strategy)
  }
  return { ...settled, date: day.date, start: day.start, manual: true }
})
const shownDaySpends = computed(() => shownDay.value.planned.spends.map((spend, index) => ({ spend, index }))
  .filter(({ spend }) => inlineDraft.value || spend.value > 0))
const shownTotals = computed(() => planTotals(shownDay.value.planned))
const todayTotals = shownTotals
const draftHasMonthlyCard = computed(() => inlineDraft.value?.gains.some(gain => gain.id === 'monthly-card-daily' && gain.value > 0))
const monthlyChipAmount = computed(() => {
  const config = sourcesForDate(plannerPreferences.value, selectedDate.value)?.monthlyCard
  return config?.dailyAmount || createGain('monthly-card-daily').value
})
const draftHasDispatch = computed(() => inlineDraft.value?.spends.some(spend => DISPATCH_LOCATIONS.includes(spend.id) && spend.value > 0))
const inlineChanged = computed(() => Boolean(inlineDraft.value) && (restoringRecommendation.value && currentDay.value.manual
  || JSON.stringify(inlineDraft.value) !== JSON.stringify(draftStartPlan.value)))
const restoringRecommendation = ref(false)
const draftOutdated = computed(() => Boolean(inlineDraft.value) && JSON.stringify(currentDay.value.planned) !== JSON.stringify(draftStartPlan.value))
function beginInlineEdit() {
  if (scheduleActionBlocked.value || scheduleLocked.value || reviewingHistory.value || inlineDraft.value) return
  draftStartPlan.value = clonePlannerValue(currentDay.value.planned)
  inlineDraft.value = clonePlannerValue(draftStartPlan.value)
}
function cancelInlineEdit(restoreFocus = true) {
  inlineSaveError.value = ''
  awaitingInlineSave.value = false
  inlineDraft.value = null
  draftStartPlan.value = null
  restoringRecommendation.value = false
  if (!plannerDates.value.includes(selectedDate.value)) selectedDate.value = plannerDates.value[0] || plannerToday.value
  if (!restoreFocus) return
  const focusEdit = () => dayEditRef.value?.focus({ preventScroll: true })
  if (!schedulePending.value) return nextTick(focusEdit)
  // 云端确认前编辑按钮仍禁用，等待期间不要抢走玩家移到别处的焦点。
  watch([schedulePending, () => scheduleState.value.error, customDailyContext, selectedDate],
    ([pending, failure, context, date], [, , previousContext, previousDate]) => {
      if (!pending && !failure && context === previousContext && date === previousDate &&
        props.active && plannerView.value === 'today' && document.activeElement === document.body) focusEdit()
    }, { once: true, flush: 'post' })
}
function restoreDraftRecommendation() {
  inlineDraft.value = clonePlannerValue(basePlan.value)
  restoringRecommendation.value = true
}
function stepRun(index, delta) {
  const spend = inlineDraft.value.spends[index]
  spend.value = Math.max(0, spend.value + delta)
  markCustomSpendOverride(inlineDraft.value, customRules.value, spend.id)
  restoringRecommendation.value = false
}
function toggleDailyMonthlyCard() {
  const plan = inlineDraft.value
  const existing = plan.gains.find(gain => gain.id === 'monthly-card-daily')
  const enabled = !draftHasMonthlyCard.value
  if (existing) existing.value = enabled ? monthlyChipAmount.value : 0
  else if (enabled) plan.gains.push(createGain('monthly-card-daily', { value: monthlyChipAmount.value }))
  restoringRecommendation.value = false
}
function toggleDailyDispatch() {
  const plan = inlineDraft.value
  if (draftHasDispatch.value) {
    for (const spend of plan.spends) if (DISPATCH_LOCATIONS.includes(spend.id)) spend.value = 0
  } else {
    const routine = routineForDate(plannerPreferences.value, selectedDate.value)
    const configured = DISPATCH_LOCATIONS.filter(id => routine[id] > 0)
    for (const id of configured.length ? configured : [routine.feiyunLocation === 'shouchun' ? 'shouchun' : 'luoyang']) {
      const existing = plan.spends.find(spend => spend.id === id)
      if (existing) existing.value = routine[id] || 1
      else plan.spends.push(createSpend(id, { value: routine[id] || 1 }, routine))
    }
  }
  restoringRecommendation.value = false
}
const inlineSaveDisabled = computed(() => !inlineChanged.value || draftOutdated.value || scheduleActionBlocked.value ||
  scheduleLocked.value || reviewingHistory.value || shownDay.value.errors.length > 0)
const inlineSaveError = ref('')
const awaitingInlineSave = ref(false)
function saveInlineEdit() {
  if (inlineSaveDisabled.value) return
  inlineSaveError.value = ''
  const plan = clonePlannerValue(inlineDraft.value)
  const accepted = restoringRecommendation.value ? restoreCurrentDay()
    : commitManualPlan({ ...manualPlans.value, [selectedDate.value]: plan }, null, true)
  if (viewMode.value === 'edit' && plannerStep.value === 'daily') {
    // 入队和云端确认分开，重试也由同一份待保存快照结算。
    if (schedulePending.value) { awaitingInlineSave.value = true; return }
    if (!accepted) { inlineSaveError.value = planError.value || '保存失败，修改还在。'; return }
    closeEditOverlay()
  }
  if (accepted) cancelInlineEdit()
}
watch([schedulePending, () => scheduleState.value.error], ([pending, failure]) => {
  if (!awaitingInlineSave.value || pending || failure) return
  awaitingInlineSave.value = false
  if (viewMode.value === 'edit' && plannerStep.value === 'daily') closeEditOverlay()
  cancelInlineEdit()
})
watch([workspaceSession, () => workspace.value.activePlanId, selectedDate], () => {
  awaitingInlineSave.value = false
  inlineSaveError.value = ''
  if (!inlineDraft.value) return
  if (viewMode.value === 'edit' && plannerStep.value === 'daily') closeEditOverlay()
  cancelInlineEdit(false)
}, { flush: 'sync' })
const basePlan = computed(() => plannerBasePlan(fixedSchedule.value, currentDay.value))
const exactAgentNames = computed(() => Object.fromEntries(orderedPlanRows.value.map(row => [row.id, row.name || row.id])))
const exactPlannerInput = computed(() => {
  if (scheduleLocked.value) return null
  const context = { ...liveScheduleContext.value, accountId: props.accountId, planId: activePlan.value?.id }
  if (!goalMode.value && scheduleDifferences.value.goalsChanged) return null
  if (goalMode.value) return {
    ...context, objective: 'coins', initialState: plannerInitialState.value, manualPlans: {},
    dates: Array.from({ length: Math.min(90, Math.max(1, Math.trunc(Number(goalDays.value)) || 1)) }, (_, index) => addDays(plannerToday.value, index)),
    initialExtra: Math.max(0, Number(goalInitialExtra.value) || 0),
    reserveSources: goalReserveSources.value.map(source => ({ ...source, mode: 'flexible', date: plannerToday.value }))
  }
  const baseline = fixedSchedule.value?.baselineDate || plannerToday.value
  const offset = Math.round((Date.parse(selectedDate.value + 'T00:00:00Z') - Date.parse(baseline + 'T00:00:00Z')) / 86400000)
  return { ...context, objective: strategy.value, initialState: currentDay.value.start,
    firstDay: currentDay.value.planned, manualPlans: manualPlans.value,
    dates: Array.from({ length: Math.max(0, 90 - Math.max(0, offset)) }, (_, index) => addDays(selectedDate.value, index)) }
})
const hasUnknownRequirements = computed(() => planRows.value.some(row => row.calculation.star.unsupported || row.calculation.sharedUnsupported))
const plannerEtaLabel = computed(() => loading.value ? '同步中' : error.value ? '库存未同步' : hasUnknownRequirements.value ? '材料规则未知 · 暂不估算'
  : scheduleDifferences.value.goalsChanged ? '旧方案待更新' : scheduleTiming.value.remainingDays == null ? simulationLabel(plannerSimulation.value)
    : scheduleTiming.value.remainingDays === 0 ? (fixedSchedule.value ? '按计划应已备齐' : '材料已备齐') : formatEta(scheduleTiming.value.remainingDays))
const plannerEtaExplanation = computed(() => {
  if (loading.value || error.value) return '等待库存同步后估算。'
  if (hasUnknownRequirements.value) return '完整目标耗时暂不估算；日程仅安排等级、修为及已知化极材料。'
  if (scheduleDifferences.value.goalsChanged) return '清单或目标已变化，请更新日程后查看新预计耗时。'
  const date = scheduleTiming.value.completionDate
  return date ? `${summaryDay(date, plannerToday.value)} 备齐` : ''
})
const plannerProgress = computed(() => {
  const required = aggregatePlannerState(plannerRequirementState.value)
  const remaining = aggregatePlannerState(plannerInitialState.value)
  const entries = Object.entries(required).filter(([, need]) => need > 0)
  if (!entries.length) return 100
  const average = entries.reduce((sum, [id, need]) => sum + (1 - (remaining[id] || 0) / need), 0) / entries.length * 100
  return Object.values(remaining).some(value => value > 0) ? Math.min(99, Math.floor(average)) : 100
})
const summaryReadiness = computed(() => !planRows.value.length || !inventoryReady.value || error.value || hasUnknownRequirements.value
  || targetLoading.value || cloudLoading.value || scheduleDifferences.value.goalsChanged ? null : plannerProgress.value)
const summaryDays = computed(() => {
  if (summaryReadiness.value == null || (!pausedPlan.value && !scheduledPlan.value && plannerSimulation.value.awaitingRecalculation)) return null
  if (scheduledPlan.value) return plannerSimulation.value.etaDays
  if (pausedPlan.value) return null
  return scheduleTiming.value.remainingDays
})
const summaryDate = computed(() => pausedPlan.value ? '暂停中，天数不再减少' : summaryDays.value == null
  ? (planRows.value.length ? scheduledPlan.value ? estimateDaysLabel.value : plannerEtaLabel.value : '') : summaryDays.value === 0
    ? (scheduledPlan.value ? '材料已备齐' : plannerEtaLabel.value)
    : scheduledPlan.value ? (activePlan.value.startDate ? estimateDateLabel.value : '') : plannerEtaExplanation.value)
const shownMaterials = computed(() => {
  if (!inventoryReady.value && (pausedPlan.value || inlineDraft.value || !selectedSavedDay.value?.progressRows)) return []
  const day = pausedPlan.value ? { start: plannerInitialState.value, end: plannerInitialState.value, yield: {} } : shownDay.value
  const rows = day.progressRows || plannerProgressRows(plannerRequirementState.value, plannerInitialState.value, day,
    { ...currentItems.value, __xp__: experienceStock(currentItems.value) })
  const savedRows = inlineDraft.value ? new Map((currentDay.value.progressRows || []).map(row => [row.id, row])) : null
  const priority = row => {
    if (row.remaining === 0 && !row.produced) return -1
    const saved = savedRows?.get(row.id) || row
    return row.id === '__xp__' ? 3 : saved.produced > 0 ? 2 : saved.remaining > 0 ? 1 : 0
  }
  return rows.map(row => ({ ...row, name: resourceName(row.id), icon: resourceIcon(row.id) }))
    .sort((a, b) => priority(b) - priority(a))
})
const yieldResourceOptions = computed(() => [...new Set(['__xp__', ...Object.keys(aggregatePlannerState(plannerRequirementState.value)),
  ...TRAINING_GROUPS.flatMap(group => group.items)])]
  .filter(id => !EXPERIENCE_BOOK_IDS.has(id)).map(id => ({ id, name: resourceName(id) })))
function simulationLabel(result) {
  if (planRows.value.some(row => row.calculation.star.unsupported || row.calculation.sharedUnsupported)) return '仅估算已知材料'
  if (result.awaitingRecalculation) return '待重新计算'
  if (result.status === 'invalid') return '日程待修正'
  if (result.status === 'blocked') return '获取途径待补充'
  if (result.status === 'horizon') return '90 天内未备齐'
  return result.etaDays === 0 ? '材料已备齐' : formatEta(result.etaDays)
}
const aggregateMoney = computed(() => planRows.value.length && !hasUnknownRequirements.value && !targetError.value
  ? planRows.value.reduce((sum, row) => sum + row.calculation.total.money, 0) : null)
const aggregateMoneyLabel = computed(() => {
  const money = planRows.value.reduce((sum, row) => sum + row.calculation.total.money, 0)
  const estimate = planRows.value.some(row => row.calculation.star.awakening) ? '（含觉醒估算）' : ''
  return `${hasUnknownRequirements.value ? '已知部分' : '目标'}五铢钱需求 ${formatNumber(money)}${estimate}`
})
function plannerStateTotal(state) { return Object.values(aggregatePlannerState(state || {})).reduce((sum, value) => sum + Math.max(0, Number(value) || 0), 0) }
function resourceIcon(id) { const key = id === '__xp__' ? 'bingshuquanjuan' : id; return getItem(key) ? itemIconUrl(key) : '' }
function operatorIcon(row) { return xinzhiIconUrl(row?.id) }
function resourceName(id) { return itemMap.value[id] || PLANNER_RESOURCE_LABELS[id] || id }
function addDays(dateText, amount) { return addCalendarDays(dateText, amount) }
function normalizedGoalDays(value = goalDays.value) { const parsed = Math.trunc(Number(value)); return Math.min(PLANNER_RULES.maxEtaDays, Math.max(1, Number.isFinite(parsed) ? parsed : 1)) }
function calendarDayOffset(fromDate, toDate) {
  const from = Date.parse(fromDate + 'T00:00:00Z')
  const to = Date.parse(toDate + 'T00:00:00Z')
  const offset = Math.round((to - from) / 86400000)
  return Number.isFinite(offset) ? offset : null
}
const goalDateMax = computed(() => addDays(plannerToday.value, PLANNER_RULES.maxEtaDays - 1))
const goalCompletionDate = computed(() => addDays(plannerToday.value, normalizedGoalDays() - 1))
const goalDatePickerDays = computed(() => new Date(goalDatePickerYear.value, goalDatePickerMonth.value + 1, 0).getDate())
const goalDatePickerOffset = computed(() => (new Date(goalDatePickerYear.value, goalDatePickerMonth.value, 1).getDay() + 6) % 7)
const goalDatePickerMonthIndex = computed(() => goalDatePickerYear.value * 12 + goalDatePickerMonth.value)
const goalDatePickerMinMonth = computed(() => dateMonthIndex(plannerToday.value))
const goalDatePickerMaxMonth = computed(() => dateMonthIndex(goalDateMax.value))
const goalDatePickerCanPrevious = computed(() => goalDatePickerMonthIndex.value > goalDatePickerMinMonth.value)
const goalDatePickerCanNext = computed(() => goalDatePickerMonthIndex.value < goalDatePickerMaxMonth.value)
function dateMonthIndex(dateText) {
  const [year, month] = String(dateText || '').split('-').map(Number)
  return Number.isFinite(year) && Number.isFinite(month) ? year * 12 + month - 1 : 0
}
function goalDatePickerKey(day) { return `${goalDatePickerYear.value}-${String(goalDatePickerMonth.value + 1).padStart(2, '0')}-${String(day).padStart(2, '0')}` }
function goalDatePickerSelectableBounds() {
  let min = 1, max = goalDatePickerDays.value
  if (goalDatePickerMonthIndex.value === goalDatePickerMinMonth.value) min = Number(plannerToday.value.slice(8, 10))
  if (goalDatePickerMonthIndex.value === goalDatePickerMaxMonth.value) max = Number(goalDateMax.value.slice(8, 10))
  return { min, max }
}
function clampGoalDatePickerDay(day) { const bounds = goalDatePickerSelectableBounds(); return Math.min(bounds.max, Math.max(bounds.min, Number(day) || bounds.min)) }
function isGoalDateSelectable(day) { const date = goalDatePickerKey(day); return date >= plannerToday.value && date <= goalDateMax.value }
async function focusGoalDatePickerDay() { await nextTick(); goalDatePickerRef.value?.querySelector(`[data-goal-day="${goalDatePickerFocusedDay.value}"]`)?.focus() }
function toggleGoalDatePicker() {
  if (goalDatePickerOpen.value) return closeGoalDatePicker()
  const [year, month, day] = goalCompletionDate.value.split('-').map(Number)
  goalDatePickerYear.value = year
  goalDatePickerMonth.value = month - 1
  goalDatePickerFocusedDay.value = clampGoalDatePickerDay(day)
  goalDatePickerOpen.value = true
  focusGoalDatePickerDay()
}
function closeGoalDatePicker(restoreFocus = true) { goalDatePickerOpen.value = false; if (restoreFocus) goalDateTrigger.value?.focus() }
function changeGoalDatePickerMonth(delta) {
  const next = goalDatePickerMonthIndex.value + delta
  if (next < goalDatePickerMinMonth.value || next > goalDatePickerMaxMonth.value) return
  goalDatePickerYear.value = Math.floor(next / 12)
  goalDatePickerMonth.value = next % 12
  goalDatePickerFocusedDay.value = clampGoalDatePickerDay(goalDatePickerFocusedDay.value)
  focusGoalDatePickerDay()
}
function selectGoalDatePickerDay(day) {
  if (!isGoalDateSelectable(day)) return
  setGoalCompletionDate(goalDatePickerKey(day))
  closeGoalDatePicker()
}
function selectGoalDatePickerToday() { setGoalCompletionDate(plannerToday.value); closeGoalDatePicker() }
function moveGoalDatePickerDay(event, day) {
  const delta = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[event.key]
  if (delta === undefined) return
  event.preventDefault()
  const target = addDays(goalDatePickerKey(day), delta)
  if (target < plannerToday.value || target > goalDateMax.value || dateMonthIndex(target) < goalDatePickerMinMonth.value || dateMonthIndex(target) > goalDatePickerMaxMonth.value) return
  const [year, month, nextDay] = target.split('-').map(Number)
  goalDatePickerYear.value = year
  goalDatePickerMonth.value = month - 1
  goalDatePickerFocusedDay.value = nextDay
  focusGoalDatePickerDay()
}
function setGoalCompletionDate(dateText) {
  const offset = calendarDayOffset(plannerToday.value, dateText)
  if (offset == null) return
  goalDays.value = Math.min(PLANNER_RULES.maxEtaDays, Math.max(1, offset + 1))
}
function dateOffset(dateText) { const start = new Date(plannerStartDate.value + 'T12:00:00'); const date = new Date(dateText + 'T12:00:00'); const offset = Math.round((date - start) / 86400000); return Number.isFinite(offset) ? offset : 0 }
function formatLongDate(dateText) { if (!dateText) return '未选择日期'; const [year, month, day] = dateText.split('-'); return year === String(new Date().getFullYear()) ? `${Number(month)}月${Number(day)}日` : `${year}年${Number(month)}月${Number(day)}日` }
function formatNumber(value) { return (Number(value) || 0).toLocaleString('zh-CN', { maximumFractionDigits: 1 }) }
function formatResource(value) { return formatNumber(value) }
function formatStamina(value) { return formatNumber(Math.round(Number(value) || 0)) }
function signedNumber(value) { const number = Math.round(Number(value) || 0); return number > 0 ? '+' + formatStamina(number) : formatStamina(number) }
function formatEta(days) { if (days == null) return '暂不可估算'; if (days <= 0) return '无需等待'; if (days < 1) return '不足 1 天'; return Math.ceil(days) + ' 天' }
function channelStyle(key) { return { '--channel': channelColors[key] || channelColors.custom } }
function recommendedValue(kind, entry) { return plannerBaseValue(basePlan.value, kind, entry) }
function progress(current, target) { if (current == null || target == null) return 0; const a = Number(current) || 0; const b = Number(target) || 0; return b <= 0 ? 100 : Math.min(100, Math.round(a * 100 / b)) }
function itemName(id) { return id === '__heart__' ? '心纸' : itemMap.value[id] || id }
function experienceStock(stock) { return Math.max(bookExperience(stock), Number(stock?.__experience__) || 0) }
function experienceEtaLabel(gap) { const days = experienceTrainingDays(gap, todayTrainingLimit.value); return days ? '仅刷绝境历练约 ' + days + ' 天' : '' }
function experienceSummary(gap) { const days = experienceTrainingDays(gap, todayTrainingLimit.value); return days ? '历练约 ' + days + ' 天' : '经验道具已备齐' }
function rateFor(id) { return trainingRate(id, workspace.value.trainingLevels, todayTrainingLimit.value) || 0 }
function rateLabel(id) { const training = trainingRate(id, workspace.value.trainingLevels, todayTrainingLimit.value); return training != null ? (training > 0 ? '历练约 ' + formatNumber(training) + '/日' : '所需层数未开放') : '未配置获取途径' }
function materialEtaLabel(row, id) { const etas = row.calculation.materialEtas || {}; if (Object.prototype.hasOwnProperty.call(etas, id)) { const days = etas[id]; return days == null ? '所需层数未开放' : '约 ' + formatEta(days) } return '暂无模拟产出' }
async function loadRecentHeartHistory(account, endDate) {
  const fromDate = addDays(endDate, -29)
  const toDate = addDays(endDate, 1)
  const from = businessDayStartIso(fromDate)
  const to = businessDayStartIso(toDate)
  if (!from || !to) return {}

  const records = []
  const seenCursors = new Set()
  let cursor = null
  while (true) {
    const page = await listRecords({ accountId: account, entityType: 'agent', from, to, cursor, limit: 100 })
    const items = Array.isArray(page?.items) ? page.items : []
    records.push(...items)
    const next = page?.next_cursor || null
    if (!next || seenCursors.has(next)) break
    seenCursors.add(next)
    cursor = next
  }

  return buildRecentAcquisitionHistory(records, endDate)
}
function heartHistoryFor(row) {
  const history = heartHistory.value[row?.id]
  if (Array.isArray(history?.series) && history.series.length) return history
  return { acquired: 0, series: recentBusinessDayKeys(plannerToday.value).map(date => ({ date, count: 0 })) }
}
function heartSeries(row) { return heartHistoryFor(row).series }
function heartHasRecentAcquisition(row) { return Number(heartHistoryFor(row).acquired) > 0 }
function heartBarHeight(row, point) {
  const max = Math.max(0, ...heartSeries(row).map(item => Number(item.count) || 0))
  const count = Math.max(0, Number(point?.count) || 0)
  return max > 0 && count > 0 ? Math.round(count * 100 / max) + '%' : '0%'
}
function heartHistorySummary(row) {
  if (heartHistoryError.value) return '近30个业务日心纸流水暂不可用'
  if (!heartHistoryReady.value) return '近30个业务日心纸流水同步中'
  return '近30个业务日共获得 ' + formatNumber(heartHistoryFor(row).acquired) + ' 片心纸'
}
function memberMaterialRows(row) {
  const { total, level, xiuwei, star, experienceGap, heartRequired, heartOwned, heartGap, gaps } = row.calculation
  const shortages = new Map(gaps.map(({ id, gap }) => [id, gap]))
  const materials = Object.entries(total.items).filter(([, required]) => required > 0).map(([id, required]) => {
    const gap = shortages.get(id) || 0
    const uses = [level.items[id] ? '等级突破' : '', xiuwei.items[id] ? '修为' : '', star.items[id] ? '化极' : '']
    if (gap > 0 && !level.items[id]) uses.push(materialEtaLabel(row, id))
    return { id, name: itemName(id), icon: resourceIcon(id), use: uses.filter(Boolean).join(' · '),
      required, owned: Math.max(0, required - gap), gap }
  })
  if (level.experience) materials.unshift({ id: '__xp__', name: '经验', icon: resourceIcon('__xp__'), use: experienceEtaLabel(experienceGap),
    required: level.experience, owned: Math.max(0, level.experience - experienceGap), gap: experienceGap })
  if (heartRequired) materials.push({ id: '__heart__', name: '心纸', required: heartRequired, owned: heartOwned, gap: heartGap })
  return materials
}
function rowProgress(row) { const level = progress(row.level, row.calculation.sharedTarget.level); const elite = progress(row.elite, row.calculation.sharedTarget.elite); const fate = growthHuajiProgress(row, targetFor(row)); return Math.round((level + elite + fate) / 3) }
function trainingGroupForSpend(spend) { const groupId = spend?.groupId || ({ feng: 'fh', dishui: 'ds', yinyang: 'yy', experience: 'experience' }[spend?.id]); return TRAINING_GROUPS.find(group => group.id === groupId) }

function workspaceCopy() { return JSON.parse(JSON.stringify(workspace.value)) }
async function commitWorkspace(next, notice = '', undoable = false) {
  const previous = workspaceCopy()
  const account = props.accountId, session = workspaceSession.value
  const movies = new Set(props.catalogEntries.filter(isMovieOperator).map(entry => entry.id))
  for (const plan of next.plans || []) {
    for (const [id, target] of Object.entries(plan.targets || {})) {
      if (movies.has(id)) target.starLevel = Math.min(5, Math.max(0, Number(target.starLevel) || 0))
    }
  }
  const saved = await saveWorkspace(next)
  if (props.accountId !== account || session !== workspaceSession.value) return false
  if (saved) { undoWorkspace.value = undoable ? previous : null; planError.value = ''; planNotice.value = notice }
  else planError.value = workspaceState.value.error?.message || '请先处理未完成的云端保存，再修改清单'
  return saved
}
async function selectPlan(id) {
  if (targetBusyIds.value.size || cloudBlocked.value || schedulePending.value) return
  const next = workspaceCopy(); next.activePlanId = id
  if (await commitWorkspace(next)) { closeStarTarget(); targetError.value = ''; targetNotice.value = '' }
}
async function savePlan(draft, onSaved) {
  let next = workspaceCopy()
  const id = draft.id || (draft.source === 'favorites' ? FAVORITES_PLAN_ID : createUuid())
  let plan = next.plans.find(item => item.id === id)
  if (!plan) { plan = { id, name: draft.name, source: draft.source === 'favorites' ? 'favorites' : 'custom', operatorIds: [], excludedOperatorIds: [], targets: {} }; next.plans.push(plan) }
  plan.name = draft.name
  if (draft.status) {
    plan.status = draft.status
    delete plan.startDate
    if (draft.startDate) plan.startDate = draft.startDate
  }
  if (plan.source === 'favorites') {
    plan.operatorIds = draft.operatorIds.filter(item => !props.favoriteIds.has(item))
    plan.excludedOperatorIds = [...props.favoriteIds].filter(item => !draft.operatorIds.includes(item))
  } else {
    plan.operatorIds = draft.operatorIds
    for (const memberId of draft.operatorIds) {
      if (draft.reserveTarget && (!draft.id || !activeMemberIds.value.has(memberId))) {
        const row = { ...props.catalogEntries.find(entry => entry.id === memberId), ...currentMap.value[memberId], id: memberId }
        plan.targets[memberId] = normalizeGrowthTarget(row, { ...targetFor(row), ...draft.reserveTarget })
      } else if (!plan.targets[memberId]) plan.targets[memberId] = targetFor({ id: memberId, ...currentMap.value[memberId] })
    }
  }
  next.activePlanId = id
  const validIds = new Set(props.catalogEntries.map(entry => entry.id).filter(Boolean))
  const invalidIds = new Set()
  if (validIds.size) next.plans.forEach(item => [...(item.operatorIds || []), ...(item.excludedOperatorIds || []), ...Object.keys(item.targets || {})].forEach(operatorId => { if (!validIds.has(operatorId)) invalidIds.add(operatorId) }))
  if (validIds.size) next = sanitizeTrainingWorkspaceOperators(next, validIds)
  const cleanup = invalidIds.size ? `，已移除 ${invalidIds.size} 位已失效密探` : ''
  if (await commitWorkspace(next, (draft.id ? '清单已保存到云端' : '养成清单已创建') + cleanup)) { closeStarTarget(); onSaved?.() }
}
async function savePlanStart({ id, status, startDate }, onSaved) {
  if (!scheduledPlan.value || activePlan.value.id !== id || planPickerDisabled.value || fixedSchedule.value || !cloudSnapshot.value) return
  const next = workspaceCopy()
  const plan = next.plans.find(item => item.id === id)
  plan.status = status
  if (startDate) plan.startDate = startDate
  else delete plan.startDate
  if (await commitWorkspace(next, '开始方式已保存')) onSaved?.()
}
async function removePlanMember(row) {
  if (!row?.id || targetLoading.value || targetBusyIds.value.size > 0 || removePromptBusy.value) return
  removePromptError.value = ''
  removePromptRow.value = row
  await nextTick()
  removePromptConfirm.value?.focus()
}
function closeRemovePrompt() {
  if (removePromptBusy.value) return
  removePromptRow.value = null
  removePromptError.value = ''
}
async function confirmRemove(graduate) {
  const row = removePromptRow.value
  if (!row || removePromptBusy.value || cloudBlocked.value || schedulePending.value) return
  const account = props.accountId, previous = workspaceCopy()
  removePromptBusy.value = true; removePromptError.value = ''
  try {
    if (await removeMember(activePlan.value.id, row.id, graduate, Number(props.annotationRevisions[row.id]) || 0)) {
      undoWorkspace.value = previous
      planNotice.value = (row.name || row.id) + (graduate ? '已毕业并移出清单；撤销仅恢复清单' : '已移出当前清单，特别关注不变')
      closeStarTarget(); targetNotice.value = ''; removePromptRow.value = null
    }
  } catch (err) {
    if (props.accountId === account) removePromptError.value = '移除未确认成功，已尝试重新同步，请核对清单后重试：' + err.message
  } finally { if (props.accountId === account) removePromptBusy.value = false }
}
async function removePlan(onRemoved) {
  if (!activePlan.value || targetBusyIds.value.size) return
  const next = workspaceCopy()
  const removedIndex = next.plans.findIndex(plan => plan.id === activePlan.value.id)
  next.plans = next.plans.filter(plan => plan.id !== activePlan.value.id)
  next.activePlanId = next.plans[Math.min(Math.max(removedIndex, 0), next.plans.length - 1)]?.id || null
  if (await commitWorkspace(next, '养成清单已删除', true)) { closeStarTarget(); targetNotice.value = ''; onRemoved?.() }
}
function undoPlanChange() {
  if (!undoWorkspace.value) return
  const next = JSON.parse(JSON.stringify(undoWorkspace.value))
  next.routineDefaults = workspace.value.routineDefaults
  commitWorkspace(next, '已恢复清单')
}
function isFixedLedgerEntry(kind, entry) {
  const preferences = routineForDate(plannerPreferences.value, selectedDate.value)
  if (kind === 'spends') {
    if (DISPATCH_LOCATIONS.includes(entry.id)) return preferences[entry.id] > 0
    return customRules.value.some(rule => rule.id === entry.id && customSpendRuleAt(rule, selectedDate.value)?.enabled)
  }
  if (['natural', 'meal'].includes(entry.id)) return true
  if (entry.id === 'buy') return preferences.purchaseCount > 0
  const sources = sourcesForDate(preferences, selectedDate.value)
  if (['monthly-card-daily', 'monthly-card-shop'].includes(entry.id)) return Boolean(sources?.monthlyCard.tier && sources.monthlyCard.tier !== 'none')
  return sources?.fixedSources.some(source => source.id === entry.id && source.enabled && (!source.startDate || source.startDate <= selectedDate.value) && (!source.endDate || source.endDate >= selectedDate.value))
}
function skipFixedDayRow(row) {
  if (row.kind === 'spends' && row.entry.custom) removePlanRow(row.kind, row.index)
  else setLedgerValue(row.kind, row.index, 0)
}
const fixedLedgerRef = ref(null)
const fixedLedgerRows = computed(() => ['gains', 'spends'].flatMap(kind => shownDay.value.planned[kind].flatMap((entry, index) => isFixedLedgerEntry(kind, entry) ? [{ kind, entry, index }] : [])))
watch(highlightedSpendId, id => {
  if (id && fixedLedgerRows.value.some(row => row.kind === 'spends' && row.entry.id === id) && fixedLedgerRef.value) fixedLedgerRef.value.open = true
}, { flush: 'post' })
const fixedLedgerTotals = computed(() => planTotals({ gains: fixedLedgerRows.value.filter(row => row.kind === 'gains').map(row => row.entry), spends: fixedLedgerRows.value.filter(row => row.kind === 'spends').map(row => row.entry) }))
const dailySourcesRef = ref(null), routineSettingsRef = ref(null), inlineRoutineSettingsRef = ref(null), dailySettingsOrigin = ref(null)
async function openDailySettings(kind, item) {
  if (scheduleActionBlocked.value) return
  if (viewMode.value !== 'edit') openEditOverlay('conditions')
  const session = customDailyContext.value
  dailySettingsOrigin.value = { date: selectedDate.value, accountId: props.accountId, planId: workspace.value.activePlanId }
  await setPlannerStep('conditions', false)
  if (session !== customDailyContext.value) return
  if (kind === 'monthly') dailySourcesRef.value?.openMonthly()
  else if (kind === 'sources') dailySourcesRef.value?.openFixed()
  else if (kind === 'templates') templateManagerRef.value?.open()
  else if (kind === 'custom') customDailyRef.value?.open(item)
  else routineSettingsRef.value?.open('preferences')
}
function returnToDaily() {
  const origin = dailySettingsOrigin.value
  if (origin && sameRoutineContext(origin)) selectedDate.value = origin.date
  dailySettingsOrigin.value = null
  if (inlineDraft.value) setPlannerStep('daily', false)
  else openInlineFromStrategy()
}
watch([() => props.accountId, () => workspace.value.activePlanId], () => { dailySettingsOrigin.value = null })
const repeatLastDate = computed(() => plannerDateAfter(fixedSchedule.value?.baselineDate || plannerToday.value, PLANNER_RULES.maxEtaDays - 1))
const pendingRoutineSave = ref(null)
async function saveCommonSpends(items, done) {
  const owner = templateOwner.value
  try {
    const ok = await commonSpends.save(items)
    done(ok && owner === templateOwner.value)
    if (owner !== templateOwner.value) return
    if (ok) { planError.value = ''; planNotice.value = '常用支出已保存，同一大账号下的子账号均可选用' }
    else planError.value = templateError.value || '常用支出尚未确认保存，请从管理常用支出入口恢复'
  } catch (err) { if (owner === templateOwner.value) planError.value = err.message; done(false) }
}
async function pinCustomSpend(spend) {
  try {
    const item = customSpendTemplate(spend)
    if (commonSpendTemplates.value.some(template => template.id === item.id)) { templateManagerRef.value?.open(item.id); return }
    const items = commonSpendTemplates.value.concat(item)
    await saveCommonSpends(items, () => {})
  } catch (err) { planError.value = err.message }
}
async function recoverCommonSpends(action, done) {
  const ok = await commonSpends[action]()
  await nextTick()
  done(Boolean(ok))
}
function addCommonSpend(item) {
  const { next, plan } = ensureManualPlan()
  const existing = plan.spends.find(spend => spend.id === item.id)
  const spend = existing || customSpendFromTemplate(item)
  if (existing) existing.value += 1
  else plan.spends.push(spend)
  finishSpendAddition(next, spend, Boolean(existing))
}
function restoreDailyRule(id) {
  const { next, plan } = ensureManualPlan()
  plan.customSpendOverrides = (plan.customSpendOverrides || []).filter(item => item !== id)
  next[selectedDate.value] = mergeCustomSpendRules(plan, customRules.value, selectedDate.value)
  commitManualPlan(next, id)
}
const customDailySnapshotKey = () => JSON.stringify([customDailyContext.value, plannerToday.value, fixedSchedule.value, manualPlans.value, plannerPreferences.value])
function previewCustomDaily(request, done) {
  try {
    if (scheduleActionBlocked.value || scheduleLocked.value || goalMode.value || scheduleDifferences.value.goalsChanged) throw new Error('请先处理当前日程，再打开每日安排')
    if (request.version.fromDate < plannerToday.value || request.version.fromDate > customDailyLastDate.value || request.endDate > customDailyLastDate.value) throw new Error('请选择当前90天内的生效日期')
    const rules = replaceCustomSpendRule(customRules.value, request.id, request.version, request.endDate)
    const schedule = fixedSchedule.value || createFixedSchedule(liveScheduleContext.value, manualPlans.value)
    const next = applyCustomSpendRulesToSchedule(schedule, manualPlans.value, rules, plannerToday.value, request.version.fromDate)
    const fromDate = plannerToday.value > schedule.baselineDate ? plannerToday.value : schedule.baselineDate
    const throughDate = plannerDateAfter(fromDate, 89)
    const affected = Object.entries(manualPlans.value).filter(([date]) => date >= request.version.fromDate && date <= throughDate)
    done({ ...next, key: customDailySnapshotKey(), fromDate, throughDate,
      exceptions: affected.filter(([, plan]) => plan.customSpendOverrides?.includes(request.id)).length,
      takeovers: affected.filter(([, plan]) => !plan.customSpendOverrides?.includes(request.id) && plan.spends.some(spend => spend.id === request.id)).length,
      replacedVersions: customRules.value.find(rule => rule.id === request.id)?.versions.filter(version => version.fromDate > request.version.fromDate && (!request.endDate || version.fromDate <= request.endDate)).length || 0 })
  } catch (err) { done({ error: err.message }) }
}
function applyCustomDaily(next, done) {
  if (scheduleActionBlocked.value || next.key !== customDailySnapshotKey()) { done({ error: '日程已变化，请重新预览' }); return }
  const previous = { schedule: fixedSchedule.value, plans: manualPlans.value, preferences: plannerPreferences.value }
  fixedSchedule.value = next.schedule; manualPlans.value = next.manualPlans; plannerPreferences.value = next.preferences
  if (!persistPlannerSnapshot(false)) {
    fixedSchedule.value = previous.schedule; manualPlans.value = previous.plans; plannerPreferences.value = previous.preferences
    done({ error: '未能保存每日安排，请查看云端恢复提示' }); return
  }
  const finish = ok => { if (ok) planNotice.value = '持续每日安排已保存；单日例外保留'; done(ok ? {} : { error: '云端未确认保存，请处理日程恢复提示后重试' }) }
  if (!schedulePending.value) { finish(!scheduleState.value.error); return }
  pendingRoutineSave.value = { context: { accountId: props.accountId, planId: workspace.value.activePlanId }, done: finish, session: workspaceSession.value }
}
function sameRoutineContext(context) { return context.accountId === props.accountId && context.planId === workspace.value.activePlanId }
async function saveTrainingLevels(levels, context, done) {
  if (!sameRoutineContext(context) || scheduleActionBlocked.value || context.revision !== workspace.value.revision || context.base !== JSON.stringify(workspace.value.trainingLevels)) { done(false); return }
  const next = workspaceCopy(); next.trainingLevels = normalizeTrainingLevels(levels)
  const saved = await commitWorkspace(next)
  if (!sameRoutineContext(context)) { done(false); return }
  if (saved) persistPlannerSnapshot()
  done(saved)
}
const routineDefaultsSaveError = '当前清单已保存，新清单的默认值未确认保存'
watch(() => workspaceState.value.error, (failure, previous) => {
  if (!failure && previous && planError.value === routineDefaultsSaveError) planError.value = ''
})
function saveRoutinePreferences(preferences, context, done) {
  if (!sameRoutineContext(context) || scheduleActionBlocked.value || context.base !== JSON.stringify(plannerPreferences.value)) { done(false); return }
  const session = workspaceSession.value
  const previous = { preferences: plannerPreferences.value, schedule: fixedSchedule.value, plans: manualPlans.value }
  let defaults
  try {
    if (context.fromDate && !scheduledPlan.value) {
      const schedule = fixedSchedule.value || createFixedSchedule(liveScheduleContext.value, manualPlans.value)
      const next = applyCustomSpendRulesToSchedule(schedule, manualPlans.value, preferences.customSpendRules || [], plannerToday.value, context.fromDate, preferences)
      fixedSchedule.value = next.schedule; manualPlans.value = next.manualPlans
    }
    plannerPreferences.value = normalizePlannerPreferences(preferences)
    if (context.fromDate === plannerToday.value && !context.endDate) {
      defaults = normalizePlannerRoutineSettings(routineForDate(plannerPreferences.value, context.fromDate))
    }
    if (!persistPlannerSnapshot(!context.fromDate)) throw new Error('未确认保存')
  } catch (err) {
    plannerPreferences.value = previous.preferences; fixedSchedule.value = previous.schedule; manualPlans.value = previous.plans
    planError.value = err.message; done(false); return
  }
  const finish = async saved => {
    if (!saved || !defaults) { done(saved); return }
    const next = workspaceCopy()
    const unchanged = JSON.stringify(next.routineDefaults) === JSON.stringify(defaults)
    next.routineDefaults = defaults
    const savedDefaults = unchanged || await commitWorkspace(next)
    if (session !== workspaceSession.value || !sameRoutineContext(context)) { done(false); return }
    planError.value = savedDefaults ? '' : routineDefaultsSaveError
    if (savedDefaults) showScheduleSaved('派遣与购买体力已保存，新清单会沿用')
    done(true)
  }
  if (!schedulePending.value) { finish(!scheduleState.value.error); return }
  pendingRoutineSave.value = { context, done: finish, session }
}
watch(() => [schedulePending.value, scheduleState.value.error, workspaceSession.value, workspace.value.activePlanId], () => {
  const pending = pendingRoutineSave.value
  if (!pending) return
  const current = sameRoutineContext(pending.context) && pending.session === workspaceSession.value
  if (current && schedulePending.value && !scheduleState.value.error) return
  pendingRoutineSave.value = null
  pending.done(current && !scheduleState.value.error)
})
function applyPlannerSnapshot(snapshot) {
  closeScheduleAction()
  plannerPreferences.value = snapshot?.preferences || normalizePlannerPreferences()
  strategy.value = snapshot?.strategy || 'overall'
  plannerOrder.value = snapshot?.agentOrder || []
  manualPlans.value = snapshot?.manualPlans || {}
  fixedSchedule.value = snapshot?.schedule || null
  scheduleTimezone.value = fixedSchedule.value ? snapshot?.timezone || BUSINESS_TIMEZONE : BUSINESS_TIMEZONE
  plannerToday.value = plannerDateInZone(BUSINESS_TIMEZONE, new Date(), BUSINESS_DAY_START_HOUR)
  if (!fixedSchedule.value && !plannerPreferences.value.routinePeriods?.length && workspace.value.routineDefaults) {
    plannerPreferences.value = { ...plannerPreferences.value, ...workspace.value.routineDefaults }
  }
  if (!fixedSchedule.value && workspace.value.staminaSources) plannerPreferences.value = withSourcePeriod(plannerPreferences.value, workspace.value.staminaSources, plannerToday.value)
  plannerStartDate.value = snapshot?.schedule?.startDate || plannerToday.value
  if (!plannerDates.value.includes(selectedDate.value)) selectedDate.value = plannerDates.value.includes(plannerToday.value) ? plannerToday.value : (plannerDates.value[0] || plannerToday.value)
}
async function saveDailySources(sources, revision, done, scope) {
  if (revision !== workspace.value.revision || scheduleActionBlocked.value || pausedPlan.value) { done(false); return }
  const context = { accountId: props.accountId, planId: workspace.value.activePlanId }
  const session = workspaceSession.value
  let application
  try {
    if (!scheduledPlan.value && (scope === 'monthly' || scope === 'fixed')) {
      if (!context.planId) throw new Error('请先选择养成清单')
      if (scheduleDifferences.value.goalsChanged) throw new Error('培养目标已变化，请先更新当前日程，再保存月卡')
      const schedule = fixedSchedule.value || createFixedSchedule(liveScheduleContext.value, manualPlans.value)
      const fromDate = schedule.baselineDate > plannerToday.value ? schedule.baselineDate : plannerToday.value
      application = applyDailySourcesToSchedule(schedule, manualPlans.value, sources, fromDate, plannerToday.value, false, { monthlyOnly: scope === 'monthly', fixedOnly: scope === 'fixed' })
    }
  } catch (err) { done(false, err.message); return }
  const next = workspaceCopy(); next.staminaSources = sources
  const same = JSON.stringify(workspace.value.staminaSources) === JSON.stringify(sources)
  const saved = same || await commitWorkspace(next, '')
  if (!sameRoutineContext(context) || session !== workspaceSession.value) { done(false); return }
  if (!saved) { done(false); return }
  if (!application) {
    if (!fixedSchedule.value) plannerPreferences.value = withSourcePeriod(plannerPreferences.value, sources, plannerToday.value)
    done(true); return
  }
  const finish = success => {
    if (session === workspaceSession.value && sameRoutineContext(context)) sourceSyncRetry.value = success ? '' : scope
    if (success) planNotice.value = '每日来源已保存，已同步当前方案今天及未来的体力'
    done(success, success ? '' : `${scope === 'monthly' ? '月卡' : '来源'}设置已保存，方案同步未成功。请关闭面板处理同步提示，再用原值保存重试。`)
  }
  const previous = { schedule: fixedSchedule.value, manualPlans: manualPlans.value, preferences: plannerPreferences.value }
  fixedSchedule.value = application.schedule; manualPlans.value = application.manualPlans; plannerPreferences.value = application.preferences
  dailySourcePreview.value = null
  if (!persistPlannerSnapshot(false)) {
    fixedSchedule.value = previous.schedule; manualPlans.value = previous.manualPlans; plannerPreferences.value = previous.preferences
    finish(false); return
  }
  if (!schedulePending.value) { finish(!scheduleState.value.error); return }
  pendingRoutineSave.value = { context, done: finish, session }
}
function previewDailySources({ fromDate, overwrite }) {
  dailySourcePreview.value = null
  if (scheduleLocked.value) return
  try {
    if (!workspace.value.staminaSources) throw new Error('请先保存子账号固定来源配置')
    if (scheduleDifferences.value.goalsChanged) throw new Error('培养目标已变化，请先更新当前日程')
    const schedule = fixedSchedule.value || createFixedSchedule(liveScheduleContext.value, manualPlans.value)
    const next = applyDailySourcesToSchedule(schedule, manualPlans.value, workspace.value.staminaSources, fromDate, plannerToday.value, overwrite)
    dailySourcePreview.value = { ...next, fromDate, key: dailySourcePreviewKey() }
    planError.value = ''
  } catch (err) { planError.value = err.message }
}
function applyRepeatedSpend(request, context, done, customSpend = null) {
  if (!sameRoutineContext(context) || context.schedule !== fixedSchedule.value || scheduleActionBlocked.value || reviewingHistory.value || goalMode.value || scheduleDifferences.value.goalsChanged) { done(false, '日程或账号已变化，请重新打开设置。'); return }
  if (customSpend && (context.entryId !== customSpend.id || !shownDay.value.planned.spends.some(spend => spend.custom && spend.id === customSpend.id))) { done(false, '自定义项目已变化，请重新打开设置。'); return }
  const previous = { schedule: fixedSchedule.value, manualPlans: manualPlans.value }
  try {
    const schedule = previous.schedule || createFixedSchedule(liveScheduleContext.value, manualPlans.value)
    const next = customSpend ? applyFixedCustomSpendToSchedule(schedule, manualPlans.value, request, plannerToday.value, customSpend)
      : applyFixedStage624ToSchedule(schedule, manualPlans.value, request, plannerToday.value)
    fixedSchedule.value = next.schedule; manualPlans.value = next.manualPlans
    if (!persistPlannerSnapshot(false)) { fixedSchedule.value = previous.schedule; manualPlans.value = previous.manualPlans; done(false); return }
    planNotice.value = `已安排 ${next.affectedDates} 天，每天${customSpend ? customSpend.label : '固定6-24'} ${request.count}次；保存结果以云端提示为准`
    if (!schedulePending.value) { done(!scheduleState.value.error); return }
    pendingRoutineSave.value = { context, done, session: workspaceSession.value }
  } catch (err) { done(false, err.message) }
}
function releaseFixedSpend(index) {
  if (scheduleActionBlocked.value || reviewingHistory.value) return
  const { next, plan } = ensureManualPlan()
  delete plan.spends[index].fixed
  commitManualPlan(next)
  if (!inlineDraft.value) planNotice.value = '已解除当天6-24固定次数；重新计算时可自动调整，其他日期不变。'
}
function applyDailySources() {
  const next = visibleDailySourcePreview.value
  if (!next || cloudBlocked.value || schedulePending.value || scheduleLocked.value) return
  const previous = { schedule: fixedSchedule.value, manualPlans: manualPlans.value, preferences: plannerPreferences.value }
  fixedSchedule.value = next.schedule; manualPlans.value = next.manualPlans; plannerPreferences.value = next.preferences
  if (!persistPlannerSnapshot(false)) {
    fixedSchedule.value = previous.schedule; manualPlans.value = previous.manualPlans; plannerPreferences.value = previous.preferences
    return
  }
  dailySourcePreview.value = null
  planNotice.value = `已应用固定来源至 ${next.affectedDates} 个日期，保存状态以云端提示为准`
}
function persistPlannerSnapshot(revise = true) {
  if (cloudBlocked.value || pausedPlan.value || (scheduledPlan.value && fixedSchedule.value)) return false
  const previous = fixedSchedule.value
  try {
    if (revise && fixedSchedule.value) fixedSchedule.value = reviseFixedSchedule(fixedSchedule.value, liveScheduleContext.value, manualPlans.value)
    return saveSchedule({ version: 1, accountId: props.accountId, timezone: scheduleTimezone.value,
      strategy: strategy.value, agentOrder: orderedRosterIds.value, preferences: plannerPreferences.value,
      manualPlans: manualPlans.value, schedule: fixedSchedule.value })
  } catch (err) { fixedSchedule.value = previous; planError.value = '体力规划保存失败：' + err.message; return false }
}
function generateAndSaveSchedule() {
  // Never replace an existing schedule, including a recovered draft.
  if (scheduleLocked.value || fixedSchedule.value || cloudSnapshot.value?.schedule || firstScheduleSaveReason.value) return
  try {
    fixedSchedule.value = createFixedSchedule(liveScheduleContext.value, manualPlans.value)
    plannerStartDate.value = fixedSchedule.value.startDate
    if (!persistPlannerSnapshot(false) && !scheduleState.value.pending) fixedSchedule.value = null
  } catch (err) { planError.value = '日程生成失败：' + err.message }
}
async function changePlanLifecycle(action) {
  syncPlannerClock()
  if (cloudBlocked.value || schedulePending.value || (action === 'pause' && !canPausePlan.value) ||
      (action === 'start' && (!scheduledPlan.value || firstScheduleSaveReason.value)) ||
      (action === 'resume' && (!pausedPlan.value || !estimateReady.value || targetBusyIds.value.size))) return
  const day = plannerToday.value, session = workspaceSession.value, id = activePlan.value.id
  const stillHere = () => workspaceSession.value === session && activePlan.value?.id === id
  try {
    planError.value = ''
    const schedule = action !== 'pause' ? createFixedSchedule(liveScheduleContext.value, manualPlans.value, fixedSchedule.value) : null
    if (action === 'start' && schedule.result.status === 'invalid') throw new Error('当前推荐暂不可用，请检查每日安排与规划条件')
    const saved = await transitionPlan(action, day, schedule ? {
      timezone: scheduleTimezone.value, strategy: strategy.value, agentOrder: orderedRosterIds.value,
      preferences: plannerPreferences.value, manualPlans: manualPlans.value, schedule
    } : null)
    if (!saved || !stillHere()) return
    if (action !== 'pause') {
      selectedDate.value = plannerDates.value.includes(day) ? day : plannerDates.value[0] || day
      if (viewMode.value === 'edit') viewMode.value = 'display'
    }
    planNotice.value = ''
  } catch (err) {
    if (stillHere()) planError.value = err.code === 'planner_business_date_changed' ? '已跨过北京时间 05:00，请刷新库存后重试' : err.message
  }
}
function downloadPending(kind) {
  const value = kind === 'workspace' ? workspaceState.value.pending : scheduleState.value.pending
  if (!value) return
  downloadJson(value, 'planner-' + kind + '-' + props.accountId + '.json')
}
function beforeLeave(event) {
  if (inlineChanged.value || workspacePending.value || schedulePending.value || lifecycleBusy.value || migrationBusy.value) { event.preventDefault(); event.returnValue = '' }
}
function updateSavedSchedule() {
  if (scheduleLocked.value || cloudBlocked.value || schedulePending.value || loading.value || targetLoading.value || error.value) return
  const previous = fixedSchedule.value
  fixedSchedule.value = createFixedSchedule(liveScheduleContext.value, manualPlans.value, previous)
  plannerStartDate.value = fixedSchedule.value.startDate
  if (persistPlannerSnapshot(false)) {
    selectedDate.value = plannerToday.value
    planNotice.value = '已按当前库存更新今天及之后的日程，过去的安排已保留'
  } else { fixedSchedule.value = previous; plannerStartDate.value = previous?.startDate || plannerToday.value }
}
function resetSavedSchedule() {
  if (scheduleLocked.value || cloudBlocked.value || schedulePending.value || loading.value || targetLoading.value || error.value) return
  const previous = fixedSchedule.value, previousPlans = manualPlans.value, previousStart = plannerStartDate.value
  try {
    const next = resetFixedSchedule(liveScheduleContext.value, previousPlans, previous)
    fixedSchedule.value = next.schedule; manualPlans.value = next.manualPlans
    plannerStartDate.value = next.schedule.startDate
    if (!persistPlannerSnapshot(false)) { fixedSchedule.value = previous; manualPlans.value = previousPlans; plannerStartDate.value = previousStart; return }
    selectedDate.value = plannerToday.value; closeScheduleAction()
    planError.value = ''; planNotice.value = '已从今天按当前库存和清单重新规划，此前阶段不再展示'
  } catch (err) { fixedSchedule.value = previous; manualPlans.value = previousPlans; plannerStartDate.value = previousStart; planError.value = '重设失败：' + err.message }
}
async function setPlannerStep(step, validate = true) {
  if ((step !== 'daily' && !plannerSteps.some(item => item.id === step)) || (scheduleLocked.value && step !== 'conditions')) return
  if (validate && plannerStep.value === 'conditions' && step === 'comparison') {
    const invalid = [...(plannerConditionsRef.value?.querySelectorAll('.goal-conditions input, .reserve-details input') || [])].find(input => !input.matches(':disabled') && !input.checkValidity())
    if (invalid) { await nextTick(); invalid.reportValidity(); return }
  }
  closeGoalDatePicker(false)
  closeSpendMenu(false); addMenu.value = ''
  plannerStep.value = step
  await nextTick()
  // 手机端清单在条件区上方，聚焦条件区会触发弹窗自动滚过清单。
  const panel = { conditions: isPhone.value ? overlayBody : plannerConditionsRef, comparison: plannerComparisonRef, daily: plannerDailyRef }[step]
  panel.value?.focus({ preventScroll: true })
  if (overlayBody.value) overlayBody.value.scrollTop = 0
}
function openEditOverlay(step = 'conditions') {
  if (step !== 'conditions' && scheduleLocked.value) return
  if (step === 'daily' && !inlineDraft.value) return
  viewMode.value = 'edit'
  setPlannerStep(step, false)
}
async function confirmDiscardDay() {
  const draft = inlineDraft.value
  const choice = await dialog.choose({
    title: '放弃这天的修改？', message: '将放弃当天所有未保存的修改，包括进入弹窗前的调整。',
    choices: [
      { value: 'edit', label: '继续编辑', tone: 'primary' },
      { value: 'discard', label: '放弃修改', tone: 'planner-discard' },
    ],
  })
  return choice.value === 'discard' && draft === inlineDraft.value && !overlayBusy.value
}
async function requestOverlayClose() {
  if (overlayBusy.value) return
  if (plannerStep.value === 'daily' && inlineChanged.value && !awaitingInlineSave.value) {
    if (!(await confirmDiscardDay())) return
    cancelInlineEdit(false)
  }
  closeEditOverlay()
}
function closeEditOverlay() {
  viewMode.value = 'display'
  dailySettingsOrigin.value = null
  closeSpendMenu(false)
  addMenu.value = ''
}
function openInlineFromStrategy() {
  closeEditOverlay()
  plannerView.value = 'today'
  if (reviewingHistory.value) selectedDate.value = plannerDates.value.find(date => date >= plannerToday.value) || selectedDate.value
  beginInlineEdit()
  nextTick(() => dayPlanRef.value?.focus({ preventScroll: true }))
}
function adoptDeadlineAlternative(outcome) {
  if (scheduleLocked.value || scheduleActionBlocked.value || inlineChanged.value || !goalMode.value) return
  const previous = fixedSchedule.value, previousPlans = manualPlans.value
  try {
    const next = applyDeadlineAlternative(previous, outcome, exactPlannerInput.value)
    fixedSchedule.value = next.schedule; manualPlans.value = next.manualPlans
    if (!persistPlannerSnapshot(false)) { fixedSchedule.value = previous; manualPlans.value = previousPlans; return }
    plannerStartDate.value = next.schedule.startDate; selectedDate.value = plannerToday.value
    goalMode.value = false
    closeEditOverlay(); plannerView.value = 'today'
    planNotice.value = '已采用补足日程，请按每日安排准备额外体力并调整派遣与购买'
  } catch (err) { fixedSchedule.value = previous; manualPlans.value = previousPlans; planError.value = err.message }
}
function adoptExactPlan(outcome) {
  if (scheduleLocked.value) return
  if (cloudBlocked.value || schedulePending.value || inlineChanged.value || loading.value || targetLoading.value || error.value || reviewingHistory.value || scheduleDifferences.value.goalsChanged) return
  const previous = fixedSchedule.value, previousPlans = manualPlans.value, previousPreferences = plannerPreferences.value
  try {
    const base = previous || createFixedSchedule(liveScheduleContext.value, previousPlans)
    const next = applyExactComparisonResult(base, selectedDate.value, outcome, exactPlannerInput.value, previousPlans)
    fixedSchedule.value = next.schedule; manualPlans.value = next.manualPlans; plannerPreferences.value = next.preferences
    if (!persistPlannerSnapshot(false)) { fixedSchedule.value = previous; manualPlans.value = previousPlans; plannerPreferences.value = previousPreferences; return }
    closeEditOverlay(); plannerView.value = 'today'
    planError.value = ''; planNotice.value = outcome.status === 'optimal' ? '已采用全局最优方案，并保留此前日期与未来手工安排' : '已采用当前可行方案，尚未证明全局最优'
  } catch (err) { fixedSchedule.value = previous; manualPlans.value = previousPlans; plannerPreferences.value = previousPreferences; planError.value = '方案采用失败：' + err.message }
}
function setStrategy(value) { if (pausedPlan.value || scheduleActionBlocked.value) return; strategy.value = value; persistPlannerSnapshot() }
function moveRosterMember(id, delta) {
  if (cloudBlocked.value || schedulePending.value) return
  const ids = [...orderedRosterIds.value]
  const from = ids.indexOf(id), to = from + delta
  if (from < 0 || to < 0 || to >= ids.length) return
  ids.splice(from, 1)
  ids.splice(to, 0, id)
  plannerOrder.value = ids
  persistPlannerSnapshot()
}
let rosterSortable, rosterDrag, rosterDragCancelled = false
const rosterDragBlocked = computed(() => cloudBlocked.value || schedulePending.value)
const rosterDragContext = computed(() => JSON.stringify([props.accountId, activePlan.value?.id, viewMode.value, plannerStep.value, orderedRosterIds.value]))
const rosterMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)')
function updateRosterMotion() { rosterSortable?.option('animation', rosterMotion?.matches ? 0 : 160) }
function cancelRosterDrag() {
  if (!rosterDrag) return
  rosterDragCancelled = true
  document.dispatchEvent(new Event('mouseup', { bubbles: true }))
}
function onRosterDragKeydown(event) {
  if (event.key !== 'Escape' || !rosterDrag) return
  event.preventDefault()
  cancelRosterDrag()
}
function finishRosterDrag(event) {
  if (!rosterDrag) return
  const before = rosterDrag
  // 先还原 Sortable 移动的节点，再交给 Vue 按新顺序更新，保留卡片与输入的对应关系。
  if (before.item.parentNode === rosterSortable.el) rosterSortable.el.insertBefore(before.item, before.next?.parentNode === rosterSortable.el ? before.next : null)
  rosterDrag = null
  document.removeEventListener('keydown', onRosterDragKeydown)
  if (event.newDraggableIndex !== event.oldDraggableIndex && !rosterDragCancelled && !/cancel$/.test(event.originalEvent?.type || '') && !rosterDragBlocked.value && before.context === rosterDragContext.value) {
    moveRosterMember(before.item.dataset.rosterId, event.newDraggableIndex - event.oldDraggableIndex)
  }
  rosterDragCancelled = false
}
watch(rosterList, element => {
  cancelRosterDrag()
  rosterSortable?.destroy()
  rosterSortable = element ? new Sortable(element, {
    draggable: '[data-roster-id]', handle: '.drag-handle, .operator-avatar, .edit-roster-name',
    filter: 'button, input, select, textarea, a', preventOnFilter: false,
    disabled: rosterDragBlocked.value, forceFallback: true, supportPointer: false,
    delay: 200, delayOnTouchOnly: true, touchStartThreshold: 5, fallbackTolerance: 4,
    animation: rosterMotion?.matches ? 0 : 160,
    ghostClass: 'roster-drag-gap', chosenClass: 'roster-drag-chosen', fallbackClass: 'roster-drag-floating',
    scroll: true, forceAutoScrollFallback: true, scrollSensitivity: 60, scrollSpeed: 12,
    onStart(event) {
      rosterDrag = { item: event.item, next: event.item.nextSibling, context: rosterDragContext.value }
      document.addEventListener('keydown', onRosterDragKeydown)
    },
    onMove: () => !rosterDragBlocked.value,
    onEnd: finishRosterDrag,
  }) : null
}, { flush: 'post' })
watch([rosterDragBlocked, rosterDragContext], () => {
  cancelRosterDrag()
  rosterSortable?.option('disabled', rosterDragBlocked.value)
}, { flush: 'sync' })
rosterMotion?.addEventListener?.('change', updateRosterMotion)
onBeforeUnmount(() => {
  cancelRosterDrag()
  rosterSortable?.destroy()
  document.removeEventListener('keydown', onRosterDragKeydown)
  rosterMotion?.removeEventListener?.('change', updateRosterMotion)
})
async function selectDate(date) {
  if (date === selectedDate.value || (fixedSchedule.value?.context.displayStartDate && date < fixedSchedule.value.context.displayStartDate)) return
  if (!(await leaveInlineDraft())) return
  selectedDate.value = date
  closeSpendMenu(false)
  addMenu.value = ''
}
function ensureManualPlan() {
  const next = clonePlannerValue(manualPlans.value)
  const plan = normalizePlannerPlan(clonePlannerValue(inlineDraft.value || currentDay.value.planned), routineForDate(plannerPreferences.value, selectedDate.value))
  next[selectedDate.value] = plan
  return { next, plan }
}
function commitManualPlan(next, restoredId = null, saveDraft = false) {
  if (scheduleLocked.value || cloudBlocked.value || schedulePending.value || reviewingHistory.value) return false
  if (loading.value || targetLoading.value || error.value) return false
  const previousDay = currentDay.value
  if (!saveDraft) {
    const previousPlan = inlineDraft.value || previousDay.planned
    for (const rule of customRules.value) {
      if (rule.id === restoredId) continue
      const before = previousPlan.spends.find(item => item.id === rule.id)
      const after = next[selectedDate.value].spends.find(item => item.id === rule.id)
      if (JSON.stringify(before) !== JSON.stringify(after)) markCustomSpendOverride(next[selectedDate.value], customRules.value, rule.id)
    }
  }
  if (inlineDraft.value && !saveDraft) {
    inlineSaveError.value = ''
    inlineDraft.value = next[selectedDate.value]
    restoringRecommendation.value = false
    return true
  }
  spendFeedback.value = ''
  const previousPlans = manualPlans.value
  const previousSchedule = fixedSchedule.value
  manualPlans.value = next
  try {
    if (!fixedSchedule.value) fixedSchedule.value = createFixedSchedule(liveScheduleContext.value, previousPlans)
    fixedSchedule.value = updateFixedSchedulePlan(fixedSchedule.value, selectedDate.value, next[selectedDate.value], previousDay)
    if (!persistPlannerSnapshot(false)) { manualPlans.value = previousPlans; fixedSchedule.value = previousSchedule; return false }
    planError.value = ''
    return true
  } catch (err) {
    manualPlans.value = previousPlans; fixedSchedule.value = previousSchedule
    planError.value = '体力规划保存失败：' + err.message
    return false
  }
}
function setLedgerValue(kind, index, value) {
  const { next, plan } = ensureManualPlan()
  plan[kind][index].value = value
  commitManualPlan(next)
}
function updateCustomName(kind, index, event) { const { next, plan } = ensureManualPlan(); const value = String(event.target.value || '').trim().slice(0, 32) || (kind === 'gains' ? '自定义来源' : '自定义支出'); plan[kind][index].name = value; plan[kind][index].label = value; commitManualPlan(next) }
function updateSpendCost(index, event) { const { next, plan } = ensureManualPlan(); plan.spends[index].costPer = Math.max(0, Number(event.target.value) || 0); commitManualPlan(next) }
function removePlanRow(kind, index) { const { next, plan } = ensureManualPlan(); plan[kind].splice(index, 1); commitManualPlan(next) }
function toggleAddMenu(kind) {
  if (addMenu.value === kind) { if (kind === 'spend') closeSpendMenu(); else addMenu.value = ''; return }
  if (kind === 'gain') closeSpendMenu(false)
  addMenu.value = kind
  if (kind === 'spend') { spendAddError.value = ''; spendFeedback.value = ''; focusSpendMenu() }
  else nextTick(() => revealAddPanel(gainPanelRef.value))
}
function revealAddPanel(panel) {
  panel?.scrollIntoView?.({ block: 'nearest', behavior: rosterMotion?.matches ? 'instant' : 'smooth' })
}
function closeGainMenu() {
  addMenu.value = ''
  strategyPanel.value?.querySelector('.add-wrap .add-button')?.focus({ preventScroll: true })
}
function addGain(channelId) { const { next, plan } = ensureManualPlan(); const existing = plan.gains.find(gain => gain.id === channelId && !gain.custom); if (existing) existing.value += createGain(channelId).value; else plan.gains.push(createGain(channelId)); commitManualPlan(next); closeGainMenu() }
async function recalculateFromCurrentDay() {
  if (scheduleDifferences.value.goalsChanged || !pendingRecalculation.value || cloudBlocked.value || schedulePending.value || loading.value || targetLoading.value || error.value || reviewingHistory.value) return
  const previousSchedule = fixedSchedule.value, previousPlans = manualPlans.value
  try {
    const next = recalculateFixedScheduleFrom(previousSchedule, selectedDate.value, previousPlans, liveScheduleContext.value)
    fixedSchedule.value = next.schedule; manualPlans.value = next.manualPlans
    if (!persistPlannerSnapshot(false)) { fixedSchedule.value = previousSchedule; manualPlans.value = previousPlans; return }
    planError.value = ''
    planNotice.value = `已重新计算 ${formatLongDate(selectedDate.value)} 及之后的日程，原有体力来源与未来手工安排已保留`
    await nextTick()
    plannerWorkspaceRef.value?.focus({ preventScroll: true })
  } catch (err) {
    fixedSchedule.value = previousSchedule; manualPlans.value = previousPlans
    planError.value = '重新计算失败：' + err.message
  }
}
function spendChannelName(spend) { const group = trainingGroupForSpend(spend); return group ? group.name + '历练' : spend.label }
function spendStageName(spend) {
  if (DISPATCH_LOCATIONS.includes(spend.id)) return formatStamina(spend.costPer) + ' 体力/次'
  const group = trainingGroupForSpend(spend)
  return group ? (group.id === 'experience' ? group.stages.find(stage => stage.level === spend.stageLevel)?.name || '' : spend.stageLevel + ' 层') : ''
}
function focusSpendMenu() {
  nextTick(() => {
    const panel = spendPanelRef.value
    const selector = spendDraft.value ? 'input:not(:disabled)' : pendingTrainingGroup.value ? '.spend-stage-grid button:not(:disabled)' : '.spend-channel-grid button:not(:disabled)'
    const target = panel?.querySelector(selector) || panel?.querySelector('button:not(:disabled)')
    target?.focus({ preventScroll: true })
    revealAddPanel(panel)
  })
}
function closeSpendMenu(restoreFocus = true) {
  if (addMenu.value === 'spend') addMenu.value = ''
  // 已入队但未确认的选择只由云端恢复结果清理，关闭不会再次提交。
  if (!pendingSpendAddition.value) { pendingSpendChannel.value = ''; selectedSpendStage.value = null; spendDraft.value = null; spendAddError.value = '' }
  if (restoreFocus) nextTick(() => spendAddRef.value?.focus())
}
function backToSpendChannels() {
  if (pendingSpendAddition.value) { closeSpendMenu(); return }
  pendingSpendChannel.value = ''; selectedSpendStage.value = null; spendDraft.value = null; spendAddError.value = ''; focusSpendMenu()
}
function focusScheduleRecovery() { closeEditOverlay(); nextTick(() => document.getElementById('planner-cloud-recovery-schedule')?.focus()) }
function finishSpendAddition(next, spend, merged = false) {
  if (inlineDraft.value && !spendBlockedReason.value) {
    commitManualPlan(next)
    closeSpendMenu()
    spendFeedback.value = '已加入当天草稿，返回当天后可保存。'
    return
  }
  if (pendingSpendAddition.value || spendBlockedReason.value) { spendAddError.value = spendBlockedReason.value || '本次添加尚未确认，请先恢复保存。'; return }
  spendAddError.value = ''
  const addition = { date: selectedDate.value, spend: clonePlannerValue(spend), merged }
  if (!commitManualPlan(next)) {
    // 本机草稿写入失败也可能留下待恢复请求，必须等待原请求恢复，不能再加一次。
    if (scheduleState.value.pending?.manualPlans?.[addition.date]?.spends.some(item => item.id === spend.id && item.value === spend.value)) pendingSpendAddition.value = addition
    spendAddError.value = planError.value || spendBlockedReason.value || '未能保存本次添加，请保留当前输入，稍后重试。'; return
  }
  pendingSpendAddition.value = addition
  highlightedSpendId.value = spend.id
  spendFeedback.value = ''
}
function addSpend(channelId) {
  if (pendingSpendAddition.value || spendBlockedReason.value) { spendAddError.value = spendBlockedReason.value || '请先恢复本次保存。'; return }
  spendAddError.value = ''
  if (trainingGroupForSpend({ id: channelId })) { pendingSpendChannel.value = channelId; selectedSpendStage.value = null; focusSpendMenu(); return }
  if (channelId === 'custom') { pendingSpendChannel.value = channelId; spendDraft.value = createSpend('custom'); focusSpendMenu(); return }
  if (!SPEND_CHANNELS.some(channel => channel.id === channelId)) { spendAddError.value = '支出渠道不可用，请重新选择。'; return }
  const { next, plan } = ensureManualPlan()
  const existing = plan.spends.find(spend => spend.id === channelId && !spend.custom)
  const spend = existing || createSpend(channelId, {}, routineForDate(plannerPreferences.value, selectedDate.value))
  if (existing) existing.value += 1
  else plan.spends.push(spend)
  finishSpendAddition(next, spend, Boolean(existing))
}
function addTrainingSpend(stageLevel) {
  const group = pendingTrainingGroup.value
  if (!group || !addTrainingStages.value.some(stage => stage.level === stageLevel)) { spendAddError.value = '请选择目前能刷的历练层数。'; return }
  const { next, plan } = ensureManualPlan()
  const existing = plan.spends.find(spend => trainingGroupForSpend(spend)?.id === group.id && spend.stageLevel === stageLevel)
  const spend = existing || { ...createSpend(pendingSpendChannel.value, { stageLevel }), id: 'training-' + group.id + '-' + stageLevel }
  if (existing) existing.value += 1
  else plan.spends.push(spend)
  finishSpendAddition(next, spend, Boolean(existing))
}
function draftNumber(event) { return event.target.value === '' ? NaN : Number(event.target.value) }
function addCustomSpend() {
  const draft = spendDraft.value
  if (!draft) return
  const name = draft.name.trim()
  if (!name || !Number.isFinite(draft.costPer) || draft.costPer < 0 || !Number.isSafeInteger(draft.value) || draft.value < 0 || Object.values(draft.yield).some(value => !Number.isFinite(value) || value < 0)) {
    spendAddError.value = '请填写名称；体力和材料产出须为非负数，次数须为非负整数。'; return
  }
  const spend = createSpend('custom', { ...draft, name, label: name })
  const { next, plan } = ensureManualPlan()
  plan.spends.push(spend)
  finishSpendAddition(next, spend)
}
watch(() => [schedulePending.value, scheduleState.value.error, cloudSnapshot.value], () => {
  const addition = pendingSpendAddition.value
  if (!addition || schedulePending.value || scheduleState.value.error) return
  const saved = cloudSnapshot.value?.manualPlans?.[addition.date]?.spends.find(spend => spend.id === addition.spend.id)
  const confirmed = saved?.value === addition.spend.value
  pendingSpendAddition.value = null
  if (!confirmed) { highlightedSpendId.value = ''; spendAddError.value = ''; spendFeedback.value = '已读取云端，本次添加未保留；可重新选择并添加。'; return }
  spendFeedback.value = `${addition.merged ? '已更新' : '已添加'}${spendChannelName(saved)}${spendStageName(saved) ? ' · ' + spendStageName(saved) : ''}，共 ${saved.value} 次，已保存到云端。`
  highlightedSpendId.value = saved.id
  clearTimeout(spendHighlightTimer)
  spendHighlightTimer = setTimeout(() => { highlightedSpendId.value = '' }, 2400)
  closeSpendMenu(addMenu.value === 'spend')
}, { flush: 'post' })
watch([() => props.accountId, () => props.isLoggedIn, () => workspace.value.activePlanId, selectedDate], () => {
  pendingSpendAddition.value = null
  closeSpendMenu(false)
  addMenu.value = ''; spendFeedback.value = ''; highlightedSpendId.value = ''
  clearTimeout(spendHighlightTimer)
})
onBeforeUnmount(() => clearTimeout(spendHighlightTimer))
function updateSpendYield(index, id, event) { const { next, plan } = ensureManualPlan(); plan.spends[index].yield = { ...plan.spends[index].yield, [id]: Math.max(0, Number(event.target.value) || 0) }; commitManualPlan(next) }
function addSpendYield(index, id) { if (!id) return; const { next, plan } = ensureManualPlan(); plan.spends[index].yield = { ...plan.spends[index].yield, [id]: 1 }; commitManualPlan(next) }
function removeSpendYield(index, id) { const { next, plan } = ensureManualPlan(); delete plan.spends[index].yield[id]; commitManualPlan(next) }
function restoreCurrentDay() {
  if (cloudBlocked.value || loading.value || targetLoading.value || error.value || reviewingHistory.value) return
  const previous = fixedSchedule.value, previousPlans = manualPlans.value
  try {
    if (previous) {
      const restored = restoreFixedScheduleDay(previous, selectedDate.value, previousPlans, currentDay.value)
      if (restored.schedule === previous) return false
      fixedSchedule.value = restored.schedule
      manualPlans.value = restored.manualPlans
    } else {
      const nextPlans = { ...previousPlans }
      delete nextPlans[selectedDate.value]
      manualPlans.value = nextPlans
    }
    if (persistPlannerSnapshot(false)) return true
    fixedSchedule.value = previous; manualPlans.value = previousPlans
    return false
  } catch (err) {
    fixedSchedule.value = previous; manualPlans.value = previousPlans
    planError.value = '恢复当日方案失败：' + err.message
  }
}
function clearFutureManualPlans() {
  const removed = futureManualCount.value
  if (!removed || inlineChanged.value || schedulePending.value) return
  const previous = manualPlans.value
  manualPlans.value = Object.fromEntries(Object.entries(previous).filter(([date]) => date <= selectedDate.value))
  if (!persistPlannerSnapshot()) { manualPlans.value = previous; return }
  planNotice.value = `已清除后续 ${removed} 个固定日，推荐会自动重算`
}
function toggleSettings() { openEditOverlay('conditions') }
async function leaveInlineDraft() {
  if (inlineChanged.value && !(await confirmDiscardDay())) return false
  if (inlineDraft.value) cancelInlineEdit(false)
  return true
}
async function setPlannerView(view) {
  if (view !== plannerView.value && await leaveInlineDraft()) plannerView.value = view
}
function normalizedTargetItem(item) { return { huaji: item.huaji || null, level: item.level == null ? null : Number(item.level), elite: item.elite == null ? null : Number(item.elite), starLevel: (item.star_level != null ? item.star_level : item.starLevel) == null ? null : Number(item.star_level != null ? item.star_level : item.starLevel), revision: Number(item.revision) || 0 } }
function targetStorageKey() { return 'yuanhub:operator-targets:' + props.accountId }
function targetMigrationKey() { return 'yuanhub:operator-targets-migrated:v1:' + props.accountId }
function readLocalTargets() { if (typeof localStorage === 'undefined' || !props.accountId) return {}; try { const parsed = JSON.parse(localStorage.getItem(targetStorageKey()) || '{}'); return parsed && typeof parsed === 'object' ? parsed : {} } catch (_) { return {} } }
function cacheTargets() { if (typeof localStorage !== 'undefined' && props.accountId) try { localStorage.setItem(targetStorageKey(), JSON.stringify(targets.value)) } catch (_) {} }
function targetErrorMessage(err, fallback) { if (err?.code === 'growth_target_revision_conflict') return '养成目标已在其他页面更新，已重新同步'; if (err?.code === 'invalid_growth_target') return '目标数值或组合不符合要求'; return err?.message || fallback }
function applyTargetItem(id, item) { if (id && item) targets.value = { ...targets.value, [id]: normalizedTargetItem(item) } }
async function migrateLocalTargets(targetAccount, remoteIds) { if (typeof localStorage === 'undefined' || localStorage.getItem(targetMigrationKey()) === 'done') return; const local = readLocalTargets(); for (const id of Object.keys(local).filter(item => !remoteIds.has(item))) { const saved = local[id] || {}; const body = { expected_revision: 0 }; if (saved.level != null) body.level = Number(saved.level); if (saved.elite != null) body.elite = Number(saved.elite); if (saved.huaji || saved.starLevel != null || saved.star_level != null) { const row = { ...props.catalogEntries.find(entry => entry.id === id), ...currentMap.value[id] }; body.huaji = normalizeGrowthTarget(row, { ...saved, starLevel: saved.starLevel ?? saved.star_level }).huaji }; if (Object.keys(body).length === 1) continue; const item = await putOperatorGrowthTarget({ accountId: targetAccount, operatorId: id, target: body }); if (props.accountId !== targetAccount) return; applyTargetItem(id, item) } localStorage.setItem(targetMigrationKey(), 'done') }
let targetLoadedAccount = ''
async function loadTargets() {
  if (targetLoadedAccount === props.accountId && targetBusyIds.value.size) return
  const account = props.accountId
  const sequence = ++targetLoadSeq
  if (!props.isLoggedIn || targetLoadedAccount !== account) {
    closeStarTarget()
    targets.value = {}
    targetBusyIds.value = new Set()
  }
  if (!props.isLoggedIn || !account) { targetLoadedAccount = ''; targetLoading.value = false; return }
  targetLoading.value = targetLoadedAccount !== account
  try {
    const data = await getOperatorGrowthTargets(account)
    if (sequence !== targetLoadSeq || props.accountId !== account) return
    const mapped = {}
    const remoteIds = new Set()
    for (const item of Array.isArray(data?.items) ? data.items : []) {
      const id = item?.operator_id || item?.operatorId
      if (id) { remoteIds.add(id); mapped[id] = normalizedTargetItem(item) }
    }
    targets.value = mapped
    await migrateLocalTargets(account, remoteIds)
    if (sequence !== targetLoadSeq || props.accountId !== account) return
    targetLoadedAccount = account
    targetError.value = ''
    cacheTargets()
  } catch (err) {
    if (sequence !== targetLoadSeq || props.accountId !== account) return
    targets.value = readLocalTargets()
    targetError.value = targetErrorMessage(err, '养成目标同步失败，当前显示本地缓存')
  } finally {
    if (sequence === targetLoadSeq && props.accountId === account) targetLoading.value = false
  }
}
function resetTargetInput(row, field, event) { event.target.value = targetFor(planRows.value.find(item => item.id === row.id) || row)[field] }
async function setTarget(row, field, event) {
  const id = row?.id, account = props.accountId, sequence = targetLoadSeq
  if (!id || cloudBlocked.value || schedulePending.value || targetLoading.value || targetBusyIds.value.has(id)) return false
  const current = currentMap.value[id] || {}, target = { ...targetFor(row) }
  const raw = event?.target ? event.target.value : event
  if (event?.target?.validity?.badInput || raw === '') { if (event?.target) resetTargetInput(row, field, event); return false }
  const max = field === 'level' ? 100 : field === 'elite' ? 17 : isMovieOperator(row) ? 5 : operatorHuajiMax(row)
  target[field] = field === 'huaji' ? normalizeGrowthTarget({ ...row, ...current }, { ...target, huaji: raw }).huaji : Math.min(max, Math.max(Number(current[field]) || 0, Math.trunc(Number(raw)) || 0))
  if (field === 'huaji') { target.starLevel = target.huaji.stage; target.awakened = target.huaji.awakened }
  const eliteLimit = getMaxEliteForLevel(target.level)
  if (field === 'elite' || field === 'level') target.elite = Math.max(Number(current.elite) || 0, Math.min(target.elite, eliteLimit))
  if (field === 'starLevel') target.huaji = { owned: target.starLevel > 0, stage: isMovieOperator(row) && target.starLevel > 0 ? 6 * (target.starLevel - 1) + 1 : target.starLevel, awakened: target.huaji?.awakened ?? null }
  if (JSON.stringify(target[field]) === JSON.stringify(targetFor(row)[field])) { if (event?.target) resetTargetInput(row, field, event); return true }
  if (activePlan.value.source === 'custom') {
    const next = workspaceCopy(); next.plans.find(plan => plan.id === activePlan.value.id).targets[id] = target
    const saved = await commitWorkspace(next, (row.name || id) + '的目标已保存到云端')
    if (event?.target && props.accountId === account) { await nextTick(); resetTargetInput(row, field, event) }
    return saved
  }
  const previous = targets.value[id]
  targets.value = { ...targets.value, [id]: target }
  targetBusyIds.value = new Set(targetBusyIds.value).add(id); targetError.value = ''
  try {
    const body = { expected_revision: Number(previous?.revision) || 0 }
    if (field === 'starLevel' || field === 'huaji') body.huaji = { ...target.huaji }
    else body[field] = target[field]
    if (field === 'level' && target.elite !== previous?.elite) body.elite = target.elite
    const item = await putOperatorGrowthTarget({ accountId: account, operatorId: id, target: body })
    if (props.accountId !== account || sequence !== targetLoadSeq) return false
    applyTargetItem(id, item); cacheTargets(); targetNotice.value = (row.name || id) + '的养成目标已同步'
    if (targetNoticeTimer) clearTimeout(targetNoticeTimer)
    targetNoticeTimer = setTimeout(() => { targetNotice.value = '' }, 1800)
    return true
  } catch (err) {
    if (props.accountId !== account || sequence !== targetLoadSeq) return false
    targets.value = { ...targets.value, [id]: previous || defaultTarget() }
    targetError.value = err.message || '养成目标保存失败'
    if (err.status === 409) {
      try {
        const data = await getOperatorGrowthTargets(account)
        if (props.accountId !== account || sequence !== targetLoadSeq) return false
        const latest = (data.items || []).find(item => (item.operator_id || item.operatorId) === id)
        applyTargetItem(id, latest || defaultTarget()); cacheTargets()
        targetError.value = '养成目标已在其他页面更新，已读取云端目标，请核对后重新修改'
      } catch (_) { targetError.value = '养成目标存在冲突，重新同步失败，请刷新后重试' }
    }
    return false
  } finally {
    if (props.accountId === account && sequence === targetLoadSeq) {
      const next = new Set(targetBusyIds.value); next.delete(id); targetBusyIds.value = next
      if (event?.target) { await nextTick(); resetTargetInput(row, field, event) }
    }
  }
}

function flattenCurrent(data) { const result = {}; const rows = Array.isArray(data) ? data : data ? [data] : []; rows.forEach(row => Object.entries(row?.entries || {}).forEach(([id, value]) => { result[id] = Number(value?.count != null ? value.count : value) || 0 })); return result }
async function readPlannerStock(account) {
  const rows = await getCurrent({ accountId: account, entityType: 'item' }, { fresh: true })
  if (!Array.isArray(rows) || rows.some(row =>
    row?.account_id !== account || row.entity_type !== 'item' || !row.entries || typeof row.entries !== 'object' ||
    Array.isArray(row.entries) || Object.values(row.entries).some(entry => !Number.isSafeInteger(entry?.count) || entry.count < 0)
  )) throw new Error('当前账号的库存响应不完整，请重新读取')
  return flattenCurrent(rows)
}
async function loadInventory() {
  if (!props.isLoggedIn || !props.accountId) {
    inventoryLoadSeq += 1
    inventoryReady.value = false
    currentItems.value = {}
    currentAgents.value = {}
    heartHistory.value = {}
    heartHistoryReady.value = false
    heartHistoryError.value = false
    loading.value = false
    error.value = ''
    return
  }
  const account = props.accountId
  const sequence = ++inventoryLoadSeq
  const today = plannerDateInZone(BUSINESS_TIMEZONE, new Date(), BUSINESS_DAY_START_HOUR)
  plannerToday.value = today
  if (!fixedSchedule.value && plannerStartDate.value !== today) { plannerStartDate.value = today; selectedDate.value = today }
  loading.value = true
  error.value = ''
  heartHistoryReady.value = false
  heartHistoryError.value = false
  const results = await Promise.allSettled([
    Promise.all([readPlannerStock(account), getCurrent({ accountId: account, entityType: 'agent' })]),
    loadRecentHeartHistory(account, today)
  ])
  if (sequence !== inventoryLoadSeq || props.accountId !== account) return
  if (results[0].status === 'rejected') {
    error.value = results[0].reason?.message || '当前库存加载失败'
  } else {
    currentItems.value = results[0].value[0]
    inventoryReady.value = true
    currentAgents.value = flattenCurrent(results[0].value[1])
  }
  if (results[1].status === 'fulfilled') {
    heartHistory.value = results[1].value
    heartHistoryReady.value = true
  } else {
    heartHistory.value = {}
    heartHistoryError.value = true
  }
  loading.value = false
}
function scheduleInventoryRefresh(message) { const eventAccount = message?.data?.account_id || message?.data?.accountId; if (eventAccount && eventAccount !== props.accountId) return; if (inventoryEventRefreshTimer != null) return; inventoryEventRefreshTimer = setTimeout(() => { inventoryEventRefreshTimer = null; loadInventory() }, 180) }
defineExpose({ refreshInventory: scheduleInventoryRefresh, inventoryRecordUnavailableReason, showToday, beforeAccountSwitch })
async function beforeAccountSwitch() {
  if (lifecycleBusy.value || migrationBusy.value || workspaceState.value.saving || scheduleState.value.saving) return false
  if (reserveTab.value && !(await reserveTab.value.beforeAccountSwitch())) return false
  return !inlineChanged.value || confirmDiscardDay()
}
onBeforeRouteLeave(async () => !inlineChanged.value || confirmDiscardDay())
function syncPlannerClock() {
  const today = plannerDateInZone(BUSINESS_TIMEZONE, new Date(), BUSINESS_DAY_START_HOUR)
  if (plannerToday.value === today) return
  plannerToday.value = today
  if (!fixedSchedule.value) { plannerStartDate.value = today; selectedDate.value = today }
}
function refreshSnapshot() { syncPlannerClock(); emit('refresh-operators'); refreshCloud(); loadInventory() }
function scheduleTargetRefresh() {
  if (targetEventRefreshTimer != null) return
  targetEventRefreshTimer = setTimeout(() => {
    targetEventRefreshTimer = null
    if (targetBusyIds.value.size) scheduleTargetRefresh()
    else loadTargets()
  }, 180)
}
function handleInventoryEvent(message) {
  if (!message) return
  const account = message.data?.account_id || message.data?.accountId
  if (account && account !== props.accountId) return
  if (message.event === 'account_stream_open' && !message.data?.reconnected) return
  if (['operator_training_workspace', 'operator_stamina_schedule', 'account_stream_open'].includes(message.event)) refreshCloud()
  if (['operator_growth_target', 'account_stream_open'].includes(message.event)) scheduleTargetRefresh()
  if (['inventory_import', 'account_stream_open', 'operator_scan_import', 'operator-upgrade', 'operator-upgrade-undone'].includes(message.event)) scheduleInventoryRefresh(message)
}

watch(() => [props.accountId, props.isLoggedIn], () => { targetError.value = ''; inventoryReady.value = false; currentItems.value = {}; currentAgents.value = {}; closeStarTarget(); undoWorkspace.value = null; planError.value = ''; planNotice.value = ''; removePromptRow.value = null; removePromptBusy.value = false; dailySourcePreview.value = null; goalMode.value = false; goalDays.value = 10; goalInitialExtra.value = 0; goalReserveSources.value = []; closeGoalDatePicker(false) }, { immediate: true })
watch(() => [props.accountId, props.isLoggedIn, props.refreshKey, props.active], () => { if (props.active) { syncPlannerClock(); emit('refresh-operators'); loadTargets(); loadInventory() } }, { immediate: true })
watch(cloudSnapshot, applyPlannerSnapshot)
watch(scheduleLocked, locked => {
  if (!locked) return
  goalMode.value = false
  if (inlineDraft.value) cancelInlineEdit(false)
  if (viewMode.value === 'edit' && plannerStep.value !== 'conditions') closeEditOverlay()
})
watch(() => [plannerStep.value, goalMode.value], ([step, mode]) => { if (step !== 'conditions' || !mode) closeGoalDatePicker(false) })
watch(scheduleTimezone, () => { if (props.active) loadInventory() })
watch(() => [loading.value, targetLoading.value, activePlan.value?.id, scheduleLoading.value], () => {
  if (scheduleLocked.value || cloudBlocked.value || schedulePending.value || loading.value || targetLoading.value || error.value || !props.isLoggedIn || !planRows.value.length || fixedSchedule.value || !Object.keys(manualPlans.value).length) return
  fixedSchedule.value = createFixedSchedule(liveScheduleContext.value, manualPlans.value)
  plannerStartDate.value = fixedSchedule.value.startDate
  persistPlannerSnapshot(false)
})
watch(plannerDates, dates => {
  if (dates.includes(selectedDate.value)) return
  if (inlineDraft.value) return
  selectedDate.value = dates[0] || plannerToday.value
}, { immediate: true })
function showToday() { return setPlannerView('today') }
watch(() => [props.reserveSession, props.reserveRequest, props.reserveAllowed], ([session, request, allowed], [previousSession, previousRequest] = []) => {
  if (allowed && request && (previousRequest === undefined || request !== previousRequest)) plannerView.value = 'reserve'
  else if ((!allowed && plannerView.value === 'reserve') || (previousSession && session !== previousSession)) plannerView.value = 'today'
}, { immediate: true })
watch([() => props.accountId, () => props.game, () => props.isLoggedIn, () => activePlan.value?.id], () => {
  if (inlineDraft.value) cancelInlineEdit(false)
  closeEditOverlay()
  showAllMaterials.value = false
})
watch([selectedDate, plannerView], () => { showAllMaterials.value = false })
watch(plannerView, view => { if (view === 'reserve') reserveVisited.value = true }, { immediate: true })
onMounted(() => { plannerClockTimer = setInterval(syncPlannerClock, 30000); window.addEventListener('focus', syncPlannerClock); window.addEventListener('beforeunload', beforeLeave); document.addEventListener('pointerdown', dismissStarTarget); document.addEventListener('focusin', dismissStarTarget); unsubscribeAccountEvents = subscribeAccountEvents(handleInventoryEvent) })
onBeforeUnmount(() => { clearInterval(plannerClockTimer); window.removeEventListener('focus', syncPlannerClock); window.removeEventListener('beforeunload', beforeLeave); document.removeEventListener('pointerdown', dismissStarTarget); document.removeEventListener('focusin', dismissStarTarget); if (targetNoticeTimer) clearTimeout(targetNoticeTimer); if (inventoryEventRefreshTimer != null) clearTimeout(inventoryEventRefreshTimer); if (targetEventRefreshTimer != null) clearTimeout(targetEventRefreshTimer); if (unsubscribeAccountEvents) unsubscribeAccountEvents() })
</script>

<style scoped>
.schedule-estimate { border-top: 1px dashed var(--planner-line); padding-top: 10px; }
.estimate-gaps summary { width: fit-content; cursor: pointer; font-weight: 700; }
.estimate-gaps ul { margin: 6px 0; padding-inline-start: 18px; }
.is-plan-estimate .day-plan { border-style: dashed; }
.is-plan-paused { background: color-mix(in srgb, var(--paper) 65%, transparent); }
.is-plan-paused .day-plan { background: var(--paper); border-style: dashed; }
.is-plan-paused .day-plan.paused-empty { min-height: 156px; background: transparent; box-shadow: none; }
.paused-empty p { color: var(--ink-60); }
.planner-tools-actions > button { gap: 6px; }
.planner-record {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: var(--control-h-lg);
  max-width: 100%;
  padding: 8px 14px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font: 600 13px/1.5 var(--font-b);
  white-space: nowrap;
  cursor: pointer;
}
.planner-record:hover:not(:disabled) { background: var(--cream); }
.planner-record:disabled { opacity: .55; cursor: not-allowed; }
@media (max-width: 767px) {
  .planner-record { position: relative; }
  .planner-record::after { content: ''; position: absolute; inset: -3px 0; }
}
/* 在稳定的外层测量清单宽度，避免库存刷新时 fieldset 内的查询容器丢失子元素布局。 */
.growth-tracker { container: growth-roster / inline-size; }
.planner-workspace { container: growth-planner / inline-size; }

.routine-custom-actions { display: flex; flex-wrap: wrap; gap: 10px; margin-block: 12px; }
.fixed-ledger { margin-block: 12px; padding: 14px; border: 1px solid var(--planner-line); border-radius: 12px; }
.fixed-ledger summary { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; cursor: pointer; }
.fixed-ledger .fixed-collapse-label, .fixed-ledger[open] .fixed-expand-label { display: none; }
.fixed-ledger[open] .fixed-collapse-label { display: inline; }
.fixed-ledger summary strong { margin-right: auto; }
.fixed-ledger-row { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; padding-block: 10px; border-bottom: 1px solid var(--planner-line); }
.fixed-ledger-row > span { flex: 1; }
.fixed-day-count { display: flex; align-items: center; gap: 8px; }

.planner-daily-view { display: grid; gap: 12px; min-width: 0; }
.planner-display-switch { display: flex; width: min(100%, 400px); border: 1px solid var(--line); border-radius: 12px; overflow: hidden; }
.planner-display-switch button { flex: 1; min-width: 0; padding: 11px 8px; border: 0; border-bottom: 3px solid transparent; background: var(--surface); color: var(--ink-60); font: inherit; font-weight: 600; }
.planner-display-switch button[aria-pressed="true"] { background: var(--paper); border-bottom-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
.planner-display-switch button:focus-visible { outline-offset: -4px; }

.planner-save-toast { position: fixed; left: max(12px, env(safe-area-inset-left)); right: max(12px, env(safe-area-inset-right)); bottom: calc(12px + env(safe-area-inset-bottom)); z-index: var(--z-sticky-controls); display: flex; align-items: center; gap: 12px; max-width: 460px; min-height: 58px; padding: 10px 14px; border: 1px solid var(--line); border-radius: 16px; background: var(--surface); color: var(--ink); box-shadow: 0 4px 16px rgba(var(--theme-shadow-rgb, 73, 59, 44), .16); }
.planner-save-icon { flex: none; color: var(--theme-accent-text, var(--accent-strong)); }
.planner-save-icon.is-success { color: var(--theme-success-text, #5f8568); }
.planner-save-icon.is-error { color: var(--theme-danger-text, var(--rouge)); }
.planner-save-copy { flex: 1; min-width: 0; display: grid; gap: 2px; font-size: 14px; line-height: 1.35; }
.planner-save-copy strong { font-weight: 700; }
.planner-save-copy span { color: var(--ink-60); font-size: 12px; }
.planner-save-retry { flex: none; padding: 7px 12px; border: 1px solid var(--theme-danger-line, var(--rouge)); border-radius: 8px; background: transparent; color: var(--theme-danger-text, var(--rouge)); font: inherit; font-weight: 700; cursor: pointer; }
.planner-save-retry:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
@media (min-width: 600px) { .planner-save-toast { left: 50%; right: auto; width: min(460px, calc(100% - 32px)); transform: translateX(-50%); } }
.custom-rule-list { display: flex; align-items: baseline; flex-wrap: wrap; gap: 8px 16px; margin: 12px 0; font-size: 13px; color: var(--ink); }
.custom-rule-list > span { font-weight: 700; }
.spend-channel-grid .common-spend-label { white-space: normal; overflow-wrap: anywhere; }
.planner-list-picker.is-editing :deep(.plan-heading) { display: none; }
.planner-overall-view { display: grid; min-width: 0; gap: 12px; }
.planner-comparison-entry { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; }
.planner-comparison-entry p { color: var(--ink-60); font-size: 12px; line-height: 1.7; }
.status-metric-heart { display: flex; align-items: baseline; flex-wrap: wrap; gap: 8px 16px; margin-top: 12px; border-top: 1px solid var(--line); border-left: 0; }
.roster-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-left: auto; }
.day-totals.without-coins { grid-template-columns: repeat(3, minmax(0, 1fr)); }
.growth-tracker { border: 1px solid var(--line); border-radius: 22px; background: var(--surface); color: var(--ink); }
.planner-cloud-fields { border: 0; }
.cloud-status { color: var(--ink-60); }
.cloud-recovery, .cloud-migration { border: 1px solid var(--line); border-radius: 12px; background: var(--paper); }
.cloud-recovery { color: var(--theme-danger-text, var(--rouge)); }
.cloud-actions button, .cloud-recovery > button { border: 1px solid var(--line); border-radius: 8px; background: var(--cream); color: var(--ink); }
.planner-heading { border-bottom: 1px dashed var(--line); }
.section-kicker, .card-kicker, .goal-kicker { color: var(--theme-accent-text, var(--accent-strong)); }
.planner-heading h2 { color: var(--ink); }
.planner-heading p { color: var(--ink-60); }
button { cursor: pointer; }
button:focus-visible, summary:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
.planner-refresh { border: 1px solid var(--line); border-radius: 10px; background: var(--paper); color: var(--ink); }
.planner-refresh:hover:not(:disabled) { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
.planner-refresh:disabled { opacity: .55; cursor: wait; }
.spin { animation: planner-spin .9s linear infinite; }
@keyframes planner-spin { to { transform: rotate(360deg); } }
.panel, .planner-card { border: 1px solid var(--theme-line, rgba(174, 137, 83, .24)); border-radius: 18px; background: var(--theme-surface, rgba(255, 250, 243, .97)); box-shadow: 0 8px 24px rgba(var(--theme-shadow-rgb, 80, 55, 30), 0.035); }
.planner-state { color: var(--ink-60); }
.planner-state.is-error { border-radius: 12px; background: var(--theme-danger-wash, rgba(166, 81, 74, .07)); color: var(--theme-danger-text, var(--rouge)); }
.planner-state button, .planner-notice button { border: 0; background: transparent; color: var(--theme-accent-text, var(--accent-strong)); text-decoration: underline; }
.planner-error { color: var(--theme-danger-text, var(--rouge)); }
.planner-notice { color: var(--theme-accent-text, var(--accent-strong)); }
.material-readiness-track { overflow: hidden; border-radius: 99px; background: var(--line); }
.material-readiness-track i { display: block; height: 100%; border-radius: inherit; background: var(--theme-accent-text, #c48b4d); }
.status-metrics { border-top: 1px solid var(--line); border-bottom: 1px solid var(--line); background: var(--surface); }
.status-metric { border-left: 1px solid var(--line); background: var(--surface); }
.status-metric:first-child { border-left: 0; }
.status-metric-primary { background: var(--cream); }
.status-metric span { color: var(--ink-60); }
.status-metric strong { color: var(--ink); }
.metric-explanation { color: var(--ink-60); }
.status-metric-primary strong { color: var(--theme-accent-text, var(--accent-strong)); }
.status-metric strong.negative { color: var(--theme-danger-text, var(--rouge)); }
.status-metric strong small { color: var(--theme-accent-text, var(--accent-strong)); }.plan-badge { border: 1px solid var(--theme-line, rgba(155, 122, 70, .12)); border-radius: 999px; background: var(--theme-surface, #f7eddc); color: var(--theme-text, #8a6a38); }.plan-badge.manual { background: var(--theme-purple-bg, #f0e8f6); color: var(--theme-purple-text, #7e6699); }.plan-badge.exact { border-color: var(--yellow-deep); background: var(--yellow); color: var(--ink); }.card-heading h3 { color: var(--ink); }.card-heading p { color: var(--planner-muted); }.gain b, .gain-text, .gain-total b { color: var(--planner-gain); }.spend b, .spend-text, .spend-total b { color: var(--planner-spend); }.coin-spend b { color: var(--theme-accent-text, var(--accent)); }.flow-section + .flow-section { border-top: 1px solid var(--planner-line); }.day-plan .flow-section + .flow-section { border-top: 1px dashed var(--planner-line); }.flow-heading { color: var(--theme-muted, #877462); }.channel-chip { border: 1px solid color-mix(in srgb, var(--channel) 20%, var(--theme-line, #d9cbb9)); border-radius: 11px; background: color-mix(in srgb, var(--channel) 8%, var(--theme-surface, #fffaf4)); color: color-mix(in srgb, var(--channel) 84%, var(--theme-text, #34291f)); }.channel-chip small { color: color-mix(in srgb, var(--channel) 68%, var(--theme-text, #6f6258)); }.channel-dot, .channel-label i, .swatch i { border-radius: 50%; background: var(--channel); }.channel-chip strong { color: var(--planner-gain); }.channel-chip:not(.natural):not(.meal):not(.buy):not(.mail):not(.event):not(.gift) strong { color: var(--planner-spend); }.flow-empty { color: var(--planner-muted); }.balance-warning { border-radius: 9px; background: var(--theme-danger-wash, rgba(166, 81, 74, .07)); color: var(--theme-danger-text, var(--rouge)); }.progress-tag { border: 1px solid var(--theme-line, rgba(155, 122, 70, .1)); border-radius: 10px; background: var(--theme-surface, #f6eee1); color: var(--theme-muted, #8f7b68); }.progress-tag.key { background: var(--theme-purple-bg, #f0e8f6); }.progress-tag b { color: var(--ink); }.progress-item-head, .progress-item-foot { color: var(--planner-muted); }.progress-item-head > span:first-child { color: var(--ink); }.progress-item-head b, .progress-item-foot b { color: var(--planner-gain); }.progress-track { border-radius: 999px; background: var(--theme-surface, #efe4d4); }.progress-current { background: #c48b4d; }.progress-old { background: #c48b4d; }.progress-today { background: #e8bc6c; }.progress-legend { color: var(--planner-muted); }.progress-legend i { border-radius: 99px; }.legend-current { background: #c48b4d; }.legend-old { background: #c48b4d; }.legend-today { background: #e8bc6c; }.planner-footnote { color: var(--ink-60); }.side-section + .side-section { border-top: 1px solid var(--planner-line); }.side-hint { color: var(--planner-muted); }.side-explain, .drag-note, .purchase-note, .side-details p, .field-help, .goal-panel > p { color: var(--planner-muted); }.strategy-switch { border: 1px solid var(--planner-line); border-radius: 10px; background: var(--theme-surface, #f6ecdc); }.strategy-switch button { border: 0; border-radius: 7px; background: transparent; color: var(--theme-muted, #8d7966); }.strategy-switch button.active { background: var(--theme-control-bg, var(--planner-deep)); color: #fff; }.edit-roster-item { border: 1px solid var(--planner-line); border-radius: 10px; background: var(--planner-card); }.edit-roster-item:hover { border-color: var(--accent); }.drag-handle { color: var(--theme-accent-text, #b19f8c); cursor: grab; }.edit-roster-name small { color: var(--planner-muted); }.move-buttons button { border: 1px solid var(--planner-line); border-radius: 5px; background: var(--theme-surface, #f2e6d3); color: var(--theme-muted, #8f7c6b); }.move-buttons button:disabled { opacity: .35; cursor: not-allowed; }.target-fields { border-top: 1px dashed var(--planner-line); }.target-fields label, .setting-line label, .ledger-input-wrap label, .goal-panel label { color: var(--planner-muted); }.target-fields input, .counter input, .ledger-input-wrap input, .goal-panel input { border: 1px solid var(--planner-line); border-radius: 7px; background: var(--cream); color: var(--ink); }.setting-line label { color: var(--ink); }.counter { border: 1px solid var(--planner-line); border-radius: 8px; }.counter button { border: 0; background: var(--theme-surface, #f4e9d8); color: var(--ink); }.counter input { border: 0; border-right: 1px solid var(--planner-line); border-left: 1px solid var(--planner-line); border-radius: 0; background: var(--planner-card); }.side-button, .back-button, .action-button { border: 1px solid var(--planner-line); border-radius: 9px; background: var(--planner-card); color: var(--ink); }.side-button:hover, .back-button:hover, .action-button:hover { border-color: var(--accent); }.side-button.primary, .action-button.primary { border-color: var(--planner-deep); background: var(--theme-control-bg, var(--planner-deep)); color: #fff; }.side-button.goal { border-color: var(--theme-purple-line, #e5d8ef); background: var(--theme-purple-bg, #f0e8f6); color: var(--theme-purple-text, #7e6699); }.side-details summary { color: var(--ink); cursor: pointer; }.training-levels label { color: var(--ink-60); }.goal-panel h3 { color: var(--ink); }.goal-panel label { color: var(--ink); }.goal-shortcuts button { border: 1px solid var(--planner-line); border-radius: 8px; background: var(--planner-card); color: var(--planner-muted); }.goal-shortcuts button.active { border-color: var(--planner-deep); background: var(--theme-control-bg, var(--planner-deep)); color: #fff; }.goal-result { border: 1px solid var(--theme-danger-line, rgba(166, 81, 74, .2)); border-radius: 11px; background: var(--theme-danger-wash, rgba(166, 81, 74, .06)); }.goal-result.feasible { border-color: var(--theme-line, rgba(109, 148, 116, .3)); background: var(--theme-wash, rgba(109, 148, 116, .08)); }.goal-result-title { color: var(--ink); }.goal-result p { color: var(--theme-danger-text, var(--rouge)); }.goal-metrics div { border: 1px solid var(--theme-line, rgba(149, 126, 100, .1)); border-radius: 8px; background: var(--theme-wash-strong, rgba(255, 255, 255, .58)); }.goal-metrics span { color: var(--planner-muted); }.goal-metrics b { color: var(--ink); }.ledger-heading h3, .compare-heading h3 { color: var(--ink); }.ledger-heading span, .compare-heading span { color: var(--planner-muted); }.ledger-row { border-top: 1px solid var(--planner-line); }.channel-label { border: 1px solid color-mix(in srgb, var(--channel) 20%, var(--theme-line, #d9cbb9)); border-radius: 8px; background: color-mix(in srgb, var(--channel) 9%, var(--theme-surface, white)); color: color-mix(in srgb, var(--channel) 82%, var(--theme-text, #34291f)); }.ledger-input-wrap input { border: 0; border-bottom: 1px solid var(--theme-line, #cdb997); border-radius: 0; background: transparent; }.ledger-input-wrap > span { color: var(--planner-muted); }.recommendation { color: var(--planner-muted); }.row-remove { border: 0; border-radius: 6px; background: transparent; color: var(--planner-muted); }.row-remove:hover { background: var(--theme-danger-wash, rgba(166, 81, 74, .08)); color: var(--theme-danger-text, var(--rouge)); }.add-button { border: 1px dashed var(--planner-line); border-radius: 8px; background: var(--planner-card); color: var(--planner-muted); }.add-menu { border: 1px solid var(--planner-line); border-radius: 10px; background: var(--planner-card); box-shadow: 0 12px 26px rgba(var(--theme-shadow-rgb, 70, 50, 32), 0.14); }.add-menu button { border: 0; border-radius: 6px; background: transparent; color: var(--theme-strong-text, var(--tea)); }.add-menu button:hover { background: var(--cream); }.ledger-total { border-top: 1px dashed var(--planner-line); color: var(--planner-muted); }.compare-option { border: 1px solid var(--theme-line, rgba(149, 126, 100, .13)); border-radius: 11px; background: var(--planner-card); }.compare-option.active { border-color: var(--theme-line, #d1b88b); background: var(--theme-surface, #f8f1e5); }.compare-option span, .compare-option small, .compare-option em { color: var(--planner-muted); }.compare-option em { color: var(--theme-accent-text, var(--accent-strong)); }.editor-actions p { color: var(--planner-muted); }
@media (max-width: 640px) { .growth-tracker { border-radius: 17px; }.status-metric:nth-child(3), .status-metric:nth-child(4) { border-top: 1px solid var(--planner-line); }.status-metric:nth-child(3) { border-left: 0; } }
/* The planner is a user-facing tool: the status header carries the visual identity,
   followed by the always-visible roster and schedule. */
.status-action, .workspace-link, .workspace-return, .toolbar-button { border: 1px solid var(--planner-line); border-radius: 10px; background: var(--theme-surface, rgba(255, 253, 246, .84)); color: var(--ink); }
.status-action:hover, .workspace-link:hover, .toolbar-button:hover { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
.status-sync-note { color: var(--theme-accent-text, var(--accent-strong)); }
.growth-card { border: 0; border-bottom: 1px solid var(--line); border-radius: 0; background: var(--surface); box-shadow: none; }
.growth-card.complete { background: color-mix(in srgb, var(--cream) 55%, var(--surface)); }
.growth-roster-columns { border-radius: 7px; background: var(--cream); color: var(--ink); }
.growth-primary-action { border: 1px solid var(--theme-accent-text, var(--accent-strong)); border-radius: 8px; background: transparent; color: var(--theme-accent-text, var(--accent-strong)); }
.growth-primary-action.is-ready { background: var(--tea); border-color: var(--tea); color: var(--on-strong); }
.growth-primary-action:hover:not(:disabled) { background: var(--cream); }
.growth-primary-action.is-ready:hover:not(:disabled) { background: var(--accent-strong); }
.growth-primary-action:disabled, .growth-details-toggle:disabled { opacity: .55; cursor: not-allowed; }
.growth-details-toggle { border: 0; background: transparent; color: var(--ink-60); }
.growth-details-toggle:hover:not(:disabled) { color: var(--ink); }
.growth-details-toggle { position: relative; }
.growth-detail-draft-dot { position: absolute; top: 10px; right: 10px; width: 7px; height: 7px; border-radius: 50%; background: var(--theme-accent-text, var(--accent-strong)); }
.growth-details-toggle[aria-expanded="true"] svg { transform: rotate(90deg); }
.growth-next-step p { color: var(--ink-60); }
.growth-next-gap { display: block; margin-top: 3px; color: var(--ink-60); font-size: 12px; }
.growth-next-step.is-ready strong, .growth-next-step.is-complete strong { color: var(--theme-success-text, #58763b); }
.growth-row-detail { border-top: 1px dashed var(--line); }
.growth-remove-row { display: flex; justify-content: flex-end; }
.growth-overview-stat .growth-track { background: color-mix(in srgb, var(--theme-accent-text, var(--accent-strong)) 15%, var(--surface)); }
.growth-overview-stat .growth-track i { background: var(--theme-accent-text, #dba24c); }
.growth-overview-stat .growth-track.mint i { background: var(--theme-success-text, #9caf78); }
.growth-overview-stat .growth-track.rose i { background: var(--theme-danger-text, #aa7c93); }
.tracker-remove { border: 1px solid var(--planner-line); border-radius: 8px; background: var(--surface); color: var(--ink-60); }
.tracker-remove:hover:not(:disabled) { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
.tracker-dialog-enter-active, .tracker-dialog-leave-active { transition: opacity .2s var(--ease); }
.tracker-dialog-enter-active .tracker-remove-dialog, .tracker-dialog-leave-active .tracker-remove-dialog { transition: transform .2s var(--ease); }
.tracker-dialog-enter-from, .tracker-dialog-leave-to { opacity: 0; }
.tracker-remove-dialog-mask { background: var(--theme-overlay, rgba(73, 59, 44, .5)); }
.tracker-remove-dialog { border: 1px solid var(--line); border-radius: 18px; background: var(--surface); color: var(--ink); box-shadow: 0 30px 70px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.3); }
.tracker-remove-dialog-head h3 { color: var(--ink); }
.tracker-dialog-close { border: 0; border-radius: 8px; background: transparent; color: var(--planner-muted); }
.tracker-dialog-close:hover:not(:disabled) { background: var(--paper); color: var(--ink); }
.tracker-dialog-close:disabled, .tracker-dialog-button:disabled { opacity: .55; cursor: wait; }
.tracker-remove-dialog-body > svg { color: var(--theme-danger-text, var(--rouge)); }
.tracker-remove-dialog-body p { color: var(--ink); }
.tracker-remove-dialog-body small { color: var(--planner-muted); }
.tracker-remove-dialog-error { color: var(--theme-danger-text, var(--rouge)); }
.tracker-dialog-button { border: 1px solid var(--planner-line); border-radius: 8px; background: var(--paper); color: var(--ink); }
.tracker-dialog-button:hover:not(:disabled) { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }
.tracker-dialog-button.discard { border-color: var(--theme-danger-line, rgba(166, 81, 74, .2)); color: var(--theme-danger-text, var(--rouge)); }
.tracker-dialog-button.primary { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.tracker-dialog-button.primary:hover:not(:disabled) { border-color: var(--accent); color: var(--on-strong); }
.tracker-dialog-button.ghost { border: 1px solid var(--line); background: var(--surface); color: var(--ink); }
.tracker-dialog-button.primary.danger { border-color: var(--rouge); background: var(--rouge); }
.growth-complete-status { color: var(--planner-gain); }
.growth-identity :deep(.operator-avatar) { border-radius: 9px; }
.growth-identity :deep(.operator-avatar img) { border-radius: 7px; }
.growth-identity h3 { color: var(--ink); }
.growth-identity p { color: var(--planner-muted); }
.growth-identity-meta .plan-badge { min-height: 17px; padding: 1px 5px; white-space: normal; }
.growth-percent { color: var(--planner-deep); }
.growth-card.complete .growth-percent { color: var(--theme-accent-text, #b88507); }
.growth-progress-label { color: var(--planner-muted); }
.growth-progress-side-label { color: var(--planner-muted); }
.growth-progress-label b { color: var(--ink); }
.growth-stage-unit { display: inline-block; white-space: nowrap; }
.growth-progress-row > small { color: var(--planner-muted); }
.growth-progress-row > .growth-limit-note { line-height: 1.5; white-space: normal; }
.heart-gap { color: var(--planner-muted); }
.heart-gap-number { color: var(--theme-danger-text, var(--rouge)); }
.growth-track { border-radius: 99px; background: var(--theme-surface, #efe4d4); }
.growth-track i { border-radius: inherit; background: var(--theme-accent-bg, #c48b4d); transition: width .2s ease; }
.growth-track.mint i { background: var(--theme-success-bg, #88b296); }
.growth-track.rose i { background: var(--theme-danger-bg, #b88ba2); }
.growth-quick-action { border: 1px solid var(--line); border-radius: 7px; background: var(--surface); color: var(--ink-60); cursor: pointer; }
.growth-quick-action:hover:not(:disabled) { border-color: var(--accent); background: var(--yellow); color: var(--ink); }
.growth-quick-action:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
.growth-quick-action.is-ready { border-color: var(--theme-success-line, #c9d8c5); background: var(--theme-success-bg, #eef5ec); color: var(--theme-muted, #6f846b); }
.growth-quick-action.is-lack { border-color: var(--theme-line, #e4c49c); background: var(--theme-surface, #fbf1e3); color: var(--theme-accent-text, #a66f2e); }
.growth-quick-action.is-complete, .growth-quick-action:disabled { border-color: var(--line); background: var(--theme-wash, rgba(73, 59, 44, .08)); color: var(--ink-60); opacity: .72; cursor: not-allowed; }
.growth-quick-action.is-complete { border-color: transparent; background: transparent; opacity: 1; cursor: default; }
.growth-quick-action.is-follow-up { border: 0; background: transparent; }
.growth-follow-up-label { color: var(--ink-60); font-weight: 500; }
.growth-quick-action.is-follow-up .growth-quick-label { color: var(--theme-accent-text, var(--accent-strong)); text-decoration: underline; text-underline-offset: 3px; }
.growth-action-notice { color: var(--theme-accent-text, var(--accent-strong)); }
.growth-materials { border-top: 0; }
.growth-materials summary { color: var(--ink); cursor: pointer; }
.growth-materials summary span { color: var(--planner-muted); }
.growth-breakthrough-materials summary:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
.growth-breakthrough-materials .growth-breakthrough-chip { grid-template-columns: 22px minmax(0, 1fr); }
.growth-breakthrough-materials .growth-breakthrough-chip b { white-space: normal; overflow-wrap: anywhere; }
.growth-breakthrough-counts { grid-column: 1 / -1; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; margin: 4px 0 0; font-size: 12px; }
.growth-breakthrough-counts dt { color: var(--planner-muted); }
.growth-breakthrough-counts dd { margin: 2px 0 0; font-weight: 700; overflow-wrap: anywhere; }
.growth-material-chip { border-radius: 8px; background: var(--theme-surface, #f8f0e4); color: var(--ink); }
.growth-material-icon { border-radius: 4px; }
.growth-material-chip em { color: var(--theme-danger-text, var(--rouge)); }
.growth-material-chip small { color: var(--planner-muted); }
.experience-chip em { color: var(--theme-accent-text, var(--accent-strong)); }
.heart-history { color: var(--planner-muted); }
.heart-history-bar { border-radius: 2px 2px 0 0; background: var(--accent); opacity: .68; }
.heart-history-empty { color: var(--planner-muted); }
.growth-material-note { color: var(--planner-muted); }
.tracker-editable { border: 0; border-bottom: 1px dashed var(--accent); border-radius: 0; background: transparent; color: var(--ink); }
.tracker-editable:hover:not(:disabled) { color: var(--theme-accent-text, var(--accent-strong)); }
.tracker-editable:focus { border-bottom-color: var(--accent-strong); background: var(--surface); }
.growth-progress-label .tracker-editable:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
.tracker-editable:disabled, .tracker-popover-actions :disabled, .tracker-star-controls :disabled { opacity: .58; cursor: wait; }
.tracker-number-input { cursor: text; }
.tracker-star-trigger { cursor: pointer; }
.tracker-star-controls select { color: var(--ink); }
.tracker-popover-actions button { border: 1px solid transparent; border-radius: 5px; background: var(--theme-control-bg, var(--planner-deep)); color: var(--on-strong); }
.tracker-popover-actions button.cancel { background: var(--paper); color: var(--ink-60); }
.tracker-popover-actions button:hover:not(:disabled) { border-color: var(--accent); }
.schedule-action-dialog::backdrop { background: var(--theme-wash-strong, rgba(73, 59, 44, .5)); }
.workspace-return { color: var(--ink); }
.workspace-return:hover { border-color: var(--rouge); color: var(--theme-danger-text, var(--rouge)); }
.roster-remove { border: 1px solid transparent; border-radius: 8px; background: transparent; color: var(--planner-muted); }
.roster-remove:hover { border-color: var(--theme-danger-line, rgba(166, 81, 74, .2)); background: var(--theme-danger-wash, rgba(166, 81, 74, .08)); color: var(--theme-danger-text, var(--rouge)); }
 .planning-panel { border: 1px solid var(--planner-line); border-radius: 14px; background: var(--surface); }
.planning-panel-heading h3 { color: var(--theme-strong-text, var(--tea)); }
.planning-panel-heading p { color: var(--ink-60); }
.conditions-workspace.planning-panel { overflow: visible; }
.conditions-account { border: 1px solid var(--planner-line); border-radius: 7px; background: var(--cream); color: var(--theme-strong-text, var(--tea)); }
.planning-mode button { border: 1px solid var(--planner-line); border-radius: 9px; background: var(--cream); color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.planning-mode button.active { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.planning-mode button:hover:not(.active) { border-color: var(--tea); }
.planning-mode button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 1px; }
.planning-condition-summary { color: var(--ink-60); }
 .goal-conditions label { color: var(--ink); }
.goal-conditions input { color: var(--ink); }
.goal-days-input-wrap { border: 1px solid var(--planner-line); border-radius: 9px; background: var(--cream); }
.goal-days-input-wrap:focus-within { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.goal-days-input-wrap > input { border: 0; border-radius: 8px; background: transparent; }
.goal-date-trigger { border: 0; border-radius: 8px; background: transparent; color: var(--ink); cursor: pointer; }
.goal-date-trigger:hover:not(:disabled) { background: var(--paper); }
.goal-date-trigger:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 1px; }
.goal-date-popover { border: 1px solid var(--line); border-radius: 10px; background: var(--surface); box-shadow: 0 12px 28px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.14); }
.goal-date-popover button { appearance: none; border: 0; border-radius: 8px; background: transparent; color: var(--ink); cursor: pointer; }
.goal-date-popover button:hover:not(:disabled) { background: var(--paper); }
.goal-date-popover button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 1px; }
.goal-date-popover button:disabled { opacity: .45; cursor: not-allowed; }
.goal-calendar-context { border-bottom: 1px solid var(--line); }
.goal-calendar-context h4 { color: var(--theme-strong-text, var(--tea)); }
.goal-calendar-context p { color: var(--ink-60); }
.goal-calendar-week { color: var(--ink-60); }
.goal-calendar-days button.today { box-shadow: inset 0 0 0 1px var(--line); }
.goal-calendar-days button.selected { background: var(--tea); color: var(--on-strong); }
.goal-calendar-days button:disabled { background: transparent; color: var(--ink-60); }
.goal-today-button { border-top: 1px solid var(--line) !important; border-radius: 0 !important; }
.goal-completion-date { color: var(--ink-60); }
.goal-completion-date time { color: var(--theme-strong-text, var(--tea)); }
.goal-date-help { color: var(--planner-muted); }
 .reserve-management { border-top: 1px solid var(--planner-line); }
.reserve-management h3, .reserve-management h4 { color: var(--theme-strong-text, var(--tea)); }
.reserve-management p { color: var(--ink-60); }
.reserve-total { color: var(--theme-strong-text, var(--tea)); }
.reserve-initial { border-right: 1px solid var(--planner-line); }
.reserve-initial > label { color: var(--ink); }
.reserve-amount span { color: var(--ink-60); }
.reserve-management input { color: var(--ink); }
@media (max-width: 640px) {.reserve-initial { border-right: 0; border-bottom: 1px solid var(--planner-line); } }
.planner-edit-toolbar > div:first-child > span { color: var(--ink); }
.planner-edit-toolbar > div:first-child small { color: var(--planner-muted); }
.toolbar-button.active { border-color: var(--planner-deep); background: var(--theme-surface, #f6ecdc); }
.toolbar-button.goal { color: var(--theme-purple-text, #7e6699); }
.toolbar-button.goal.active { border-color: var(--theme-purple-line, #c8b2d6); background: var(--theme-purple-bg, #f0e8f6); }
.settings-block-head h3 { color: var(--ink); }
.settings-block-head span { color: var(--planner-muted); }
.setting-help { color: var(--planner-muted); }
.goal-field-help { color: var(--planner-muted); }

@media (prefers-reduced-motion: reduce) { .spin { animation: none; }.progress-track i, .growth-track i { transition: none; } }
.compare-option { color: var(--ink); cursor: pointer; }.compare-option:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }

/* Give each spending channel a stable reading order: category, stage, runs, cost. */
.spend-name b { color: inherit; }
.spend-stage { border: 1px solid color-mix(in srgb, var(--channel) 22%, transparent); border-radius: 5px; background: var(--surface); }
.target-fields label > span:first-child { color: var(--planner-muted); }
.target-fields .progress-values > b { color: var(--ink); }
.target-fields .progress-values > span { color: var(--planner-muted); }
.target-fields .progress-values input { border: 0; border-bottom: 1px dashed var(--accent); border-radius: 0; background: transparent; color: var(--ink); }
.add-menu button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: -2px; }
.spend-draft-form :deep(.custom-entry) { border: 0; background: transparent; }
.spend-add-panel { border: 1px solid var(--planner-line); border-radius: 10px; background: var(--cream); }
.spend-panel-heading h4 { color: var(--ink); }
.spend-back { border: 0; background: transparent; color: var(--planner-muted); }
.spend-channel-grid > button, .spend-stage-grid > button { border: 1px solid var(--planner-line); border-radius: 7px; background: var(--planner-card); color: var(--ink); cursor: pointer; }
.spend-channel-grid > button { border-color: color-mix(in srgb, var(--channel) 25%, var(--planner-line)); background: color-mix(in srgb, var(--channel) 5%, var(--planner-card)); }
.spend-channel-grid .channel-label { border: 0; background: transparent; }
.spend-next-label, .spend-panel-actions, .spend-save-status { color: var(--planner-muted); }
.spend-stage-grid > button[aria-pressed="true"] { border-color: var(--theme-focus, var(--accent)); background: var(--theme-surface, #f7eddc); color: var(--ink); }
.spend-panel-actions b { color: var(--planner-spend); }
.spend-inline-error { color: var(--theme-danger-text, var(--rouge)); }
.spend-inline-error a { color: inherit; text-decoration: underline; }
.spend-added { outline: 1px solid var(--theme-focus, var(--accent)); outline-offset: -1px; background: var(--theme-surface, #f7eddc); border-radius: 8px; }
.spend-add-area :is(button, a):focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.spend-add-area button:disabled, .spend-ledger-row :is(button, input):disabled { opacity: .55; cursor: default; }
@media (hover: hover) { .spend-channel-grid > button:hover:not(:disabled), .spend-stage-grid > button:hover:not(:disabled) { border-color: var(--theme-focus, var(--accent)); } }
.schedule-plan-note { color: var(--ink-60); }
.schedule-optimize { border: 0; border-radius: 2px; background: transparent; color: var(--theme-accent-text, var(--accent-strong)); text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
.schedule-optimize:disabled { opacity: .5; cursor: default; }
.schedule-optimize:active:not(:disabled) { color: var(--theme-strong-text, var(--tea)); }
@media (hover: hover) { .schedule-optimize:hover:not(:disabled) { color: var(--theme-strong-text, var(--tea)); } }
.schedule-difference-details { color: var(--ink-60); }
.schedule-difference-details summary { cursor: pointer; }

/* Compact execution summary; labels and figures retain a stable reading order. */
.day-totals { border-bottom: 1px dashed var(--planner-line); }
.day-totals > div { border-radius: 8px; background: color-mix(in srgb, var(--paper) 62%, var(--surface)); }
.day-totals dt { color: var(--ink-60); }
.day-totals dd { color: var(--theme-strong-text, var(--tea)); }
.day-totals .gain dd { color: var(--planner-gain); }
.day-totals .spend dd, .day-totals .negative dd { color: var(--theme-danger-text, var(--rouge)); }
.day-totals .coin-spend dd { color: var(--theme-accent-text, var(--accent-strong)); }
.spend-summary { border-top: 1px dashed var(--planner-line); }
.spend-summary .ledger-total { border: 0; }
.spend-balance { color: var(--ink-60); }
.spend-balance strong { color: var(--planner-gain); }
.spend-balance.negative, .spend-balance.negative strong { color: var(--theme-danger-text, var(--rouge)); }
.roster-add { border: 1px dashed var(--planner-line); border-radius: 8px; background: var(--cream); color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.roster-add:disabled { opacity: .55; cursor: default; }
@media (hover: hover) { .roster-add:hover:not(:disabled) { border-color: var(--accent); background: var(--paper); } }
.roster-move-actions button { border: 0; border-radius: 7px; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.roster-move-actions button:disabled { opacity: .3; cursor: default; }
.edit-roster-item.roster-drag-gap { border: 2px dashed var(--accent); background: var(--cream); }
.roster-drag-gap > * { opacity: .25; }
.edit-roster-item.roster-drag-chosen { border-color: var(--accent); }
.edit-roster-item.roster-drag-floating { opacity: .96 !important; box-shadow: 0 12px 28px rgba(var(--theme-shadow-rgb, 70, 50, 32), 0.2); cursor: grabbing; }
.roster-drag-floating > * { opacity: 1; }
.edit-roster-name { cursor: grab; }
.roster-toggle:focus-visible, .routine-gains-toggle:focus-visible, .roster-move-actions button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.target-fields .target-field-label { color: var(--ink-60); }
.target-field-label small { color: var(--ink-60); }
.planner-steps button { border: 1px solid var(--planner-line); border-radius: 10px; background: var(--surface); color: var(--ink-60); cursor: pointer; }
.planner-steps button[aria-current="step"] { border-color: var(--tea); background: var(--cream); color: var(--theme-strong-text, var(--tea)); box-shadow: inset 0 -2px var(--accent); }
.step-number { border: 1px solid var(--planner-line); border-radius: 50%; }
[aria-current="step"] .step-number { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.planner-steps button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.planner-step-actions { border-top: 1px solid var(--planner-line); }
.planner-step-actions > p { color: var(--ink-60); }
.planner-comparison-step > .planning-condition-summary { background: var(--cream); }
.monthly-card-hint-action { min-height: 32px; padding: 0 6px; border: 0; background: transparent; color: inherit; font: inherit; text-decoration: underline; white-space: nowrap; cursor: pointer; }
.monthly-card-hint-action:disabled { opacity: .55; cursor: default; }
.monthly-card-hint-action:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
@media (hover: hover) { .roster-move-actions button:hover:not(:disabled), .planner-steps button:hover { background: var(--paper); } }
@media (max-width: 767px) {
  .roster-toggle { border: 0; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
  .roster-toggle-label small { color: var(--ink-60); }
  .roster-preview :deep(.operator-avatar) { border-radius: 8px; }
  .edit-roster-item > :deep(.operator-avatar) { border-radius: 8px; }
  .planner-sidebar .target-fields .progress-values input { border: 1px solid var(--planner-line); border-radius: 6px; background: var(--surface); }
}
.day-gains { display: contents; }

</style>
<style scoped src="./operatorGrowthTrackerDesktop.css"></style>
<style scoped src="./operatorGrowthTrackerMobile.css"></style>
<style scoped src="./operatorSubtabsMobile.css"></style>
<style scoped src="./plannerConditionCards.css"></style>
<style scoped src="./operatorGrowthPlannerWorkspace.css"></style>
