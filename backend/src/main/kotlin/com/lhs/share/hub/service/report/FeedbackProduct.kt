package com.lhs.share.hub.service.report

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.entity.FeedbackTicket

enum class FeedbackProduct(val key: String, val category: String?) {
    YUANHUB("yuanhub", null),
    MAAYUAN("maayuan", FeedbackArea.MAAYUAN),
    YUANASSIST("yuanassist", FeedbackArea.YUANASSIST),
    ;

    companion object {
        val partnerCategories = entries.mapNotNull { it.category }.toSet()

        fun parse(key: String): FeedbackProduct = entries.firstOrNull { it.key == key } ?: throw ApiResultException(400, "无效的反馈产品: $key")

        // Mirrors the category filter: an explicit workArea wins; legacy values must be in the catalog.
        fun of(ticket: FeedbackTicket, knownAreas: Set<String>): FeedbackProduct =
            of(ticket.workArea, ticket.area, ticket.category, knownAreas)

        fun of(workArea: String?, area: String?, category: String?, knownAreas: Set<String>): FeedbackProduct {
            val effectiveArea = workArea
                ?: area?.trim()?.uppercase()?.takeIf { it in knownAreas }
                ?: category?.trim()?.uppercase()?.takeIf { it in knownAreas }
            return entries.firstOrNull { it.category == effectiveArea } ?: YUANHUB
        }
    }
}
