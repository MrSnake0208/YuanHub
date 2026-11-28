package com.lhs.share.hub.controller.account

import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.operator.OperatorService.Companion.GENERIC_GAME
import com.lhs.share.hub.service.operator.OperatorService.Companion.UNIVERSAL_GAME
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.RestController

@RestController
class TodayAccountSummaryController(
    private val helper: AuthenticationHelper,
    private val accounts: SubAccountService,
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
) {
    @GetMapping("/v1/accounts/{accountId}/today-summary")
    fun summary(@PathVariable accountId: String): ApiResult<Map<String, Any?>> {
        val userId = helper.requireUserId()
        val game = accounts.requireAccount(userId, accountId).game
        val owner = Document("userId", userId).append("accountId", accountId)
        return success(
            mapOf(
                "account_id" to accountId,
                "operator_count" to operatorCount(owner, game),
                "star_count" to starCount(owner),
            ),
        )
    }

    private fun operatorCount(owner: Document, game: String): Int? {
        val games = listOf(GENERIC_GAME, UNIVERSAL_GAME, game).distinct()
        val filter = Document(owner).append("game", Document("\$in", games))
        val objectEntries = Document("\$objectToArray", "\$entries")
        val levels = Document(
            "\$map",
            Document("input", objectEntries)
                .append("as", "entry")
                .append("in", Document("id", "\$\$entry.k").append("level", "\$\$entry.v.starLevel")),
        )
        val projected = Document(
            "\$switch",
            Document(
                "branches",
                listOf(
                    Document("case", Document("\$eq", listOf(Document("\$type", "\$entries"), "missing")))
                        .append("then", emptyList<Any>()),
                    Document("case", Document("\$eq", listOf(Document("\$type", "\$entries"), "object")))
                        .append("then", levels),
                ),
            ).append("default", null),
        )
        val documents = mongo.getCollection("operator_current").aggregate(
            listOf(
                Document("\$match", filter),
                Document("\$sort", Document("updatedAt", -1)),
                Document("\$project", Document("_id", 0).append("game", 1).append("levels", projected)),
            ),
        ).toList().groupBy { it.getString("game") }
        val merged = mutableMapOf<String, Any?>()
        for (key in games) {
            val document = documents[key]?.firstOrNull() ?: continue
            val rows = document["levels"] as? List<*> ?: return null
            for (value in rows) {
                val row = value as? Document ?: return null
                val id = row.getString("id") ?: return null
                merged[id] = row["level"]
            }
        }
        if (merged.values.any { (it !is Int && it !is Long) || (it as Number).toLong() < 0 }) return null
        return merged.values.count { (it as Number).toLong() > 0 }
    }

    private fun starCount(owner: Document): Int? {
        val ids = Document(
            "\$map",
            Document("input", "\$inventory").append("as", "star").append("in", "\$\$star.instanceId"),
        )
        val projection = Document(
            "\$cond",
            listOf(Document("\$isArray", "\$inventory"), ids, null),
        )
        val document = mongo.getCollection("star_state_current").aggregate(
            listOf(
                Document("\$match", owner),
                Document("\$project", Document("_id", 0).append("ids", projection)),
            ),
        ).first() ?: return 0
        val inventory = document["ids"] as? List<*> ?: return null
        return inventory.size.takeIf { inventory.all { item -> item is String && item.isNotEmpty() } }
    }
}
