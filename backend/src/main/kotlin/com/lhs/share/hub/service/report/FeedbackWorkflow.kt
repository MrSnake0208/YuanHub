package com.lhs.share.hub.service.report

import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.FeedbackWorkflowEvent

object FeedbackWorkflow {
    fun area(ticket: FeedbackTicket): String = ticket.workArea?.takeIf { it.isNotBlank() }
        ?: ticket.area?.trim()?.uppercase()?.takeIf { it in FeedbackArea.all }
        ?: ticket.category?.trim()?.uppercase()?.takeIf { it in FeedbackArea.all }
        ?: FeedbackArea.OTHER

    fun needsReply(ticket: FeedbackTicket): Boolean {
        val lastReporter = ticket.messages.indexOfLast { it.senderKind == "REPORTER" }
        return lastReporter >= 0 && ticket.messages.drop(lastReporter + 1).none { it.senderKind == "ADMIN" }
    }

    fun lastReporterIndex(ticket: FeedbackTicket): Int = ticket.messages.indexOfLast { it.senderKind == "REPORTER" }

    fun isActive(ticket: FeedbackTicket): Boolean = ticket.status == "OPEN" && ticket.mergedIntoId == null

    fun unparkEvent(ticketId: String, actor: String, note: String) =
        FeedbackWorkflowEvent(ticketId = ticketId, action = "UNPARK", actorUserId = actor, note = note)
}
