package com.lhs.share.config

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.controller.inventory.response.EntityCatalogItemDto
import com.lhs.share.hub.controller.operator.response.OperatorCatalogResponse
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.level.LevelCatalogEntity
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.ledger.LedgerCatalogResponse
import org.springframework.beans.factory.annotation.Value
import org.springframework.stereotype.Component
import java.util.Optional

@Component
class PublicCatalogReads(@Value("\${share.perf.catalog-cache-ttl-seconds:60}") ttlSeconds: Long) {
    internal val operators = LocalReadCache<Unit, OperatorCatalogResponse>(ttlSeconds, 1)
    internal val operatorById = LocalReadCache<String, Optional<OperatorCatalogEntity>>(ttlSeconds, 2_048)
    internal val items = LocalReadCache<Unit, List<EntityCatalogItemDto>>(ttlSeconds, 1)
    internal val recruitment = LocalReadCache<String, JsonNode>(ttlSeconds, 2)
    internal val levels = LocalReadCache<Unit, List<LevelCatalogEntity>>(ttlSeconds, 1)
    internal val ledger = LocalReadCache<Unit, LedgerCatalogResponse>(ttlSeconds, 1)

    internal fun operatorChanged(id: String) {
        operatorById.invalidate(id)
        operators.invalidate(Unit)
        // Public pool snapshots include operator names.
        SubAccountService.SUPPORTED_GAMES.forEach(recruitment::invalidate)
    }
}
