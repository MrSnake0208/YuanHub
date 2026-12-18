package com.lhs.share.testinfra

import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.mongodb.client.model.CreateCollectionOptions
import com.mongodb.client.model.IndexOptions
import com.mongodb.client.model.ValidationOptions
import org.bson.Document
import org.bson.RawBsonDocument
import org.bson.types.ObjectId
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.util.concurrent.TimeUnit

@Tag("integration")
class MigrationRehearsalMongoTest {
    private fun Path.runStep(action: String, expected: String, fails: Boolean = false): String {
        val confirm = when (action) {
            "rollback" -> "no-writes"
            "seal" -> "before-first-write"
            else -> "offline-independent"
        }
        val log = resolve("step.log")
        val process = ProcessBuilder("../migration.sh", action, toString(), "--confirm", confirm)
            .redirectErrorStream(true).redirectOutput(log.toFile()).start()
        if (!process.waitFor(90, TimeUnit.SECONDS)) {
            process.descendants().forEach { it.destroyForcibly() }
            process.destroyForcibly().waitFor()
            error("migration timeout")
        }
        val output = Files.readString(log)
        assertEquals(fails, process.exitValue() != 0, "$action: $output")
        assertTrue(output.contains(expected), "$action: $output")
        return output.trim()
    }

    private val root = Files.createTempDirectory(Files.createDirectories(Path.of("build/test-data")), "handoff-").toAbsolutePath()
    private val owned = mutableListOf<String>()
    private val json = jacksonObjectMapper()
    private val client = TestMongo.client()

    private fun allocate(): String {
        val name = TestMongo.database("handoff")
        owned.add(name)
        return TestMongo.uri(name).also { check(TestMongo.isOwnedUri(it)) }
    }

    private fun profile(name: String): Map<String, String> {
        val config = mapOf(
            "identity" to allocate(),
            "business" to allocate(),
            "media" to root.resolve(name).toString(),
        )
        val path = Files.writeString(root.resolve("$name.json"), json.writeValueAsString(config))
        return config + ("profile" to path.toString())
    }

    private fun database(side: Map<String, String>, role: String) =
        client.getDatabase(side.getValue(role).substringAfterLast('/').substringBefore('?'))

    private fun collection(side: Map<String, String>, role: String) = database(side, role).getCollection(role)

    private fun batch(name: String, source: Map<String, String>, target: Map<String, String>): Path {
        val directory = Files.createDirectory(
            root.resolve("batch-$name"),
            PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")),
        )
        val plan = directory.resolve("plan.json")
        Files.writeString(plan, json.writeValueAsString(mapOf("source" to source, "target" to target)))
        Files.setPosixFilePermissions(plan, PosixFilePermissions.fromString("rw-------"))
        return directory
    }

    @AfterEach
    fun cleanup() {
        try {
            client.use {
                owned.forEach { name -> TestMongo.dropDatabase(it, name) }
                val remaining = it.listDatabases().nameOnly(true)
                    .filter(Document("name", Document("\$regex", "^yuanhub_test_"))).toList()
                val names = remaining.map { db -> db.getString("name") }
                val handoff = names.count { name -> name.startsWith("yuanhub_test_handoff_") }
                println("TestMongo databases after cleanup: handoff=$handoff, other=${names.size - handoff}")
                assertTrue(names.none { name -> name in owned }, "owned TestMongo databases remain")
            }
        } finally {
            root.toFile().deleteRecursively()
        }
    }

    @Test
    fun sharedIdentityHandoff() {
        val source = profile("source")
        val uid = ObjectId()
        val bytes = byteArrayOf(0, 1, -1)
        Files.write(Files.createDirectories(root.resolve("source/private")).resolve("a.bin"), bytes)
        val db = database(source, "identity")
        val sharedSource = (source - "identity") + mapOf(
            "sharedIdentity" to source.getValue("identity"),
            "sharedIdentityDatabase" to db.name,
        )
        val users = db.getCollection("maa_user")
        users.createIndex(Document("email", 1), IndexOptions().unique(true))
        users.createIndex(Document("userName", 1))
        users.insertOne(Document("_id", uid).append("email", "active@example.com").append("status", 1))
        // Cross both the initial cursor batch and the restore batch with non-YuanHub accounts.
        val unused = (1..300).map {
            Document("_id", "unused-$it").append("email", "unused-$it@example.com")
                .append("status", 0).append("pwdUpdateTime", java.util.Date(Long.MIN_VALUE))
        }
        users.insertMany(unused)
        db.getCollection("yuanhub_choices").insertOne(Document("_id", "site:$uid").append("revision", 1L))
        val events = db.getCollection("yuanhub_choice_events")
        events.createIndex(Document("owner", 1))
        events.insertOne(Document("owner", "site:$uid"))
        val validation = ValidationOptions().validator(Document("lookup", Document("\$type", "string")))
        db.createCollection("yuanhub_registration", CreateCollectionOptions().validationOptions(validation))
        db.getCollection("yuanhub_registration").createIndex(Document("lookup", 1), IndexOptions().unique(true))
        db.getCollection("yuanhub_registration").createIndex(Document("expires", 1), IndexOptions().expireAfter(0L, TimeUnit.SECONDS))
        db.getCollection("yuanhub_registration").insertOne(Document("lookup", "pending"))
        db.getCollection("unrelated").insertOne(Document("protected", true))
        db.getCollection("unrelated_empty").createIndex(Document("other", 1))
        val hub = database(source, "business")
        hub.getCollection("sub_accounts").insertOne(Document("userId", uid.toHexString()))
        hub.getCollection("admin_role_bindings").insertOne(Document("_id", uid).append("grantedBy", uid.toHexString()))
        hub.getCollection("login_session").insertOne(Document("user", uid.toHexString()))
        hub.getCollection("integration_tokens").insertOne(Document("ownerUserId", uid.toHexString()))
        hub.getCollection("inventory_revision").insertOne(Document("_id", "$uid:main").append("userId", uid.toHexString()))
        hub.getCollection("admin_audit_logs").insertOne(
            Document("actorUserId", "migration:20260830-admin-role-bindings").append("targetResource", "admin_role_bindings/$uid"),
        )

        fun snapshot() = db.listCollections().toList().associate { meta ->
            val name = meta.getString("name")
            val rows = db.getCollection(name, RawBsonDocument::class.java)
            name to Triple(meta, rows.listIndexes().toList(), rows.find().sort(Document("_id", 1)).toList())
        }

        val before = snapshot()
        val target = profile("shared")
        batch("wrong", sharedSource - "sharedIdentityDatabase", target)
            .runStep("capture", "unexpected shared identity database", true)
        batch("ambiguous", sharedSource + ("identity" to source.getValue("identity")), target)
            .runStep("capture", "choose exactly one", true)
        val copy = batch("shared", sharedSource, target)
        copy.runStep("capture", "captured source")
        assertEquals(before, snapshot())
        val report = json.readTree(Files.readString(copy.resolve("state.json"))).get("maa_user")
        assertEquals(unused.size + 1, report.get("exported").asInt())
        assertEquals(2, report.get("atClusterTime").size())
        assertEquals(0, report.get("delta").asInt())
        users.updateOne(Document("_id", uid), Document("\$set", Document("status", 0)))
        users.insertOne(Document("_id", "later").append("email", "later@example.com"))
        val afterWrite = snapshot()
        val drift = Document("_id", "drift").append("owner", "site:$uid")
        events.insertOne(drift)
        copy.runStep("restore", "source frozen identity mismatch", true)
        events.deleteOne(drift)
        copy.runStep("restore", "restored source")
        val restored = database(target, "identity")
        val allowed = setOf("maa_user", "yuanhub_choices", "yuanhub_choice_events", "yuanhub_registration")
        assertEquals(allowed, restored.listCollectionNames().toSet())
        for (name in allowed) {
            val (meta, indexes, rows) = before.getValue(name)
            assertEquals(meta["options"], restored.listCollections().filter(Document("name", name)).first()!!["options"])
            val targetIndexes = restored.getCollection(name).listIndexes().toList().sortedBy { it.getString("name") }
            assertEquals(indexes.sortedBy { it.getString("name") }, targetIndexes)
            assertEquals(rows, restored.getCollection(name, RawBsonDocument::class.java).find().sort(Document("_id", 1)).toList())
        }
        val archive = copy.resolve("identity.maa_user.bson.gz")
        val original = Files.readAllBytes(archive)
        Files.writeString(archive, "bad")
        copy.runStep("verify", "archive checksum", true)
        Files.write(archive, original)
        copy.runStep("verify", "verified source")
        copy.runStep("select", "selected target")
        copy.runStep("rollback", "rolled-back source")
        assertEquals(source.getValue("profile"), copy.runStep("profile", source.getValue("profile")))
        assertEquals(afterWrite, snapshot())

        val forward = batch("seal", sharedSource, profile("seal"))
        forward.runStep("capture", "captured source")
        forward.runStep("restore", "restored source")
        forward.runStep("verify", "verified source")
        forward.runStep("select", "selected target")
        forward.runStep("seal", "sealed target")
        forward.runStep("rollback", "rollback blocked", true)

        hub.getCollection("sub_accounts").insertOne(Document("userId", "missing"))
        hub.getCollection("feedback_access_grants").insertOne(Document("_id", "missing"))
        hub.getCollection("hub_media").insertOne(Document("ownerUserId", "missing"))
        hub.getCollection("inventory_current").insertOne(Document("_id", "missing:main:item").append("userId", uid.toHexString()))
        hub.getCollection("admin_audit_logs").insertOne(
            Document("actorUserId", uid.toHexString()).append("targetResource", "feedback_access_grants/missing"),
        )
        hub.getCollection("feedback_tickets").insertOne(
            Document("reporterUserId", uid.toHexString()).append("messages", listOf(Document("authorUserId", "missing"))),
        )
        val orphan = batch("orphan", sharedSource, profile("orphan"))
        orphan.runStep("capture", "captured source")
        orphan.runStep("restore", "restored source")
        val failures = orphan.runStep("verify", "missing UID references", true)
        for (name in listOf("sub_accounts", "feedback_access_grants", "hub_media", "feedback_tickets", "inventory_current", "admin_audit_logs")) {
            assertTrue(failures.contains("\"$name\": 1"), failures)
        }
        orphan.runStep("select", "cannot select from restored", true)
        orphan.runStep("rollback", "rolled-back source")
        assertEquals(afterWrite, snapshot())
    }

    @Test
    fun offlineHandoff() {
        val source = profile("source")
        val uid = ObjectId()
        val bytes = byteArrayOf(0, 1, -1)
        Files.write(Files.createDirectories(root.resolve("source/private")).resolve("a.bin"), bytes)
        val identities = collection(source, "identity")
        identities.createIndex(Document("uid", 1), IndexOptions().unique(true))
        identities.insertOne(Document("uid", uid).append("disabled", false))
        val business = collection(source, "business")
        business.insertOne(Document("owner", uid).append("value", 1234567890123456L).append("file", "private/a.bin"))
        for (name in listOf("return", "forward", "unexpected")) {
            val target = profile(name)
            val batch = batch(name, source, target)

            fun step(action: String, expected: String, fails: Boolean = false) = batch.runStep(action, expected, fails)

            fun selectedBusiness(expected: Map<String, String>) = run {
                val path = step("profile", expected.getValue("profile"))
                val selected = json.readTree(Files.readString(Path.of(path)))
                val uri = selected.get("business").asText()
                check(TestMongo.isOwnedUri(uri))
                collection(mapOf("business" to uri), "business")
            }

            val targetBusiness = collection(target, "business")
            step("capture", "captured source")
            if (name == "return") {
                val archive = batch.resolve("business.gz")
                val original = Files.readAllBytes(archive)
                Files.writeString(archive, "bad")
                step("restore", "archive checksum", true)
                Files.write(archive, original)
                targetBusiness.insertOne(Document("_id", "sentinel"))
                step("restore", "nonempty target", true)
                assertEquals(1L, targetBusiness.countDocuments())
                assertEquals(0L, collection(target, "identity").countDocuments())
                targetBusiness.drop()
                val candidate = Path.of(target.getValue("profile"))
                val saved = Files.readString(candidate)
                Files.writeString(candidate, "changed")
                step("restore", "profile changed", true)
                Files.writeString(candidate, saved)
            }
            step("restore", "restored source")
            assertEquals(uid, targetBusiness.find().first()!!["owner"])
            assertEquals(2, collection(target, "identity").listIndexes().toList().size)
            val file = root.resolve("$name/private/a.bin")
            assertTrue(bytes.contentEquals(Files.readAllBytes(file)))
            Files.writeString(file, "changed")
            step("verify", "target media mismatch", true)
            step("status", "restored source")
            Files.write(file, bytes)
            step("verify", "verified source")
            step("profile", "no deployment profile", true)
            step("select", "selected target")
            assertEquals(targetBusiness.namespace, selectedBusiness(target).namespace)
            if (name == "return") {
                step("rollback", "rolled-back source")
                assertEquals(business.namespace, selectedBusiness(source).namespace)
                step("seal", "cannot seal", true)
            } else if (name == "unexpected") {
                val stray = Document("_id", "unexpected").append("owner", uid)
                selectedBusiness(target).insertOne(stray)
                step("rollback", "target business mismatch", true)
                step("status", "blocked target")
                targetBusiness.deleteOne(stray)
                step("rollback", "rollback blocked", true)
                step("seal", "cannot seal", true)
            } else {
                step("seal", "sealed target")
                selectedBusiness(target).insertOne(Document("owner", uid))
                step("rollback", "rollback blocked", true)
                step("status", "sealed target")
                assertEquals(2L, targetBusiness.countDocuments())
            }
            assertEquals(1L, business.countDocuments())
        }
    }
}
