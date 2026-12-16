package com.lhs.share.hub.service.notification

import com.lhs.share.hub.controller.notification.response.NotificationEventResponse
import com.lhs.share.hub.controller.notification.response.NotificationListResponse
import com.lhs.share.hub.controller.notification.response.NotificationResponse
import com.lhs.share.hub.controller.notification.response.NotificationSideCounts
import com.lhs.share.hub.repository.NOTIFICATION_RETENTION
import com.lhs.share.hub.repository.NotificationQueries
import com.lhs.share.hub.repository.NotificationRepository
import com.lhs.share.hub.repository.entity.Notification
import com.lhs.share.hub.repository.entity.NotificationEvent
import com.lhs.share.hub.service.HubUserInfoService
import com.lhs.share.hub.service.report.FeedbackAccessService
import com.lhs.share.hub.service.report.FeedbackCategoryService
import com.lhs.share.hub.service.report.FeedbackProduct
import com.lhs.share.hub.service.report.FeedbackWorkflow
import org.springframework.data.domain.PageImpl
import org.springframework.data.domain.PageRequest
import org.springframework.data.domain.Sort
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import org.springframework.web.server.ResponseStatusException
import java.security.SecureRandom
import java.time.Instant

private val managerEvents = setOf("FEEDBACK_ASSIGNED", "FEEDBACK_MESSAGE_FROM_REPORTER")
private val reporterEvents = setOf("FEEDBACK_REPLY", "FEEDBACK_STATUS_UPDATED")
private val managementKinds = managerEvents + setOf("FEEDBACK_DEV_HANDOFF", "FEEDBACK_DEV_RETURN")

/**
 * 通知服务
 *
 * 提供通知的创建、查询、标记已读等功能。
 * 反馈消息、管理员回复或状态更新后，由反馈服务调用 [create] 生成通知。
 */
@Service
@Transactional(transactionManager = "hubTransactionManager")
class NotificationService(
    private val notificationRepository: NotificationRepository,
    private val notificationEvents: NotificationEventService,
    private val feedback: FeedbackNotificationCards? = null,
) {
    private val random = SecureRandom()

    /**
     * 生成 ntf_ 前缀的安全随机 ID
     */
    private fun generateId(): String {
        val bytes = ByteArray(12)
        random.nextBytes(bytes)
        return "ntf_" + bytes.joinToString("") { "%02x".format(it) }
    }

    /**
     * 创建通知
     */
    fun create(
        userId: String,
        kind: String,
        title: String,
        body: String,
        refType: String,
        refId: String,
        messageIndex: Int? = null,
        actorUserId: String? = null,
        summary: String = body,
        eventKind: String = kind,
    ): Notification {
        val notification = Notification(
            id = generateId(),
            userId = userId,
            kind = kind,
            title = title,
            body = body,
            refType = refType,
            refId = refId,
            messageIndex = messageIndex,
        )
        val kinds = when (kind) {
            in managerEvents -> managerEvents
            in reporterEvents -> reporterEvents
            else -> null
        }
        val saved = if (refType == "FEEDBACK" && kinds != null && feedback != null) {
            val event = NotificationEvent(eventKind, actorUserId, summary, notification.createdAt)
            feedback.queries.merge(notification, kinds, event)
        } else {
            check(actorUserId == null) { "反馈动态需要通知聚合服务" }
            notificationRepository.save(notification)
        }
        notificationEvents.publishCreated(userId, checkNotNull(saved.id))
        return saved
    }

    fun clearFeedbackReminders(ticketId: String, throughIndex: Int) {
        val reminders = notificationRepository.findByRefTypeAndRefIdAndReadAtIsNull("FEEDBACK", ticketId)
            .filter { it.messageIndex != null && it.messageIndex <= throughIndex }
        if (reminders.isNotEmpty()) notificationRepository.saveAll(reminders.map { it.copy(readAt = Instant.now()) })
    }

    fun clearFeedbackTasks(ticketId: String) {
        val reminders = notificationRepository.findByRefTypeAndRefIdAndReadAtIsNull("FEEDBACK", ticketId)
            .filter { it.kind != "FEEDBACK_REPLY" && it.kind != "FEEDBACK_STATUS_UPDATED" }
        if (reminders.isNotEmpty()) notificationRepository.saveAll(reminders.map { it.copy(readAt = Instant.now()) })
    }

    /**
     * 查询通知列表
     *
     * @param userId 当前用户 id
     * @param page 页码，从 1 开始
     * @param pageSize 每页大小
     * @param unreadOnly 是否仅查未读
     * @param side manage 管理侧，personal 个人侧，省略时包含全部通知
     */
    fun list(
        userId: String,
        page: Int = 1,
        pageSize: Int = 20,
        unreadOnly: Boolean = false,
        side: String? = null,
    ): NotificationListResponse {
        if (side != null && side != "manage" && side != "personal") {
            throw ResponseStatusException(HttpStatus.BAD_REQUEST, "无效的通知归属")
        }
        val pageable = PageRequest.of(
            (page - 1).coerceAtLeast(0),
            pageSize.coerceIn(1, 100),
            Sort.by(Sort.Direction.DESC, "createdAt", "id"),
        )

        val queries = feedback?.queries
        val cutoff = Instant.now().minus(NOTIFICATION_RETENTION)
        val result = when {
            side != null -> {
                checkNotNull(queries)
                val query = queries.visible(userId, managementKinds, side, unreadOnly)
                val count = queries.count(query)
                PageImpl(queries.find(query, pageable), pageable, count)
            }
            unreadOnly -> notificationRepository.findByUserIdAndReadAtIsNullOrderByCreatedAtDesc(userId, cutoff, pageable)
            else -> notificationRepository.findByUserIdOrderByCreatedAtDesc(userId, cutoff, pageable)
        }
        val unread = if (unreadOnly && side == null) result.totalElements else getUnreadCount(userId)
        val manage = when {
            unread == 0L || queries == null -> 0L
            unreadOnly && side == "manage" -> result.totalElements
            unreadOnly && side == "personal" -> unread - result.totalElements
            else -> queries.count(queries.visible(userId, managementKinds, "manage", true))
        }
        val allTotal = if (queries != null && (side != null || unreadOnly)) {
            queries.count(queries.visible(userId, managementKinds, null, false))
        } else {
            result.totalElements
        }
        return NotificationListResponse(
            notifications = responses(userId, result.content),
            total = result.totalElements,
            unreadCount = unread,
            unreadBySide = NotificationSideCounts(manage, unread - manage),
            allTotal = allTotal,
        )
    }

    /**
     * 获取未读通知数
     */
    fun getUnreadCount(userId: String): Long {
        return notificationRepository.countByUserIdAndReadAtIsNull(userId, Instant.now().minus(NOTIFICATION_RETENTION))
    }

    /**
     * 标记单条通知为已读
     *
     * @param userId 当前用户 id（用于校验归属）
     * @param notificationId 通知 id
     * @return 更新后的通知
     */
    fun markRead(userId: String, notificationId: String): NotificationResponse {
        val notification = notificationRepository.findById(notificationId)
            .orElseThrow { ResponseStatusException(HttpStatus.NOT_FOUND, "通知不存在") }

        if (notification.createdAt <= Instant.now().minus(NOTIFICATION_RETENTION)) {
            throw ResponseStatusException(HttpStatus.NOT_FOUND, "通知不存在")
        }
        if (notification.userId != userId) {
            throw ResponseStatusException(HttpStatus.FORBIDDEN, "无权操作他人的通知")
        }

        val updated = if (notification.readAt != null) {
            notification
        } else {
            notificationRepository.save(notification.copy(readAt = Instant.now()))
        }
        return responses(userId, listOf(updated)).single()
    }

    /**
     * 标记全部通知为已读
     *
     * @param userId 当前用户 id
     * @return 更新的通知数
     */
    fun markAllRead(userId: String): Int {
        val now = Instant.now()
        return notificationRepository.markVisibleUnreadAsRead(userId, now.minus(NOTIFICATION_RETENTION), now)
    }

    private fun responses(userId: String, rows: List<Notification>): List<NotificationResponse> {
        val cutoff = Instant.now().minus(NOTIFICATION_RETENTION)
        val retained = rows.map { row ->
            val events = row.events.filter { it.createdAt > cutoff }
            if (events.size == row.events.size) row else row.copy(events = events, eventCount = events.size)
        }
        return feedback?.responses(userId, retained) ?: retained.map { it.toResponse() }
    }
}

private fun Notification.toResponse(): NotificationResponse = NotificationResponse(
    id = checkNotNull(id),
    kind = kind,
    title = title,
    body = if (kind in managementKinds) "收到一条新的反馈" else body,
    refType = refType,
    refId = refId,
    readAt = readAt,
    createdAt = createdAt,
    side = if (kind in managementKinds) "manage" else "personal",
    canViewTicket = if (refType == "FEEDBACK") false else null,
    eventCount = eventCount,
    events = emptyList(),
    feedbackSummary = null,
    product = null,
    categoryLabel = null,
    reporterName = null,
    feedbackStatus = null,
)

@Service
class FeedbackNotificationCards(
    val queries: NotificationQueries,
    private val access: FeedbackAccessService,
    private val categories: FeedbackCategoryService,
    private val users: HubUserInfoService,
) {
    fun responses(userId: String, rows: List<Notification>): List<NotificationResponse> {
        val refs = rows.filter { it.refType == "FEEDBACK" }.mapTo(mutableSetOf()) { it.refId }
        if (refs.isEmpty()) return rows.map { it.toResponse() }
        val tickets = queries.tickets(refs)
        val labels = categories.list().associate { it.key to it.label }
        val names = users.getDict(
            (tickets.values.map { it.reporterUserId } + rows.flatMap { row -> row.events.mapNotNull { it.actorUserId } }).toSet(),
        )
        // canViewTicket 的判定取决于当前用户和工单板块，单页内按板块复用。
        val permissions = mutableMapOf<String, Boolean>()
        return rows.map { row ->
            val response = row.toResponse()
            val ticket = tickets[row.refId]?.takeIf { row.refType == "FEEDBACK" } ?: return@map response
            val deadline = ticket.closedAt?.atZone(java.time.ZoneOffset.UTC)?.plusYears(1)?.toInstant()
            if (deadline != null && deadline <= Instant.now()) return@map response.copy(body = "反馈已过保留期", events = emptyList())
            val area = FeedbackWorkflow.area(ticket)
            val manage = response.side == "manage"
            val visible = if (manage) {
                permissions.getOrPut(area) { access.canViewTicket(userId, ticket) }
            } else {
                ticket.reporterUserId == userId
            }
            if (!visible) return@map response
            response.copy(
                body = row.body,
                canViewTicket = true,
                feedbackSummary = ticket.content.lineSequence().firstOrNull { it.isNotBlank() }?.trim()?.take(200),
                product = FeedbackProduct.of(ticket, labels.keys).key,
                categoryLabel = labels[area],
                reporterName = if (manage) names[ticket.reporterUserId]?.userName else null,
                feedbackStatus = ticket.status,
                events = row.events.asReversed().map { event ->
                    NotificationEventResponse(
                        kind = event.kind,
                        actor = event.actorUserId?.let { names[it]?.userName },
                        summary = event.summary,
                        createdAt = event.createdAt,
                    )
                },
            )
        }
    }
}
