<template>
  <div class="page-taishan">
    <IslandSidebar />
    <main id="main-content">
      <CompactToolHeader mobile-context title="泰山府镇守">
        <template v-if="auth.isLoggedIn" #account>
          <DataAccountContextBar
            compact :accounts="accounts || []" :account-id="account?.id || ''" :game="game || ''"
            :is-logged-in="auth.isLoggedIn" :loading="accountsLoading" :error="accountError"
          />
        </template>
      </CompactToolHeader>

      <div class="wrap tsf-content" :class="{ 'is-ready': viewState === 'ready' }">
        <aside class="tsf-sidebar" aria-label="排布总览">
          <p class="tsf-development-note">
            <Info :size="14" aria-hidden="true" />
            本功能正在开发中，可能存在错误，一切以实际体验为准
          </p>
          <div class="tsf-rule-context">
            <p v-if="ruleList.length === 1" class="tsf-rule-label">
              {{ currentRule.name }} · {{ currentRule.period }}
            </p>
            <div
              v-else-if="viewState === 'ready' || viewState === 'empty'"
              class="tsf-rule-switch"
              role="group"
              aria-label="选择泰山府规则"
            >
              <button
                v-for="r in ruleList"
                :key="r.id"
                type="button"
                class="tsf-rule-btn touch-target"
                :aria-pressed="currentRule.id === r.id"
                @click="switchRule(r.id)"
              >
                <strong>{{ r.name }}</strong>
                <small>{{ r.period }}</small>
              </button>
            </div>
            <select
              v-if="viewState === 'ready'" class="tsf-progress-select" aria-label="已通关关卡"
              :value="clearedStages" @change="changeProgress"
            >
              <option :value="0">尚未通关</option>
              <option v-for="n in currentRule.stages.length" :key="n" :value="n">已通关第 {{ n }} 关</option>
            </select>
          </div>

          <section v-if="viewState === 'ready'" class="tsf-overview" aria-labelledby="tsf-verdict-heading">
            <div class="tsf-overview-top">
              <div class="tsf-verdict">
                <div class="tsf-verdict-main">
                  <span
                    class="tsf-status-stamp"
                    :class="plan.isFull ? 'is-full' : 'is-gap'"
                  >
                    <Check v-if="plan.isFull" :size="14" :stroke-width="3" aria-hidden="true" />
                    <AlertCircle v-else :size="14" aria-hidden="true" />
                    {{ !plan.totalSeats ? '无需镇守' : plan.isFull ? '已排满' : `差 ${plan.missingTotal} 席` }}
                  </span>
                  <h2 id="tsf-verdict-heading" :class="plan.totalSeats ? 'tsf-verdict-count' : 'sr-only'">
                    <template v-if="plan.totalSeats">
                      <strong>{{ plan.filledTotal }}</strong>
                      <span>/ {{ plan.totalSeats }} 席</span>
                    </template>
                    <template v-else>当前无需镇守</template>
                  </h2>
                </div>

                <p class="tsf-verdict-sub">
                  <template v-if="!plan.isFull">
                    <span class="tsf-gap-summary">{{ gapStagesSummary }}</span>
                    <span class="tsf-dot" aria-hidden="true">·</span>
                  </template>
                  <span>{{ isFinalBattle ? currentRule.note : `下一场是${battleName}，只排已通关的关卡` }}</span>
                  <template v-if="currentRule.pending">
                    <span class="tsf-dot" aria-hidden="true">·</span>
                    <span class="tsf-pending-note">{{ currentRule.pending }}</span>
                  </template>
                </p>
                <p v-if="finalPreview" class="tsf-verdict-sub">
                  最终战预计 {{ finalPreview.filledTotal }}/{{ finalPreview.totalSeats }} 席
                  {{ finalPreview.isFull ? '，可排满' : `，差 ${finalPreview.missingTotal} 席` }}
                </p>
              </div>

              <div class="tsf-quick-entries">
                <button
                  type="button"
                  class="tsf-entry-btn"
                  @click="lineupSheetOpen = true"
                >
                  <span class="tsf-entry-visual">
                    <span v-if="lineupAgents.length" class="tsf-avatar-stack" aria-hidden="true">
                      <TaishanAvatar v-for="ag in lineupAgents.slice(0, 3)" :key="ag.id" :agent="ag" :size="22" />
                    </span>
                    <Shield v-else :size="16" aria-hidden="true" />
                  </span>
                  <span class="tsf-entry-copy">
                    <strong>{{ battleName }}出战</strong>
                    <small>{{ lineupAgents.length ? `已选 ${lineupAgents.length} 人` : '选择出战密探' }}</small>
                  </span>
                  <ChevronRight :size="15" class="tsf-entry-arrow" aria-hidden="true" />
                </button>

                <button
                  type="button"
                  class="tsf-entry-btn"
                  :class="{ 'has-alert': missingPanelCount > 0 }"
                  @click="openPanelSheet(null)"
                >
                  <span class="tsf-entry-visual">
                    <SlidersHorizontal :size="16" aria-hidden="true" />
                  </span>
                  <span class="tsf-entry-copy">
                    <strong>面板校准</strong>
                    <small v-if="missingPanelCount > 0" class="is-warn">{{ missingPanelCount }} 位读不到</small>
                    <small v-else-if="manualOverrideCount > 0">已手改 {{ manualOverrideCount }} 位</small>
                    <small v-else>攻 / 血微调</small>
                  </span>
                  <span v-if="missingPanelCount > 0" class="tsf-entry-badge is-warn">{{ missingPanelCount }}</span>
                  <ChevronRight v-else :size="15" class="tsf-entry-arrow" aria-hidden="true" />
                </button>
              </div>
            </div>

            <p v-if="notice" class="action-feedback tsf-inline-feedback" role="status">{{ notice }}</p>

            <!-- 四关 / 五关 进度矩阵导航条（手机 4/5 列一排，即总览又切换关卡） -->
            <div
              class="tsf-stage-strip"
              :class="{ 'is-five': plan.stages.length === 5 }"
              :style="{ '--tsf-stage-count': plan.stages.length }"
              role="group"
              aria-label="各关排布进度"
            >
              <button
                v-for="st in plan.stages"
                :key="st.idx"
                type="button"
                class="tsf-stage-cell"
                :class="{
                  'is-active': activeStageIdx === st.idx && !showAllMobile && !onlyGaps,
                  'is-focused-desktop': focusedStageIdx === st.idx,
                  'is-gap': st.missing > 0,
                  'is-full': !st.locked && st.missing === 0,
                  'is-locked': st.locked,
                }"
                :aria-pressed="isPhone ? activeStageIdx === st.idx && !showAllMobile && !onlyGaps : focusedStageIdx === st.idx"
                @click="onSelectStage(st.idx)"
              >
                <span class="tsf-stage-cell-top">
                  <strong>{{ st.name }}</strong>
                  <Lock v-if="st.locked" :size="13" class="tsf-cell-lock" aria-hidden="true" />
                  <span v-else-if="st.missing === 0" class="tsf-cell-tick" aria-label="已排满">
                    <Check :size="12" :stroke-width="3" aria-hidden="true" />
                  </span>
                  <span v-else class="tsf-cell-gap-dot"><span class="tsf-cell-gap-prefix">缺</span>{{ st.missing }}</span>
                </span>
                <span class="tsf-stage-cell-mid">
                  <span v-if="st.locked" class="tsf-cell-locked-label">未通关</span>
                  <template v-else>
                    <b class="tsf-cell-num">{{ st.filled }}/{{ st.total }}</b>
                    <small v-if="st.minLevel">Lv{{ st.minLevel }}+</small>
                  </template>
                </span>
                <span class="tsf-cell-bar" aria-hidden="true">
                  <span v-if="!st.locked" :style="{ width: `${Math.round((st.filled / st.total) * 100)}%` }"></span>
                </span>
              </button>
            </div>

            <!-- 下一步培养建议（仅在有空缺时展示；默认展开，可收起） -->
            <div v-if="!plan.isFull && plan.suggestions.length" class="tsf-advice" :class="{ 'is-open': adviceOpen }">
              <button
                type="button"
                class="tsf-advice-toggle"
                :aria-expanded="adviceOpen"
                aria-controls="tsf-advice-panel"
                @click="adviceOpen = !adviceOpen"
              >
                <Sparkles :size="16" class="tsf-advice-icon" aria-hidden="true" />
                <span class="tsf-advice-toggle-copy">
                  <strong>下一步培养建议</strong>
                  <small>{{ adviceHeadline }}</small>
                </span>
                <span class="tsf-advice-toggle-action">
                  {{ adviceOpen ? '收起' : '展开' }}
                  <ChevronUp v-if="adviceOpen" :size="14" aria-hidden="true" />
                  <ChevronDown v-else :size="14" aria-hidden="true" />
                </span>
              </button>

              <div v-show="adviceOpen" id="tsf-advice-panel" class="tsf-advice-panel">
                <ol class="tsf-advice-list">
                  <li v-for="(item, idx) in visibleSuggestions" :key="item.id" class="tsf-advice-row">
                    <span class="tsf-advice-rank" :class="{ 'is-first': idx === 0 }" aria-hidden="true">{{ idx + 1 }}</span>
                    <TaishanAvatar v-if="item.agent" class="tsf-advice-av" :agent="item.agent" :size="34" />
                    <span v-else class="tsf-advice-av is-placeholder" aria-hidden="true">?</span>

                    <div class="tsf-advice-main">
                      <div class="tsf-advice-title">
                        <strong v-if="item.agent">{{ item.agent.name }}</strong>
                        <span v-if="item.agent" class="tsf-advice-sub">{{ [item.agent.prof.join('/'), item.agent.subProf.join('/')].filter(Boolean).join('·') }}</span>
                        <b class="tsf-advice-action-text" :class="`is-${item.kind}`">{{ item.actionText }}</b>
                      </div>
                      <p class="tsf-advice-meta">
                        <span>{{ item.stageName }} · {{ item.condTitle }}</span>
                        <template v-if="item.gapDetail">
                          <span class="tsf-dot" aria-hidden="true">·</span>
                          <span>{{ item.gapDetail }}</span>
                        </template>
                      </p>
                    </div>

                    <div class="tsf-advice-cta">
                      <button
                        v-if="item.kind === 'missing-panel' && item.agent"
                        type="button"
                        class="tsf-mini-btn is-accent touch-target"
                        @click="openPanelSheet(item.agent.id)"
                      >填数值</button>
                      <button
                        v-else
                        type="button"
                        class="tsf-mini-btn touch-target"
                        @click="locateSeat(item.stageIdx, item.seatKey)"
                      >看位置</button>
                    </div>
                  </li>
                </ol>

                <button
                  v-if="plan.suggestions.length > 3"
                  type="button"
                  class="tsf-more-btn touch-target"
                  @click="showAllAdvice = !showAllAdvice"
                >
                  {{ showAllAdvice ? '只看前 3 条建议' : `查看全部 ${plan.suggestions.length} 条建议` }}
                </button>
              </div>
            </div>

            <p v-else-if="!plan.totalSeats" class="tsf-full-foot">
              打完第 1 关后，再配置第一关的镇守。
            </p>

            <div v-if="plan.totalSeats" class="tsf-garrison-record">
              <div v-if="garrisonChanges.length" class="tsf-garrison-changes">
                <h3>换人清单</h3>
                <ul>
                  <li v-for="change in garrisonChanges" :key="change.key">
                    <strong>{{ change.stageName }} · {{ change.title }}</strong>
                    <span v-if="change.removed.length">换下 {{ changeNames(change.removed) }}</span>
                    <span v-if="change.removed.length && change.added.length" aria-hidden="true"> → </span>
                    <span v-if="change.added.length">
                      {{ change.removed.length ? '换上' : '补入' }} {{ changeNames(change.added) }}
                    </span>
                  </li>
                </ul>
              </div>
              <button
                type="button" class="tsf-btn-ghost"
                :disabled="hasRecordedGarrison && !garrisonChanges.length"
                @click="recordGarrison"
              >{{ hasRecordedGarrison && !garrisonChanges.length ? '已记录实际镇守' : '我已按此镇守' }}</button>
            </div>
          </section>
        </aside>

        <section v-if="viewState === 'loading'" class="tsf-skeleton" aria-busy="true">
          <span class="sr-only skeleton-status" role="status">正在读取密探记录并计算泰山府镇守排布…</span>
          <div class="skeleton-panel tsf-sk-overview">
            <div class="tsf-sk-top">
              <div class="tsf-sk-verdict">
                <div class="skeleton-fill tsf-sk-badge"></div>
                <div class="skeleton-fill skeleton-title"></div>
                <div class="skeleton-fill skeleton-line skeleton-short"></div>
              </div>
              <div class="tsf-sk-actions">
                <div class="skeleton-fill tsf-sk-pill"></div>
                <div class="skeleton-fill tsf-sk-pill"></div>
              </div>
            </div>
            <div class="tsf-sk-stages" :style="{ '--tsf-stage-count': currentRule.stages.length }">
              <div v-for="n in currentRule.stages.length" :key="n" class="skeleton-fill tsf-sk-stage-cell"></div>
            </div>
          </div>

          <div class="tsf-stages-grid">
            <div v-for="n in currentRule.stages.length" :key="n" class="skeleton-panel tsf-sk-stage-card">
              <div class="skeleton-fill skeleton-title"></div>
              <div v-for="m in currentRule.stages[0].slots.length" :key="m" class="tsf-sk-cond">
                <div class="skeleton-fill skeleton-line skeleton-short"></div>
                <div class="tsf-sk-pair" :style="{ '--tsf-condition-seats': currentRule.perCondition }">
                  <div v-for="copy in currentRule.perCondition" :key="copy" class="skeleton-fill tsf-sk-seat"></div>
                </div>
              </div>
            </div>
          </div>
        </section>

        <!-- ===================== 状态 2：读取失败 ===================== -->
        <section v-else-if="viewState === 'error'" class="tsf-state-card is-error" role="alert">
          <div class="tsf-state-icon is-error" aria-hidden="true">
            <AlertTriangle :size="24" />
          </div>
          <div class="tsf-state-copy">
            <h2>暂时无法读取密探记录</h2>
            <p>{{ auth.isLoggedIn ? '请重新读取当前账号的密探数据。' : '登录已失效，请重新登录后读取密探数据。' }}</p>
            <div class="tsf-state-actions">
              <button v-if="auth.isLoggedIn" type="button" class="tsf-btn-primary" @click="retry">
                <RefreshCw :size="15" aria-hidden="true" />
                重新读取
              </button>
              <router-link v-else class="tsf-btn-primary" :to="{ path: '/login', query: { redirect: '/taishan' } }">重新登录</router-link>
            </div>
          </div>
        </section>

        <!-- ===================== 状态 3：零数据（账号未录入密探） ===================== -->
        <template v-else-if="viewState === 'empty'">
          <section class="tsf-state-card">
            <div class="tsf-state-icon" aria-hidden="true">
              <BookUser :size="24" />
            </div>
            <div class="tsf-state-copy">
              <h2>{{ account ? '当前账号还没有录入密探' : '还没有游戏账号' }}</h2>
              <p>{{ account ? '先去密探名册录入已拥有的密探，回来即可查看镇守排布。' : '在密探名册中创建游戏账号并录入密探后，即可查看镇守排布。' }}</p>
              <div class="tsf-state-actions">
                <router-link class="tsf-btn-primary" to="/operator">
                  去密探名册录入
                  <ArrowRight :size="15" aria-hidden="true" />
                </router-link>
              </div>
            </div>
          </section>

          <section class="tsf-rule-preview" aria-labelledby="rule-preview-title">
            <div class="tsf-preview-head">
              <h3 id="rule-preview-title">{{ currentRule.name }} · 镇守条件速览</h3>
              <p>{{ currentRule.note }}<template v-if="currentRule.pending"> · {{ currentRule.pending }}</template></p>
            </div>
            <div class="tsf-preview-grid">
              <article v-for="(st, idx) in currentRule.stages" :key="idx" class="tsf-preview-stage">
                <div class="tsf-preview-stage-head">
                  <strong>{{ st.name }}</strong>
                  <small v-if="st.minLevel">Lv≥{{ st.minLevel }} · 每项 {{ currentRule.perCondition }} 人</small>
                  <small v-else>{{ st.slots.length }} 席组合条件</small>
                </div>
                <ul>
                  <li v-for="(slot, sIdx) in st.slots" :key="sIdx">
                    <template v-for="(chip, index) in conditionChips(slot)" :key="chip.kind">
                      <span v-if="index > 0" aria-hidden="true">+</span>
                      <img v-for="icon in chip.icons" :key="icon" class="tsf-prof-icon" :src="icon" alt="" width="15" height="15">
                      <span>{{ chip.text }}</span>
                    </template>
                  </li>
                </ul>
              </article>
            </div>
          </section>
        </template>

        <section v-else class="tsf-roster-section" aria-labelledby="tsf-roster-heading">
          <div class="tsf-roster-bar">
            <div class="tsf-roster-heading">
              <h2 id="tsf-roster-heading">镇守名单</h2>
              <small class="tsf-desktop-only">
                {{ onlyGaps ? '仅显示有空缺的关卡' : `已通关 ${clearedStages}/${plan.stages.length} 关 · ${plan.totalSeats} 席` }}
              </small>
              <small class="tsf-mobile-only">
                {{ onlyGaps ? '仅显示空缺' : showAllMobile ? `已展开全部 ${plan.stages.length} 关` : `正在查看 ${plan.stages[activeStageIdx]?.name}` }}
              </small>
            </div>

            <div class="tsf-roster-controls">
              <button
                v-if="!plan.isFull"
                type="button"
                class="tsf-chip-btn touch-target"
                :aria-pressed="onlyGaps"
                @click="toggleOnlyGaps"
              >只看空缺（{{ plan.missingTotal }}）</button>

              <button
                v-if="!onlyGaps"
                type="button"
                class="tsf-chip-btn tsf-mobile-only touch-target"
                :aria-pressed="showAllMobile"
                @click="showAllMobile = !showAllMobile"
              >{{ showAllMobile ? '单关查看' : `展开全 ${plan.stages.length} 关` }}</button>
            </div>
          </div>

          <!-- 关卡列表（桌面 2 列网格展示全关；手机默认只展当前选中的 1 关，彻底告别 40 人长列表） -->
          <div class="tsf-stages-grid">
            <article
              v-for="st in renderedStages"
              :id="`stage-${st.idx}`"
              :key="st.idx"
              class="tsf-stage-card"
              :class="{
                'is-mobile-hidden': !showAllMobile && !onlyGaps && st.idx !== activeStageIdx,
                'is-highlighted': focusedStageIdx === st.idx,
                'is-locked': st.locked,
              }"
            >
              <header class="tsf-stage-head">
                <div class="tsf-stage-title">
                  <h3>{{ st.name }}</h3>
                  <span v-if="st.minLevel" class="tsf-req-pill">Lv≥{{ st.minLevel }}</span>
                  <span v-else class="tsf-req-pill">每席条件须同时满足</span>
                </div>
                <span v-if="st.locked" class="tsf-stage-tally is-locked">通关后再镇守</span>
                <span v-else class="tsf-stage-tally" :class="st.missing === 0 ? 'is-full' : 'is-gap'">
                  {{ st.missing === 0 ? `${st.filled}/${st.total} 已满` : `${st.filled}/${st.total} · 缺 ${st.missing}` }}
                </span>
              </header>

              <!-- 角之分野（每条件 2 人：5 条条件轨 × 双列密探小格） -->
              <ul v-if="st.locked" class="tsf-locked-conditions">
                <li v-for="cond in st.conditions" :key="cond.key">
                  <img v-for="icon in cond.chips[0]?.icons" :key="icon" class="tsf-prof-icon" :src="icon" alt="" width="15" height="15">
                  {{ cond.title }}
                </li>
              </ul>
              <div v-else-if="currentRule.perCondition > 1" class="tsf-cond-list">
                <div
                  v-for="cond in visibleConditions(st)"
                  :key="cond.key"
                  class="tsf-cond-block"
                  :class="{ 'has-gap': cond.missing > 0 }"
                >
                  <div class="tsf-cond-head">
                    <span class="tsf-cond-label" :data-kind="cond.chips[0]?.kind">
                      <img v-for="icon in cond.chips[0]?.icons" :key="icon" class="tsf-prof-icon" :src="icon" alt="" width="15" height="15">
                      {{ cond.title }}
                    </span>
                    <span class="tsf-cond-tally" :class="{ 'is-gap': cond.missing > 0 }">
                      {{ cond.missing === 0 ? `${cond.filled}/${cond.total}` : `缺 ${cond.missing}` }}
                    </span>
                  </div>

                  <div class="tsf-seat-pair">
                    <template v-for="seat in cond.seats" :key="seat.key">
                      <!-- 已排密探小格 -->
                      <button
                        v-if="seat.filled"
                        type="button"
                        class="tsf-seat" :id="`seat-${seat.key}`"
                        :class="{ 'is-manual': seat.agent.isManual, 'is-flash': highlightedSeatKey === seat.key }"
                        :aria-label="`${seat.agent.name}，${seat.verifyText}${seat.agent.isManual ? '，手填面板' : ''}，校准面板或加入下一场出战名单`"
                        @click="openPanelSheet(seat.agent.id)"
                      >
                        <TaishanAvatar class="tsf-seat-av" :agent="seat.agent" :size="36" lazy />
                        <span class="tsf-seat-info">
                          <span class="tsf-seat-name">
                            <strong>{{ seat.agent.name }}</strong>
                            <span v-if="seat.agent.isManual" class="tsf-manual-label">手填</span>
                          </span>
                          <small class="tsf-seat-verify"><span class="tsf-verify-narrow">{{ seat.primaryStat }}</span><span class="tsf-verify-detail">{{ seat.verifyText }}</span></small>
                        </span>
                      </button>

                      <!-- 空缺小格 -->
                      <button
                        v-else
                        type="button"
                        class="tsf-seat is-empty" :id="`seat-${seat.key}`"
                        :class="{ 'is-flash': highlightedSeatKey === seat.key }"
                        @click="onClickEmptySeat(seat)"
                      >
                        <span class="tsf-empty-mark" aria-hidden="true">空</span>
                        <span class="tsf-seat-info">
                          <span class="tsf-seat-name">
                            <strong>空缺</strong>
                          </span>
                          <small class="tsf-seat-verify is-gap-hint">
                            <template v-if="seat.suggestion?.kind === 'missing-panel'">
                              补填 {{ seat.suggestion.agent.name }} 面板
                            </template>
                            <template v-else-if="seat.suggestion?.agent">
                              推 {{ seat.suggestion.agent.name }}
                            </template>
                            <template v-else>
                              暂无候选
                            </template>
                          </small>
                        </span>
                      </button>
                    </template>
                  </div>
                </div>
              </div>

              <!-- 六关制（每条件 1 人：5 条组合条件行） -->
              <div v-else class="tsf-combo-list">
                <div
                  v-for="cond in visibleConditions(st)"
                  :key="cond.key"
                  :id="`seat-${cond.seats[0].key}`" class="tsf-combo-row"
                  :class="{
                    'is-empty': cond.missing > 0,
                    'is-flash': highlightedSeatKey === cond.seats[0]?.key,
                  }"
                >
                  <div class="tsf-combo-reqs" aria-label="需同时满足的条件">
                    <template v-for="(chip, cIdx) in cond.chips" :key="cIdx">
                      <span v-if="cIdx > 0" class="tsf-combo-plus" aria-hidden="true">+</span>
                      <span class="tsf-combo-chip" :data-kind="chip.kind">
                        <img v-for="icon in chip.icons" :key="icon" class="tsf-prof-icon" :src="icon" alt="" width="15" height="15">
                        {{ chip.text }}
                      </span>
                    </template>
                  </div>

                  <button
                    v-if="cond.seats[0]?.filled"
                    type="button"
                    class="tsf-combo-agent"
                    :class="{ 'is-manual': cond.seats[0].agent.isManual }"
                    @click="openPanelSheet(cond.seats[0].agent.id)"
                  >
                    <TaishanAvatar :agent="cond.seats[0].agent" :size="34" lazy />
                    <span class="tsf-seat-info">
                      <span class="tsf-seat-name">
                        <strong>{{ cond.seats[0].agent.name }}</strong>
                        <span v-if="cond.seats[0].agent.isManual" class="tsf-manual-label">手填</span>
                      </span>
                      <small class="tsf-seat-verify">{{ cond.seats[0].verifyText }}</small>
                    </span>
                  </button>

                  <button
                    v-else
                    type="button"
                    class="tsf-combo-agent is-empty"
                    @click="onClickEmptySeat(cond.seats[0])"
                  >
                    <span class="tsf-empty-mark" aria-hidden="true">空</span>
                    <span class="tsf-seat-info">
                      <span class="tsf-seat-name"><strong>空缺</strong></span>
                      <small class="tsf-seat-verify is-gap-hint">
                        <template v-if="cond.seats[0]?.suggestion?.agent">
                          {{ cond.seats[0].suggestion.agent.name }} · {{ cond.seats[0].suggestion.actionText }}
                        </template>
                        <template v-else>暂无可用密探</template>
                      </small>
                    </span>
                  </button>
                </div>
              </div>
            </article>
          </div>

          <!-- 手机单关模式下的底部上一关/下一关快捷翻页 -->
          <nav
            v-if="!showAllMobile && !onlyGaps"
            class="tsf-mobile-stage-pager tsf-mobile-only"
            aria-label="切换关卡"
          >
            <button
              type="button"
              class="tsf-pager-btn"
              :disabled="activeStageIdx <= 0"
              @click="onSelectStage(activeStageIdx - 1, true)"
            >
              <ChevronLeft :size="15" aria-hidden="true" />
              {{ activeStageIdx > 0 ? plan.stages[activeStageIdx - 1].name : '已是第一关' }}
            </button>
            <span class="tsf-pager-pos">{{ activeStageIdx + 1 }} / {{ plan.stages.length }}</span>
            <button
              type="button"
              class="tsf-pager-btn"
              :disabled="activeStageIdx >= plan.stages.length - 1"
              @click="onSelectStage(activeStageIdx + 1, true)"
            >
              {{ activeStageIdx < plan.stages.length - 1 ? plan.stages[activeStageIdx + 1].name : '已是最后一关' }}
              <ChevronRight :size="15" aria-hidden="true" />
            </button>
          </nav>

          <p class="tsf-roster-footnote">
            同一密探仅镇守一个席位。点密探可校准面板或加入下一场出战名单。
          </p>
        </section>
      </div>
    </main>

    <ReserveSheet
      v-if="lineupSheetOpen && viewState === 'ready'"
      :key="battleKey"
      :rule="currentRule"
      :box="effectiveBox"
      :battle-name="battleName"
      :cleared-stages="clearedStages"
      :actual-garrison="actualGarrison"
      :lineup-ids="activeLineupIds"
      @close="lineupSheetOpen = false"
      @apply="applyLineup"
    />

    <!-- 弹层 2：面板数值校准 -->
    <PanelEditSheet
      v-if="panelSheetOpen && viewState === 'ready'"
      :box="effectiveBox"
      :initial-agent-id="panelEditAgentId"
      :lineup-ids="activeLineupIds"
      :battle-name="battleName"
      :assigned-map="plan.assignedMap"
      @close="closePanelSheet"
      @save="savePanelOverride"
      @reset="resetPanelOverride"
      @reset-all="resetAllPanelOverrides"
      @toggle-lineup="toggleLineupAgent"
    />
  </div>
</template>

<script setup>
import { computed, nextTick, onScopeDispose, ref, shallowRef, watch } from 'vue'
import {
  AlertCircle, AlertTriangle, ArrowRight, BookUser, Check, ChevronDown,
  ChevronLeft, ChevronRight, ChevronUp, Info, Lock, RefreshCw, Shield, SlidersHorizontal, Sparkles,
} from '@lucide/vue'
import { listAccounts } from '../../api/accounts.js'
import { getCurrentOperatorPanels, getOperatorCatalog, getOperatorCurrent } from '../../api/operator.js'
import { avatarUrl } from '../../api/request.js'
import CompactToolHeader from '../../components/CompactToolHeader.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import PanelEditSheet from '../../components/taishan/PanelEditSheet.vue'
import ReserveSheet from '../../components/taishan/ReserveSheet.vue'
import TaishanAvatar from '../../components/taishan/TaishanAvatar.vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { TAISHAN_RULES } from '../../data/taishanGarrison.js'
import { useAccountListUpdates } from '../../store/accountList.js'
import { activeAccount } from '../../store/activeAccount.js'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '../../utils/authPermissions.js'
import { battleStorageScope } from '../../utils/battleDraft.js'
import { dialog } from '../../utils/dialog.js'
import { calculateOperatorCombatStats, normalizeOperatorCombatStats } from '../../utils/operatorCombatStats.js'
import { isOperatorOwned, subProfList, tokens } from '../../utils/operatorFilters.js'
import { operatorLevelBreakthroughStage } from '../../utils/operatorGrowthRules.js'
import { operatorHuaji } from '../../utils/operatorHuaji.js'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'
import { applyPanelOverrides, conditionChips, panelValue, solveGarrison } from '../../utils/taishanPlanner.js'

const { isPhone } = useViewportTier()
const owner = computed(() => auth.isLoggedIn ? auth.userInfo?.id : null)
const accounts = shallowRef(null)
const account = computed(() => accounts.value?.find(item => item.id === activeAccount.id))
const accountId = computed(() => account.value?.id)
const game = computed(() => accountId.value ? account.value.game || activeAccount.gameFor(accountId.value) : '')
const accountsLoading = ref(false)
const accountError = ref('')
const storageKey = computed(() => owner.value && accountId.value
  ? 'yh_taishan:v1:' + battleStorageScope(owner.value, accountId.value) : '')
const rawBox = shallowRef([])
const savedProgress = ref(null)
const battleLineups = shallowRef({})
const recordedGarrisons = shallowRef({})
const panelOverrides = shallowRef({})
const boxState = ref('loading')
const viewState = computed(() => {
  if (!owner.value || accountError.value) return 'error'
  if (accountsLoading.value) return 'loading'
  if (accounts.value?.length === 0) return 'empty'
  return boxState.value
})

const ruleList = Object.values(TAISHAN_RULES).filter(rule => rule.enabled)
const currentRule = shallowRef(ruleList[0])
const clearedStages = computed(() => Math.min(savedProgress.value ?? currentRule.value.stages.length, currentRule.value.stages.length))
const isFinalBattle = computed(() => clearedStages.value === currentRule.value.stages.length)
const battleKey = computed(() => isFinalBattle.value ? 'final' : String(clearedStages.value + 1))
const battleName = computed(() => isFinalBattle.value ? '最终战' : `第 ${battleKey.value} 关`)
const actualGarrison = computed(() => recordedGarrisons.value[currentRule.value.id] ?? {})
const effectiveBox = computed(() => applyPanelOverrides(rawBox.value, panelOverrides.value))
const agentsById = computed(() => new Map(rawBox.value.map(agent => [agent.id, agent])))
const lineupIds = computed(() => battleLineups.value[battleKey.value] ?? [])
const lineupAgents = computed(() => lineupIds.value.map(id => agentsById.value.get(id)).filter(Boolean))
const activeLineupIds = computed(() => lineupAgents.value.map(agent => agent.id))
const plan = computed(() => solveGarrison(currentRule.value, effectiveBox.value, activeLineupIds.value, {
  clearedStages: clearedStages.value, actualGarrison: actualGarrison.value,
}))
const finalPreview = computed(() => {
  const finalIds = battleLineups.value.final
  if (isFinalBattle.value || !finalIds?.some(id => agentsById.value.has(id))) return null
  return solveGarrison(currentRule.value, effectiveBox.value, finalIds, { includeSuggestions: false })
})
const clearedConditions = computed(() => plan.value.stages.filter(stage => !stage.locked)
  .flatMap(stage => stage.conditions.map(condition => ({
    key: condition.key,
    stageName: stage.name,
    title: condition.title,
    ids: condition.seats.flatMap(seat => seat.agent ? [seat.agent.id] : []),
  }))))
const hasRecordedGarrison = computed(() => Object.keys(actualGarrison.value).length > 0)
const garrisonChanges = computed(() => {
  if (!hasRecordedGarrison.value) return []
  return clearedConditions.value.flatMap(condition => {
    const previous = actualGarrison.value[condition.key] ?? []
    const removed = previous.filter(id => !condition.ids.includes(id))
    const added = condition.ids.filter(id => !previous.includes(id))
    return removed.length || added.length ? [{ ...condition, removed, added }] : []
  })
})
const changeNames = ids => ids.map(id => agentsById.value.get(id)?.name ?? id).join('、')
const missingPanelCount = computed(() => effectiveBox.value.filter(agent => agent.needsPanel).length)
const manualOverrideCount = computed(() => effectiveBox.value.filter(agent => agent.isManual).length)
const gapStagesSummary = computed(() => plan.value.stages
  .filter(stage => stage.missing).map(stage => `${stage.name}缺 ${stage.missing}`).join(' · '))

const activeStageIdx = ref(0)
const focusedStageIdx = ref(null)
const highlightedSeatKey = ref('')
const showAllMobile = ref(false)
const onlyGaps = ref(false)
const adviceOpen = ref(true)
const showAllAdvice = ref(false)
const lineupSheetOpen = ref(false)
const panelSheetOpen = ref(false)
const panelEditAgentId = ref(null)
const notice = ref('')
let accountsRead = 0
let boxRead = 0
let noticeTimer
let flashTimer
onScopeDispose(() => {
  accountsRead += 1
  boxRead += 1
  clearTimeout(noticeTimer)
  clearTimeout(flashTimer)
})

const adviceHeadline = computed(() => {
  const first = plan.value.suggestions[0]
  return first?.agent ? `优先：${first.agent.name} ${first.actionText}` : first?.actionText
})
const visibleSuggestions = computed(() => showAllAdvice.value ? plan.value.suggestions : plan.value.suggestions.slice(0, 3))
const renderedStages = computed(() => onlyGaps.value ? plan.value.stages.filter(stage => stage.missing) : plan.value.stages)
const visibleConditions = stage => onlyGaps.value ? stage.conditions.filter(condition => condition.missing) : stage.conditions

function applyAccounts(rows) {
  if (!Array.isArray(rows)) throw new Error('游戏账号列表无效')
  activeAccount.syncAccounts(rows)
  if (!rows.some(item => item.id === activeAccount.id)) activeAccount.set(rows[0]?.id || '')
  accounts.value = rows
  accountsLoading.value = false
  accountError.value = ''
}

async function loadAccounts() {
  const user = owner.value
  const read = ++accountsRead
  accountsLoading.value = !!user
  accountError.value = ''
  if (!user) return
  try {
    const rows = await listAccounts(user)
    if (read === accountsRead && user === owner.value) applyAccounts(rows)
  } catch {
    if (read !== accountsRead || user !== owner.value) return
    accountsLoading.value = false
    accountError.value = '游戏账号读取失败'
  }
}

function readPreferences(key) {
  savedProgress.value = null
  battleLineups.value = {}
  recordedGarrisons.value = {}
  panelOverrides.value = {}
  if (!key) return
  try {
    const saved = JSON.parse(localStorage.getItem(key) || '{}')
    if (Number.isSafeInteger(saved?.clearedStages) && saved.clearedStages >= 0) {
      savedProgress.value = saved.clearedStages
    }
    battleLineups.value = readIdLists(saved?.battleLineups, battle => battle === 'final' || /^[1-9]\d*$/.test(battle))
    if (!Object.hasOwn(battleLineups.value, 'final') && Array.isArray(saved?.reservedIds)) {
      battleLineups.value.final = uniqueIds(saved.reservedIds)
    }
    recordedGarrisons.value = Object.fromEntries(Object.keys(TAISHAN_RULES).map(id => [
      id, readIdLists(saved?.actualGarrison?.[id], condition => /^\d+-\d+$/.test(condition)),
    ]))
    if (saved?.panelOverrides && typeof saved.panelOverrides === 'object' && !Array.isArray(saved.panelOverrides)) {
      panelOverrides.value = saved.panelOverrides
    }
  } catch {
    // 存储不可用时仍可查看当前账号的自动排布。
  }
}

function uniqueIds(values) {
  return [...new Set(values.filter(id => typeof id === 'string' && id))]
}

function readIdLists(value, validKey) {
  return Object.fromEntries(Object.entries(value ?? {})
    .filter(([key, ids]) => validKey(key) && Array.isArray(ids))
    .map(([key, ids]) => [key, uniqueIds(ids)]))
}

function savePreferences() {
  if (!storageKey.value) return
  try {
    localStorage.setItem(storageKey.value, JSON.stringify({
      clearedStages: savedProgress.value ?? clearedStages.value,
      battleLineups: battleLineups.value,
      actualGarrison: recordedGarrisons.value,
      panelOverrides: panelOverrides.value,
    }))
  } catch {
    void dialog.alert({ title: '浏览器存储不可用', message: '修改已用于当前排布。刷新或离开页面后需要重新设置。' })
  }
}

async function loadBox() {
  const user = owner.value
  const id = accountId.value
  const version = game.value
  const read = ++boxRead
  const isCurrent = () => read === boxRead && user === owner.value && id === accountId.value && version === game.value
  rawBox.value = []
  boxState.value = 'loading'
  if (!user || !id) return
  try {
    const [catalog, snapshots] = await Promise.all([
      getOperatorCatalog(),
      getOperatorCurrent({ accountId: id, game: version }, { fresh: true }),
    ])
    if (!isCurrent()) return
    if (!Array.isArray(catalog?.operators) || !Array.isArray(snapshots) || snapshots.some(snapshot =>
      snapshot?.account_id !== id || String(snapshot.user_id) !== String(user) ||
      !snapshot.entries || typeof snapshot.entries !== 'object' || Array.isArray(snapshot.entries)
    )) throw new Error('密探记录响应无效')

    const metadata = new Map(catalog.operators.map(entry => [entry.operatorId || entry.operator_id || entry.id, entry]))
    const entries = Object.assign(Object.create(null), ...snapshots.map(snapshot => snapshot.entries))
    const owned = Object.entries(entries).filter(([, entry]) => isOperatorOwned(entry))
    let panels = {}
    if (owned.length && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.OPERATOR_PANEL_USE)) {
      panels = await getCurrentOperatorPanels(id, owned.map(([operatorId]) => operatorId)).catch(() => ({}))
    }
    if (!isCurrent()) return
    rawBox.value = owned.map(([operatorId, entry]) => {
      const operator = metadata.get(operatorId)
      const stored = normalizeOperatorCombatStats(entry.combat_stats, operator?.oddity_schema)
      const stones = Object.fromEntries((entry.star_stones ?? []).map(({ type, name, level }) => [type, { name, level }]))
      const { attack, hp } = calculateOperatorCombatStats({
        stored,
        input: {
          operatorName: operator?.name || operatorId,
          level: entry.level,
          elite: entry.elite,
          starLevel: entry.star_level,
          huaji: operatorHuaji({ ...operator, ...entry }),
          levelBreakthroughStage: operatorLevelBreakthroughStage(entry),
          stones,
          oddities: stored.oddities,
        },
        serverResult: panels[operatorId],
        allowAutomatic: account.value.operator_panel_auto_fill !== false,
      })
      return {
        id: operatorId,
        characterId: operator?.sp_of || operator?.spOf || operatorId,
        name: operator?.name || operatorId,
        avatar: operator?.avatar ? avatarUrl(operator.avatar) : resolveOperatorPortrait(operatorId, operator),
        prof: tokens(operator?.prof),
        subProf: subProfList(operator),
        level: panelValue(entry.level) || null,
        attack,
        hp,
      }
    })
    if (owned.length) {
      boxState.value = 'ready'
      selectFirstGap()
    } else {
      boxState.value = 'empty'
    }
  } catch {
    if (isCurrent()) boxState.value = 'error'
  }
}

watch(owner, () => {
  accounts.value = null
  void loadAccounts()
}, { immediate: true, flush: 'sync' })
useAccountListUpdates(rows => {
  if (!owner.value) return
  accountsRead += 1
  applyAccounts(rows)
})
watch([storageKey, game], ([key], previous) => {
  if (key !== previous?.[0]) readPreferences(key)
  lineupSheetOpen.value = false
  closePanelSheet()
  notice.value = ''
  showAllMobile.value = false
  resetStageView()
  void loadBox()
}, { immediate: true, flush: 'sync' })
watch(() => viewState.value === 'ready' && plan.value.isFull, full => {
  if (full) onlyGaps.value = false
})

function retry() {
  if (accountError.value) void loadAccounts()
  else void loadBox()
}

function showNotice(message) {
  clearTimeout(noticeTimer)
  notice.value = message
  noticeTimer = setTimeout(() => { notice.value = '' }, 3600)
}

function resetStageView() {
  activeStageIdx.value = 0
  focusedStageIdx.value = null
  highlightedSeatKey.value = ''
  onlyGaps.value = false
  adviceOpen.value = true
  showAllAdvice.value = false
}

function selectFirstGap() {
  activeStageIdx.value = plan.value.stages.find(stage => stage.missing)?.idx ?? (isFinalBattle.value ? 0 : clearedStages.value)
}

function changeProgress(event) {
  savedProgress.value = Number(event.target.value)
  resetStageView()
  selectFirstGap()
  savePreferences()
}

function switchRule(id) {
  const rule = ruleList.find(option => option.id === id)
  if (!rule || rule === currentRule.value) return
  currentRule.value = rule
  resetStageView()
  if (viewState.value === 'ready') selectFirstGap()
}

function scrollToItem(id, block) {
  nextTick(() => {
    const behavior = window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth'
    document.getElementById(id)?.scrollIntoView({ behavior, block })
  })
}

function onSelectStage(idx, fromPager = false) {
  activeStageIdx.value = idx
  focusedStageIdx.value = idx
  if (!plan.value.stages[idx].missing) onlyGaps.value = false
  if (!isPhone.value || fromPager || showAllMobile.value || onlyGaps.value) {
    scrollToItem(`stage-${idx}`, fromPager ? 'start' : 'nearest')
  }
}

function toggleOnlyGaps() {
  onlyGaps.value = !onlyGaps.value
  if (onlyGaps.value) selectFirstGap()
}

function locateSeat(stageIdx, seatKey) {
  onlyGaps.value = false
  activeStageIdx.value = stageIdx
  focusedStageIdx.value = stageIdx
  highlightedSeatKey.value = seatKey
  clearTimeout(flashTimer)
  flashTimer = setTimeout(() => { highlightedSeatKey.value = '' }, 2400)
  scrollToItem(`seat-${seatKey}`, 'center')
}

function onClickEmptySeat(seat) {
  const suggestion = seat.suggestion
  if (suggestion?.kind === 'missing-panel') openPanelSheet(suggestion.agent.id)
  else {
    adviceOpen.value = true
    showAllAdvice.value = true
    scrollToItem('tsf-advice-panel', 'nearest')
  }
}

function saveLineup(ids) {
  battleLineups.value = { ...battleLineups.value, [battleKey.value]: ids }
  savePreferences()
}

function applyLineup(nextIds) {
  saveLineup([...lineupIds.value.filter(id => !agentsById.value.has(id)), ...nextIds])
  lineupSheetOpen.value = false
  showNotice(`已更新${battleName.value}出战名单（${nextIds.length} 人） · ${planStatus()}`)
}

function recordGarrison() {
  const recorded = Object.fromEntries(clearedConditions.value.map(({ key, ids }) => [key, ids]))
  recordedGarrisons.value = {
    ...recordedGarrisons.value,
    [currentRule.value.id]: { ...actualGarrison.value, ...recorded },
  }
  savePreferences()
  showNotice('已记录当前实际镇守')
}

function openPanelSheet(agentId) {
  panelEditAgentId.value = agentId
  panelSheetOpen.value = true
}

function closePanelSheet() {
  panelSheetOpen.value = false
  panelEditAgentId.value = null
}

function planStatus() {
  const { filledTotal, totalSeats, missingTotal, isFull } = plan.value
  if (!totalSeats) return '当前无需镇守'
  return isFull ? '镇守已排满' : `当前 ${filledTotal}/${totalSeats}，差 ${missingTotal} 席`
}

function savePanelOverride({ id, attack, hp }) {
  if (attack == null && hp == null) {
    resetPanelOverride(id)
    return
  }
  panelOverrides.value = { ...panelOverrides.value, [id]: { attack, hp } }
  savePreferences()
  const agent = rawBox.value.find(item => item.id === id)
  showNotice(`已校准 ${agent.name} 面板 · ${planStatus()}`)
}

function resetPanelOverride(id) {
  if (!Object.hasOwn(panelOverrides.value, id)) return
  const next = { ...panelOverrides.value }
  delete next[id]
  panelOverrides.value = next
  savePreferences()
  showNotice(`已恢复自动读取面板 · ${planStatus()}`)
}

function resetAllPanelOverrides() {
  panelOverrides.value = {}
  savePreferences()
  showNotice(`已恢复当前账号全部自动面板 · ${planStatus()}`)
}

function toggleLineupAgent(id) {
  const selected = lineupIds.value.includes(id)
  saveLineup(selected ? lineupIds.value.filter(item => item !== id) : [...lineupIds.value, id])
  const agent = rawBox.value.find(item => item.id === id)
  showNotice(`已将 ${agent.name} ${selected ? '移出' : '加入'}${battleName.value}出战名单 · ${planStatus()}`)
}
</script>

<style src="./taishanPage.css"></style>
<style src="./taishanPageDesktop.css"></style>
<style src="./taishanPageMobile.css"></style>
