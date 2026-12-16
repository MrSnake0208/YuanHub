package com.lhs.share.openapi

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.doc.RequireOpenApiToken
import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.hub.controller.inventory.request.InventoryImportRequest
import com.lhs.share.hub.controller.operator.request.OperatorImportRequest
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.hub.service.beta.BetaApiException
import com.lhs.share.hub.service.consent.ConsentException
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.hub.service.inventory.InventoryService
import com.lhs.share.hub.service.operator.OperatorService
import jakarta.validation.Valid
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.http.HttpStatus
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController
import org.springframework.transaction.support.TransactionTemplate

@RestController
@RequireOpenApiToken
@RequestMapping("/open-api/v2")
class OneWayUploadController(
    private val tokens: OpenApiTokenService,
    private val inventory: InventoryService,
    private val operators: OperatorService,
    private val events: AccountEventService,
    private val mapper: ObjectMapper,
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
    @param:Qualifier("hubTransactionTemplate") private val transactions: TransactionTemplate,
) {
    @PostMapping("/inventory/upload")
    fun inventory(
        @RequestHeader("Authorization", required = false) authorization: String?,
        @RequestHeader("Idempotency-Key") key: String,
        @Valid @RequestBody request: InventoryImportRequest,
    ) = accept(authorization, OpenApiPermission.INVENTORY_WRITE, key, request) { principal ->
        val record = request.records.single()
        require(record.recordType == "reward_delta" || record.snapshotScope == "listed")
        require(!record.recordId.startsWith("yuanhub:"))
        val result = inventory.importFromConnection(principal.userId, principal.accountId, checkNotNull(principal.connectionId), request)
        require(result.warnings.isEmpty() && result.superseded == 0)
        if (result.accepted == 1) events.publishChange(principal.userId, principal.accountId, "inventory_changed")
    }

    @PostMapping("/operator/upload")
    fun operator(
        @RequestHeader("Authorization", required = false) authorization: String?,
        @RequestHeader("Idempotency-Key") key: String,
        @Valid @RequestBody request: OperatorImportRequest,
    ) = accept(authorization, OpenApiPermission.OPERATOR_WRITE, key, request) { principal ->
        val record = request.records.single()
        require(record.snapshotScope == "listed" && record.game == principal.game && record.entries.size == 1)
        val result = operators.import(principal.userId, principal.accountId, request)
        require(result.warnings.isEmpty() && result.superseded == 0)
    }

    private fun accept(
        authorization: String?,
        permission: OpenApiPermission,
        key: String,
        request: Any,
        write: (OpenApiPrincipal) -> Unit,
    ): ResponseEntity<Void> {
        val principal = tokens.upload(authorization, permission)
        require(key.matches(Regex("[A-Za-z0-9._-]{1,128}")))
        val id = OpenApiTokenCipher.digest(mapper.writeValueAsString(listOf(
            principal.userId, principal.accountId, principal.gameEpoch, principal.game, principal.connectionId, permission.code, key,
        )))
        val hash = OpenApiTokenCipher.digest(mapper.writeValueAsString(request))
        // 先占键。失败或中断的请求保留拒绝结果，不能换正文再投。成功标志和业务记录同事务提交。
        val collection = "open_api_upload_receipts"
        try {
            mongo.insert(Document("_id", id).append("hash", hash).append("accepted", false), collection)
        } catch (_: DuplicateKeyException) {
            val existing = mongo.findById(id, Document::class.java, collection)
            require(existing?.getString("hash") == hash && existing?.getBoolean("accepted") == true)
            return ResponseEntity.noContent().build()
        }
        transactions.executeWithoutResult {
            val current = tokens.upload(authorization, permission)
            require(current == principal && current.connectionId == principal.connectionId &&
                current.gameEpoch == principal.gameEpoch && current.authorizationVersion == principal.authorizationVersion)
            write(current)
            val query = Query.query(Criteria.where("_id").`is`(id).and("hash").`is`(hash).and("accepted").`is`(false))
            check(mongo.updateFirst(query, Update.update("accepted", true), collection).modifiedCount == 1L)
        }
        return ResponseEntity.noContent().build()
    }

    @ExceptionHandler(Exception::class)
    fun rejected(error: Exception) = oneWayError(error)
}

internal fun oneWayError(error: Exception): ResponseEntity<Void> {
    val status = when (error) {
        is FeatureDisabledException -> HttpStatus.NOT_FOUND
        is ConsentException -> error.status
        is BetaApiException -> error.status
        is InventoryApiException -> error.status.takeIf { it.value() in setOf(401, 403, 429) }
        else -> null
    }
    return ResponseEntity.status(status ?: HttpStatus.UNPROCESSABLE_ENTITY).build()
}
