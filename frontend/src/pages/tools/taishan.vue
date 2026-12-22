<template>
  <div class="page-taishan" @click="closeMenuOnOutside">
    <main id="main-content" class="tsf-content">
      <!-- 极简顶栏：只留标题 + 出战 + 更多 -->
      <header class="wrap v4-header">
        <div class="v4-header-left">
          <h1>泰山府镇守</h1>
          <span class="v4-rule-sub">{{ currentRule.name }} · {{ battleSummary }}</span>
        </div>

        <div class="v4-header-actions">
          <DataAccountContextBar
            v-if="auth.isLoggedIn"
            class="v4-account-tag"
            compact :accounts="accounts || []" :account-id="accountId || ''" :game="game || ''"
            :is-logged-in="auth.isLoggedIn" :loading="accountsLoading" :error="accountError"
          />

          <button
            type="button"
            class="v4-lineup-btn touch-target"
            :disabled="viewState !== 'ready'"
            @click="lineupSheetOpen = true"
          >
            <span v-if="lineupAgents.length" class="tsf-avatar-stack" aria-hidden="true">
              <TaishanAvatar v-for="ag in lineupAgents.slice(0, 3)" :key="ag.id" :agent="ag" :size="20" />
            </span>
            <Shield v-else :size="15" aria-hidden="true" />
            <span>{{ battleName }}出战</span>
            <span class="v4-lineup-count">{{ lineupAgents.length }}人</span>
          </button>

          <div ref="moreWrapRef" class="v4-more-wrap" @keydown.esc.stop.prevent="closeMoreMenu()" @focusout="onMoreFocusOut">
            <button
              type="button"
              ref="moreButton"
              class="v4-more-btn touch-target"
              :disabled="viewState !== 'ready'"
              :aria-expanded="moreMenuOpen"
              aria-controls="tsf-more-actions"
              :aria-label="moreHasBadge ? '更多，有待处理事项' : undefined"
              @click.stop="moreMenuOpen = !moreMenuOpen"
            >
              <span>更多</span>
              <span class="v4-more-dot" :class="{ 'is-hidden': !moreHasBadge }" aria-hidden="true"></span>
              <MoreHorizontal :size="15" aria-hidden="true" />
            </button>

            <div v-if="moreMenuOpen" id="tsf-more-actions" class="v4-more-menu" role="group" aria-label="更多操作" @click.stop>
              <button type="button" class="v4-more-item" @click="onMoreAction('panel')">
                <span class="v4-more-item-left"><SlidersHorizontal :size="14" aria-hidden="true" />面板校准</span>
                <small v-if="missingPanelIds.size" class="is-alert">{{ missingPanelIds.size }} 待核</small>
                <small v-else-if="manualOverrideCount">已改 {{ manualOverrideCount }}</small>
              </button>

              <button type="button" class="v4-more-item" @click="onMoreAction('advice')">
                <span class="v4-more-item-left"><Sparkles :size="14" aria-hidden="true" />培养建议</span>
                <small :class="{ 'is-alert': suggestions.length }">
                  {{ suggestions.length ? `${suggestions.length} 条` : '无' }}<template v-if="skippedTrainingIds.length"> · 跳过 {{ skippedTrainingIds.length }}</template>
                </small>
              </button>

              <button type="button" class="v4-more-item" @click="onMoreAction('changes')">
                <span class="v4-more-item-left"><ArrowLeftRight :size="14" aria-hidden="true" />换人清单</span>
                <small>{{ garrisonChanges.length ? `${garrisonChanges.length} 项` : '无变动' }}</small>
              </button>

              <button
                type="button"
                class="v4-more-item"
                :disabled="!pinCount"
                @click="onMoreAction('clear-pins')"
              >
                <span class="v4-more-item-left"><PinOff :size="14" aria-hidden="true" />清除指定</span>
                <small>{{ pinCount ? `${pinCount} 格` : '无' }}</small>
              </button>

              <button
                v-for="rule in otherRules" :key="rule.id"
                type="button" class="v4-more-item" @click="switchRule(rule)"
              ><span class="v4-more-item-left">{{ rule.name }}</span><small>{{ rule.period }}</small></button>

              <div class="v4-more-sep" role="separator"></div>

              <button
                type="button"
                class="v4-more-item"
                @click="onMoreAction('relock')"
              >
                <span class="v4-more-item-left"><Lock :size="14" aria-hidden="true" />调整已通关关数</span>
                <small>已通 {{ clearedStages }} 关</small>
              </button>

              <button type="button" class="v4-more-item" @click="onMoreAction('new-period')">
                <span class="v4-more-item-left"><RotateCcw :size="14" aria-hidden="true" />开始新一期</span>
              </button>
            </div>
          </div>
        </div>
      </header>

      <div v-if="notice" class="v4-toast" role="status">{{ notice }}</div>

      <div v-if="viewState !== 'ready'" class="wrap v4-body v4-states">
        <template v-if="viewState === 'loading'">
          <span class="sr-only" role="status">正在读取密探记录</span>
          <div class="v4-stage-tabs" :style="{ '--tsf-stage-count': currentRule.stages.length }" aria-hidden="true">
            <div v-for="stage in currentRule.stages" :key="stage.name" class="skeleton-fill v4-stage-tab"></div>
          </div>
          <div class="tsf-stage-card v4-stage-card" aria-hidden="true">
            <div class="skeleton-fill skeleton-title"></div>
            <div class="tsf-cols">
              <div v-for="n in currentRule.stages[0].slots.length" :key="n" class="tsf-col">
                <div class="skeleton-fill skeleton-line"></div>
                <div class="skeleton-fill skeleton-line"></div>
                <div class="tsf-col-seats">
                  <div v-for="copy in currentRule.perCondition" :key="copy" class="tsf-col-seat">
                    <span class="skeleton-fill tsf-col-av"></span>
                    <span class="skeleton-fill skeleton-line skeleton-short"></span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </template>
        <section v-else-if="viewState === 'error'" class="tsf-state-card is-error" role="alert">
          <div class="tsf-state-icon is-error" aria-hidden="true">
            <AlertTriangle :size="24" />
          </div>
          <div class="tsf-state-copy">
            <template v-if="resolvedErrorKind === 'compat'">
              <h2>当前浏览器暂不支持此功能</h2>
              <p>请更新浏览器，或复制网址到其他浏览器打开。已保存的密探数据不会丢失。</p>
            </template>
            <template v-else-if="resolvedErrorKind === 'render'">
              <h2>页面处理密探数据时遇到异常</h2>
              <p>已保存的密探数据不会丢失。请刷新重试，或复制网址到其他浏览器打开。</p>
            </template>
            <template v-else>
              <h2>暂时无法读取密探记录</h2>
              <p>{{ resolvedErrorKind === 'auth' ? '登录已失效，请重新登录后读取密探数据。' : '请重新读取当前账号的密探数据。' }}</p>
            </template>
            <div class="tsf-state-actions">
              <router-link v-if="resolvedErrorKind === 'auth'" class="tsf-btn-primary" :to="{ path: '/login', query: { redirect: '/taishan' } }">重新登录</router-link>
              <template v-else>
                <button v-if="resolvedErrorKind !== 'compat'" type="button" class="tsf-btn-primary" @click="retry">
                  <RefreshCw :size="15" aria-hidden="true" />
                  重新读取
                </button>
                <button
                  v-if="resolvedErrorKind === 'compat' || resolvedErrorKind === 'render'" type="button"
                  class="tsf-copy-url" :class="resolvedErrorKind === 'compat' ? 'tsf-btn-primary' : 'tsf-btn-ghost'"
                  @click="copyUrl"
                >
                  <Check v-if="copiedUrl" :size="15" aria-hidden="true" />
                  <Copy v-else :size="15" aria-hidden="true" />
                  <span aria-live="polite">{{ copiedUrl ? '已复制网址' : '复制当前网址' }}</span>
                </button>
                <button v-if="resolvedErrorKind === 'compat'" type="button" class="tsf-btn-ghost" @click="retry">
                  <RefreshCw :size="15" aria-hidden="true" />
                  重新读取
                </button>
              </template>
            </div>
          </div>
        </section>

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

      </div>

      <div v-else class="wrap v4-body">
        <!-- 关卡页签一条：切关 + 点锁住的关解锁通关 -->
        <nav class="v4-stage-tabs" aria-label="镇守关卡" :style="{ '--tsf-stage-count': stages.length }">
          <button
            v-for="st in stages"
            :key="st.idx"
            type="button"
            class="v4-stage-tab"
            :class="{
              'is-selected': !st.locked && activeStageIdx === st.idx,
              'is-done': st.done,
              'is-locked': st.locked,
              'is-waiting': st.waiting,
            }"
            :aria-current="!st.locked && activeStageIdx === st.idx ? 'step' : undefined"
            :aria-label="st.locked ? `${st.name}，解锁` : `${st.name}，${stageTopStatus(st)}`"
            @click="onClickStageTab(st)"
          >
            <span>{{ st.name }}</span>
            <Lock v-if="st.locked" :size="12" aria-hidden="true" />
            <span v-else-if="st.done" class="v4-tab-check" aria-label="已完成">
              <Check :size="11" :stroke-width="3" aria-hidden="true" />
            </span>
            <span v-else-if="st.waiting" class="v4-tab-waiting">{{ st.waitingLabel }}</span>
            <span v-else-if="st.canPass" class="v4-tab-ready">可完成</span>
            <span v-else class="v4-tab-gap">差{{ st.gapCount }}</span>
          </button>
        </nav>

        <!-- 主舞台：只放当前这一关的一张干净卡片 -->
        <div class="v4-card-wrap">
          <article v-if="!activeStage" class="tsf-stage-card v4-stage-card">
            <p class="tsf-roster-footnote">第 1 关打完后再排镇守。点上方「第一关」解锁。</p>
          </article>

          <article
            v-else
            :id="`stage-${activeStage.idx}`"
            class="tsf-stage-card v4-stage-card"
            :class="{ 'is-done': activeStage.done }"
          >
            <div class="v4-card-scroll">
              <!-- 精简元信息行（不重复关卡大标题） -->
              <div class="v4-card-meta">
                <div class="v4-card-meta-left">
                  <span v-if="activeStage.minLevel" class="tsf-req-pill">Lv≥{{ activeStage.minLevel }}</span>
                  <span
                    class="v4-card-status"
                    :class="activeStage.waiting ? '' : activeStage.done || activeStage.canPass ? 'is-ok' : 'is-gap'"
                  >{{ stageTopStatus(activeStage) }}</span>
                </div>
                <span class="v4-card-hint">{{ activeStage.done ? '撤回后可以换人' : '点格子可换人或校准面板' }}</span>
              </div>

              <!-- 5 列生产头像网格：只留头像、名字、一行数值（需换星石在数值后加小星标） -->
              <div class="tsf-cols" :style="{ '--tsf-col-count': activeStage.conditions.length }">
                <section
                  v-for="cond in visibleColumns(activeStage)"
                  :key="cond.key"
                  class="tsf-col"
                  :class="{ 'has-gap': cond.missing > 0 || (!activeStage.done && cond.hasShort) }"
                  :aria-label="[cond.name || '职业/属性无要求', ...cond.reqs.map(req => req.long)].join('，')"
                >
                  <div class="tsf-col-cond">
                    <span v-if="cond.icons.length || cond.jobs.length" class="tsf-col-icons" aria-hidden="true">
                      <img v-for="icon in cond.icons" :key="icon" class="tsf-col-icon" :src="icon" alt="" width="26" height="26">
                      <span v-for="job in cond.jobs" :key="job" class="tsf-col-icon tsf-col-seal">{{ job.slice(0, 1) }}</span>
                    </span>
                    <strong class="tsf-col-name" :class="{ 'is-free': !cond.name }">
                      <template v-if="cond.name">{{ cond.name }}</template>
                      <template v-else><span class="tsf-free-long">职业/属性<br></span>无要求</template>
                    </strong>
                  </div>

                  <p class="tsf-col-reqs">
                    <span v-for="req in cond.reqs" :key="req.long">
                      <span class="tsf-req-long">{{ req.long }}</span><span class="tsf-req-short">{{ req.short }}</span>
                    </span>
                  </p>

                  <div class="tsf-col-seats">
                    <button
                      v-for="seat in cond.seats"
                      :id="`seat-${seat.key}`"
                      :key="seat.key"
                      type="button"
                      class="tsf-col-seat"
                      :class="{
                        'is-manual': seat.agent?.isManual,
                        'is-empty': !seat.filled,
                        'is-pinned': seat.pinned,
                        'is-borrowed': !activeStage.done && seat.seatKind === 'borrow',
                        'is-short': !activeStage.done && seat.seatKind === 'short',
                        'is-pending': !activeStage.done && seat.seatKind === 'pending',
                        'is-flash': highlightedSeatKey === seat.key,
                      }"
                      :aria-label="seatAriaLabel(activeStage, seat)"
                      aria-haspopup="dialog"
                      @click="openSeatPicker(seat)"
                    >
                      <span class="tsf-col-av" aria-hidden="true">
                        <TaishanAvatar v-if="seat.filled" :agent="seat.agent" :size="64" lazy />
                        <template v-else>空</template>
                        <span v-if="seat.pinned" class="tsf-pin-badge"><Pin :size="9" :stroke-width="2.6" /></span>
                      </span>
                      <span class="tsf-col-agent">{{ seat.filled ? seat.agent.name : '空缺' }}</span>
                      <small class="tsf-col-stat">
                        <span>{{ seatStatText(activeStage, seat) }}</span>
                        <Sparkles
                          v-if="!activeStage.done && seat.seatKind === 'borrow'"
                          :size="10"
                          :stroke-width="2.4"
                          class="v4-stat-star"
                          aria-hidden="true"
                        />
                      </small>
                    </button>
                  </div>
                </section>
              </div>

              <section v-if="activeStarRows.length" class="v4-swap-section" aria-labelledby="tsf-star-heading">
                <div class="v4-swap-head">
                  <strong id="tsf-star-heading">攻血格的主星</strong>
                  <small>只有主星影响攻血，点行可换人或校准</small>
                </div>
                <ul class="v4-swap-list">
                  <li v-for="row in activeStarRows" :key="row.seat.key">
                    <button type="button" class="v4-swap-row" :class="`is-${row.tone}`" aria-haspopup="dialog" @click="openSeatPicker(row.seat)">
                      <span class="v4-swap-left">
                        <span v-if="row.tone === 'borrow'" class="v4-swap-badge">要换</span>
                        <b>{{ row.seat.agent.name }}：</b>
                        <span class="v4-swap-stones">{{ row.stonesText }}</span>
                      </span>
                      <span class="v4-swap-result">→ {{ row.resultText }}</span>
                    </button>
                  </li>
                </ul>
              </section>

              <p v-if="activeStage.degraded" class="v4-degrade-note">
                星石暂时算不了，先按现有面板排。
              </p>

            </div>

            <!-- 桌面/平板底栏：唯一主按钮「这关放好了」或「撤回」 -->
            <footer class="v4-card-foot">
              <p class="v4-foot-msg" :class="footerTone(activeStage)">{{ footerText(activeStage) }}</p>

              <button
                v-if="activeStage.done"
                type="button"
                class="v4-revoke-btn touch-target"
                @click="revokeStageDone(activeStage.idx)"
              >
                <RotateCcw :size="13" aria-hidden="true" />
                撤回
              </button>
              <button
                v-else
                type="button"
                class="v4-primary-btn touch-target"
                :class="{ 'is-soft': !activeStage.canPass }"
                :disabled="activeStage.waiting || activeStage.filled < activeStage.total"
                @click="confirmStageDone(activeStage.idx)"
              >
                <Check v-if="!activeStage.waiting" :size="15" :stroke-width="2.6" aria-hidden="true" />
                {{ activeStage.completeLabel }}
              </button>
            </footer>
          </article>
        </div>
      </div>

      <!-- 手机底部固定栏：唯一主按钮「这关放好了」或「撤回」 -->
      <footer v-if="viewState === 'ready' && activeStage" class="v4-mobile-foot" aria-label="本关操作">
        <p class="v4-foot-msg" :class="footerTone(activeStage)">{{ mobileFooterText(activeStage) }}</p>

        <button
          v-if="activeStage.done"
          type="button"
          class="v4-revoke-btn touch-target"
          @click="revokeStageDone(activeStage.idx)"
        >
          <RotateCcw :size="13" aria-hidden="true" />
          撤回
        </button>
        <button
          v-else
          type="button"
          class="v4-primary-btn touch-target"
          :class="{ 'is-soft': !activeStage.canPass }"
          :disabled="activeStage.waiting || activeStage.filled < activeStage.total"
          @click="confirmStageDone(activeStage.idx)"
        >
          <Check v-if="!activeStage.waiting" :size="14" :stroke-width="2.6" aria-hidden="true" />
          {{ activeStage.completeLabel }}
        </button>
      </footer>
    </main>
    <SiteFooter />

    <div v-if="seatMessage && !pickedContext" class="sa-snack sa-page-snack" role="status">
      <span>{{ seatMessage }}</span>
      <button type="button" class="touch-target" @click="undoSeatAction">撤销</button>
    </div>

    <!-- 复用生产弹层：出战名单 -->
    <ReserveSheet
      v-if="lineupSheetOpen && viewState === 'ready'"
      :key="battleKey"
      :rule="currentRule"
      :box="effectiveBox"
      :battle-name="battleName"
      :preview="previewLineup"
      :completed-characters="completedCharacters"
      :star-data="borrowData"
      :final-preview="finalPreview"
      :lineup-ids="activeLineupIds"
      @close="lineupSheetOpen = false"
      @apply="applyLineup"
    />

    <!-- 点格子或主星行打开换人弹层 -->
    <SeatPickSheet
      v-if="pickedContext"
      :seat="pickedContext.seat"
      :title="seatTitle(pickedContext.seat)"
      :candidates="seatCandidates"
      :keep-label="battleAfter(pickedContext.stage.idx) === 'final' ? '留着打最终战' : '留着打下一关'"
      :current-can-battle="!!pickedContext.seat.agent && canJoinBattle(currentRule, pickedContext.seat.agent)"
      :snack="seatMessage"
      :star-hint="seatStarHint(pickedContext.seat)"
      :star-state="pickerStarState"
      :stage-done="pickedContext.stage.done"
      @close="closePicker()"
      @pick="pinSeat"
      @auto="unpinSeat"
      @keep="keepForBattle"
      @exclude="excludeHere"
      @skip="skipSuggestion"
      @restore="restoreCandidate"
      @restore-skip="restoreTraining"
      @undo="undoSeatAction"
      @edit-panel="editPickedPanel"
      @advice="showPickedSuggestion"
    />

    <!-- 复用生产弹层：面板校准 -->
    <PanelEditSheet
      v-if="panelSheetOpen"
      :box="effectiveBox"
      :missing-ids="missingPanelIds"
      :initial-agent-id="panelEditAgentId"
      :lineup-ids="activeLineupIds"
      :battle-name="battleName"
      :assigned-map="plan.assignedMap"
      :completed-characters="completedCharacters"
      :retrying="panelsRetrying"
      @close="closePanelSheet"
      @retry="loadBox({ refresh: true })"
      @save="savePanelOverride"
      @reset="resetPanelOverride"
      @reset-all="resetAllPanelOverrides"
      @toggle-lineup="toggleLineupAgent"
    />

    <!-- 从「更多」打开的培养建议 / 换人清单弹层 -->
    <MoreInfoSheet
      v-if="moreSheetMode"
      :key="moreSheetMode"
      :mode="moreSheetMode"
      :suggestions="suggestions"
      :skipped-ids="skippedTrainingIds"
      :training-agent="trainingAgent"
      :garrison-changes="garrisonChanges"
      :change-names="changeNames"
      @close="closeMoreSheet()"
      @open-panel="onMoreOpenPanel"
      @locate-seat="onMoreLocateSeat"
      @update:skipped-ids="saveSkippedTraining"
    />

  </div>
</template>

<script setup>
import SiteFooter from '@/components/SiteFooter.vue'
import { computed, nextTick, onScopeDispose, ref, shallowRef, watch } from 'vue'
import {
  AlertTriangle, ArrowLeftRight, ArrowRight, BookUser, Check, Copy, Lock, MoreHorizontal, Pin, PinOff,
  RefreshCw, RotateCcw, Shield, SlidersHorizontal, Sparkles,
} from '@lucide/vue'
import { listAccounts } from '../../api/accounts.js'
import { getCurrentOperatorPanels, getOperatorCatalog, getOperatorCurrent } from '../../api/operator.js'
import { avatarUrl } from '../../api/images.js'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import MoreInfoSheet from '../../components/taishan/MoreInfoSheet.vue'
import PanelEditSheet from '../../components/taishan/PanelEditSheet.vue'
import ReserveSheet from '../../components/taishan/ReserveSheet.vue'
import SeatPickSheet from '../../components/taishan/SeatPickSheet.vue'
import TaishanAvatar from '../../components/taishan/TaishanAvatar.vue'
import { TAISHAN_RULES } from '../../data/taishanGarrison.js'
import { useAccountListUpdates } from '../../store/accountList.js'
import { activeAccount } from '../../store/activeAccount.js'
import { auth } from '../../store/auth.js'
import { battleStorageScope } from '../../utils/battleDraft.js'
import { getBrowserCompatReport, isLikelyCompatError } from '../../utils/browserCompat.js'
import { copyText } from '../../utils/copyText.js'
import { dialog } from '../../utils/dialog.js'
import { calculateOperatorCombatStats, normalizeOperatorCombatStats } from '../../utils/operatorCombatStats.js'
import { isOperatorOwned, subProfList, tokens } from '../../utils/operatorFilters.js'
import { operatorLevelBreakthroughStage } from '../../utils/operatorGrowthRules.js'
import { operatorHuaji } from '../../utils/operatorHuaji.js'
import { operatorPanelHint } from '../../utils/operatorPanelRequest.js'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'
import {
  applyPanelOverrides, canJoinBattle, characterIdOf, conditionChips, formatNum, getDeficits,
  panelValue, primaryStat, solveGarrison, vacancyHint,
} from '../../utils/taishanPlanner.js'
import {
  allocateStageStars, borrowingTargets, cachedTaishanStars, equippedStoneText, fetchTaishanStars, manualPanel, readTaishanStars,
  seatStarTarget, starChoices, statField, stoneLabels, targetKey,
} from '../../utils/taishanStars.js'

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
const catalogById = shallowRef(new Map())
const savedProgress = ref(null)
const battleLineups = shallowRef({})
const recordedGarrisons = shallowRef({})
const completedGarrisons = shallowRef({})
const pinnedGarrisons = shallowRef({})
const excludedGarrisons = shallowRef({})
const skipTraining = shallowRef({})
const panelOverrides = shallowRef({})
const boxState = ref('loading')
const boxErrorKind = ref('')
const resolvedErrorKind = computed(() => (!auth.isLoggedIn || !owner.value) ? 'auth' : (boxErrorKind.value || 'network'))
const copiedUrl = ref(false)
let copyTimer

async function copyUrl() {
  try {
    copiedUrl.value = await copyText(location.href)
    clearTimeout(copyTimer)
    copyTimer = setTimeout(() => { copiedUrl.value = false }, 2000)
  } catch {
    copiedUrl.value = false
    showNotice('自动复制受限，请手动复制浏览器地址。')
  }
}
const panelsRetrying = ref(false)
const viewState = computed(() => {
  if (!owner.value || accountError.value) return 'error'
  if (accountsLoading.value) return 'loading'
  if (accounts.value?.length === 0) return 'empty'
  return boxState.value
})

const ruleList = Object.values(TAISHAN_RULES).filter(rule => rule.enabled)
const currentRule = shallowRef(ruleList[0])
const otherRules = computed(() => ruleList.filter(rule => rule !== currentRule.value))
const clearedStages = computed(() => Math.min(savedProgress.value ?? currentRule.value.stages.length, currentRule.value.stages.length))
const isFinalBattle = computed(() => clearedStages.value === currentRule.value.stages.length)
const battleAfter = idx => idx === currentRule.value.stages.length - 1 ? 'final' : String(idx + 2)
const battleLabel = key => key === 'final' ? '最终战' : `第${key}关`
const battleKey = computed(() => battleAfter(clearedStages.value - 1))
const battleName = computed(() => battleLabel(battleKey.value))
const battleSummary = computed(() => {
  const allowed = currentRule.value.battleAllow
  return allowed?.length ? `${battleName.value}限${allowed.join('、')}属性` : currentRule.value.note
})
const actualGarrison = computed(() => recordedGarrisons.value[currentRule.value.id] ?? {})
const completed = computed(() => completedGarrisons.value[currentRule.value.id] ?? {})
const pins = computed(() => pinnedGarrisons.value[currentRule.value.id] ?? {})
const excluded = computed(() => excludedGarrisons.value[currentRule.value.id] ?? {})
const skippedTrainingIds = computed(() => skipTraining.value[currentRule.value.id] ?? [])
const skippedTrainingSet = computed(() => new Set(skippedTrainingIds.value))
const pinCount = computed(() => Object.values(pins.value).flat().filter(Boolean).length)
const effectiveBox = computed(() => applyPanelOverrides(rawBox.value, panelOverrides.value))
const agentsById = computed(() => new Map(effectiveBox.value.map(agent => [agent.id, agent])))
const characterFor = id => {
  const operator = catalogById.value.get(id)
  return operator?.sp_of || operator?.spOf || id
}

function recordedAgent(id) {
  const operator = catalogById.value.get(id)
  return {
    id, characterId: characterFor(id), name: operator?.name || id,
    avatar: operator?.avatar ? avatarUrl(operator.avatar) : resolveOperatorPortrait(id, operator),
    prof: tokens(operator?.prof), subProf: subProfList(operator),
    level: null, attack: null, hp: null,
  }
}

function trainingAgent(id) {
  return agentsById.value.get(id) ?? recordedAgent(id)
}

const completedCharacters = computed(() => new Set(Object.entries(actualGarrison.value).flatMap(([key, ids]) =>
  completed.value[key.split('-')[0]] ? ids.map(characterFor) : [],
)))
const lineupIds = computed(() => battleLineups.value[battleKey.value] ?? [])
const activeLineupIds = computed(() => {
  const seen = new Set(completedCharacters.value)
  return lineupIds.value.filter(id => {
    const character = characterFor(id)
    if (!agentsById.value.has(id) || seen.has(character)) return false
    seen.add(character)
    return true
  })
})
const lineupAgents = computed(() => viewState.value === 'ready'
  ? activeLineupIds.value.map(id => agentsById.value.get(id)) : [])
// 只看已解锁关卡之后的场次，同一角色按最晚的一场留人。
function reservedUntil(lineups, count) {
  const until = new Map()
  for (let idx = 0; idx < count; idx += 1) {
    for (const id of lineups[battleAfter(idx)] ?? []) {
      if (agentsById.value.has(id)) until.set(characterFor(id), idx)
    }
  }
  return until
}
const keptUntil = computed(() => reservedUntil(battleLineups.value, clearedStages.value))
function unavailableByColumn(until, exclusions) {
  const result = {}
  currentRule.value.stages.forEach((stage, idx) => {
    const blocked = new Set(completedCharacters.value)
    for (const [character, last] of until) {
      if (last >= idx) blocked.add(character)
    }
    stage.slots.forEach((_, column) => {
      const key = `${idx}-${column}`
      result[key] = new Set([...blocked, ...(exclusions[key] ?? []).map(characterFor)])
    })
  })
  return result
}
const unavailable = computed(() => unavailableByColumn(keptUntil.value, excluded.value))
function solve(options) {
  return solveGarrison(currentRule.value, effectiveBox.value, {
    clearedStages: clearedStages.value, actualGarrison: actualGarrison.value, completed: completed.value,
    pins: pins.value, recordedAgent, unavailable: unavailable.value, includeSuggestions: false, ...options,
  })
}
const starSnapshot = shallowRef()
const borrowData = shallowRef(null)
const borrowState = ref('idle')
const snapshotCache = new Map()
const borrowOptions = (agent, requirement) => starChoices(borrowData.value, agent, requirement)
const basePlan = computed(() => solve())
let previousSeats
const plan = computed(() => solve({
  borrowOptions, includeSuggestions: true, skipTraining: skippedTrainingSet.value, previous: previousSeats,
}))
watch(plan, layout => { previousSeats = layout.assignedMap }, { flush: 'post' })
watch([storageKey, game, currentRule], () => { previousSeats = null }, { flush: 'sync' })
function previewLineup(ids) {
  const lineups = { ...battleLineups.value, [battleKey.value]: ids }
  return solve({
    borrowOptions, previous: plan.value.assignedMap,
    unavailable: unavailableByColumn(reservedUntil(lineups, clearedStages.value), excluded.value),
  })
}
const finalPreview = computed(() => {
  const finalIds = battleLineups.value.final
  if (isFinalBattle.value || !finalIds?.some(id => agentsById.value.has(id))) return null
  const count = currentRule.value.stages.length
  return solve({ clearedStages: count, unavailable: unavailableByColumn(reservedUntil(battleLineups.value, count), excluded.value) })
})
const starTargetsEnabled = computed(() => viewState.value === 'ready' && currentRule.value.id === 'jiaozhi')
const starTargetsFor = layout => borrowingTargets(effectiveBox.value, layout)
const starTargets = computed(() => starTargetsEnabled.value ? starTargetsFor(basePlan.value) : [])

function starCacheFor(snapshot) {
  const scope = storageKey.value
  let cache = snapshotCache.get(scope)
  if (cache?.key !== snapshot.key) {
    cache = { key: snapshot.key, results: new Map(), pending: Promise.resolve() }
    snapshotCache.set(scope, cache)
  }
  return cache
}

watch([starSnapshot, starTargets], ([snapshot, targets], _, onCleanup) => {
  if (!snapshot?.hasBorrowableStones || !targets.length) {
    borrowData.value = null
    borrowState.value = snapshot === false ? 'unavailable' : targets.length && snapshot === undefined ? 'loading' : 'idle'
    return
  }
  const scope = storageKey.value
  const userId = owner.value
  const id = accountId.value
  const cache = starCacheFor(snapshot)
  function applyBorrowData(data) {
    if (data?.pool.size === 0) {
      borrowData.value = null
      borrowState.value = 'idle'
      return
    }
    if (data) borrowData.value = data
    borrowState.value = data && [...data.results.values()].some(row => row.status !== 'unavailable') ? 'ready' : 'unavailable'
  }
  const cached = cachedTaishanStars(cache, snapshot, targets)
  if (cached) {
    applyBorrowData(cached)
    return
  }
  // 指定后先沿用同一快照已有的方案，其他目标补齐后再重排。
  borrowData.value = cachedTaishanStars(cache, snapshot, targets.filter(target => cache.results.has(target.key)))
  let cancelled = false
  const isCurrent = () => !cancelled && scope === storageKey.value && snapshot === starSnapshot.value
  borrowState.value = 'loading'
  const timer = setTimeout(() => {
    cache.pending = cache.pending.then(async () => {
      if (!isCurrent()) return
      try {
        const data = await fetchTaishanStars(cache, snapshot, targets, userId, id, isCurrent)
        if (!isCurrent()) return
        applyBorrowData(data)
      } catch {
        if (isCurrent()) borrowState.value = 'unavailable'
      }
    })
  }, 150)
  onCleanup(() => { cancelled = true; clearTimeout(timer) })
})

const stages = computed(() => plan.value.stages.map((stage, index, stagePlans) => {
  const firstIncomplete = stagePlans.find(item => !item.done)
  const waiting = !stage.locked && !stage.done && firstIncomplete.idx < stage.idx
  const allocation = allocateStageStars(stage, borrowData.value)
  let shortCount = 0
  let hasStatShort = false
  let incompleteStarData = false
  let swapCount = 0
  const conditions = stage.conditions.map(condition => {
    const seats = condition.seats.map(seat => {
      if (!seat.agent) return seat
      const stat = statField(seat.requirement)
      const rosterEstimated = stat != null && seat.agent.panelReason === 'estimated' &&
        seat.agent[stat + 'Source'] === 'calculated' && seat.agent[stat === 'attack' ? 'manualAttack' : 'manualHp'] == null
      if (stage.done) return { ...seat, estimated: rosterEstimated }
      const option = allocation.get(seat.key)
      const deficit = seat.deficits?.[0]
      const row = stat && borrowData.value?.results.get(targetKey(seat.agent.id, stat, seat.requirement[stat]))
      const borrowed = option?.changes > 0
      const estimated = option ? option.estimated : rosterEstimated
      const unmet = !option && !!seat.unmet
      if (unmet) shortCount += 1
      if (unmet && stat && seat.deficits?.some(gap => gap.field === stat)) {
        hasStatShort = true
        if (row?.status === 'unavailable') incompleteStarData = true
      }
      const result = {
        ...seat,
        unmet,
        seatKind: borrowed ? 'borrow' : unmet ? (deficit?.current == null ? 'pending' : 'short') : 'normal',
        displayStat: option ? (borrowed ? formatNum(option.value) : `${stat === 'attack' ? '攻' : '血'} ${formatNum(option.value)}`) : seat.primaryStat,
        estimated,
        starRow: row,
      }
      if (borrowed) {
        const label = stat === 'attack' ? '攻' : '血'
        const stonesText = stoneLabels(option.stones, [...borrowData.value.pool.values()]).join('、')
        result.borrowedStonesText = stonesText
        result.starHint = {
          text: `需要星石：${stonesText} → 预计${label} ${formatNum(option.value)}（门槛 ${formatNum(seat.requirement[stat])}）${estimated ? ' · 按未突破估算' : ''}`,
          tone: 'info',
        }
        swapCount += 1
      }
      return result
    })
    return { ...condition, seats, hasShort: seats.some(seat => seat.unmet) }
  })
  const gapCount = stage.missing + shortCount
  const degraded = hasStatShort && currentRule.value.id === 'jiaozhi' && (
    borrowState.value === 'unavailable' || (borrowState.value === 'ready' && incompleteStarData)
  )
  return {
    ...stage, conditions, gapCount, shortCount, swapCount, degraded, waiting,
    waitingLabel: waiting ? `待${stagePlans[index - 1].name}` : '',
    completeLabel: waiting ? `先完成${firstIncomplete.name}` : '这关放好了',
    canPass: !stage.locked && !stage.done && !waiting && !gapCount,
  }
}))
const activeStageIdx = ref(0)
const activeStage = computed(() => clearedStages.value ? stages.value[Math.min(activeStageIdx.value, clearedStages.value - 1)] : null)
const activeStarRows = computed(() => {
  const stage = activeStage.value
  if (!stage || stage.locked || stage.done) return []
  return stage.conditions.flatMap(condition => condition.seats.flatMap(seat => {
    const stat = statField(seat.requirement)
    if (!stat || !seat.agent) return []
    const label = stat === 'attack' ? '攻' : '血'
    if (seat.seatKind === 'borrow') {
      return [{ seat, tone: 'borrow', stonesText: seat.borrowedStonesText, resultText: `${label} ${seatStatText(stage, seat)}` }]
    }
    const deficit = seat.unmet && seat.deficits.find(gap => gap.field === stat)
    let resultText = seatStatText(stage, seat)
    if (deficit) {
      resultText = deficit.current == null ? '待核' : `${seat.estimated ? '≈' : ''}${label}差 ${formatNum(deficit.target - deficit.current)}`
    }
    return [{
      seat, tone: seat.unmet ? 'gap' : 'current',
      stonesText: equippedStoneText(starSnapshot.value, seat.agent), resultText,
    }]
  }))
})
const suggestions = computed(() => plan.value.suggestions)
const missingPanelIds = computed(() => {
  const minLevel = Math.min(...stages.value.filter(stage => !stage.locked && !stage.done).map(stage => stage.minLevel ?? 0))
  return new Set(effectiveBox.value
    .filter(agent => agent.needsPanel && (agent.level ?? 0) >= minLevel)
    .map(agent => agent.id))
})
const manualOverrideCount = computed(() => effectiveBox.value.filter(agent => agent.isManual).length)
const moreHasBadge = computed(() => viewState.value === 'ready' && (!!missingPanelIds.value.size || !!suggestions.value.length))
const garrisonChanges = computed(() => {
  if (!Object.keys(actualGarrison.value).length) return []
  return stages.value.filter(stage => !stage.locked).flatMap(stage => stage.conditions.flatMap(condition => {
    const current = condition.seats.flatMap(seat => seat.agent ? [seat.agent.id] : [])
    const previous = actualGarrison.value[condition.key] ?? []
    const removed = previous.filter(id => !current.includes(id))
    const added = current.filter(id => !previous.includes(id))
    return removed.length || added.length ? [{ key: condition.key, stageName: stage.name, title: condition.title, removed, added }] : []
  }))
})
const changeNames = ids => ids.map(id => agentsById.value.get(id)?.name ?? recordedAgent(id).name).join('、')

const moreMenuOpen = ref(false)
const moreWrapRef = ref(null)
const moreButton = ref(null)
const moreSheetMode = ref(null)
const lineupSheetOpen = ref(false)
const pickingSeatKey = ref(null)
const panelSheetOpen = ref(false)
const panelEditAgentId = ref(null)
const highlightedSeatKey = ref('')
const seatAction = shallowRef(null)
let seatTimer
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
  clearTimeout(seatTimer)
  clearTimeout(copyTimer)
})

const pickedContext = computed(() => {
  const key = pickingSeatKey.value
  if (!key) return null
  const stage = stages.value[Number(key.split('-')[0])]
  const seat = stage?.conditions.flatMap(condition => condition.seats).find(seat => seat.key === key)
  return seat ? { stage, seat } : null
})
const pickerSeat = computed(() => {
  const key = pickingSeatKey.value
  if (!key) return null
  const stage = basePlan.value.stages[Number(key.split('-')[0])]
  return stage && !stage.done
    ? stage.conditions.flatMap(condition => condition.seats).find(seat => seat.key === key)
    : null
})
const candidatePanels = computed(() => {
  if (!pickerSeat.value) return []
  const { requirement, conditionKey, stageIdx } = pickerSeat.value
  return effectiveBox.value.flatMap(agent => {
    const character = characterIdOf(agent)
    if (completedCharacters.value.has(character)) return []
    const deficits = getDeficits(agent, requirement)
    if (!deficits) return []
    const until = keptUntil.value.get(character)
    const off = until >= stageIdx ? 'keep' : unavailable.value[conditionKey].has(character) ? 'exclude' :
      deficits.length && skippedTrainingSet.value.has(agent.id) ? 'skip' : ''
    return [{ agent, deficits, off, until, target: off === 'keep' ? null : seatStarTarget(agent, requirement, deficits) }]
  })
})
const pickerTargets = computed(() => starTargetsEnabled.value
  ? candidatePanels.value.flatMap(({ target }) => target ? [target] : []) : [])
const pickerStars = shallowRef(null)
const pickerReadState = ref('idle')
watch([starSnapshot, pickerTargets], ([snapshot, targets], _, onCleanup) => {
  pickerStars.value = null
  if (!targets.length || snapshot === false || snapshot?.hasBorrowableStones === false) {
    pickerReadState.value = snapshot === false ? 'unavailable' : 'ready'
    return
  }
  pickerReadState.value = 'loading'
  if (!snapshot) return
  const scope = storageKey.value
  const userId = owner.value
  const id = accountId.value
  const cache = starCacheFor(snapshot)
  function apply(data) {
    pickerStars.value = data
    pickerReadState.value = data && [...data.results.values()].some(row =>
      row.status !== 'unavailable' && (!row.searchExhausted || row.options.length))
      ? 'ready' : 'unavailable'
  }
  const cached = cachedTaishanStars(cache, snapshot, targets)
  if (cached) {
    apply(cached)
    return
  }
  let cancelled = false
  onCleanup(() => { cancelled = true })
  const isCurrent = () => !cancelled && scope === storageKey.value && snapshot === starSnapshot.value
  cache.pending = cache.pending.then(async () => {
    if (!isCurrent()) return
    try {
      const data = await fetchTaishanStars(cache, snapshot, targets, userId, id, isCurrent)
      if (isCurrent()) apply(data)
    } catch {
      if (isCurrent()) apply(null)
    }
  })
})
const pickerStarState = computed(() => {
  if (!pickerTargets.value.length) return 'ready'
  if (pickerReadState.value === 'unavailable') return 'unavailable'
  return pickerReadState.value === 'loading' || borrowState.value === 'loading' ? 'loading' : 'ready'
})

const previewLayoutKey = computed(() => JSON.stringify([
  currentRule.value.id, clearedStages.value, pins.value, completed.value, actualGarrison.value,
  Object.entries(unavailable.value).map(([key, characters]) => [key, [...characters]]),
  [...plan.value.assignedMap].map(([id, seat]) => [id, seat.key]),
  [...Object.values(pins.value).flat().filter(Boolean), ...Object.values(actualGarrison.value).flat()].map(characterFor),
  effectiveBox.value.map(agent => [
    agent.id, characterIdOf(agent), agent.level, agent.attack, agent.hp, agent.prof, agent.subProf, Boolean(manualPanel(agent)),
  ]),
]))
let lastSeatPreviews

function seatPreviews(seat) {
  const snapshot = starSnapshot.value
  const cache = snapshotCache.get(storageKey.value)
  // 快照内的缓存目标只追加；新结果可能改变模拟排布中的其他席位。
  const key = JSON.stringify([
    seat.key, snapshot?.key, previewLayoutKey.value, cache?.results.size,
    borrowData.value && [...borrowData.value.results.keys()],
  ])
  if (lastSeatPreviews?.key !== key || lastSeatPreviews.cache !== cache) {
    lastSeatPreviews = { key, cache, results: new Map() }
  }
  return lastSeatPreviews
}

function previewSeatStars(agent, target, here, seat, { cache, results }) {
  const snapshot = starSnapshot.value
  if (!snapshot) return null
  if (!snapshot.hasBorrowableStones || pickerStars.value?.pool.size === 0) return { status: 'not_found' }
  const row = pickerStars.value?.results.get(target.key)
  if (!row || row.status === 'unavailable') return null
  if (!row.options.length) return row.searchExhausted || row.currentUnknown ? null : { status: 'not_found' }
  const previous = results.get(target.key)
  if (previous?.here === here) return previous.star

  // 模拟实际指定：同角色的旧指定也会被移除，其余位置按正式逻辑重排。
  const exclusions = withoutExclusion(seat.conditionKey, agent)
  const settings = {
    pins: pinsForSeat(seat, agent), previous: plan.value.assignedMap,
    unavailable: exclusions === excluded.value ? unavailable.value : unavailableByColumn(keptUntil.value, exclusions),
  }
  const simulate = options => solve({ ...settings, borrowOptions: options })
  const targets = here ? starTargets.value : starTargetsFor(simulate())
  if (here && !targets.some(item => item.key === target.key)) return null
  const cached = targets.filter(item => cache.results.has(item.key))
  const data = cachedTaishanStars(cache, snapshot, cached)
  const stage = here ? plan.value.stages[seat.stageIdx] :
    simulate((member, requirement) => starChoices(data, member, requirement)).stages[seat.stageIdx]
  const option = allocateStageStars(stage, data).get(seat.key)
  let star = null
  if (option?.changes) {
    star = {
      status: 'pass', ...option, threshold: target.threshold,
      labels: stoneLabels(option.stones, [...data.pool.values()]),
    }
  } else if (!option && !row.searchExhausted && !row.currentUnknown && cached.length === targets.length) {
    star = { status: 'not_found' }
  }
  results.set(target.key, { here, star })
  return star
}

const seatCandidates = computed(() => {
  const seat = pickerSeat.value
  if (!seat) return []
  const { requirement } = seat
  const previews = pickerTargets.value.length && pickerStarState.value === 'ready' ? seatPreviews(seat) : null
  const assignedByCharacter = new Map([...plan.value.assignedMap.values()].map(item => [characterIdOf(item.agent), item]))
  return candidatePanels.value.map(({ agent, deficits, target, off, until }) => {
    const assigned = assignedByCharacter.get(characterIdOf(agent))
    const here = assigned?.key === seat.key && assigned.agent.id === agent.id
    const star = target && previews ? previewSeatStars(agent, target, here, seat, previews) : null
    let where = ''
    if (off === 'keep') where = `留着打${battleLabel(battleAfter(until))}`
    else if (off === 'exclude') where = '不放这里'
    else if (off === 'skip') where = '暂不培养'
    else if (here) where = '在这个位置'
    else if (assigned?.key === seat.key) where = `${assigned.agent.name}在这个位置`
    else if (assigned?.conditionKey === seat.conditionKey) where = '本列另一格'
    else if (assigned) where = `${seatTitle(assigned)}${assigned.pinned ? ' · 已指定' : ''}`
    else if (!deficits.length || star?.status === 'pass') where = '空闲'
    return {
      agent, deficits, here, where, off, assigned: !!assigned, pinned: assigned?.pinned,
      stat: primaryStat(agent, requirement), canBattle: canJoinBattle(currentRule.value, agent),
      starEligible: Boolean(target), star,
    }
  })
})

function conditionName({ attr, job, attack, hp }) {
  return [attr && `属性${attr.join('/')}`, job?.join('/')].filter(Boolean).join('·') ||
    (attack ? '攻击' : hp ? '生命' : '职业/属性无要求')
}

const seatTitle = seat => `${seat.stageName} · ${conditionName(seat.requirement)}`

function visibleColumns(stage) {
  return stage.conditions.map(cond => {
    const { attr, job = [], level, attack, hp } = cond.seats[0].requirement
    const reqs = []
    if (level) reqs.push({ long: `等级≥${level}`, short: `Lv≥${level}` })
    if (attack) reqs.push({ long: `攻击≥${attack}`, short: `攻≥${attack}` })
    if (hp) reqs.push({ long: `生命≥${hp}`, short: `血≥${hp / 10000}万` })
    return {
      ...cond,
      icons: cond.chips.find(chip => chip.kind === 'attr')?.icons ?? [],
      jobs: job,
      name: [attr && `属性${attr.join('/')}`, job.join('/')].filter(Boolean).join('·'),
      reqs,
    }
  })
}

function stageTopStatus(stage) {
  if (stage.done) return '已完成 ✓'
  if (stage.waiting) return stage.waitingLabel
  return `${stage.filled}/${stage.total} · ${stage.canPass ? '可以完成' : `差 ${stage.gapCount} 格`}`
}

function seatStatText(stage, seat) {
  if (!seat.filled) return seat.suggestion ? vacancyHint(seat.suggestion) : '空缺'
  if (stage.done) return seat.estimated ? `≈${seat.primaryStat}` : seat.primaryStat
  if (seat.seatKind === 'pending') return '待核'
  if (seat.seatKind === 'short') {
    const { field, target, current } = seat.deficits[0]
    const gap = formatNum(target - current)
    return field === 'level' ? `差 ${gap} 级` : `${seat.estimated ? '≈' : ''}${field === 'attack' ? '攻' : '血'}差 ${gap}`
  }
  return seat.estimated ? `≈${seat.displayStat}` : seat.displayStat
}

function seatAriaLabel(stage, seat) {
  if (!seat.filled) return `${stage.name} · ${conditionName(seat.requirement)}，空缺，点击选人`
  return [
    seat.agent.name, seatStatText(stage, seat), seat.estimated && '按未突破估算', seat.starHint && '需换星石', seat.pinned && '已指定',
    stage.done ? '已完成' : '点击换人或校准',
  ].filter(Boolean).join('，')
}

function seatStarHint(seat) {
  if (!seat.agent) return { text: '补上人后显示要换的主星', tone: 'muted' }
  if (seat.starHint) return seat.starHint
  if (seat.unmet && seat.starRow && ['options', 'not_found', 'current_pass'].includes(seat.starRow.status) && !seat.starRow.currentUnknown) {
    return { text: '现有星石凑不够', tone: 'gap' }
  }
  if (!seat.completed && !seat.unmet && statField(seat.requirement)) {
    const text = equippedStoneText(starSnapshot.value, seat.agent)
    return { text: manualPanel(seat.agent) ? text : `现戴主星：${text}`, tone: 'muted' }
  }
  return null
}

const footerTone = stage => stage.done || stage.canPass ? 'is-ok' : stage.missing ? 'is-gap' : ''
function footerText(stage) {
  if (stage.waiting) return ''
  if (stage.done) {
    const source = stage.doneSource === 'auto' ? '自动计算达标' : '按游戏结果确认'
    return `已完成（${source}）· 人选不变，星石可给别的关用`
  }
  if (stage.missing) return `还差 ${stage.missing} 人，补齐后才能点完成`
  if (stage.canPass) return stage.swapCount ? `换好上面 ${stage.swapCount} 人的星石，就能在游戏里放好` : '人齐了，在游戏里核对主星后放好'
  return `差 ${stage.shortCount} 格，游戏里放好也可点完成`
}
function mobileFooterText(stage) {
  if (stage.done) return stage.doneSource === 'auto' ? '已完成 · 自动计算达标' : '已完成 · 按游戏结果确认'
  if (stage.canPass) return stage.swapCount ? '人齐了，游戏里放好就点完成' : '人齐了，核对主星后放好'
  return footerText(stage)
}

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
  boxErrorKind.value = user ? '' : 'auth'
  if (!user) return
  try {
    const rows = await listAccounts(user)
    if (read === accountsRead && user === owner.value) applyAccounts(rows)
  } catch (error) {
    if (read !== accountsRead || user !== owner.value) return
    accountsLoading.value = false
    boxErrorKind.value = isLikelyCompatError(error) ? 'compat' : 'network'
    accountError.value = '游戏账号读取失败'
  }
}

function readPreferences(key) {
  savedProgress.value = null
  battleLineups.value = {}
  recordedGarrisons.value = {}
  completedGarrisons.value = {}
  pinnedGarrisons.value = {}
  excludedGarrisons.value = {}
  skipTraining.value = {}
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
    const readColumns = lists => Object.fromEntries(Object.keys(TAISHAN_RULES).map(id => [
      id, readIdLists(lists?.[id], condition => /^\d+-\d+$/.test(condition)),
    ]))
    recordedGarrisons.value = readColumns(saved?.actualGarrison)
    excludedGarrisons.value = readColumns(saved?.excludedGarrison)
    pinnedGarrisons.value = Object.fromEntries(Object.entries(TAISHAN_RULES).map(([id, rule]) => [
      id, Object.fromEntries(Object.entries(saved?.pinnedGarrison?.[id] ?? {})
        .filter(([key, ids]) => /^\d+-\d+$/.test(key) && Array.isArray(ids))
        .map(([key, ids]) => [key, ids.slice(0, rule.perCondition).map(id => typeof id === 'string' && id ? id : null)])),
    ]))
    skipTraining.value = Object.fromEntries(Object.keys(TAISHAN_RULES).flatMap(ruleId => {
      const ids = saved?.skipTraining?.[ruleId]
      return Array.isArray(ids)
        ? [[ruleId, uniqueIds(ids.filter(id => typeof id === 'string' || typeof id === 'number').map(String))]]
        : []
    }))
    completedGarrisons.value = Object.fromEntries(Object.entries(TAISHAN_RULES).map(([id, rule]) => [
      id, Object.fromEntries(rule.stages.flatMap((stage, index) => {
        const source = saved?.completedGarrison?.[id]?.[index]
        if (!['auto', 'player'].includes(source) || index >= (savedProgress.value ?? rule.stages.length)) return []
        const ids = stage.slots.flatMap((_, column) => recordedGarrisons.value[id][`${index}-${column}`] ?? [])
        const full = stage.slots.every((_, column) => recordedGarrisons.value[id][`${index}-${column}`]?.length === rule.perCondition)
        return full && new Set(ids).size === ids.length ? [[index, source]] : []
      })),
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
      completedGarrison: completedGarrisons.value,
      pinnedGarrison: pinnedGarrisons.value,
      excludedGarrison: excludedGarrisons.value,
      skipTraining: skipTraining.value,
      panelOverrides: panelOverrides.value,
    }))
  } catch {
    void dialog.alert({ title: '浏览器存储不可用', message: '修改已用于当前排布。刷新或离开页面后需要重新设置。' })
  }
}

function setSkippedTraining(ids) {
  skipTraining.value = { ...skipTraining.value, [currentRule.value.id]: ids }
}

function saveSkippedTraining(ids) {
  setSkippedTraining(ids)
  savePreferences()
}

function panelFeedback(result, failed, usesEstimate) {
  if (failed) return { panelReason: 'failed', panelHint: '面板计算失败，可重试或先手填。' }
  if (result?.status === 'unsupported') {
    return { panelReason: 'unsupported', panelHint: '该密探暂不支持自动计算，可手填缺少的攻击或生命。' }
  }
  if (usesEstimate) return { panelReason: 'estimated', panelHint: operatorPanelHint(result) }
  if (result?.status !== 'incomplete') return { panelReason: null, panelHint: '' }
  if (result.reason === 'quality_unsupported') {
    return { panelReason: 'quality', panelHint: operatorPanelHint(result) }
  }
  const fields = result.missing_fields || []
  const fieldAliases = {
    potential: ['elite'],
    oddities: ['oddities.attack', 'oddities.hp'],
    oddity_attack: ['oddities.attack'],
    oddity_hp: ['oddities.hp'],
    stones: ['loadout'],
  }
  const hint = fields.length
    ? operatorPanelHint({ ...result, missing_fields: fields.flatMap(field => fieldAliases[field] ?? [field]) })
    : '请核对养成信息'
  const loadoutHint = !result.reason && fields.includes('loadout') ? '星石配装未与当前扫描记录同步。' : ''
  return { panelReason: 'incomplete', panelHint: `${hint}。${loadoutHint}补全后可自动计算，也可先手填。` }
}

async function loadBox({ refresh = false } = {}) {
  const user = owner.value
  const id = accountId.value
  const version = game.value
  if (refresh && (panelsRetrying.value || boxState.value !== 'ready' || !user || !id)) return
  const read = ++boxRead
  const isCurrent = () => read === boxRead && user === owner.value && id === accountId.value && version === game.value
  panelsRetrying.value = refresh
  if (!refresh) {
    rawBox.value = []
    catalogById.value = new Map()
    starSnapshot.value = undefined
    boxState.value = 'loading'
    boxErrorKind.value = user ? '' : 'auth'
  }
  if (!user || !id) return
  let catalog, snapshots
  try {
    [catalog, snapshots] = await Promise.all([
      getOperatorCatalog(),
      getOperatorCurrent({ accountId: id, game: version }, { fresh: true }),
    ])
    if (!isCurrent()) return
    if (!Array.isArray(catalog?.operators) || !Array.isArray(snapshots) || snapshots.some(snapshot =>
      snapshot?.account_id !== id || String(snapshot.user_id) !== String(user) ||
      !snapshot.entries || typeof snapshot.entries !== 'object' || Array.isArray(snapshot.entries)
    )) throw new Error('密探记录响应无效')
  } catch (error) {
    if (!isCurrent()) return
    panelsRetrying.value = false
    if (!refresh) {
      boxErrorKind.value = isLikelyCompatError(error) ? 'compat' : 'network'
      boxState.value = 'error'
    }
    return
  }

  try {
    const metadata = new Map(catalog.operators.map(entry => [entry.operatorId || entry.operator_id || entry.id, entry]))
    const entries = Object.assign(Object.create(null), ...snapshots.map(snapshot => snapshot.entries))
    const owned = Object.entries(entries).filter(([, entry]) => isOperatorOwned(entry))
    let panels = {}
    if (owned.length && auth.isLoggedIn) {
      panels = await getCurrentOperatorPanels(id, owned.map(([operatorId]) => operatorId)).catch(() => null)
    }
    if (!isCurrent()) return
    catalogById.value = metadata
    rawBox.value = owned.map(([operatorId, entry]) => {
      const operator = metadata.get(operatorId)
      const stored = normalizeOperatorCombatStats(entry.combat_stats, operator?.oddity_schema)
      const stones = Object.fromEntries((entry.star_stones ?? []).map(({ type, name, level }) => [type, { name, level }]))
      const serverResult = panels?.[operatorId]
      const { attack, hp, attackSource, hpSource, assumedFields } = calculateOperatorCombatStats({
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
        serverResult,
        allowAutomatic: account.value.operator_panel_auto_fill !== false,
      })
      const usesEstimate = assumedFields.length > 0 && (attackSource === 'calculated' || hpSource === 'calculated')
      return {
        id: operatorId,
        characterId: characterFor(operatorId),
        name: operator?.name || operatorId,
        avatar: operator?.avatar ? avatarUrl(operator.avatar) : resolveOperatorPortrait(operatorId, operator),
        prof: tokens(operator?.prof),
        subProf: subProfList(operator),
        level: panelValue(entry.level) || null,
        attack,
        hp,
        attackSource,
        hpSource,
        assumedFields,
        ...panelFeedback(serverResult, panels === null, usesEstimate),
      }
    })
    if (owned.length) {
      if (!refresh) {
        const initialStages = basePlan.value.stages
        activeStageIdx.value = initialStages.find(stage => !stage.locked && !stage.done && stage.missing)?.idx ??
          initialStages.find(stage => !stage.locked && !stage.done)?.idx ?? Math.max(0, clearedStages.value - 1)
      }
      boxState.value = 'ready'
      const rule = Object.values(panels ?? {}).find(panel => panel?.rule_version)?.rule_version
      // 面板照常先显示；星石只补算，不阻塞原配排布。
      void readTaishanStars(id).then(snapshot => {
        if (!isCurrent()) return
        const rosterVersion = snapshots.map(({ game, updated_at }) => [game, updated_at])
        starSnapshot.value = {
          ...snapshot, rule,
          key: JSON.stringify([version, catalog.catalog_version, rosterVersion, rule, snapshot.versions]),
        }
      }).catch(() => { if (isCurrent()) starSnapshot.value = false })
    } else {
      boxState.value = 'empty'
    }
  } catch (error) {
    if (isCurrent() && !refresh) {
      boxErrorKind.value = isLikelyCompatError(error) || getBrowserCompatReport().level !== 'ok' ? 'compat' : 'render'
      boxState.value = 'error'
    }
  } finally {
    if (isCurrent()) panelsRetrying.value = false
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
  moreSheetMode.value = null
  moreMenuOpen.value = false
  pickingSeatKey.value = null
  notice.value = ''
  activeStageIdx.value = 0
  void loadBox()
}, { immediate: true, flush: 'sync' })

function retry() {
  if (accountError.value) void loadAccounts()
  else void loadBox()
}

function showNotice(message) {
  clearTimeout(noticeTimer)
  notice.value = message
  noticeTimer = setTimeout(() => { notice.value = '' }, 2800)
}

function closeMoreMenu(restoreFocus = true) {
  moreMenuOpen.value = false
  if (restoreFocus) moreButton.value?.focus({ preventScroll: true })
}
function closeMenuOnOutside(event) {
  if (moreMenuOpen.value && !moreWrapRef.value?.contains(event.target)) closeMoreMenu(false)
}
function onMoreFocusOut(event) {
  if (event.relatedTarget && !moreWrapRef.value?.contains(event.relatedTarget)) closeMoreMenu(false)
}

function setProgress(count) {
  savedProgress.value = count
  setCompleted(Object.fromEntries(Object.entries(completed.value).filter(([stage]) => Number(stage) < count)))
  activeStageIdx.value = Math.max(0, count - 1)
  savePreferences()
}

function onClickStageTab(stage) {
  if (!stage.locked) {
    activeStageIdx.value = stage.idx
    return
  }
  const count = stage.idx + 1
  const skippedStages = count > clearedStages.value + 1
  setProgress(count)
  showNotice(skippedStages ? `已解锁到${stage.name}` : `已解锁${stage.name}`)
}

function switchRule(rule) {
  closeMoreMenu()
  currentRule.value = rule
  activeStageIdx.value = Math.max(0, clearedStages.value - 1)
}

async function onMoreAction(action) {
  closeMoreMenu()
  if (action === 'panel') openPanelSheet(null)
  else if (action === 'advice' || action === 'changes') moreSheetMode.value = action
  else if (action === 'clear-pins') await clearPins()
  else if (action === 'new-period') await startNewPeriod()
  else if (action === 'relock') {
    const scope = storageKey.value
    const rule = currentRule.value
    const { value } = await dialog.choose({
      title: '调整已通关关数',
      message: '调低后，重新锁住的关会撤回完成标记，人选仍保留。',
      choices: [{ value: 0, label: '尚未通关' }, ...rule.stages.map(({ name }, i) => ({
        value: i + 1, label: `已通关 · ${name}`,
      }))],
    })
    if (value != null && value !== clearedStages.value && scope === storageKey.value && rule === currentRule.value) {
      setProgress(value)
      showNotice(value ? `已调整为通关第 ${value} 关` : '已调整为尚未通关')
    }
  }
}

function setCompleted(next) {
  completedGarrisons.value = { ...completedGarrisons.value, [currentRule.value.id]: next }
}
function recordStages(chosenStages) {
  const roster = Object.fromEntries(chosenStages.flatMap(stage => stage.conditions.map(condition => [
    condition.key, condition.seats.flatMap(seat => seat.agent ? [seat.agent.id] : []),
  ])))
  recordedGarrisons.value = {
    ...recordedGarrisons.value, [currentRule.value.id]: { ...actualGarrison.value, ...roster },
  }
}

async function confirmStageDone(idx) {
  const stage = stages.value[idx]
  if (!stage || stage.locked || stage.done || stage.waiting || stage.missing) return
  const scope = storageKey.value
  const rule = currentRule.value
  const ok = await dialog.confirm(stage.canPass ? {
    title: `${stage.name}在游戏里放好了吗？`,
    message: '这些密探会继续占名额，星石可以拆给别的关用。',
    confirmText: '放好了', cancelText: '再看看',
  } : {
    title: `按游戏结果记为${stage.name}已完成？`,
    message: `站内算出来还差 ${stage.shortCount} 格。以你在游戏里的结果为准，确认后这些密探继续占名额，星石可给别的关用。`,
    confirmText: '游戏里放好了，确认完成', cancelText: '再看看',
  })
  if (!ok || scope !== storageKey.value || rule !== currentRule.value) return
  recordStages([stage])
  setCompleted({ ...completed.value, [idx]: stage.canPass ? 'auto' : 'player' })
  const nextIdx = idx + 1
  const nextStage = rule.stages[nextIdx]
  if (nextStage && nextIdx >= clearedStages.value) {
    setProgress(nextIdx + 1)
  } else {
    if (nextStage) activeStageIdx.value = nextIdx
    savePreferences()
  }
  showNotice(nextStage ? `${stage.name}已完成，已切到${nextStage.name}` : `${stage.name}已完成`)
}

async function revokeStageDone(idx) {
  const stage = stages.value[idx]
  if (!stage?.done) return
  const scope = storageKey.value
  const rule = currentRule.value
  const laterDone = stages.value.filter(item => item.idx > idx && item.done).map(item => item.name)
  const ok = await dialog.confirm({
    title: `撤回${stage.name}的完成标记？`,
    message: '人选会保留，再按当前面板和星石排布。' +
      (laterDone.length ? `后面已完成的${laterDone.join('、')}也会一起撤回。` : ''),
    confirmText: '撤回',
  })
  if (!ok || scope !== storageKey.value || rule !== currentRule.value) return
  setCompleted(Object.fromEntries(Object.entries(completed.value).filter(([stage]) => Number(stage) < idx)))
  savePreferences()
  showNotice(`已撤回${stage.name}`)
}

async function startNewPeriod() {
  const scope = storageKey.value
  const rule = currentRule.value
  const ok = await dialog.confirm({
    title: '开始新一期泰山府？',
    message: '清掉各关的完成标记和「不放这里」记录，保留镇守名单、手动指定、出战名单和暂不培养名单。',
    confirmText: '开始新一期',
  })
  if (!ok || scope !== storageKey.value || rule !== currentRule.value) return
  setCompleted({})
  setExcluded({})
  savePreferences()
  showNotice('新一期开始了，名单已保留')
}

function filterPins(keep) {
  return Object.fromEntries(Object.entries(pins.value)
    .map(([key, ids]) => [key, ids.map(id => id && keep(id, key) ? id : null)])
    .filter(([, ids]) => ids.some(Boolean)))
}

function setPins(next) {
  pinnedGarrisons.value = { ...pinnedGarrisons.value, [currentRule.value.id]: next }
}

function setExcluded(next) {
  excludedGarrisons.value = { ...excludedGarrisons.value, [currentRule.value.id]: next }
}

function clearSeatAction() {
  clearTimeout(seatTimer)
  seatAction.value = null
}

watch([
  storageKey, game, currentRule, savedProgress, completedGarrisons, recordedGarrisons, panelOverrides, rawBox,
  battleLineups, pinnedGarrisons, excludedGarrisons, skipTraining, lineupSheetOpen, panelSheetOpen, moreSheetMode,
], clearSeatAction, { flush: 'sync' })

function openSeatPicker(seat) {
  clearSeatAction()
  pickingSeatKey.value = seat.key
}
async function closePicker(keepMessage = false) {
  if (!keepMessage) clearSeatAction()
  const key = pickingSeatKey.value
  pickingSeatKey.value = null
  await nextTick()
  if (key) document.getElementById(`seat-${key}`)?.focus({ preventScroll: true })
}

function changeSeat(text, update, { mover, pick, skip } = {}) {
  const context = pickedContext.value
  if (!context || context.stage.done) return
  const before = plan.value
  const action = {
    text, pick, skip, seat: context.seat, before,
    from: mover && [...before.assignedMap.values()].find(item => characterIdOf(item.agent) === characterIdOf(mover)),
    lineups: battleLineups.value, pins: pinnedGarrisons.value, excluded: excludedGarrisons.value, skipped: skipTraining.value,
  }
  previousSeats = before.assignedMap
  update()
  seatAction.value = action
  savePreferences()
  if (pick) {
    void closePicker(true)
    seatTimer = setTimeout(clearSeatAction, 6000)
  }
}

// 星石结果可能稍后才到，提示始终对照操作前和当前实际排布。
const seatMessage = computed(() => {
  if (!seatAction.value) return ''
  const { text, before, seat, from, pick, skip } = seatAction.value
  const parts = [text]
  const current = plan.value.stages[seat.stageIdx].conditions.flatMap(condition => condition.seats).find(item => item.key === seat.key)
  if (skip) parts.push(current.suggestion?.agent ? `改推${current.suggestion.agent.name}` : '没有其他候选了')
  if (!pick && seat.agent?.id !== current.agent?.id) parts.push(current.agent ? `这格换成${current.agent.name}` : '这格空出来了')
  const incoming = current.agent && before.assignedMap.get(current.agent.id)
  for (const stage of plan.value.stages) {
    for (const [i, condition] of stage.conditions.entries()) {
      const old = before.stages[stage.idx].conditions[i]
      condition.seats.forEach((now, index) => {
        const was = old.seats[index]
        if (now.key === seat.key || was.agent?.id === now.agent?.id) return
        const place = now.conditionKey === seat.conditionKey ? '本列另一格' : seatTitle(now)
        if (!now.agent) parts.push(`${place}空出一格`)
        else if (!was.agent) parts.push(`${place}补上了${now.agent.name}`)
        else if (from?.key === now.key || incoming?.key === now.key) parts.push(`${place}改由${now.agent.name}`)
      })
    }
  }
  return parts.join('，')
})

function undoSeatAction() {
  const action = seatAction.value
  if (!action) return
  previousSeats = action.before.assignedMap
  battleLineups.value = action.lineups
  pinnedGarrisons.value = action.pins
  excludedGarrisons.value = action.excluded
  skipTraining.value = action.skipped
  savePreferences()
}

function withoutExclusion(key, agent) {
  if (!excluded.value[key]) return excluded.value
  const next = { ...excluded.value }
  next[key] = next[key].filter(id => characterFor(id) !== characterIdOf(agent))
  if (!next[key].length) delete next[key]
  return next
}

function pinSeat(agent) {
  const seat = pickedContext.value?.seat
  if (!seat || seat.agent?.id === agent.id ||
      keptUntil.value.get(characterIdOf(agent)) >= seat.stageIdx || completedCharacters.value.has(characterIdOf(agent))) return
  changeSeat(`已换成${agent.name}`, () => {
    setPins(pinsForSeat(seat, agent))
    setExcluded(withoutExclusion(seat.conditionKey, agent))
  }, { mover: agent, pick: true })
}

function pinsForSeat(seat, agent) {
  const next = filterPins(id => characterFor(id) !== characterIdOf(agent))
  const ids = next[seat.conditionKey] ?? []
  ids[Number(seat.key.split('-').at(-1))] = agent.id
  return { ...next, [seat.conditionKey]: ids }
}

function unpinSeat() {
  const seat = pickedContext.value.seat
  changeSeat(`${seat.agent.name}已交给自动排`, () => {
    setPins(filterPins((id, key) => key !== seat.conditionKey || id !== seat.agent.id))
  })
}

function keepForBattle(agent) {
  const { stageIdx } = pickedContext.value.seat
  const key = battleAfter(stageIdx)
  if (!canJoinBattle(currentRule.value, agent) || completedCharacters.value.has(characterIdOf(agent))) return
  changeSeat(`${agent.name}留着打${battleLabel(key)}`, () => {
    const ids = (battleLineups.value[key] ?? []).filter(id => characterFor(id) !== characterIdOf(agent))
    battleLineups.value = { ...battleLineups.value, [key]: [...ids, agent.id] }
    setPins(filterPins((id, column) => {
      const idx = Number(column.split('-')[0])
      return idx > stageIdx || completed.value[idx] || characterFor(id) !== characterIdOf(agent)
    }))
  }, { mover: agent })
}

function excludeHere(agent) {
  const key = pickedContext.value.seat.conditionKey
  changeSeat(`${agent.name}不放这里`, () => {
    setExcluded({ ...excluded.value, [key]: [...(excluded.value[key] ?? []), agent.id] })
    setPins(filterPins((id, column) => column !== key || characterFor(id) !== characterIdOf(agent)))
  })
}

function skipSuggestion(agent) {
  changeSeat(`已跳过${agent.name}`, () => {
    setSkippedTraining([...skippedTrainingIds.value, agent.id])
  }, { skip: true })
}

function restoreTraining(ids) {
  changeSeat(`已恢复${changeNames(ids)}`, () => {
    setSkippedTraining(skippedTrainingIds.value.filter(id => !ids.includes(id)))
  })
}

function restoreCandidate({ agent, off }) {
  const { stageIdx, conditionKey } = pickedContext.value.seat
  if (off === 'keep') {
    changeSeat(`${agent.name}又可以守这关了`, () => {
      const next = { ...battleLineups.value }
      for (let idx = stageIdx; idx < clearedStages.value; idx += 1) {
        const key = battleAfter(idx)
        if (next[key]) next[key] = next[key].filter(id => characterFor(id) !== characterIdOf(agent))
      }
      battleLineups.value = next
    })
  } else if (off === 'exclude') {
    changeSeat(`${agent.name}又可以放这里了`, () => setExcluded(withoutExclusion(conditionKey, agent)))
  } else restoreTraining([agent.id])
}

async function clearPins() {
  const scope = storageKey.value
  const rule = currentRule.value
  const ok = await dialog.confirm({
    title: '清除全部手动指定？',
    message: '未完成的关会重新排，已完成的名单不变。',
    confirmText: '清除指定',
  })
  if (!ok || scope !== storageKey.value || rule !== currentRule.value) return
  setPins({})
  savePreferences()
  showNotice('已清除手动指定')
}

async function editPickedPanel(agent) {
  if (!agent || !agentsById.value.has(agent.id)) return
  await closePicker()
  openPanelSheet(agent.id)
}

async function showPickedSuggestion() {
  await closePicker()
  moreSheetMode.value = 'advice'
}

function closeMoreSheet() {
  moreSheetMode.value = null
}

async function onMoreOpenPanel(agentId) {
  closeMoreSheet()
  await nextTick()
  openPanelSheet(agentId)
}

async function onMoreLocateSeat({ stageIdx, seatKey }) {
  closeMoreSheet()
  activeStageIdx.value = stageIdx
  highlightedSeatKey.value = seatKey
  clearTimeout(flashTimer)
  flashTimer = setTimeout(() => { highlightedSeatKey.value = '' }, 2200)
  await nextTick()
  document.getElementById(`seat-${seatKey}`)?.focus()
}

function saveLineup(ids) {
  const characters = new Set()
  const validIds = ids.filter(id => {
    const character = characterFor(id)
    if (completedCharacters.value.has(character) || characters.has(character)) return false
    characters.add(character)
    return true
  })
  battleLineups.value = { ...battleLineups.value, [battleKey.value]: validIds }
  const removed = []
  setPins(filterPins(id => {
    if (!characters.has(characterFor(id))) return true
    removed.push(agentsById.value.get(id)?.name ?? id)
    return false
  }))
  savePreferences()
  return removed.length ? `；已取消 ${removed.join('、')} 的镇守指定` : ''
}

function applyLineup(ids) {
  const saved = new Set(lineupIds.value.filter(id => !agentsById.value.has(id)))
  const cancelled = saveLineup([...ids, ...saved])
  lineupSheetOpen.value = false
  showNotice(`已更新${battleName.value}出战（${activeLineupIds.value.length} 人）${cancelled}`)
}

function openPanelSheet(agentId) {
  panelEditAgentId.value = agentId
  panelSheetOpen.value = true
}

function closePanelSheet() {
  panelSheetOpen.value = false
  panelEditAgentId.value = null
}

function savePanelOverride({ id, attack, hp }) {
  if (attack == null && hp == null) {
    resetPanelOverride(id)
    return
  }
  panelOverrides.value = { ...panelOverrides.value, [id]: { attack, hp } }
  savePreferences()
  showNotice(`已校准 ${agentsById.value.get(id)?.name ?? id} 的面板`)
}

function resetPanelOverride(id) {
  if (!Object.hasOwn(panelOverrides.value, id)) return
  const next = { ...panelOverrides.value }
  delete next[id]
  panelOverrides.value = next
  savePreferences()
  showNotice('已恢复自动面板')
}

function resetAllPanelOverrides() {
  panelOverrides.value = {}
  savePreferences()
  showNotice('已恢复自动面板')
}

function toggleLineupAgent(id) {
  if (completedCharacters.value.has(characterFor(id))) return
  const selected = activeLineupIds.value.includes(id)
  const otherIds = lineupIds.value.filter(item => characterFor(item) !== characterFor(id))
  const cancelled = saveLineup(selected ? otherIds : [...otherIds, id])
  showNotice(`已将 ${agentsById.value.get(id)?.name ?? id} ${selected ? '移出' : '加入'}${battleName.value}出战${cancelled}`)
}
</script>

<style src="./taishanPage.css"></style>
<style src="./taishanPageDesktop.css"></style>
<style src="./taishanPageMobile.css"></style>
<style src="./taishanPageSingle.css"></style>
