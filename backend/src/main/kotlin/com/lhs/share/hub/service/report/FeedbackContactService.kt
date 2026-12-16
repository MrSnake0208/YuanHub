package com.lhs.share.hub.service.report

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.FeedbackTicketRepository
import com.lhs.share.hub.repository.entity.AdminAuditAction
import com.lhs.share.hub.repository.entity.AdminAuditLog
import com.lhs.share.hub.repository.entity.AdminRole
import com.lhs.share.hub.repository.entity.retained
import com.lhs.share.hub.service.admin.AdminAuditService
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.service.AuthAttempts
import com.lhs.share.service.UserService
import com.lhs.share.service.jwt.JwtAuthToken
import com.lhs.share.service.jwt.LoginSessions
import org.springframework.security.crypto.password.PasswordEncoder
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional

enum class ContactPurpose { FOLLOW_UP, ACCOUNT_SUPPORT }

/** 仅站务本人按工单单次调阅。审计写入失败时不交付结果。 */
@Service
class FeedbackContactService(
    private val tickets: FeedbackTicketRepository,
    private val authorization: AdminAuthorizationService,
    private val access: FeedbackAccessService,
    private val sessions: LoginSessions,
    private val passwords: PasswordEncoder,
    private val attempts: AuthAttempts,
    private val users: UserService,
    private val audit: AdminAuditService,
) {
    @Transactional(transactionManager = "hubTransactionManager", noRollbackFor = [ApiResultException::class])
    fun reveal(token: JwtAuthToken, ticketId: String, purpose: ContactPurpose, password: String): String? {
        val actor = token.subject
        fun record(result: String) {
            audit.record(
                AdminAuditLog(
                    actorUserId = actor,
                    action = AdminAuditAction.FEEDBACK_CONTACT_ACCESS,
                    targetResource = "feedback:$ticketId:${purpose.name}:$result",
                ),
            )
        }
        fun deny(): Nothing {
            record("denied")
            throw ApiResultException(403, "无法查看邮箱，请核对权限和当前账号密码")
        }
        if (!ticketId.matches(Regex("rpt_[a-f0-9]{16}"))) throw ApiResultException(404, "工单不存在")
        if (!authorization.hasRole(actor, AdminRole.SUPER_ADMIN)) deny()
        val ticket = tickets.findById(ticketId).orElse(null) ?: deny()
        if (!ticket.retained() || !access.canViewTicket(actor, ticket)) deny()
        val user = sessions.freshUser(token) ?: deny()
        attempts.check("feedback-contact", user.email)
        if (password.isBlank() || password.length > 256 || !passwords.matches(password, user.password)) deny()
        val email = users.findByUsersId(listOf(ticket.reporterUserId))[ticket.reporterUserId]?.email?.takeIf { it.isNotBlank() }
        record(if (email == null) "unavailable" else "granted")
        return email
    }
}
