package com.lhs.share.hub.service.report

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.report.request.FeedbackMessageAppendRequest
import com.lhs.share.hub.repository.FeedbackTicketQueryRepository
import com.lhs.share.hub.repository.FeedbackTicketRepository
import com.lhs.share.hub.repository.FeedbackWorkflowEventRepository
import com.lhs.share.hub.repository.entity.FeedbackParking
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.requireRetained
import com.lhs.share.hub.repository.entity.FeedbackWorkflowEvent
import com.lhs.share.hub.service.notification.NotificationService
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import java.time.Instant

@Service
class FeedbackWorkflowService(
    private val tickets: FeedbackTicketRepository,
    private val query: FeedbackTicketQueryRepository,
    private val events: FeedbackWorkflowEventRepository,
    private val access: FeedbackAccessService,
    private val notifications: NotificationService,
    private val categories: FeedbackCategoryService,
    private val reports: FeedbackReportService,
) {
    private fun ticket(id: String): FeedbackTicket = tickets.findById(id).orElseThrow {
        ApiResultException(HttpStatus.NOT_FOUND.value(), "工单不存在: $id")
    }.also { it.requireRetained() }

    private fun active(ticket: FeedbackTicket) {
        if (!FeedbackWorkflow.isActive(ticket)) throw ApiResultException(HttpStatus.CONFLICT.value(), "工单已结束或合并")
    }

    private fun save(previous: FeedbackTicket, updated: FeedbackTicket): FeedbackTicket = query.saveIfUnchanged(previous, updated)
        ?: throw ApiResultException(HttpStatus.CONFLICT.value(), "工单已被其他管理员更新，请刷新后重试")

    private fun reclassified(ticket: FeedbackTicket, area: String, now: Instant): FeedbackTicket = ticket.copy(
        type = if (ticket.type.equals(FeedbackType.LEGACY_FEEDBACK, ignoreCase = true)) {
            ticket.category?.trim()?.uppercase()?.takeIf { it in FeedbackType.all } ?: ticket.type
        } else {
            ticket.type
        },
        category = area,
        area = area,
        workArea = area,
        updatedAt = now,
    )

    @Transactional(transactionManager = "hubTransactionManager")
    fun changeArea(actor: String, id: String, workArea: String, note: String): FeedbackTicket {
        val previous = ticket(id)
        active(previous)
        if (!access.canControlTicket(actor, previous)) throw ApiResultException(HttpStatus.FORBIDDEN.value(), "没有该工单的管理权限")
        val area = categories.requireValid(workArea)
        if (area !in access.operatorAreas(actor)) {
            throw ApiResultException(HttpStatus.FORBIDDEN.value(), "没有目标板块的管理权限")
        }
        val reason = note.trim().takeIf { it.isNotEmpty() }
            ?: throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "请填写调整原因")
        if (FeedbackWorkflow.area(previous) == area && previous.category == area && previous.area == area) return previous
        val updated = save(previous, reclassified(previous, area, Instant.now()))
        events.save(FeedbackWorkflowEvent(ticketId = id, action = "CHANGE_AREA", actorUserId = actor, note = reason))
        notifications.clearFeedbackTasks(id)
        access.ticketOperatorUserIds(updated).forEach {
            notifications.create(
                it,
                "FEEDBACK_ASSIGNED",
                "反馈板块已调整",
                "反馈摘要：${updated.content.take(100)}\n调整说明：${reason.take(100)}",
                "FEEDBACK",
                id,
                actorUserId = actor,
                summary = reason.take(200),
                eventKind = "FEEDBACK_AREA_CHANGED",
            )
        }
        return updated
    }

    fun events(actor: String, id: String): List<FeedbackWorkflowEvent> {
        val ticket = ticket(id)
        if (!access.canViewTicket(actor, ticket)) throw ApiResultException(HttpStatus.FORBIDDEN.value(), "无权查看内部记录")
        return events.findByTicketIdOrderByCreatedAtAsc(id)
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun park(actor: String, id: String, reason: String?, reply: String? = null): FeedbackTicket {
        val previous = parkingTarget(actor, id)
        val code = reason?.trim()?.takeIf { it.isNotEmpty() }
        val note = when (code) {
            null -> ""
            "BACKLOG" -> "需求池"
            "NO_SOLUTION" -> "暂无方案"
            "UPSTREAM" -> "等上游"
            else -> throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "无效的搁置原因")
        }
        if (previous.parking != null) return previous
        val content = reply?.trim()?.takeIf { it.isNotEmpty() }
        val snapshot = if (content != null) {
            reports.appendMessage(actor, id, FeedbackMessageAppendRequest(content = content, actorMode = "ADMIN"))
            ticket(id)
        } else {
            previous
        }
        val updated = save(snapshot, snapshot.copy(parking = FeedbackParking(Instant.now(), code, actor)))
        events.save(FeedbackWorkflowEvent(ticketId = id, action = "PARK", actorUserId = actor, note = note))
        notifications.clearFeedbackTasks(id)
        return updated
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun unpark(actor: String, id: String): FeedbackTicket {
        val previous = parkingTarget(actor, id)
        if (previous.parking == null) return previous
        val updated = save(previous, previous.copy(parking = null))
        events.save(FeedbackWorkflow.unparkEvent(id, actor, "手动取消"))
        return updated
    }

    private fun parkingTarget(actor: String, id: String): FeedbackTicket {
        val previous = ticket(id)
        if (!access.canControlTicket(actor, previous)) {
            throw ApiResultException(HttpStatus.FORBIDDEN.value(), "没有该工单的管理权限")
        }
        active(previous)
        return previous
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun markRead(actor: String, id: String, messageId: String): FeedbackTicket {
        val ticket = ticket(id)
        if (!access.canViewTicket(actor, ticket)) throw ApiResultException(HttpStatus.FORBIDDEN.value(), "无权标记已读")
        val boundary = ticket.messages.indexOfLast { it.id == messageId && it.senderKind == "REPORTER" }
        if (boundary < 0) throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "用户消息不存在")
        val updated = query.advanceTeamRead(id, boundary)
            ?: throw ApiResultException(HttpStatus.CONFLICT.value(), "工单已变化")
        notifications.clearFeedbackReminders(id, boundary)
        return updated
    }
}
