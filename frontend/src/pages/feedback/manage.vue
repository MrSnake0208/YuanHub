<template>
  <div class="feedback-page feedback-center manage-feedback">
    <IslandSidebar />

    <main id="main-content">
      <header class="page-header page-header--mobile-context page-header--keep-title feedback-manage-header">
        <div class="wrap">
          <div class="page-header-row">
            <h1 class="page-header-title">反馈工作台</h1>
            <router-link class="page-header-back page-header-mobile-actions" to="/maayuan-diagnostics">MaaYuan 诊断</router-link>
          </div>
        </div>
      </header>

      <section class="feedback-content">
        <div class="wrap">
          <div v-if="loadingAccess" class="permission-state" role="status">正在检查反馈权限…</div>
          <div v-else-if="!hasManagePermission" class="permission-state" role="alert">
            <ShieldAlert :size="24" aria-hidden="true" />
            <strong>{{ error || '暂无板块管理权限' }}</strong>
            <router-link class="feedback-primary-action" to="/feedback">前往我的反馈</router-link>
          </div>

          <template v-else>
            <div class="fw-toolbar">
              <div class="feedback-work-queues" role="group" aria-label="工作队列">
                <button v-for="status in statusTabs" :key="status.key" type="button" :aria-pressed="filterStatus === status.key" :class="{ on: filterStatus === status.key }" @click="setFilter(status)">
                  {{ status.label }} <span v-if="status.key !== 'PARKED'">{{ queueCounts[status.key] ?? '—' }}</span>
                </button>
              </div>
              <span v-if="onlyMine" class="fw-filter-chip">只看我负责的 <button type="button" class="touch-target" aria-label="取消只看我负责的" @click="toggleMine"><X :size="13" aria-hidden="true" /></button></span>
              <div class="fw-toolbar-filters">
                <select class="fw-select" :value="filterCategory" aria-label="负责板块" @change="changeListOption('category', $event)">
                  <option value="">全部板块</option>
                  <option v-for="option in categoryOptions" :key="option.key" :value="option.key">{{ feedbackCategoryLabel(option) }}</option>
                </select>
                <select class="fw-select" :value="sort" aria-label="反馈排序" @change="changeListOption('sort', $event)">
                  <option value="oldest">最早提交</option>
                  <option value="updated">最近更新</option>
                  <option value="latest">最新提交</option>
                </select>
                <button v-if="unreadCount" class="feedback-mark-read-button fw-unread" type="button" :disabled="markingAllRead || actionBusy || mergeBusy || feedbackUnreadState.loading" :title="markAllReadHint" @click="markAllUnreadFeedback">
                  <CheckCheck :size="15" aria-hidden="true" />{{ markingAllRead ? '标记中…' : `${unreadCount} 条未读 · 全部已读` }}
                </button>
                <div class="fw-pop-anchor" data-workbench-popover="settings">
                  <button class="fw-icon-btn touch-target" type="button" aria-label="列表设置" :aria-expanded="popover === 'settings'" @click="togglePopover('settings')"><SlidersHorizontal :size="17" aria-hidden="true" /></button>
                  <div v-if="popover === 'settings'" class="fw-pop fw-pop-right" role="group" aria-label="列表设置">
                    <label class="fw-pop-check"><input type="checkbox" :checked="onlyMine" @change="toggleMine($event)" />只看我负责的</label>
                    <label class="fw-pop-field">每页显示<select class="fw-select" :value="pageSize" aria-label="每页显示数量" @change="changeListOption('pageSize', $event)">
                      <option v-for="size in [20, 30, 50]" :key="size" :value="size">{{ size }} 条</option>
                    </select></label>
                    <p class="fw-pop-note">同一工单可能出现在多个队列，数量不可相加。</p>
                  </div>
                </div>
              </div>
            </div>
            <p v-if="queueCountError" class="feedback-form-error fw-queue-error" role="status">{{ queueCountError }} <button type="button" @click="loadQueueCounts">重试</button></p>

            <FeedbackTicketWorkspace
              :items="feedbacks"
              :selected-id="selectedId"
              :selected-item="selectedDetail"
              :loading="loading"
              :error="error"
              :total="totalCount"
              :page="page"
              :page-size="pageSize"
              :total-pages="totalPages"
              :category-label="categoryLabel"
              :status-label="statusLabel"
              :format-date="formatDate"
              :unread-feedback-ids="unreadFeedbackIds"
              :viewer-user-id="currentUserId()"
              :show-parking="filterStatus === 'ALL'"
              workflow
              :empty-message="filterStatus === 'PENDING' && !hasListFilters ? '待处理的都清空了' : '暂无符合条件的授权工单'"
              @select="selectTicket"
              @close="closeDetail"
              @escape="closePopover(true) || closeDetail()"
              @retry="loadFeedback"
              @page="changePage"
            >
              <template #search>
                <form class="feedback-search fw-search" role="search" @submit.prevent="searchFeedback">
                  <Search :size="16" aria-hidden="true" />
                  <input v-model="q" type="search" name="managed-feedback-search" aria-label="搜索工单" placeholder="搜索工单号或内容" />
                  <button type="submit" title="搜索" aria-label="搜索"><ArrowRight :size="16" aria-hidden="true" /></button>
                </form>
              </template>
              <template #empty>
                <button v-if="filterStatus === 'PENDING'" class="feedback-button fw-btn" type="button" @click="setFilter(statusTabs[1])">
                  {{ queueCounts.FOLLOWING ? `看看跟进中的 ${queueCounts.FOLLOWING} 条` : '看看跟进中' }}
                </button>
              </template>
              <template #notice>
                <div v-if="pageMessage && pageMessage.userId === currentUserId()" class="feedback-page-message fw-snack" role="status">
                  <span>{{ pageMessage.text }}</span>
                  <button v-if="pageMessage.undoId" type="button" :disabled="actionBusy || mergeBusy || markingAllRead" @click="undoLastAction"><Undo2 :size="15" aria-hidden="true" />撤销</button>
                  <button class="fw-snack-x" type="button" aria-label="关闭操作提示" @click="pageMessage = null"><X :size="15" aria-hidden="true" /></button>
                </div>
              </template>

              <template #detail-header="{ item }">
                <header class="fw-d-head">
                  <div class="fw-d-top">
                    <button class="fw-icon-btn fw-back touch-target" type="button" aria-label="返回列表" @click="closeDetail"><ArrowLeft :size="18" aria-hidden="true" /></button>
                    <div class="fw-d-heading">
                      <h2 id="ticket-detail-title" tabindex="-1" :title="item.title || item.content">{{ ticketTitle(item) }}</h2>
                      <span v-if="item.status" class="fw-status" :class="item.status !== 'OPEN' || item.mergedIntoId || item.parking ? 'is-closed' : item.needsReply ? 'is-reply' : 'is-waiting'">{{ statusLabel(item.status, item.hasAdminReply, item) }}</span>
                    </div>
                    <div class="fw-d-actions">
                      <template v-if="!detailLoading && item.status">
                        <button v-if="isOpen(item) && item.viewerCanManage" class="feedback-button fw-btn" type="button" :title="item.workflowStage !== 'PROCESSING' ? '先接单或发送回复后再结案' : undefined" :disabled="actionBusy || mergeBusy || markingAllRead || item.workflowStage !== 'PROCESSING'" @click="updateStatus(item.id, 'RESOLVED')"><CheckCircle2 :size="16" aria-hidden="true" />标记完成</button>
                        <button v-else-if="!item.mergedIntoId && item.status !== 'OPEN' && item.viewerCanManage" class="feedback-button fw-btn" type="button" :disabled="actionBusy || mergeBusy || markingAllRead" @click="updateStatus(item.id, 'OPEN')"><RotateCcw :size="16" aria-hidden="true" />重新打开</button>
                        <div class="fw-pop-anchor" data-workbench-popover="more">
                          <button ref="workflowMenuButton" class="fw-icon-btn touch-target" type="button" aria-label="更多操作" :aria-expanded="popover === 'more'" @click="togglePopover('more')"><Ellipsis :size="18" aria-hidden="true" /></button>
                          <div v-if="popover === 'more'" class="fw-pop fw-pop-right" role="group" aria-label="工单操作">
                            <span class="fw-menu-label">流转与归属</span>
                            <button v-if="isOpen(item) && item.viewerCanManage && item.workflowStage === 'UNASSIGNED'" type="button" :disabled="actionBusy" @click="runWorkflow('claim', item)">接单</button>
                            <button v-if="isOpen(item) && item.viewerCanTakeOver" type="button" :disabled="actionBusy" @click="openWorkflow('takeover')">接手…</button>
                            <button v-if="isOpen(item) && canManageSettings(item)" type="button" :disabled="actionBusy" @click="openWorkflow('assign')">转交运营…</button>
                            <button v-if="isOpen(item) && item.viewerCanManage && !item.parking" type="button" :disabled="actionBusy" @click="openWorkflow('park')">搁置…</button>
                            <button v-if="isOpen(item) && item.viewerCanManage && item.parking" type="button" :disabled="actionBusy" @click="updateParking(item.id, false)">取消搁置</button>
                            <button type="button" @click="openWorkflowHistory(item.id)">处理记录</button>
                            <template v-if="canMergeFeedback(item)">
                              <hr /><span class="fw-menu-label">整理归并</span>
                              <button type="button" :disabled="actionBusy" @click="openMergeDialog">合并到其他反馈…</button>
                            </template>
                            <template v-if="isOpen(item) && item.viewerCanManage">
                              <hr /><button class="danger" type="button" :disabled="actionBusy || markingAllRead" @click="openWorkflow('close')">关闭反馈…</button>
                            </template>
                          </div>
                        </div>
                      </template>
                      <span class="fw-d-nav">
                        <button class="fw-icon-btn" type="button" aria-label="上一条" title="上一条（K）" :disabled="!previousTicket || loading || actionBusy" @click="selectTicket(previousTicket.id)"><ChevronUp :size="17" aria-hidden="true" /></button>
                        <button class="fw-icon-btn" type="button" aria-label="下一条" title="下一条（J）" :disabled="!nextTicket || loading || actionBusy" @click="selectTicket(nextTicket.id)"><ChevronDown :size="17" aria-hidden="true" /></button>
                      </span>
                    </div>
                  </div>
                  <div v-if="item.status && !detailLoading" class="fw-meta">
                    <div class="fw-meta-group">
                      <span class="fw-meta-item fw-reporter">
                        <User :size="13" aria-hidden="true" /><strong>{{ reporterName(item) }}</strong>
                        <span v-if="reporterContact?.userId === currentUserId()" class="fw-reporter-email">{{ reporterContact.email }}</span>
                      </span>
                      <div v-if="isOpen(item) && canManageSettings(item)" class="fw-pop-anchor" data-workbench-popover="area">
                        <button class="fw-fact-btn touch-target" type="button" aria-label="调整板块" :aria-expanded="popover === 'area'" :disabled="actionBusy" @click="togglePopover('area')">{{ categoryLabel(item.workArea) }}<ChevronDown :size="13" aria-hidden="true" /></button>
                        <div v-if="popover === 'area'" class="fw-pop" role="group" aria-label="调整板块">
                          <button v-for="area in categoryOptions" :key="area.key" type="button" :aria-pressed="item.workArea === area.key" @click="runWorkflow('area', item, area.key)">
                            <Check v-if="item.workArea === area.key" :size="14" aria-hidden="true" /><span v-else class="fw-check-gap" />{{ feedbackCategoryLabel(area) }}
                          </button>
                        </div>
                      </div>
                      <span v-else class="fw-tag">{{ categoryLabel(item.workArea) }}</span>
                      <span v-if="!item.operatorAssigneeUserId || item.operatorAssigneeUserId !== currentUserId()" class="fw-meta-item"><span class="fw-meta-k">负责</span>{{ item.operatorAssigneeUserId ? item.operatorAssigneeName || item.operatorAssigneeUserId : '未接单' }}</span>
                      <span v-if="item.createdAt" class="fw-meta-item"><span class="fw-meta-k">提交</span><time :datetime="item.createdAt">{{ formatDate(item.createdAt) }}</time></span>
                    </div>
                    <div class="fw-meta-group fw-meta-tech">
                      <span v-if="diagnosticsLine(item)" class="detail-build fw-build" :title="[diagnosticsLine(item), item.diagnostics?.buildTime].filter(Boolean).join(' · ')">{{ diagnosticsLine(item) }}</span>
                      <button class="fw-id-chip" type="button" :title="'复制工单号 ' + item.id" :aria-label="'复制工单号 ' + item.id" @click="copyTicketId(item.id)"><code>{{ shortTicketId(item.id) }}</code><Copy :size="12" aria-hidden="true" /></button>
                    </div>
                  </div>
                </header>

                <div v-if="item.mergedIntoId || item.mergedSourceIds?.length" class="fw-strip fw-merge-relations" aria-label="反馈合并关系">
                  <GitMerge :size="14" aria-hidden="true" />
                  <template v-if="item.mergedIntoId">
                    <span>已合并至</span><button type="button" :title="item.mergedIntoId" @click="selectTicket(item.mergedIntoId)">{{ shortTicketId(item.mergedIntoId) }}</button>
                  </template>
                  <template v-else>
                    <span>已归并 {{ item.mergedCount }} 条：</span><button v-for="sourceId in item.mergedSourceIds" :key="sourceId" type="button" :title="sourceId" @click="selectTicket(sourceId)">{{ shortTicketId(sourceId) }}</button>
                  </template>
                </div>

                <div v-if="item.parking" class="fw-strip fw-parking">
                  <strong>已搁置</strong>
                  <span v-if="item.parking.reason">· {{ parkingReasons[item.parking.reason] }}</span>
                  <span>· <time :datetime="item.parking.at">{{ formatDate(item.parking.at) }}</time></span>
                  <span>· {{ item.parking.byName || item.parking.by }}</span>
                  <button v-if="item.viewerCanManage" class="feedback-button fw-btn" type="button" :disabled="actionBusy" @click="updateParking(item.id, false)">取消搁置</button>
                </div>

                <form v-if="workflowMode" class="fw-strip fw-inline-flow" :aria-label="workflowModeLabel(workflowMode)" @submit.prevent="submitWorkflow(item)">
                  <strong>{{ workflowModeLabel(workflowMode) }}</strong>
                  <template v-if="workflowMode === 'park' || workflowMode === 'close'">
                    <div v-if="workflowMode === 'park'" class="fw-reason-chips" role="group" aria-label="搁置原因（选填）">
                      <button v-for="(label, code) in parkingReasons" :key="code" class="feedback-button" type="button" :disabled="actionBusy" :aria-pressed="workflowTarget === code" @click="workflowTarget = workflowTarget === code ? '' : code">{{ label }}</button>
                    </div>
                    <div v-else class="fw-reason-chips" role="group" aria-label="常见关闭原因">
                      <button v-for="(note, label) in closeReasons" :key="label" class="feedback-button" type="button" :disabled="actionBusy" :aria-pressed="workflowTarget === label" @click="fillCloseReason(label, note)">{{ label }}</button>
                    </div>
                    <p v-if="workflowMode === 'close' && workflowTarget === '重复反馈'" class="fw-flow-hint">
                      可以合并时，建议通过「更多操作 → 合并到其他反馈」统一跟进。
                    </p>
                    <label class="fw-flow-text">
                      {{ workflowMode === 'park' ? '同时回复玩家（选填）' : '关闭原因（玩家可见）' }}
                      <textarea ref="workflowForm" v-model="workflowNote" class="fw-inline-note" rows="2" :maxlength="workflowMode === 'park' ? 1000 : undefined" :required="workflowMode === 'close'" :disabled="actionBusy" />
                    </label>
                  </template>
                  <template v-else>
                    <select v-if="workflowMode === 'assign'" v-model="workflowTarget" class="fw-select" aria-label="新负责人" required :disabled="workflowBusy || assigneesLoading || !!assigneesError || !workflowAssignees.length">
                      <option value="">选择运营负责人</option><option v-for="assignee in workflowAssignees" :key="assignee.id" :value="assignee.id">{{ assignee.userName }}（{{ assignee.id }}）</option>
                    </select>
                    <span v-else class="fw-flow-owner">新负责人：我</span>
                    <input ref="workflowForm" v-model.trim="workflowNote" class="fw-inline-note" type="text" maxlength="1000" required :disabled="workflowBusy" placeholder="交接说明（必填）" aria-label="交接说明" />
                  </template>
                  <button class="feedback-button fw-btn" type="button" :disabled="actionBusy" @click="cancelWorkflow">取消</button>
                  <button class="feedback-button fw-btn" type="submit" :disabled="actionBusy || (workflowMode === 'assign' && (assigneesLoading || !workflowTarget)) || (workflowMode === 'close' && !workflowNote.trim())">{{ actionBusy ? '处理中…' : workflowSubmitLabel[workflowMode] }}</button>
                  <template v-if="workflowMode === 'assign'">
                    <p v-if="assigneesLoading" class="fw-flow-hint" role="status">正在加载可转交的运营负责人…</p>
                    <p v-else-if="assigneesError" class="fw-flow-hint feedback-workflow-error" role="alert">{{ assigneesError }} <button type="button" @click="loadWorkflowAssignees(item.id)">重试</button></p>
                    <p v-else-if="!workflowAssignees.length" class="fw-flow-hint">当前板块没有其他可转交的运营负责人。</p>
                  </template>
                </form>
              </template>

              <template #detail="{ item }">
                <FeedbackTicketDetail v-if="!detailLoading" :item="item" :error="item.status ? '' : detailError" :format-date="formatDate" :viewer-user-id="currentUserId()" viewer-actor-mode="ADMIN" reporter-label="提交人" workflow />
                <div v-else class="fw-detail-skel" role="status">
                  <span class="sr-only skeleton-status">正在加载详情…</span><i v-for="i in 3" :key="i" class="skeleton-fill" aria-hidden="true" />
                </div>
                <button v-if="!detailLoading && !item.status && detailError" class="feedback-button fw-btn" type="button" @click="loadFeedbackDetail(item.id)">重新加载详情</button>
              </template>
              <template #detail-actions="{ item }">
                <p v-if="item.status && detailError" class="fw-action-error feedback-workflow-error" role="alert">{{ detailError }}</p>
                <FeedbackWorkbenchComposer
                  v-if="!detailLoading && isOpen(item) && item.viewerCanManage"
                  :key="item.id"
                  v-model="replyContent"
                  :reporter="reporterName(item)"
                  :media="replyMedia"
                  :busy="actionBusy || mergeBusy || markingAllRead"
                  :sending="replying"
                  :quick-open="popover === 'quick'"
                  @toggle-quick="togglePopover('quick')"
                  @close-quick="closePopover()"
                  @submit="submitReply(item.id, $event)"
                />
                <footer v-else-if="!detailLoading && !item.mergedIntoId && (item.status === 'RESOLVED' || item.status === 'DISMISSED')" class="fw-closed-bar">
                  <CheckCircle2 v-if="item.status === 'RESOLVED'" :size="16" aria-hidden="true" /><CircleX v-else :size="16" aria-hidden="true" />
                  <strong>{{ statusLabel(item.status, item.hasAdminReply, item) }}</strong><span v-if="item.updatedAt">· <time :datetime="item.updatedAt">{{ formatDate(item.updatedAt) }}</time></span><span v-if="item.handler?.userName && item.handledAt === item.updatedAt">· {{ item.handler.userName }} {{ item.status === 'RESOLVED' ? '结案' : '关闭' }}</span>
                </footer>
              </template>
            </FeedbackTicketWorkspace>
          </template>
        </div>
      </section>
    </main>

    <AdminFeedbackMergeDialog
      :open="mergeOpen"
      :source-id="selectedId"
      :source-title="selectedDetail?.title || selectedDetail?.content || selectedId"
      :busy="mergeBusy"
      :submit-error="mergeError"
      @close="mergeOpen = false"
      @confirm="confirmMerge"
    />
    <Teleport to="body">
      <div v-if="workflowHistoryOpen" class="modal-mask is-raised" role="presentation" v-on="backdropClose">
        <section ref="historyPanel" class="modal feedback-modal feedback-history-dialog" role="dialog" aria-modal="true" aria-labelledby="feedback-history-title" tabindex="-1">
          <header class="modal-head"><div><h2 id="feedback-history-title">处理记录</h2><small>工单 {{ selectedId }}</small></div><button ref="workflowHistoryCloseButton" type="button" aria-label="关闭处理记录" title="关闭" @click="closeWorkflowHistory"><X :size="20" aria-hidden="true" /></button></header>
          <div class="feedback-history-body">
            <p v-if="workflowEventsLoading" role="status">正在加载处理记录…</p>
            <p v-else-if="workflowEventsError" class="feedback-workflow-error" role="alert">{{ workflowEventsError }} <button type="button" @click="loadWorkflowEvents(selectedId)">重试</button></p>
            <ol v-else-if="workflowEvents.length" class="feedback-workflow-events"><li v-for="event in workflowEvents" :key="event.id"><div><b>{{ workflowActionLabel(event.action) }}</b><time v-if="event.createdAt" :datetime="event.createdAt">{{ formatDate(event.createdAt) }}</time></div><span v-if="event.actorUserId">操作人 {{ event.actorUserId }}</span><p v-if="event.note && event.note !== workflowActionLabel(event.action)">{{ event.note }}</p></li></ol>
            <p v-else>暂无处理记录</p>
          </div>
        </section>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { subscribeFeedbackNotificationRefresh } from '../../store/notificationRealtime.js'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter, onBeforeRouteUpdate } from 'vue-router'
import { modalFocusState, useModalFocus } from '@/composables/useModalFocus.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'
import { dialog } from '@/utils/dialog.js'
import {
  ArrowLeft, ArrowRight, Check, CheckCheck, CheckCircle2, ChevronDown, ChevronUp, CircleX, Copy, Ellipsis,
  GitMerge, RotateCcw, Search, ShieldAlert, SlidersHorizontal, Undo2, User, X
} from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import AdminFeedbackMergeDialog from '@/components/feedback/AdminFeedbackMergeDialog.vue'
import FeedbackWorkbenchComposer from '@/components/feedback/FeedbackWorkbenchComposer.vue'
import FeedbackTicketDetail from '@/components/feedback/FeedbackTicketDetail.vue'
import FeedbackTicketWorkspace from '@/components/feedback/FeedbackTicketWorkspace.vue'
import { feedbackCategoryLabel } from '@/utils/feedbackCategories.js'
import {
  appendManagedFeedbackMessage,
  claimFeedback,
  assignFeedback,
  changeFeedbackWorkArea,
  listFeedbackWorkflowEvents,
  listFeedbackAssignees,
  getManagedFeedback,
  getFeedbackAccess,
  getFeedbackQueueCounts,
  listWorkflowFeedback,
  mergeFeedback,
  parkFeedback,
  unparkFeedback,
  updateManagedFeedbackStatus
} from '@/api/feedback.js'
import { auth } from '@/store/auth.js'
import * as feedbackUnreadStore from '@/store/feedbackUnread.js'
import { useFeedbackMedia } from '@/utils/feedbackMedia.js'
import { formatBuildInfo } from '@/config/buildInfo.js'
import '@/styles/page-header.css'

const { feedbackUnreadState, subscribeFeedbackUnread } = feedbackUnreadStore
const statusTabs = [
  { key: 'PENDING', label: '待处理' },
  { key: 'FOLLOWING', label: '跟进中' },
  { key: 'PARKED', label: '搁置' },
  { key: 'CLOSED', label: '已结束' },
  { key: 'ALL', label: '全部' }
]
const defaultParkingReply = '已记下，暂时还没法处理，有进展会在这里告诉你。'
const parkingReasons = { BACKLOG: '需求池', NO_SOLUTION: '暂无方案', UPSTREAM: '等上游' }
const closeReasons = {
  重复反馈: '这个问题和另一条反馈是同一件事，我们会在那边统一跟进，这条先关闭啦。',
  设计如此: '这里目前是有意这样设计的：',
  暂时无法复现: '我们这边暂时没能复现这个问题。如果再遇到，欢迎重新提交一条反馈并附上截图或操作步骤。',
  不在处理范围: '这个不在 YuanHub 能处理的范围内，'
}
const workflowSubmitLabel = { takeover: '确认接手', assign: '确认转交', park: '确认搁置', close: '确认关闭' }
const route = useRoute()
const router = useRouter()
const feedbacks = ref([])
const rawAccess = ref({ superAdmin: false, operatorAreas: [], availableWorkAreas: [] })
const access = computed(() => {
  const keys = new Set(categoryCatalog.value.map(option => option.key))
  return { ...rawAccess.value,
    operatorAreas: rawAccess.value.operatorAreas.filter(key => keys.has(key)),
    availableWorkAreas: rawAccess.value.availableWorkAreas.filter(option => keys.has(option.key))
  }
})
const categoryCatalog = ref([])
const loadingAccess = ref(true)
const loading = ref(false)
const error = ref('')
const page = ref(1)
const pageSize = ref(20)
const totalCount = ref(0)
const q = ref('')
const searchKeyword = ref('')
const sort = ref('oldest')
const queueCounts = ref({})
const queueCountError = ref('')
const pageMessage = ref(null)
const filterStatus = ref('PENDING')
const filterCategory = ref('')
const onlyMine = ref(false)
const selectedId = ref('')
const selectedListIndex = ref(-1)
const selectedDetail = ref(null)
const reporterContact = ref(null)
const detailLoading = ref(false)
const detailError = ref('')
const replyContent = ref('')
const replying = ref(false)
const updatingStatus = ref(false)
const markingAllRead = ref(false)
const mergeOpen = ref(false)
const mergeBusy = ref(false)
const mergeError = ref('')
const popover = ref('')
const workflowMode = ref('')
const workflowTarget = ref('')
const workflowNote = ref('')
const workflowBusy = ref(false)
const workflowMenuButton = ref(null)
const workflowForm = ref(null)
const workflowHistoryOpen = ref(false)
const workflowHistoryCloseButton = ref(null)
const historyPanel = ref(null)
const workflowEvents = ref([])
const workflowEventsLoading = ref(false)
const workflowEventsError = ref('')
const workflowAssignees = ref([])
const assigneesLoading = ref(false)
const assigneesError = ref('')
const replyMedia = useFeedbackMedia()
const replyDirty = computed(() => Boolean(replyContent.value.trim() || replyMedia.items.length))
const flowDirty = computed(() => Boolean(workflowMode.value && (
  workflowTarget.value || workflowNote.value.trim() !== (workflowMode.value === 'park' ? defaultParkingReply : '')
)))
const draftDirty = computed(() => replyDirty.value || flowDirty.value)
onBeforeRouteUpdate(() => !(workflowBusy.value || updatingStatus.value || replying.value || mergeBusy.value || markingAllRead.value))
const confirmDraftDiscard = useUnsavedChanges(draftDirty, '回复或流转草稿')
useModalFocus(() => workflowHistoryOpen.value, historyPanel, {
  initialFocus: () => workflowHistoryCloseButton.value,
  onEscape: closeWorkflowHistory
})
const actionBusy = computed(() => workflowBusy.value || updatingStatus.value || replying.value || detailLoading.value)
let isMounted = false
let ready = false
let loadRequestId = 0
let detailRequestId = 0
let workflowEventsRequestId = 0
let assigneesRequestId = 0
let queueCountRequestId = 0
let stopFeedbackUnread = null

const hasManagePermission = computed(() => access.value.superAdmin || access.value.operatorAreas.length > 0)
const categoryOptions = computed(() => {
  const all = access.value.availableWorkAreas
  return access.value.superAdmin ? all : all.filter(option => access.value.operatorAreas.includes(option.key))
})
const totalPages = computed(() => Math.max(1, Math.ceil(totalCount.value / pageSize.value)))
const unreadFeedbackIds = computed(() => feedbackUnreadState.ids)
const unreadCount = computed(() => unreadFeedbackIds.value.length)
const hasListFilters = computed(() => onlyMine.value || filterCategory.value || searchKeyword.value)
const currentIndex = computed(() => feedbacks.value.findIndex(item => item.id === selectedId.value))
const previousTicket = computed(() => feedbacks.value[(currentIndex.value >= 0 ? currentIndex.value : selectedListIndex.value) - 1])
const nextTicket = computed(() => feedbacks.value[currentIndex.value >= 0 ? currentIndex.value + 1 : Math.max(0, selectedListIndex.value)])
const markAllReadHint = computed(() => unreadCount.value > 0
  ? `将全部 ${unreadCount.value} 条未读反馈标记为已读`
  : '当前没有未读反馈')

function categoryLabel(category) {
  const option = categoryCatalog.value.find(option => option.key === category)
  return option ? feedbackCategoryLabel(option) : category || '其他模块'
}

function statusLabel(status, hasAdminReply, item) {
  if (item?.mergedIntoId) return '已合并'
  if (item?.parking) return '已搁置'
  if (status === 'OPEN') return item?.needsReply ? (item.operatorAssigneeUserId ? '待回复' : '新反馈') : '跟进中'
  return { RESOLVED: '已完成', DISMISSED: '已关闭' }[status] || status || '未知状态'
}

function isOpen(item) {
  return item?.status === 'OPEN' && !item.mergedIntoId
}

function reporterName(item) {
  return item.reporterName || item.reporter?.userName || '未知用户'
}

function ticketTitle(item) {
  return item.title || item.content?.slice(0, 100) || '工单 #' + item.id
}

function shortTicketId(id) {
  return '#' + id.replace(/^rpt_/, '').slice(0, 8)
}

function diagnosticsLine(item) {
  const info = item.diagnostics
  const client = item.clientInfo ?? item.client_info
  const agent = client?.consent ? client.userAgent ?? client.user_agent ?? '' : ''
  const browser = agent.match(/(?:Edg(?:A|iOS)?|Chrome|CriOS|Firefox|FxiOS)\/[\d.]+/)?.[0]
    ?.replace(/^Edg(?!e)\w*/, 'Edge').replace(/^CriOS/, 'Chrome').replace(/^FxiOS/, 'Firefox').replace('/', ' ')
    || (/Safari\//.test(agent) ? 'Safari' : '')
  const platform = /Android/.test(agent) ? 'Android' : agent.match(/iPhone|iPad|Windows|Mac OS X|Linux/)?.[0]
  return [info?.productVersion ? formatBuildInfo(info) : '', browser, platform].filter(Boolean).join(' · ')
}

function canManageSettings(item) {
  return Boolean(item?.viewerCanManage && item.workflowStage !== 'UNASSIGNED' && !item.mergedIntoId)
}

function canMergeFeedback(item) {
  if (item?.source === 'maayuan_diagnostic') return false
  return canManageSettings(item) && item.status === 'OPEN' && !item.mergedCount
}

function formatDate(value) {
  if (!value) return ''
  return new Date(value).toLocaleDateString('zh-CN', { month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' })
}

function currentUserId() {
  const user = auth.userInfo
  return user && (user.id || user.userId || user.user_id) ? String(user.id || user.userId || user.user_id) : ''
}

async function loadQueueCounts() {
  const requestId = ++queueCountRequestId
  const userId = currentUserId()
  queueCountError.value = ''
  try {
    const counts = await getFeedbackQueueCounts(statusTabs.filter(tab => tab.key !== 'PARKED').map(tab => tab.key), {
      mine: onlyMine.value,
      workArea: filterCategory.value || undefined,
      q: searchKeyword.value || undefined
    })
    if (isMounted && requestId === queueCountRequestId && userId === currentUserId()) queueCounts.value = counts
  } catch (e) {
    if (!isMounted || requestId !== queueCountRequestId || userId !== currentUserId()) return
    queueCounts.value = {}
    if (!await handleForbidden(e)) queueCountError.value = '队列数量暂不可用'
  }
}

async function loadAccess() {
  loadingAccess.value = true
  try {
    const data = await getFeedbackAccess()
    if (!isMounted) return
    const rawAreas = data.availableCategories || data.available_categories || data.availableAreas || data.available_areas || []
    const catalog = data.categoryCatalog || data.category_catalog || rawAreas
    if (!catalog.length) throw new Error('反馈板块目录为空')
    categoryCatalog.value = catalog
    rawAccess.value = {
      superAdmin: Boolean(data.superAdmin ?? data.super_admin),
      operatorAreas: data.operatorAreas || data.operator_areas || [],
      availableWorkAreas: rawAreas
    }
  } catch (e) {
    if (isMounted && !await handleForbidden(e)) error.value = e.message || '反馈权限加载失败'
  } finally {
    loadingAccess.value = false
  }
}

async function loadFeedback({ background = false } = {}) {
  if (!isMounted || !hasManagePermission.value || (background && loading.value)) return
  const requestId = ++loadRequestId
  const userId = currentUserId()
  if (!background) {
    loading.value = true
    error.value = ''
    queueCounts.value = {}
  }
  void loadQueueCounts()
  try {
    const data = await listWorkflowFeedback({
      page: page.value,
      pageSize: pageSize.value,
      queue: filterStatus.value,
      mine: onlyMine.value,
      workArea: filterCategory.value || undefined,
      q: searchKeyword.value || undefined,
      sortBy: sort.value === 'updated' ? 'updatedAt' : 'createdAt',
      sortOrder: sort.value === 'oldest' ? 'asc' : 'desc'
    })
    if (!isMounted || requestId !== loadRequestId || userId !== currentUserId()) return
    totalCount.value = Number(data.total ?? data.items?.length ?? 0)
    if (page.value > totalPages.value) {
      page.value = totalPages.value
      return await loadFeedback({ background })
    }
    feedbacks.value = data.items || []
    if (currentIndex.value >= 0) selectedListIndex.value = currentIndex.value
    return true
  } catch (e) {
    if (requestId === loadRequestId && userId === currentUserId() && !await handleForbidden(e) && !background) error.value = e.message || '反馈加载失败'
  } finally {
    if (requestId === loadRequestId && !background) loading.value = false
  }
}

async function changeListOption(key, event) {
  const model = { category: filterCategory, sort, pageSize }[key]
  const input = event.target
  const next = input.value
  input.value = String(model.value)
  if (!await closeDetail()) return
  model.value = key === 'pageSize' ? Number(next) : next
  page.value = 1
  await loadFeedback()
}

async function toggleMine(event) {
  if (event?.target.type === 'checkbox') event.target.checked = onlyMine.value
  if (!await closeDetail()) return
  onlyMine.value = !onlyMine.value
  page.value = 1
  await loadFeedback()
}

async function setFilter(status) {
  if (filterStatus.value === status.key) return
  if (!await closeDetail()) return
  filterStatus.value = status.key
  page.value = 1
  await loadFeedback()
}

function togglePopover(name) {
  popover.value = popover.value === name ? '' : name
}

function closePopover(restoreFocus = false) {
  const name = popover.value
  if (!name) return false
  if (restoreFocus) document.querySelector(`[data-workbench-popover="${name}"] [aria-expanded], [data-workbench-popover="${name}"][aria-expanded]`)?.focus()
  popover.value = ''
  return true
}

function dismissPopover(event) {
  if (popover.value && event.target.closest?.('[data-workbench-popover]')?.dataset.workbenchPopover !== popover.value) closePopover()
}

function handleWorkbenchKeys(event) {
  if (event.defaultPrevented || modalFocusState.active || dialog._state?.visible || mergeOpen.value) return
  if (event.key === 'Escape' && closePopover(true)) {
    event.preventDefault()
    return
  }
  if (popover.value || event.isComposing || event.repeat || event.metaKey || event.ctrlKey || event.altKey ||
    event.target.closest?.('input, textarea, select, [contenteditable]') || loading.value || actionBusy.value) return
  const key = event.key.toLowerCase()
  const ticket = key === 'j' ? nextTicket.value : key === 'k' ? previousTicket.value : null
  if (ticket && selectedId.value) {
    event.preventDefault()
    void selectTicket(ticket.id)
  }
}

function showNotice(text, undo = {}) {
  pageMessage.value = { text, userId: currentUserId(), ...undo }
}

async function copyTicketId(id) {
  const userId = currentUserId()
  try {
    await navigator.clipboard.writeText(id)
    if (isMounted && selectedId.value === id && currentUserId() === userId) showNotice('工单号已复制')
  } catch {
    if (isMounted && selectedId.value === id && currentUserId() === userId) showNotice(`无法复制，工单号：${id}`)
  }
}

async function searchFeedback() {
  const next = q.value.trim()
  if (!await closeDetail()) return
  searchKeyword.value = next
  page.value = 1
  await loadFeedback()
}

async function markAllUnreadFeedback() {
  if (markingAllRead.value || actionBusy.value || mergeBusy.value || feedbackUnreadState.loading || unreadCount.value === 0) return
  const markAllRead = feedbackUnreadStore.markAllManagedFeedbackRead
  if (typeof markAllRead !== 'function') return
  const userId = currentUserId()
  const count = unreadCount.value
  markingAllRead.value = true
  try {
    const confirmed = await dialog.confirm({
      title: '将全部反馈标为已读？',
      message: `将 ${count} 条未读反馈标为已读，包含当前筛选之外的工单。此操作不会完成或结案工单。`,
      confirmText: '全部标为已读', cancelText: '取消'
    })
    if (!confirmed || !isMounted || userId !== currentUserId()) return
    pageMessage.value = null
    await markAllRead()
    if (isMounted && userId === currentUserId()) {
      showNotice('全部未读反馈已标为已读，工单处理状态未改变。')
      void loadFeedback({ background: true })
    }
  } catch (e) {
    if (isMounted && userId === currentUserId()) showNotice(e.message || '标为已读失败，请重试。')
  } finally {
    markingAllRead.value = false
  }
}

async function changePage(nextPage) {
  if (nextPage < 1 || nextPage > totalPages.value || loading.value) return
  if (!await closeDetail()) return
  page.value = nextPage
  await loadFeedback()
}

function selectTicket(id) {
  const nextId = String(id)
  if (nextId !== selectedId.value) return changeSelectedTicket(nextId)
}

function replaceTicketQuery(id) {
  const query = { ...route.query }
  delete query.space
  if (id) query.id = id
  else delete query.id
  return router.replace({ query })
}

function openTicket(id) {
  if (!id || !hasManagePermission.value) return
  selectedId.value = id
  selectedListIndex.value = currentIndex.value
  selectedDetail.value = { id }
  void loadFeedbackDetail(id)
}

function isCurrentDetail(requestId, id, userId) {
  return isMounted && requestId === detailRequestId && selectedId.value === id && currentUserId() === userId
}

async function loadFeedbackDetail(id, { background = false } = {}) {
  const requestId = ++detailRequestId
  const userId = currentUserId()
  if (!background) {
    resetWorkflowHistory()
    detailLoading.value = true
    detailError.value = ''
  }
  try {
    const { reporterEmail, ...detail } = await getManagedFeedback(id)
    if (!isCurrentDetail(requestId, id, userId)) return
    reporterContact.value = reporterEmail ? { email: reporterEmail, userId } : null
    replaceTicket(detail)
    if (background) void loadFeedback({ background: true })
    await nextTick()
    if (!isCurrentDetail(requestId, id, userId)) return
    selectedId.value = id
    void feedbackUnreadStore.refreshFeedbackUnread({ force: true })
    return true
  } catch (e) {
    if (isCurrentDetail(requestId, id, userId) && !await handleForbidden(e)) detailError.value = e.message || '详情加载失败'
  } finally {
    if (isCurrentDetail(requestId, id, userId)) detailLoading.value = false
  }
}

function replaceTicket(detail) {
  const previous = selectedDetail.value
  if (previous?.id === detail.id) {
    if (!detail.firstUnreadMessageId && detail.status === 'OPEN') detail.firstUnreadMessageId = previous.firstUnreadMessageId
    if (detail.mergedCount && !detail.mergedSourceIds?.length) detail.mergedSourceIds = previous.mergedSourceIds
    if (isOpen(detail) && detail.parking === undefined) detail.parking = previous.parking
  }
  selectedDetail.value = detail
  const index = feedbacks.value.findIndex(item => item.id === detail.id)
  if (index >= 0) {
    feedbacks.value.splice(index, 1, detail)
    selectedListIndex.value = index
  }
}

function closeDetail() {
  return changeSelectedTicket('')
}

async function changeSelectedTicket(nextId, { afterStatus = false } = {}) {
  if (workflowBusy.value || mergeBusy.value || markingAllRead.value) return false
  if (!nextId && !selectedId.value && !route.query.id) {
    if (!afterStatus) pageMessage.value = null
    return true
  }
  const requestId = detailRequestId
  const userId = currentUserId()
  if (!afterStatus && draftDirty.value && (!await confirmDraftDiscard() || !isMounted || requestId !== detailRequestId || userId !== currentUserId())) return false
  if (!afterStatus) pageMessage.value = null
  resetDetail()
  openTicket(nextId)
  if (nextId || route.query.id) await replaceTicketQuery(nextId)
  return true
}

function resetDetail() {
  detailRequestId += 1
  detailLoading.value = false
  replying.value = false
  updatingStatus.value = false
  selectedId.value = ''
  selectedListIndex.value = -1
  selectedDetail.value = null
  reporterContact.value = null
  detailError.value = ''
  cancelReply()
  mergeOpen.value = false
  mergeBusy.value = false
  clearWorkflow()
  popover.value = ''
  resetWorkflowHistory()
}

async function openWorkflow(mode) {
  if (workflowBusy.value || workflowMode.value === mode) return
  const requestId = detailRequestId
  const userId = currentUserId()
  if (flowDirty.value && (!await confirmDraftDiscard() || !isCurrentDetail(requestId, selectedId.value, userId))) return
  closePopover(true)
  clearWorkflow()
  workflowMode.value = mode
  if (mode === 'park') workflowNote.value = defaultParkingReply
  detailError.value = ''
  if (mode === 'assign') void loadWorkflowAssignees(selectedId.value)
  if (mode) nextTick(() => workflowForm.value?.focus())
  else nextTick(() => workflowMenuButton.value?.focus())
}

function clearWorkflow() {
  assigneesRequestId += 1
  workflowMode.value = ''
  workflowTarget.value = ''
  workflowNote.value = ''
  workflowAssignees.value = []
  assigneesError.value = ''
  assigneesLoading.value = false
}

function cancelWorkflow() {
  return openWorkflow('')
}

function workflowModeLabel(mode) {
  return { takeover: '接手工单', assign: '转交运营', park: '搁置反馈', close: '关闭反馈' }[mode]
}

function fillCloseReason(label, note) {
  workflowTarget.value = label
  workflowNote.value = note
  workflowForm.value?.focus()
}

function submitWorkflow(item) {
  if (workflowMode.value === 'park') return updateParking(item.id, true)
  if (workflowMode.value === 'close') return updateStatus(item.id, 'DISMISSED', { reason: workflowNote.value.trim() })
  return runWorkflow(workflowMode.value, item)
}

async function loadWorkflowAssignees(id) {
  const requestId = ++assigneesRequestId
  const userId = currentUserId()
  assigneesLoading.value = true
  assigneesError.value = ''
  try {
    const users = await listFeedbackAssignees(id)
    if (requestId === assigneesRequestId && userId === currentUserId() && selectedId.value === id && workflowMode.value === 'assign') workflowAssignees.value = users
  } catch (e) {
    if (requestId === assigneesRequestId && userId === currentUserId() && selectedId.value === id && workflowMode.value === 'assign' && !await handleForbidden(e)) assigneesError.value = e.message || '运营负责人加载失败'
  } finally {
    if (requestId === assigneesRequestId) assigneesLoading.value = false
  }
}

function workflowActionLabel(action) {
  return {
    CLAIM: '接单', ASSIGN: '转交运营', HANDOFF: '转程序', CHANGE_AREA: '调整板块', RETURN: '交回运营', WITHDRAW: '撤回交接',
    MIGRATE_WORKFLOW: '流转迁移', REQUEUE: '重新待接单', PARK: '搁置', UNPARK: '取消搁置', DISMISS: '关闭工单'
  }[action] || action
}

function resetWorkflowHistory() {
  workflowEventsRequestId += 1
  workflowHistoryOpen.value = false
  workflowEvents.value = []
  workflowEventsLoading.value = false
  workflowEventsError.value = ''
}

function openWorkflowHistory(id) {
  closePopover(true)
  workflowHistoryOpen.value = true
  workflowEvents.value = []
  void loadWorkflowEvents(id)
  nextTick(() => workflowHistoryCloseButton.value?.focus())
}

function closeWorkflowHistory() {
  workflowEventsRequestId += 1
  workflowHistoryOpen.value = false
  workflowEventsLoading.value = false
  nextTick(() => workflowMenuButton.value?.focus())
}

async function loadWorkflowEvents(id) {
  const requestId = ++workflowEventsRequestId
  const detailId = detailRequestId
  const userId = currentUserId()
  workflowEventsLoading.value = true
  workflowEventsError.value = ''
  try {
    const events = await listFeedbackWorkflowEvents(id)
    if (requestId === workflowEventsRequestId && isCurrentDetail(detailId, id, userId) && workflowHistoryOpen.value) {
      workflowEvents.value = events
    }
  } catch (e) {
    if (requestId === workflowEventsRequestId && isCurrentDetail(detailId, id, userId) && workflowHistoryOpen.value && !await handleForbidden(e)) workflowEventsError.value = e.message || '处理记录加载失败'
  } finally {
    if (requestId === workflowEventsRequestId) workflowEventsLoading.value = false
  }
}

async function runWorkflow(mode, item, targetArea = '', { undo = false } = {}) {
  if (actionBusy.value || mergeBusy.value || markingAllRead.value || !item?.id || item.id !== selectedId.value) return
  const previousArea = item.workArea
  if (mode === 'area' && targetArea === previousArea) {
    closePopover(true)
    return
  }
  const note = mode === 'area'
    ? `${undo ? '撤销板块调整' : '调整板块'}：${categoryLabel(previousArea)} → ${categoryLabel(targetArea)}`
    : workflowNote.value.trim()
  const actionLabel = { claim: '接单', takeover: '接手', assign: '转交运营', area: '调整板块' }[mode]
  if (mode !== 'claim' && !note) { detailError.value = '请填写处理说明'; return }
  const assignee = workflowAssignees.value.find(user => user.id === workflowTarget.value)
  if (mode === 'assign' && !assignee) { detailError.value = '请选择可转交的运营负责人'; return }
  if ((mode === 'assign' || mode === 'takeover') && !window.confirm(`${actionLabel}工单 ${item.id}？${assignee ? `新负责人：${assignee.userName}` : ''}`)) return
  const requestId = ++detailRequestId
  const userId = currentUserId()
  const previousNotice = pageMessage.value
  closePopover(true)
  workflowBusy.value = true
  detailError.value = ''
  try {
    if (mode === 'area' && flowDirty.value &&
      (!await confirmDraftDiscard() || !isCurrentDetail(requestId, item.id, userId))) return
    pageMessage.value = null
    const detail = mode === 'claim' ? await claimFeedback(item.id)
      : mode === 'takeover' ? await assignFeedback(item.id, userId, note)
        : mode === 'assign' ? await assignFeedback(item.id, assignee.id, note)
          : await changeFeedbackWorkArea(item.id, targetArea, note)
    if (!isCurrentDetail(requestId, item.id, userId)) return
    replaceTicket(detail)
    if (mode !== 'claim') clearWorkflow()
    if (mode === 'area') {
      if (undo) showNotice(`已恢复到「${categoryLabel(targetArea)}」`)
      else showNotice(`已调整到「${categoryLabel(targetArea)}」`, { undoId: item.id, previousArea })
    } else {
      showNotice(`${actionLabel}成功`)
    }
    void loadFeedback({ background: true })
  } catch (e) {
    if (isCurrentDetail(requestId, item.id, userId) && !await handleForbidden(e)) {
      if (undo) pageMessage.value = { ...previousNotice, text: e.message || '撤销失败，请重试。' }
      else detailError.value = e.message || `${actionLabel}失败`
      if (e.status === 409) void loadFeedbackDetail(item.id, { background: true })
    }
  } finally {
    workflowBusy.value = false
  }
}

function undoLastAction() {
  const notice = pageMessage.value
  if (!notice?.undoId || notice.userId !== currentUserId()) return
  if (notice.undoPark) return updateParking(notice.undoId, false, { undo: true })
  if (notice.previousArea) {
    if (notice.undoId === selectedId.value) return runWorkflow('area', selectedDetail.value, notice.previousArea, { undo: true })
    return
  }
  return updateStatus(notice.undoId, 'OPEN', { undo: true })
}

function openMergeDialog() {
  if (!canMergeFeedback(selectedDetail.value)) return
  closePopover(true)
  mergeError.value = ''
  mergeOpen.value = true
}

async function confirmMerge(targetId) {
  const id = selectedId.value
  if (!id || mergeBusy.value) return
  const requestId = ++detailRequestId
  const userId = currentUserId()
  mergeBusy.value = true
  mergeError.value = ''
  try {
    if (draftDirty.value && (!await confirmDraftDiscard() || !isCurrentDetail(requestId, id, userId))) return
    pageMessage.value = null
    const detail = await mergeFeedback(id, targetId)
    if (!isCurrentDetail(requestId, id, userId)) return
    replaceTicket(detail)
    cancelReply()
    clearWorkflow()
    mergeOpen.value = false
    showNotice('已合并到主反馈；后续进度统一跟随主反馈。')
    void loadFeedback({ background: true })
  } catch (e) {
    if (isCurrentDetail(requestId, id, userId) && !await handleForbidden(e)) mergeError.value = e.message || '合并失败'
  } finally {
    mergeBusy.value = false
  }
}

function cancelReply() {
  replyMedia.clear()
  replyContent.value = ''
}

async function submitReply(id, resolveAfterReply = false) {
  const content = replyContent.value.trim()
  const item = selectedDetail.value
  if (!content || actionBusy.value || mergeBusy.value || markingAllRead.value || replyMedia.uploading || replyMedia.optimizing ||
    item?.id !== id || !isOpen(item) || !item.viewerCanManage) return
  if (content.length > 1000) {
    detailError.value = '消息长度不能超过 1000 字符'
    return
  }
  const index = currentIndex.value >= 0 ? currentIndex.value : selectedListIndex.value
  const requestId = ++detailRequestId
  const userId = currentUserId()
  replying.value = true
  detailError.value = ''
  try {
    if (resolveAfterReply && flowDirty.value && (!await confirmDraftDiscard() || !isCurrentDetail(requestId, id, userId))) return
    pageMessage.value = null
    closePopover()
    const mediaIds = await replyMedia.uploadAll()
    if (!isCurrentDetail(requestId, id, userId)) return
    const detail = await appendManagedFeedbackMessage(id, { content, mediaIds })
    if (!isCurrentDetail(requestId, id, userId)) return
    replaceTicket(detail)
    cancelReply()
  } catch (e) {
    if (isCurrentDetail(requestId, id, userId) && !await handleForbidden(e)) detailError.value = e.message || '发送失败'
    return
  } finally {
    if (isCurrentDetail(requestId, id, userId)) replying.value = false
  }
  if (resolveAfterReply) {
    if (!await updateStatus(id, 'RESOLVED', { replyIndex: index })) void loadFeedback({ background: true })
  } else {
    void loadFeedback({ background: true })
  }
}

async function advanceAfterAction(id, index) {
  const stillListed = feedbacks.value.some(item => item.id === id)
  const nextIndex = Math.max(0, stillListed ? index + 1 : index)
  const next = feedbacks.value[Math.min(nextIndex, feedbacks.value.length - 1)]
  if (next?.id !== id) {
    await changeSelectedTicket(next ? String(next.id) : '', { afterStatus: true })
    return next
  }
}

async function updateParking(id, park, { undo = false } = {}) {
  if (actionBusy.value || mergeBusy.value || markingAllRead.value) return
  const contextId = selectedId.value
  if (id !== contextId && !undo) return
  const index = currentIndex.value >= 0 ? currentIndex.value : selectedListIndex.value
  const userId = currentUserId()
  const requestId = ++detailRequestId
  const isCurrent = () => isCurrentDetail(requestId, contextId, userId)
  const reason = workflowTarget.value || null
  const reply = workflowNote.value.trim() || null
  closePopover(true)
  updatingStatus.value = true
  detailError.value = ''
  try {
    if ((park && replyDirty.value || undo && id !== contextId && draftDirty.value) &&
      (!await confirmDraftDiscard() || !isCurrent())) return
    pageMessage.value = null
    const detail = park ? await parkFeedback(id, reason, reply) : await unparkFeedback(id)
    if (!isCurrent()) return
    if (id === contextId) replaceTicket(detail)
    if (park || (undo && id !== contextId)) {
      cancelReply()
      clearWorkflow()
    }
    if (park) showNotice('已搁置', { undoId: id, undoPark: true })
    else showNotice(undo ? '已撤销搁置' : '已取消搁置')
    void feedbackUnreadStore.refreshFeedbackUnread({ force: true })
    const listLoaded = await loadFeedback()
    if (!isCurrent()) return
    if (undo && id !== contextId) await changeSelectedTicket(id, { afterStatus: true })
    if (park && listLoaded) await advanceAfterAction(id, index)
  } catch (e) {
    if (!isCurrent() || await handleForbidden(e)) return
    if (undo) showNotice(e.message || '撤销失败，请重试。', { undoId: id, undoPark: true })
    else detailError.value = e.message || (park ? '搁置失败' : '取消搁置失败')
  } finally {
    if (isCurrent()) updatingStatus.value = false
  }
}

async function updateStatus(id, status, { undo = false, replyIndex, reason = null } = {}) {
  if (actionBusy.value || mergeBusy.value || markingAllRead.value) return
  if (status === 'DISMISSED' && !reason) return
  const index = replyIndex ?? (currentIndex.value >= 0 ? currentIndex.value : selectedListIndex.value)
  const contextId = selectedId.value
  const userId = currentUserId()
  if (undo && (pageMessage.value?.undoId !== id || pageMessage.value.userId !== userId)) return
  const requestId = ++detailRequestId
  const isCurrent = () => isCurrentDetail(requestId, contextId, userId)
  closePopover(true)
  updatingStatus.value = true
  detailError.value = ''
  try {
    const discardingDraft = status === 'DISMISSED' ? replyDirty.value : draftDirty.value
    if (replyIndex === undefined && (status !== 'OPEN' || (undo && id !== contextId)) && discardingDraft) {
      if (!await confirmDraftDiscard() || !isCurrent()) {
        return false
      }
    }
    if (status === 'OPEN' && !undo) {
      const confirmed = await dialog.confirm({
        title: '重新打开反馈？',
        message: '重新打开后，用户可以继续补充说明与附件。',
        confirmText: '重新打开'
      })
      if (!confirmed || !isCurrent()) return
    }
    pageMessage.value = null
    const detail = await updateManagedFeedbackStatus(id, status, reason, true)
    if (!isCurrent()) return
    if (id === contextId) replaceTicket(detail)
    if (status !== 'OPEN' || (undo && id !== contextId)) {
      cancelReply()
      clearWorkflow()
    }
    if (undo) showNotice('已撤销，工单重新打开')
    else if (status === 'RESOLVED') showNotice('已标记完成', { undoId: id })
    else showNotice(status === 'DISMISSED' ? '已关闭' : '反馈已重新打开。')
    const listLoaded = await loadFeedback()
    if (!isCurrent()) return
    if (undo) {
      if (id !== contextId) await changeSelectedTicket(id, { afterStatus: true })
    } else if (status !== 'OPEN' && listLoaded) {
      const next = await advanceAfterAction(id, index)
      if (next && status === 'RESOLVED' && isMounted && selectedId.value === next.id && currentUserId() === userId) {
        showNotice('已标记完成，已打开下一条', { undoId: id })
      }
    }
    return true
  } catch (e) {
    if (!isCurrent() || await handleForbidden(e)) return
    if (undo) showNotice(e.message || '撤销失败，请重试。', { undoId: id })
    else detailError.value = replyIndex === undefined ? e.message || '操作失败' : `回复已发送，结案失败：${e.message || '请重试'}`
  } finally {
    if (isCurrent()) updatingStatus.value = false
  }
}

async function handleForbidden(value) {
  if (!isMounted || !value || value.status !== 403) return false
  loadRequestId += 1
  feedbacks.value = []
  queueCountRequestId += 1
  resetDetail()
  await router.replace({ path: '/forbidden', query: { from: '/feedback/manage' } })
  return true
}

let stopNotificationRefresh = null

async function refreshOpenFeedback(notification) {
  if (!isMounted || !hasManagePermission.value) return false
  if (selectedId.value !== String(notification.refId)) {
    if (notification.kind === 'FEEDBACK_MESSAGE_FROM_REPORTER') {
      void feedbackUnreadStore.refreshFeedbackUnread({ force: true })
      void loadFeedback({ background: true })
    }
    return false
  }
  if (actionBusy.value) return false
  const id = selectedId.value
  return await loadFeedbackDetail(id, { background: true }) === true
}

onMounted(async () => {
  isMounted = true
  document.addEventListener('pointerdown', dismissPopover)
  document.addEventListener('focusin', dismissPopover)
  window.addEventListener('keydown', handleWorkbenchKeys)
  stopNotificationRefresh = subscribeFeedbackNotificationRefresh(refreshOpenFeedback)
  stopFeedbackUnread = subscribeFeedbackUnread()
  await loadAccess()
  if (!isMounted) return
  if (!hasManagePermission.value) return
  await loadFeedback()
  if (!isMounted) return
  ready = true
  if (route.query.id) openTicket(String(route.query.id))
})

watch(() => route.query.id, id => {
  if (!isMounted || !ready) return
  const nextId = id ? String(id) : ''
  if (nextId === selectedId.value) return
  pageMessage.value = null
  resetDetail()
  openTicket(nextId)
}, { flush: 'sync' })

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', dismissPopover)
  document.removeEventListener('focusin', dismissPopover)
  window.removeEventListener('keydown', handleWorkbenchKeys)
  if (stopNotificationRefresh) stopNotificationRefresh()
  isMounted = false
  ready = false
  loadRequestId += 1
  detailRequestId += 1
  queueCountRequestId += 1
  if (stopFeedbackUnread) stopFeedbackUnread()
})
const backdropClose = useBackdropClose(closeWorkflowHistory)
</script>

<style src="../../styles/feedback-workspace.css"></style>
<style src="../../styles/feedback-workspaceDesktop.css"></style>
<style src="../../styles/feedback-workspaceMobile.css"></style>
<style scoped src="./feedbackManageDesktop.css"></style>
<style scoped src="./feedbackManageMobile.css"></style>
