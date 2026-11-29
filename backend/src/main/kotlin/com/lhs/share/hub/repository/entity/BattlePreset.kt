package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.index.CompoundIndex
import org.springframework.data.mongodb.core.index.CompoundIndexes
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

@Document("battle_presets")
@CompoundIndexes(
    CompoundIndex(name = "battle_preset_slot", def = "{'userId':1,'accountId':1,'slot':1}", unique = true),
    CompoundIndex(name = "battle_preset_name", def = "{'userId':1,'accountId':1,'game':1,'name':1}", unique = true),
)
data class BattlePreset(
    @Id val id: String,
    val userId: String,
    val accountId: String,
    val slot: Int,
    val name: String,
    val game: String,
    val membersJson: String,
    val revision: Long,
    val updatedAt: Instant,
)
