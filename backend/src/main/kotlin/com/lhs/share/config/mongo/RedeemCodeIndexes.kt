package com.lhs.share.config.mongo

import com.lhs.share.hub.repository.RedeemCodeRepository
import jakarta.annotation.PostConstruct
import org.springframework.context.annotation.Profile
import org.springframework.stereotype.Component

@Component
@Profile("!test")
class RedeemCodeIndexes(private val repository: RedeemCodeRepository) {
    @PostConstruct
    fun createIndexes() = repository.createIndexes()
}
