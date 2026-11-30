<template>
  <main id="main-content" class="pcx-page">
    <div class="pcx-shell" :data-mobile-view="mobileView" :class="{ 'has-mobile-bar': canSubmit }" :inert="showSheet || !!history || !!zoom">
      <header class="pcx-top-head">
        <div class="pcx-head-left">
          <router-link class="pcx-back touch-target" :to="rosterRoute"><ChevronLeft :size="15" aria-hidden="true" />我的密探</router-link>
          <div class="pcx-title-row">
            <h1 class="pcx-page-title">面板共建</h1>
            <span v-if="open" class="pcx-badge">剩 {{ windowState.daysLeft }} 天</span>
            <span v-else-if="windowState.phase === 'ended'" class="pcx-badge">收集已结束</span>
            <span v-else-if="windowState.phase === 'unconfigured' && overview" class="pcx-deadline">征集尚未配置</span>
            <span v-if="open || windowState.phase === 'upcoming'" class="pcx-deadline">
              <template v-if="!open">{{ contributionDateTime(windowState.startsAt) }}开始 · </template>收集到 {{ contributionLastDay }}
            </span>
          </div>
        </div>
        <div class="pcx-head-tools">
          <button v-if="overview && !staffPanel" type="button" class="pcx-btn is-secondary is-sm pcx-receipts-toggle touch-target"
            :aria-expanded="receiptsOpen" aria-controls="pcx-mine-strip" :disabled="uploading" @click="receiptsOpen = !receiptsOpen">
            我的投稿 <span class="pcx-count-pill">{{ receiptTotal }}</span>
            <span class="pcx-status is-pending">{{ pendingTotal }} 待核对</span>
          </button>
          <div v-if="overview?.can_manage" class="pcx-staff-controls">
            <div v-if="staff" class="pcx-staff-tabs" role="group" aria-label="站务视图面板">
              <button type="button" class="pcx-seg-btn" :aria-pressed="staffPanel === ''" @click="staffPanel = ''">整理进度</button>
              <button type="button" class="pcx-seg-btn" :aria-pressed="staffPanel === 'reviews'" @click="openReviews">待核对</button>
              <button type="button" class="pcx-seg-btn" :aria-pressed="staffPanel === 'config'" @click="staffPanel = 'config'">征集名单</button>
            </div>
            <button type="button" class="pcx-btn is-secondary is-sm touch-target" :aria-pressed="staff" :disabled="uploading" @click="toggleStaff">
              {{ staff ? '返回玩家视图' : '站务视图' }}
            </button>
          </div>
        </div>
      </header>

      <p v-if="reshootReceipt" class="pcx-reshoot-line">
        <AlertCircle :size="15" aria-hidden="true" />
        <span><strong>{{ reshootReceipt.operator_name }} · {{ targetLabel(reshootReceipt.target_id) }}</strong> 需要补拍</span>
        <button type="button" class="pcx-text-btn is-inline touch-target" :disabled="uploading" @click="openReceipt(reshootReceipt)">看原因</button>
      </p>

      <section v-if="staff && staffPanel === 'config'" class="pcx-main">
        <ContributionConfig :key="overview.revision" :overview="overview" :catalog="catalog" @saved="$emit('refresh')" />
      </section>
      <section v-else-if="staff && staffPanel === 'reviews'" class="pcx-main pcx-review-list">
        <h2>待核对投稿</h2>
        <p v-if="reviewError" class="pcx-inline-note is-danger" role="alert">{{ reviewError }} <button class="pcx-text-btn" type="button" @click="loadReviews(reviewPage)">重试</button></p>
        <p v-else-if="reviewLoading" class="pcx-muted" role="status">正在读取待核对投稿…</p>
        <p v-else-if="!reviews.length" class="pcx-muted">目前没有待核对投稿。</p>
        <ul v-if="reviews.length" class="pcx-op-list">
          <li v-for="row in reviews" :key="row.receipt.id">
            <button type="button" class="pcx-op-row" :aria-expanded="reviewId === row.receipt.id" @click="reviewId = reviewId === row.receipt.id ? '' : row.receipt.id">
              <span class="pcx-op-main"><strong>{{ row.receipt.operator_name }} · {{ targetLabel(row.receipt.target_id) }}</strong>
                <small>{{ contributionDateTime(row.receipt.created_at) }} · {{ row.receipt.image_count }} 张</small></span>
              <ChevronDown :size="16" aria-hidden="true" />
            </button>
            <AdminReview v-if="reviewId === row.receipt.id" :review="row" @zoom="zoom = $event" @reviewed="onReviewed" />
          </li>
        </ul>
        <div class="pcx-review-actions">
          <button v-if="reviewPage > 0" type="button" class="pcx-btn is-secondary is-sm" :disabled="reviewLoading" @click="loadReviews(reviewPage - 1)">上一页</button>
          <button v-if="moreReviews" type="button" class="pcx-btn is-secondary is-sm" :disabled="reviewLoading" @click="loadReviews(reviewPage + 1)">下一页</button>
        </div>
      </section>

      <template v-else>
        <div v-if="error" class="pcx-card pcx-error" role="alert">
          <p><strong>共建进度没读到。</strong>已选的图还在。</p>
          <button type="button" class="pcx-btn is-secondary" @click="$emit('refresh')"><RefreshCw :size="14" aria-hidden="true" />重试</button>
        </div>
        <div v-else-if="!overview" class="skeleton-panel" aria-busy="true">
          <span class="sr-only skeleton-status" role="status">正在读取共建进度</span>
          <span class="skeleton-fill skeleton-title"></span>
          <span v-for="n in 4" :key="n" class="skeleton-fill pcx-skel-row"></span>
        </div>
        <template v-if="overview">
          <section id="pcx-mine-strip" class="pcx-submissions-strip" :class="{ 'is-open': receiptsOpen }" aria-labelledby="pcx-mine-title">
            <div class="pcx-strip-head">
              <h2 id="pcx-mine-title">我的投稿 <span class="pcx-count-pill">{{ receiptTotal }}</span></h2>
              <button v-if="!isPhone && receiptTotal > 3" type="button" class="pcx-text-btn touch-target" :disabled="uploading"
                @click="showAllReceipts = !showAllReceipts">{{ showAllReceipts ? '收起' : '查看全部 ' + receiptTotal + ' 条' }}</button>
            </div>
            <ul v-if="visibleReceipts.length" class="pcx-receipt-row">
              <li v-for="row in visibleReceipts" :key="row.id">
                <button type="button" class="pcx-receipt-chip" :disabled="uploading" @click="openReceipt(row)">
                  <OperatorAvatar v-if="operatorFor(row)" class="pcx-av-32" :avatar="operatorFor(row).avatar || ''" :name="row.operator_name" :rarity="operatorFor(row).rarity ?? 3" />
                  <span class="pcx-receipt-text">
                    <strong>{{ row.operator_name }} · {{ targetLabel(row.target_id) }}</strong>
                    <small>{{ contributionDateTime(row.created_at) }} · {{ row.image_count }} 张</small>
                  </span>
                  <span class="pcx-status" :class="'is-' + row.status">{{ RECEIPT_LABEL[row.status] }}</span>
                </button>
              </li>
            </ul>
            <p v-else class="pcx-muted pcx-empty-inline">还没有投稿记录。</p>
            <template v-if="isPhone || showAllReceipts">
              <p v-if="historyError" class="pcx-inline-note is-danger" role="alert">{{ historyError }}</p>
              <button v-if="hasMore" type="button" class="pcx-text-btn touch-target pcx-more-history" :disabled="historyBusy || uploading" @click="$emit('more-history')">
                {{ historyBusy ? '读取中…' : historyError ? '重试' : '更多投稿' }}
              </button>
            </template>
          </section>

          <section class="pcx-roster-strip" aria-labelledby="pcx-ops-title">
            <div class="pcx-strip-head">
              <h2 id="pcx-ops-title">本轮 {{ operators.length }} 位</h2>
              <span v-if="open && operators.length" class="pcx-roster-summary">你有 <strong>{{ totalContributable }}</strong> 位现在就能补</span>
            </div>
            <p v-if="!operators.length" class="pcx-muted pcx-empty-inline">{{ windowState.phase === 'unconfigured' ? '征集名单还没发布。' : '本轮还没有开放的项目。' }}</p>
            <ul v-else class="pcx-roster-grid">
              <li v-for="op in operators" :key="keyOf(op)">
                <button type="button" class="pcx-op-tile" :class="{ 'is-active': op === active }"
                  :aria-current="op === active ? 'true' : undefined" :disabled="uploading" @click="openOperator(op)">
                  <OperatorAvatar class="pcx-av-36" :avatar="op.avatar || ''" :name="op.name" :rarity="op.rarity ?? 3" />
                  <span class="pcx-op-tile-body">
                    <span class="pcx-op-tile-top">
                      <strong class="pcx-op-name">{{ op.name }}<small v-if="multipleGames"> · {{ op.game }}</small></strong>
                      <span v-if="op.done === op.items.length" class="pcx-status is-accepted">已收齐</span>
                      <span v-else-if="open && op.now.length" class="pcx-can-pill">你能补 {{ op.now.length }} 项</span>
                      <span v-else-if="open && !op.record && recordsStatus === 'ready'" class="pcx-muted pcx-op-tail">未记录</span>
                    </span>
                    <span class="pcx-op-tile-meter">
                      <span class="pcx-meter-track" aria-hidden="true"><i :style="{ width: op.done * 100 / op.items.length + '%' }"></i></span>
                      <small class="pcx-op-frac" :aria-label="'已确认 ' + op.done + ' / ' + op.items.length">{{ op.done }}/{{ op.items.length }}</small>
                    </span>
                  </span>
                  <ChevronRight :size="15" class="pcx-mobile-chev" aria-hidden="true" />
                </button>
              </li>
            </ul>
          </section>

          <section v-if="active && selected" class="pcx-workspace" aria-labelledby="pcx-op-title">
            <div class="pcx-mobile-op-nav">
              <button type="button" class="pcx-back touch-target" :disabled="uploading" @click="backToOverview">
                <ChevronLeft :size="16" aria-hidden="true" />返回 {{ operators.length }} 位总览
              </button>
              <span v-if="open" class="pcx-mobile-deadline">剩 {{ windowState.daysLeft }} 天 · 到 {{ contributionLastDay }}</span>
              <span v-else-if="windowState.phase === 'upcoming'" class="pcx-mobile-deadline">{{ contributionDateTime(windowState.startsAt) }}开始</span>
              <span v-else-if="windowState.phase === 'ended'" class="pcx-mobile-deadline">收集已结束</span>
              <span v-else class="pcx-mobile-deadline">征集尚未配置</span>
            </div>
            <header class="pcx-op-banner">
              <div class="pcx-op-identity">
                <OperatorAvatar class="pcx-av-48" :avatar="active.avatar || ''" :name="active.name" :rarity="active.rarity ?? 3" />
                <div class="pcx-op-title-block">
                  <div class="pcx-op-name-line">
                    <h2 id="pcx-op-title">{{ active.name }}</h2>
                    <span class="pcx-op-meta">{{ active.game }}<template v-if="active.prof.length"> · {{ active.prof.join(' · ') }}</template></span>
                  </div>
                  <div v-if="open" class="pcx-fit-strip">
                    <template v-if="active.record">
                      <template v-if="nowItems.length">
                        <span class="pcx-fit-label is-now">现在能补</span>
                        <button v-for="item in nowItems" :key="item.id" type="button" class="pcx-pill is-now touch-target"
                          :aria-pressed="item.id === selected.id" :disabled="uploading" @click="select(item, true)">{{ item.label }}</button>
                      </template>
                      <span v-else class="pcx-fit-empty">按现有记录，暂时没有可以直接补的项</span>
                      <template v-if="laterSegments.length">
                        <span class="pcx-fit-divider" aria-hidden="true">·</span>
                        <span class="pcx-fit-label">升级顺路</span>
                        <button v-for="segment in laterSegments" :key="segment.from" type="button" class="pcx-pill touch-target"
                          :disabled="uploading" @click="select(segment.items[0], true)">{{ segmentLabel(segment) }}</button>
                      </template>
                    </template>
                    <span v-else-if="recordsStatus === 'loading'" class="pcx-fit-empty" role="status">正在读取你的养成记录…</span>
                    <span v-else-if="recordsStatus === 'error'" class="pcx-fit-empty">养成记录没读到，仍可按状态补图</span>
                    <span v-else class="pcx-fit-empty">还没在「我的密探」记录{{ active.name }}的养成，仍可按状态补图</span>
                  </div>
                </div>
              </div>
              <div class="pcx-op-progress" :class="{ 'is-full': active.done === active.items.length }">
                <span class="pcx-progress-num">{{ active.done }}<small>/{{ active.items.length }}</small></span>
                <span class="pcx-progress-label">已确认</span>
              </div>
            </header>

            <div v-if="staff" class="pcx-admin-bar">
              <span class="pcx-admin-tag">站务整理</span>
              <strong>{{ selected.label }}</strong>
              <button v-if="!isFilled(selected.state)" type="button" class="pcx-btn is-secondary is-sm" :disabled="organizing" @click="organize([selected.id], true)">标为站务整理</button>
              <button v-else-if="selected.state === 'staff'" type="button" class="pcx-btn is-secondary is-sm" :disabled="organizing" @click="organize([selected.id], false)">撤回整理</button>
              <button v-if="unconfirmed.length" type="button" class="pcx-btn is-secondary is-sm" :disabled="organizing" @click="organize(unconfirmed, true)">「{{ selectedGroup.label }}」剩余 {{ unconfirmed.length }} 项标为整理</button>
              <button v-if="staffTargets.length" type="button" class="pcx-btn is-secondary is-sm" :disabled="organizing" @click="organize(staffTargets, false)">撤回本组 {{ staffTargets.length }} 项整理</button>
              <p v-if="organizeError" class="pcx-inline-note is-danger" role="alert">{{ organizeError }}</p>
            </div>

            <div class="pcx-workbench-grid">
              <template v-for="column in workbenchColumns" :key="column">
                <div v-if="column === 'groups'" class="pcx-col-groups">
                  <GroupGrid v-for="group in active.groups" :key="group.key" :group="group" :open="openGroups.includes(group.key)"
                    :selected-id="selected.id" :now-ids="nowIds" :disabled="uploading" @toggle="toggleGroup(group.key)" @select="select($event)" />
                </div>
                <div v-else :ref="setDetail" class="pcx-col-detail">
                  <section class="pcx-card pcx-detail-card">
                    <header class="pcx-target-head">
                      <div class="pcx-target-title-wrap">
                        <span class="pcx-eyebrow" :class="eyebrowClass">{{ eyebrowText }}</span>
                        <h3>{{ selected.label }}</h3>
                      </div>
                      <span v-if="open && !isFilled(selected.state) && (staff || selected.state !== 'pending') && selectedFit !== 'unknown'" class="pcx-fit-badge" :class="'is-' + selectedFit">
                        <CheckCircle2 v-if="selectedFit === 'now'" :size="14" aria-hidden="true" />{{ fitText[selectedFit] }}
                      </span>
                    </header>

                    <div v-if="isFilled(selected.state) || selectedPending" class="pcx-done-box" :class="{ 'is-pending': selectedPending }">
                      <Clock v-if="selectedPending" :size="18" aria-hidden="true" />
                      <CheckCircle2 v-else :size="18" class="pcx-ready-icon" aria-hidden="true" />
                      <div>
                        <strong>{{ confirmedText }}</strong>
                        <p v-if="selectedPending" class="pcx-muted">{{ selected.state === 'staff' ? '站务已整理，核对后用于复核，进度只计一次。' : '核对通过后会计入进度。' }}</p>
                        <p v-else-if="selected.progress" class="pcx-muted">{{ contributionDate(selected.progress.at) }}确认</p>
                        <button v-if="!staff && selected.receipt" type="button" class="pcx-text-btn touch-target" :disabled="uploading" @click="openReceipt(selected.receipt)">查看投稿</button>
                      </div>
                    </div>
                    <template v-else>
                      <p v-if="!open" class="pcx-muted">
                        {{ windowState.phase === 'ended' ? '征集已结束。此前提交的图仍会核对。' : '征集开始后可以提交截图。' }}
                      </p>
                      <template v-else>
                        <div v-if="distinctRequirement || selectedFit === 'later' || (selectedFit === 'past' && nowItems.length)" class="pcx-req-bar">
                          <p v-if="distinctRequirement" class="pcx-req-line"><span class="pcx-muted">需要的状态：</span><strong>{{ distinctRequirement }}</strong></p>
                          <p v-if="selectedFit === 'past' && nowItems.length" class="pcx-req-hint">
                            <button type="button" class="pcx-text-btn is-inline" :disabled="uploading" @click="select(nowItems[0], true)">看你现在能补的「{{ nowItems[0].label }}」</button>
                          </p>
                          <p v-else-if="selectedFit === 'later'" class="pcx-req-hint pcx-muted">升级到这一步时顺手截图即可，别一口气跳过。</p>
                        </div>
                        <details v-if="canSubmit || staff" :key="selected.id" class="pcx-steps-disclosure">
                          <summary>怎么拍（{{ steps.length }} 步）<ChevronDown :size="15" class="pcx-steps-chev" aria-hidden="true" /></summary>
                          <ol class="pcx-steps"><li v-for="step in steps" :key="step">{{ step }}</li></ol>
                        </details>
                        <ShotGuide v-if="staff" v-bind="shotPropsOf(selected)" />
                      </template>
                      <p v-if="!staff && selected.status === 'reshoot'" class="pcx-inline-note is-danger">
                        <AlertCircle :size="15" aria-hidden="true" />
                        <span><strong>上次投稿需补拍</strong> · {{ selected.receipt.reason }}
                          <button type="button" class="pcx-text-btn is-inline" :disabled="uploading" @click="openReceipt(selected.receipt)">看原因</button>
                        </span>
                      </p>
                      <div v-if="canSubmit && !isPhone" class="pcx-desktop-submit">
                        <SubmitPanel :key="draftKey" v-bind="submitProps" :disabled="!!history || !!zoom"
                          @pick="pick" @reuse="reuse" @remove="remove" @retry-preview="loadReusedPreview" @zoom="zoom = $event" @submit="submit" />
                      </div>
                      <div v-if="canSubmit && isPhone" class="pcx-mobile-draft-summary">
                        <span>拍图前确认<strong>主辅星全空</strong><template v-if="draft?.failed"> · 上次上传失败</template><template v-else-if="draft?.images.length"> · 已备好 {{ draft.images.length }} 张图</template></span>
                        <button type="button" class="pcx-text-btn touch-target" :disabled="uploading" @click="sheetOpen = true">查看示意图与上传</button>
                      </div>
                    </template>
                  </section>
                </div>
              </template>
            </div>

            <div v-if="isPhone && canSubmit" class="pcx-mobile-bar">
              <div class="pcx-mobile-bar-info">
                <strong>{{ active.name }} · {{ selected.label }}</strong>
                <span class="pcx-muted">{{ mobileBarText }}</span>
              </div>
              <button type="button" class="pcx-btn is-primary pcx-mobile-cta" :disabled="uploading" @click="sheetOpen = true">
                {{ draft?.images.length ? '继续提交（' + draft.images.length + ' 张）' : submitLabel }}
              </button>
            </div>
          </section>
        </template>
      </template>
    </div>

    <Teleport to="body">
      <div v-if="showSheet" class="pcx-mask" :style="sheetViewport" :inert="!!zoom" v-on="sheetBackdrop">
        <section ref="sheetPanel" class="pcx-sheet" :class="{ 'is-short': shortSheet }" role="dialog" aria-modal="true" aria-labelledby="pcx-sheet-title" tabindex="-1" @focusin="revealSheetControl">
          <div class="pcx-sheet-handle" aria-hidden="true"><i></i></div>
          <header class="pcx-sheet-head">
            <div>
              <h2 id="pcx-sheet-title">{{ active.name }} · {{ selected.label }}</h2>
              <p v-if="distinctRequirement" class="pcx-muted pcx-sheet-sub">{{ distinctRequirement }}</p>
            </div>
            <button type="button" class="pcx-icon-btn touch-target" aria-label="收起，已选的图会保留" :disabled="uploading" @click="closeSheet"><X :size="20" aria-hidden="true" /></button>
          </header>
          <div ref="sheetBody" class="pcx-sheet-body">
            <SubmitPanel :key="draftKey" v-bind="submitProps" in-sheet :disabled="!canSubmit || !!zoom"
              @pick="pick" @reuse="reuse" @remove="remove" @retry-preview="loadReusedPreview" @zoom="zoom = $event" @submit="submit" @cancel="closeSheet" />
          </div>
        </section>
      </div>

      <div v-if="history" class="pcx-mask is-center" :inert="!!zoom" v-on="historyBackdrop">
        <section ref="historyPanel" class="pcx-modal" role="dialog" aria-modal="true" aria-labelledby="pcx-history-title" tabindex="-1">
          <header class="pcx-modal-head">
            <div class="pcx-modal-title-wrap">
              <span class="pcx-status" :class="'is-' + history.status">{{ RECEIPT_LABEL[history.status] }}</span>
              <h2 id="pcx-history-title">{{ history.operator_name }} · {{ targetLabel(history.target_id) }}</h2>
            </div>
            <button type="button" class="pcx-icon-btn touch-target" aria-label="关闭投稿详情" @click="closeHistory"><X :size="20" aria-hidden="true" /></button>
          </header>
          <ContributionReceipt :receipt="history" :status="history.status" :operator="operatorFor(history)" @zoom="zoom = $event" />
          <footer class="pcx-modal-foot">
            <button type="button" class="pcx-btn is-secondary is-sm" @click="closeHistory">关闭</button>
            <button v-if="operatorFor(history)?.items.some(item => item.id === receiptTarget(history))" type="button"
              class="pcx-btn is-primary is-sm" @click="openOperator(operatorFor(history), receiptTarget(history))">查看这一项</button>
          </footer>
        </section>
      </div>

      <div v-if="zoom" ref="zoomPanel" class="pcx-zoom" role="dialog" aria-modal="true" aria-label="放大查看截图" tabindex="-1" v-on="zoomBackdrop">
        <button type="button" class="pcx-zoom-close touch-target" aria-label="关闭放大" @click="closeZoom"><X :size="22" aria-hidden="true" /></button>
        <div class="pcx-zoom-scroll" tabindex="0" aria-label="滚动查看大图">
          <ShotGuide v-if="zoom.guide" v-bind="zoom.guide" class="pcx-zoom-guide" />
          <div v-else class="pcx-zoom-image">
            <img :src="zoom.url" alt="投稿截图原图" />
            <i v-if="zoom.mark" class="pcx-image-mark" :style="{ left: zoom.mark.x * 100 + '%', top: zoom.mark.y * 100 + '%' }" aria-hidden="true"></i>
          </div>
        </div>
        <p v-if="isPhone && !zoom.guide" class="pcx-zoom-hint">可左右拖动查看数值</p>
      </div>
    </Teleport>
  </main>
</template>

<script setup>
import { computed, nextTick, onScopeDispose, reactive, ref, watch } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate, useRoute, useRouter } from 'vue-router'
import { AlertCircle, CheckCircle2, ChevronDown, ChevronLeft, ChevronRight, Clock, RefreshCw, X } from '@lucide/vue'
import { getContributionImage, listContributionReviews, submitContribution, updateContributionProgress } from '@/api/operatorContribution.js'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { contributionDate, contributionDateTime, contributionIdentity, contributionLastDay, contributionWindow } from '@/store/operatorContribution.js'
import { createUuid } from '@/utils/createUuid.js'
import { IMAGE_UPLOAD_PROFILES, ImageUploadError, prepareImageUpload } from '@/utils/imageUpload.js'
import OperatorAvatar from '@/components/operator/OperatorAvatar.vue'
import AdminReview from './AdminReview.vue'
import ContributionConfig from './ContributionConfig.vue'
import ContributionReceipt from './ContributionReceipt.vue'
import GroupGrid from './GroupGrid.vue'
import ShotGuide from './ShotGuide.vue'
import SubmitPanel from './SubmitPanel.vue'
import { CONTRIBUTION_IMAGE_GROUPS, contributionImageKind, contributionRoute, fitOf, isFilled, mainKindOf, missingImageGroups, RECEIPT_LABEL, receiptTarget, requirementOf, segments, shotPropsOf, stepsOf, targetLabel } from './model.js'
import '@/styles/skeleton.css'
import './contribution.css'

const props = defineProps({
  overview: Object,
  operators: { type: Array, required: true },
  receipts: { type: Array, required: true },
  catalog: { type: Array, required: true },
  recordsStatus: String,
  error: String,
  historyError: String,
  historyBusy: Boolean,
  hasMore: Boolean,
  accountId: String
})
const emit = defineEmits(['refresh', 'more-history', 'received'])
const route = useRoute()
const router = useRouter()
const { isPhone, isDesktop } = useViewportTier()
const windowState = contributionWindow
const rosterRoute = computed(() => {
  const query = { ...route.query }
  delete query.contribute
  delete query.contribute_game
  delete query.item
  return { path: '/operator', query }
})
const staff = ref(false)
const staffPanel = ref('')
const history = ref(null)
const historyOpen = computed(() => !!history.value)
const receiptsOpen = ref(false)
const showAllReceipts = ref(false)
const visibleReceipts = computed(() => isPhone.value || showAllReceipts.value ? props.receipts : props.receipts.slice(0, 3))
const receiptTotal = computed(() => props.overview?.my_submissions?.total ?? props.receipts.length)
const pendingTotal = computed(() => props.overview?.my_submissions?.pending ?? props.receipts.filter(row => row.status === 'pending').length)
const reshootReceipt = computed(() => props.overview?.my_submissions
  ? props.overview.my_submissions.latest_reshoot
  : props.receipts.find(row => row.status === 'reshoot'))
const open = computed(() => windowState.value.phase === 'open')
const totalContributable = computed(() => props.operators.filter(op => op.now.length).length)
const multipleGames = computed(() => new Set(props.operators.map(op => op.game)).size > 1)
const keyOf = op => op.game + ':' + op.id
const operatorFor = row => props.operators.find(op => op.id === row.operator_id && op.game === row.game)
const queryOperator = computed(() => props.operators.find(op => op.id === route.query.contribute && (!route.query.contribute_game || op.game === route.query.contribute_game)))
const active = computed(() => queryOperator.value || (!isPhone.value ? props.operators[0] : null))
const selected = computed(() => {
  const op = active.value
  return op?.items.find(item => item.id === route.query.item) || op?.now[0] || op?.items.find(item => !isFilled(item.state)) || op?.items[0]
})
const mobileView = computed(() => queryOperator.value && !staffPanel.value ? 'op' : 'overview')
const selectedGroup = computed(() => active.value?.groups.find(group => group.key === selected.value?.group))
const selectedFit = computed(() => selected.value ? fitOf(selected.value, active.value?.record) : 'unknown')
const selectedPending = computed(() => !staff.value && selected.value?.status === 'pending')
const fitText = { now: '按记录正好能拍', later: '按记录还没到这一步', past: '按记录已过这一步' }
const distinctRequirement = computed(() => {
  if (!selected.value) return ''
  const requirement = requirementOf(selected.value)
  return requirement === selected.value.label ? '' : requirement
})
const steps = computed(() => selected.value ? stepsOf(selected.value, active.value.name) : [])
const eyebrowText = computed(() => {
  const state = selected.value?.state
  if (isFilled(state)) return '已确认'
  if (!staff.value && (state === 'pending' || state === 'reshoot')) return RECEIPT_LABEL[state]
  return open.value && selectedFit.value === 'now' ? '你现在能拍' : '还缺这一项'
})
const eyebrowClass = computed(() => ({
  'is-now': eyebrowText.value === '你现在能拍',
  'is-done': isFilled(selected.value?.state),
  'is-danger': !staff.value && selected.value?.state === 'reshoot'
}))
const confirmedText = computed(() => {
  const item = selected.value
  if (selectedPending.value) return '你的截图正在等待站务核对'
  if (item.state === 'mine') return '这一项由你补齐并已采用'
  return item.state === 'staff' ? '站务已整理确认' : '已有玩家实拍确认'
})
const unconfirmed = computed(() => selectedGroup.value?.items.filter(item => !isFilled(item.state)).map(item => item.id) || [])
const staffTargets = computed(() => selectedGroup.value?.items.filter(item => item.state === 'staff').map(item => item.id) || [])
const openGroups = ref([])
const detail = ref(null)
const setDetail = element => { detail.value = element }
const workbenchColumns = computed(() => isPhone.value ? ['detail', 'groups'] : ['groups', 'detail'])
const nowItems = computed(() => open.value ? active.value?.now || [] : [])
const nowIds = computed(() => nowItems.value.map(item => item.id))
const laterSegments = computed(() => !open.value ? [] : segments(active.value?.items.filter(item =>
  item.group === 'level' && item.state === 'missing' && fitOf(item, active.value.record) === 'later') || []).slice(0, 3))
const segmentLabel = segment => segment.from === segment.to ? `${segment.from} 级` : `${segment.from}–${segment.to} 级（${segment.items.length} 项）`

watch(() => active.value && keyOf(active.value), () => { openGroups.value = [] }, { immediate: true })
watch([() => active.value && keyOf(active.value), () => selected.value?.group], ([, key]) => {
  if (key && !openGroups.value.includes(key)) openGroups.value.push(key)
}, { immediate: true })

function toggleGroup(key) {
  openGroups.value = openGroups.value.includes(key) ? openGroups.value.filter(value => value !== key) : [...openGroups.value, key]
}

function backToOverview() {
  closeHistory()
  staffPanel.value = ''
  void router.push(contributionRoute()).then(scrollToTop)
}

function openReceipt(row) {
  if (!uploading.value) history.value = row
}

function openOperator(op, itemId) {
  if (uploading.value) return
  closeHistory()
  staffPanel.value = ''
  const item = op.items.find(value => value.id === itemId) || op.now[0] || op.items.find(value => !isFilled(value.state)) || op.items[0]
  void router.push(contributionRoute(op, item)).then(() => {
    if (isPhone.value) scrollToTop()
    else if (itemId) detail.value?.scrollIntoView({ block: 'start' })
  })
}

function scrollToTop() {
  window.scrollTo({ top: 0, behavior: 'instant' })
}

async function select(item, reveal = false) {
  if (uploading.value) return
  await router.replace(contributionRoute(active.value, item))
  if (!openGroups.value.includes(item.group)) openGroups.value.push(item.group)
  if (isPhone.value || (reveal && !isDesktop.value)) {
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    await nextTick()
    detail.value?.scrollIntoView({ block: 'start', behavior: reduced ? 'instant' : 'smooth' })
  }
}

const drafts = reactive(new Map())
const draftKey = computed(() => selected.value ? JSON.stringify([contributionIdentity.value, props.accountId, keyOf(active.value), selected.value.id]) : '')
const emptyDraft = { images: [], reuseInitialized: false, failed: false, busy: false, error: '' }
const draft = computed(() => drafts.get(draftKey.value))
const uploading = ref(false)
const canSubmit = computed(() => !!(
  open.value && !props.error && !staff.value && selected.value && !isFilled(selected.value.state) && selected.value.status !== 'pending'
))
const submitLabel = computed(() => selected.value?.status === 'reshoot' ? '重新选图' : '我来补这张图')
const reusableImages = computed(() => {
  const op = active.value
  if (!op) return []
  if (op.reusable_images) return op.reusable_images
  const rows = props.receipts.filter(row => row.game === op.game && row.operator_id === op.id)
  return CONTRIBUTION_IMAGE_GROUPS.flatMap(({ kind }) => {
    for (const row of rows) {
      const index = row.image_kinds?.findIndex(value => contributionImageKind(value) === kind) ?? -1
      if (index >= 0) return [{ kind, submission_id: row.id, index }]
    }
    return []
  })
})
const submitProps = computed(() => ({
  item: selected.value, draft: draft.value || emptyDraft, reusableImages: reusableImages.value
}))
const mobileBarText = computed(() => {
  const images = draft.value?.images || []
  const missing = missingImageGroups(images)
  if (missing.length) return '还缺：' + missing.map(group => group.label).join('、')
  return images.every(image => image.reuse) ? '至少换一张新图' : '四张截图已齐全'
})
const sheetOpen = ref(false)
const showSheet = computed(() => sheetOpen.value && !!selected.value && (canSubmit.value || uploading.value))
const submitVisible = computed(() => canSubmit.value && !history.value && (!isPhone.value || showSheet.value))
const sheetPanel = ref(null)
const sheetBody = ref(null)
const historyPanel = ref(null)
const { viewportStyle: sheetViewport, shortViewport: shortSheet, revealFocusedControl: revealSheetControl } = useModalViewport(showSheet, sheetBody, sheetPanel)
const zoom = ref(null)
const zoomOpen = computed(() => !!zoom.value)
const zoomPanel = ref(null)
const closeSheet = () => { if (!uploading.value) sheetOpen.value = false }
const closeHistory = () => { history.value = null }
const closeZoom = () => { zoom.value = null }
const sheetBackdrop = useBackdropClose(closeSheet, { busy: uploading })
const historyBackdrop = useBackdropClose(closeHistory)
const zoomBackdrop = useBackdropClose(closeZoom)
useModalFocus(showSheet, sheetPanel, { initialFocus: () => sheetPanel.value, onEscape: closeSheet, preventRestoreScroll: true })
useModalFocus(historyOpen, historyPanel, { initialFocus: () => historyPanel.value, onEscape: closeHistory, preventRestoreScroll: true })
useModalFocus(zoomOpen, zoomPanel, { initialFocus: () => zoomPanel.value?.querySelector('button'), onEscape: closeZoom, preventRestoreScroll: true })
useBodyScrollLock(showSheet)
useBodyScrollLock(historyOpen)
useBodyScrollLock(zoomOpen)
watch(isPhone, phone => { if (!phone) closeSheet() })
watch(draftKey, () => { closeSheet(); closeZoom() })
watch(open, value => { if (!value) closeSheet() })
onBeforeRouteLeave(() => !uploading.value)
onBeforeRouteUpdate(() => !uploading.value)

watch([canSubmit, draftKey, reusableImages], ([allowed, , sources]) => {
  if (!allowed || !sources.length || uploading.value || draft.value?.reuseInitialized) return
  const current = ensureDraft()
  current.reuseInitialized = true
  const mainKind = mainKindOf(selected.value)
  current.images = [...current.images, ...sources
    .filter(source => source.kind !== mainKind && !current.images.some(image => image.kind === source.kind))
    .map(source => ({ kind: source.kind, reuse: source, url: null }))]
}, { immediate: true })

watch([submitVisible, () => draft.value?.images], ([visible, images]) => {
  if (visible) images?.filter(image => !image.previewError).forEach(loadReusedPreview)
}, { immediate: true })

function ensureDraft() {
  if (!draft.value) drafts.set(draftKey.value, { ...emptyDraft, images: [] })
  return draft.value
}

function setDraftImages(images) {
  Object.assign(ensureDraft(), { error: '', failed: false, requestId: null, images })
}

async function loadReusedPreview(image) {
  const current = draft.value
  if (!image.reuse || !current?.images.includes(image) || image.previewLoading || image.url) return
  const key = draftKey.value
  const { submission_id, index } = image.reuse
  image.previewLoading = true
  image.previewError = false
  try {
    const blob = await getContributionImage(submission_id, index)
    if (drafts.get(key) === current && current.images.includes(image)) image.url = URL.createObjectURL(blob)
  } catch {
    image.previewError = true
  } finally {
    image.previewLoading = false
  }
}

function releaseImage(image) {
  if (image.url) URL.revokeObjectURL(image.url)
}

const mimeByExtension = { jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', webp: 'image/webp' }
function pick(kind, file) {
  if (!file || !canSubmit.value || uploading.value) return
  const current = ensureDraft()
  const type = mimeByExtension[file.name.split('.').at(-1)?.toLowerCase()]
  if (!type || (file.type && file.type !== type) || file.size < 1) {
    current.error = '请选择 JPG、PNG 或 WebP 截图。'
    return
  }
  const maxSourceBytes = IMAGE_UPLOAD_PROFILES.FEEDBACK.maxSourceBytes
  if (file.size > maxSourceBytes) {
    current.error = `单张原图不能超过 ${maxSourceBytes / (1024 * 1024)} MiB。`
    return
  }
  const previous = current.images.find(image => image.kind === kind)
  if (previous) releaseImage(previous)
  const image = { kind, file: file.type ? file : new File([file], file.name, { type }), url: URL.createObjectURL(file) }
  setDraftImages([...current.images.filter(value => value !== previous), image])
}

function reuse(kind) {
  if (!canSubmit.value || uploading.value) return
  const source = reusableImages.value.find(image => image.kind === kind)
  const current = ensureDraft()
  if (!source || current.images.some(image => image.kind === kind)) return
  setDraftImages([...current.images, { kind, reuse: source, url: null }])
}

function remove(image) {
  if (uploading.value || !draft.value?.images.includes(image)) return
  releaseImage(image)
  setDraftImages(draft.value.images.filter(value => value !== image))
}

async function submit() {
  const current = draft.value
  if (!canSubmit.value || !current || missingImageGroups(current.images).length || uploading.value) return
  const owner = contributionIdentity.value
  const key = draftKey.value
  if (route.query.item !== selected.value.id) {
    await router.replace(contributionRoute(active.value, selected.value))
    if (key !== draftKey.value || !canSubmit.value || uploading.value || missingImageGroups(current.images).length) return
  }
  const images = CONTRIBUTION_IMAGE_GROUPS.flatMap(group => current.images.filter(image => image.kind === group.kind))
  const uploads = images.filter(image => !image.reuse)
  if (!uploads.length) return
  current.requestId ||= createUuid()
  const payload = current.payload?.request_id === current.requestId ? current.payload : {
    request_id: current.requestId,
    game: active.value.game,
    operator_id: active.value.id,
    target_id: selected.value.id,
    image_kinds: uploads.map(image => image.kind),
    reused_images: images.flatMap(image => image.reuse ? [image.reuse] : []),
    cultivation: { ...active.value.record }
  }
  current.payload = payload
  current.busy = uploading.value = true
  current.error = ''
  try {
    const files = []
    try {
      for (const { file } of uploads) {
        const prepared = await prepareImageUpload(file, IMAGE_UPLOAD_PROFILES.FEEDBACK)
        if (key !== draftKey.value || drafts.get(key) !== current || owner !== contributionIdentity.value) return
        files.push(prepared.file)
      }
    } catch (failure) {
      current.failed = true
      current.error = failure instanceof ImageUploadError ? failure.message : '图片处理失败，请更换截图后重试。'
      return
    }
    const receipt = await submitContribution(payload, files)
    current.images.forEach(releaseImage)
    drafts.delete(key)
    if (owner === contributionIdentity.value) {
      sheetOpen.value = false
      emit('received', receipt)
      emit('refresh')
    }
  } catch (failure) {
    current.failed = true
    current.error = (failure?.status && failure.message ? failure.message + '。' : '图片没传上去，可能是网络不稳。') + '图和目标都还在，可以重试。'
  } finally {
    current.busy = uploading.value = false
    if (!open.value || !isPhone.value) closeSheet()
  }
}

const reviews = ref([])
const reviewPage = ref(0)
const reviewId = ref('')
const reviewLoading = ref(false)
const moreReviews = ref(false)
const reviewError = ref('')
let reviewGeneration = 0

function toggleStaff() {
  staff.value = !staff.value
  staffPanel.value = ''
  closeHistory()
}

function openReviews() {
  staffPanel.value = 'reviews'
  void loadReviews(0)
}

async function loadReviews(page) {
  const read = ++reviewGeneration
  reviewLoading.value = true
  reviewError.value = ''
  try {
    const result = await listContributionReviews(page)
    if (read !== reviewGeneration) return
    reviews.value = result.items
    moreReviews.value = result.has_more
    reviewPage.value = page
  } catch (failure) {
    if (read === reviewGeneration) reviewError.value = failure?.message || '待核对投稿没读到。'
  } finally {
    if (read === reviewGeneration) reviewLoading.value = false
  }
}

function onReviewed() {
  reviewId.value = ''
  void loadReviews(0)
  emit('refresh')
}

const organizing = ref(false)
const organizeError = ref('')
async function organize(target_ids, organized) {
  organizing.value = true
  organizeError.value = ''
  try {
    await updateContributionProgress({ game: active.value.game, operator_id: active.value.id, target_ids, organized })
    emit('refresh')
  } catch (failure) {
    organizeError.value = failure?.message || '整理结果未保存。'
  } finally {
    organizing.value = false
  }
}

onScopeDispose(() => {
  reviewGeneration++
  drafts.forEach(value => value.images.forEach(releaseImage))
  drafts.clear()
})
</script>
