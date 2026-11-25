package com.lhs.share.hub.service.operator

import com.lhs.share.hub.controller.operator.response.OperatorUpgradeUndoResponse
import com.lhs.share.hub.repository.InventoryCurrentRepository
import com.lhs.share.hub.repository.InventoryRecordRepository
import com.lhs.share.hub.repository.InventoryRevisionRepository
import com.lhs.share.hub.repository.OperatorCorrectionRecordRepository
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.OperatorMilestoneRepository
import com.lhs.share.hub.repository.OperatorUpgradeTransactionRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.InventoryRecord
import com.lhs.share.hub.repository.entity.OperatorCurrent
import com.lhs.share.hub.repository.entity.OperatorUpgradeTransaction
import com.lhs.share.hub.repository.entity.ProducerInfo
import com.lhs.share.hub.repository.entity.RecordEntry
import com.lhs.share.hub.service.account.AccountEventService
import com.mongodb.MongoException
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.time.temporal.ChronoUnit

@Service
class OperatorUpgradeUndoService(
    private val accounts: SubAccountRepository,
    private val catalog: OperatorCatalogService,
    private val operators: OperatorCurrentRepository,
    private val stock: InventoryCurrentRepository,
    private val records: InventoryRecordRepository,
    private val revisions: InventoryRevisionRepository,
    private val receipts: OperatorUpgradeTransactionRepository,
    private val corrections: OperatorCorrectionRecordRepository,
    private val milestones: OperatorMilestoneRepository,
    private val events: AccountEventService,
    @param:Qualifier("hubTransactionTemplate") private val transactions: TransactionTemplate,
) {
    fun preview(user: String, account: String, id: String): OperatorUpgradeUndoResponse {
        val receipt = receipt(user, account, id)
        if (receipt.undoneAt == null) checkState(receipt)
        return response(receipt)
    }

    fun undo(user: String, account: String, id: String): OperatorUpgradeUndoResponse {
        try {
            return checkNotNull(
                transactions.execute {
                    val receipt = receipt(user, account, id)
                    if (receipt.undoneAt != null) return@execute response(receipt)
                    val current = checkState(receipt)
                    val snapshot = checkNotNull(receipt.undoSnapshot)
                    if (!accounts.fenceRecruitmentWrite(user, account, snapshot.game)) conflict("游戏账号已变化，请重新核对")
                    val now = Instant.now().truncatedTo(ChronoUnit.MILLIS)
                    val entries = current.entries.toMutableMap()
                    snapshot.after.forEach { (member, after) ->
                        val before = snapshot.before[member]
                        if (before == null) {
                            entries.remove(member)
                        } else if (before != after) {
                            entries[member] = before.copy(revision = after.revision + 1, updatedAt = now)
                        }
                    }
                    operators.save(current.copy(entries = entries, updatedAt = now))
                    refund(receipt, now)
                    corrections.deleteByUserIdAndAccountIdAndId(user, account, id)
                    snapshot.milestoneRevision?.let { revision ->
                        val dates = milestones.find(user, account, snapshot.game, receipt.operatorId)?.dates.orEmpty()
                        milestones.replace(user, account, snapshot.game, receipt.operatorId, revision, dates - snapshot.addedMilestones)
                            ?: conflict("里程碑日期已修改，无法撤销这次升级")
                    }
                    val saved = receipts.save(receipt.copy(undoneAt = now))
                    events.publishChange(user, account, "operator-upgrade-undone", mapOf("transaction_id" to id))
                    response(saved)
                },
            )
        } catch (error: Exception) {
            val mongo = generateSequence<Throwable>(error) { it.cause }.filterIsInstance<MongoException>()
            val retryable = mongo.any {
                it.code == 112 || it.hasErrorLabel("TransientTransactionError") || it.hasErrorLabel("UnknownTransactionCommitResult")
            }
            if (!retryable) throw error
            val latest = receipt(user, account, id)
            if (latest.undoneAt != null) return response(latest)
            conflict("撤销结果尚未确认，请重新核对后重试")
        }
    }

    private fun receipt(user: String, account: String, id: String): OperatorUpgradeTransaction {
        val owner = accounts.findByUserIdAndAccountId(user, account)
        val receipt = receipts.findByUserIdAndAccountIdAndId(user, account, id)
        if (owner == null || receipt == null || (receipt.undoSnapshot != null && owner.game != receipt.undoSnapshot.game)) {
            throw OperatorApiException(HttpStatus.NOT_FOUND, "upgrade_not_found", "找不到这个账号的升级记录")
        }
        return receipt
    }

    private fun checkState(receipt: OperatorUpgradeTransaction): OperatorCurrent {
        val snapshot = receipt.undoSnapshot ?: conflict("这笔历史升级没有保存升级前的状态，无法撤销")
        val user = receipt.userId
        val account = receipt.accountId
        val current = operators.findByUserIdAndAccountIdAndGame(user, account, snapshot.game)
        val members = OperatorSharedGrowth.members(receipt.operatorId, catalog)
        if (current == null || current.fullBaselineAt != snapshot.fullBaselineAt ||
            current.entries.filterKeys { it in members } != snapshot.after
        ) {
            conflict("该密探或共享养成的密探已有修改，无法撤销这次升级")
        }
        if (revisions.findByUserIdAndAccountId(user, account)?.revision != receipt.inventoryRevision) inventoryChanged()
        if (snapshot.milestoneRevision != null &&
            milestones.find(user, account, snapshot.game, receipt.operatorId)?.revision != snapshot.milestoneRevision
        ) {
            conflict("里程碑日期已修改，无法撤销这次升级")
        }
        return current
    }

    private fun refund(receipt: OperatorUpgradeTransaction, now: Instant) {
        val user = receipt.userId
        val account = receipt.accountId
        val revision = revisions.compareAndIncrement(user, account, receipt.inventoryRevision, now) ?: inventoryChanged()
        receipt.consumed.groupBy { it.entityType }.forEach { (type, consumed) ->
            val current = stock.findByUserIdAndAccountIdAndEntityType(user, account, type) ?: inventoryChanged()
            val entries = current.entries.toMutableMap()
            consumed.forEach { row ->
                val entry = entries[row.id]?.takeIf { it.count == row.balanceAfter } ?: inventoryChanged()
                entries[row.id] = entry.copy(count = entry.count + row.count)
            }
            stock.save(current.copy(entries = entries, updatedAt = now))
            records.insert(
                InventoryRecord(
                    recordId = "upgrade:${receipt.id}:undo:$type", userId = user, accountId = account,
                    recordType = "resource_delta", entityType = type, acquisitionChannel = "撤销密探升级",
                    effectiveAt = now, receivedAt = now, producer = ProducerInfo("yuanhub"),
                    entries = consumed.map { RecordEntry(it.id, count = it.count) }, stockEffect = "applied",
                    transactionId = receipt.id, resourceRevision = revision.revision,
                ),
            )
        }
    }

    private fun response(receipt: OperatorUpgradeTransaction) = OperatorUpgradeUndoResponse(
        receipt.id,
        receipt.operatorId,
        catalog.getOperator(receipt.operatorId)?.name,
        receipt.consumed,
        receipt.undoneAt,
    )
    private fun inventoryChanged(): Nothing = conflict("这次升级后库存已变化，无法撤销")
    private fun conflict(message: String): Nothing = throw OperatorApiException(HttpStatus.CONFLICT, "upgrade_undo_conflict", message)
}
