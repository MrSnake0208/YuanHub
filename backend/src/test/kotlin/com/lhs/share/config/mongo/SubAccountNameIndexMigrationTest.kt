package com.lhs.share.config.mongo

import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.testinfra.TestMongo
import com.mongodb.client.model.IndexOptions
import org.bson.Document
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.index.MongoPersistentEntityIndexResolver

@Tag("integration")
class SubAccountNameIndexMigrationTest {
    private val database = TestMongo.database("accountnames")
    private val client = TestMongo.client()
    private val template = MongoTemplate(client, database)
    private val accounts = template.getCollection("sub_accounts")
    private val migration = SubAccountNameIndexMigration(template)
    private val legacy = "idx_sub_user_account_name_unique"
    private val current = "idx_sub_user_game_account_name_unique"

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    @Test
    fun `replace the legacy index without rewriting accounts`() {
        accounts.createIndex(Document("userId", 1).append("name", 1), IndexOptions().name(legacy).unique(true))
        val original = Document("_id", "one").append("userId", "owner").append("game", "如鸢").append("name", "大号")
        accounts.insertOne(original)
        migration.migrate()
        assertMigrated()
        assertEquals(original, accounts.find().single())
    }

    @Test
    fun `fresh database and repeated migration agree with annotated indexes`() {
        migration.migrate()
        assertMigrated()
        val resolver = MongoPersistentEntityIndexResolver(template.converter.mappingContext)
        resolver.resolveIndexFor(SubAccount::class.java).forEach { template.indexOps(SubAccount::class.java).createIndex(it) }
        val before = accounts.listIndexes().toList()
        migration.migrate()
        assertMigrated()
        assertEquals(before, accounts.listIndexes().toList())
    }

    @Test
    fun `failure to create the new unique index leaves the old protection in place`() {
        accounts.createIndex(Document("userId", 1).append("name", 1), IndexOptions().name(legacy).unique(true))
        accounts.createIndex(Document("game", 1), IndexOptions().name(current))
        migration.migrate()
        assertTrue(accounts.listIndexes().any { it["name"] == legacy && it["unique"] == true })
    }

    private fun assertMigrated() {
        val indexes = accounts.listIndexes().toList()
        val replacement = indexes.single { it["name"] == current }
        assertEquals(listOf("userId" to 1, "game" to 1, "name" to 1), replacement.get("key", Document::class.java).toList())
        assertEquals(true, replacement["unique"])
        assertFalse(indexes.any { it["name"] == legacy })
    }
}
