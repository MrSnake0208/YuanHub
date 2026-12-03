package com.lhs.share.config.mongo

import com.lhs.share.hub.repository.entity.SUB_ACCOUNT_NAME_INDEX
import com.lhs.share.hub.repository.entity.SUB_ACCOUNT_NAME_KEYS
import com.mongodb.MongoCommandException
import com.mongodb.client.model.IndexOptions
import io.github.oshai.kotlinlogging.KotlinLogging
import jakarta.annotation.PostConstruct
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.context.annotation.Profile
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.stereotype.Component

@Component
@Profile("!test")
class SubAccountNameIndexMigration(@param:Qualifier("hubMongoTemplate") private val template: MongoTemplate) {
    @PostConstruct
    fun migrate() {
        try {
            val accounts = template.getCollection("sub_accounts")
            val keys = Document.parse(SUB_ACCOUNT_NAME_KEYS)
            accounts.createIndex(keys, IndexOptions().name(SUB_ACCOUNT_NAME_INDEX).unique(true))

            val indexes = accounts.listIndexes().toList()
            check(
                indexes.any {
                    it["name"] == SUB_ACCOUNT_NAME_INDEX && it["unique"] == true &&
                        it.get("key", Document::class.java).entries.toList() == keys.entries.toList()
                },
            ) { "Could not verify $SUB_ACCOUNT_NAME_INDEX" }

            val legacy = "idx_sub_user_account_name_unique"
            if (indexes.none { it["name"] == legacy }) return
            try {
                accounts.dropIndex(legacy)
            } catch (e: MongoCommandException) {
                if (e.errorCode != 27) throw e // Another instance may have already dropped the index.
            }
        } catch (e: Exception) {
            KotlinLogging.logger { }.warn(e) { "Sub-account name index migration incomplete; check sub_accounts indexes" }
        }
    }
}
