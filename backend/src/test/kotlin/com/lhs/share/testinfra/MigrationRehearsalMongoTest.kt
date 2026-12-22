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
import java.security.MessageDigest
import java.util.HexFormat
import java.util.concurrent.TimeUnit

@Tag("integration")
class MigrationRehearsalMongoTest {
    private fun Path.runStep(action: String, expected: String, fails: Boolean = false, options: List<String> = emptyList()): String {
        val confirm = when (action) {
            "rollback" -> "no-writes"
            "seal" -> "before-first-write"
            "reapprove" -> "reapprove-no-writes"
            else -> "offline-independent"
        }
        val log = resolve("step.log")
        val command = if (action == "smoke") {
            listOf(System.getenv("MIGRATION_PYTHON") ?: "python3", "-I", "../backend-rs/deploy/stage-smoke.py", toString())
        } else {
            listOf("../migration.sh", action, toString(), "--confirm", confirm) + options
        }
        val process = ProcessBuilder(command)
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

    private fun batch(name: String, source: Map<String, Any>, target: Map<String, String>): Path {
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
    fun reapprovalKeepsTheSelectedBatchAndOriginalEvidence() {
        fun sha(path: Path) = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(path)))
        fun privateFile(path: Path, text: String) = Files.setPosixFilePermissions(
            Files.writeString(path, text),
            PosixFilePermissions.fromString("rw-------"),
        )
        val source = profile("legacy")
        Files.createDirectory(root.resolve("legacy"))
        val identity = database(source, "identity")
        val uid = ObjectId()
        val users = identity.getCollection("maa_user")
        users.createIndex(Document("email", 1), IndexOptions().unique(true))
        users.insertOne(Document("_id", uid).append("email", "account@example.com"))
        val hub = database(source, "business")
        hub.getCollection("sub_accounts").insertOne(Document("userId", uid.toHexString()))
        val config = (source - "identity") + mapOf(
            "sharedIdentity" to source.getValue("identity"),
            "sharedIdentityDatabase" to identity.name,
            "legacyIdentity" to true,
        )
        val docs = Files.createDirectory(root.resolve("documents"))
        val bundle = Files.writeString(docs.resolve("bundle"), """{"approved":true}""")
        val pin = sha(bundle)
        val document = Files.move(bundle, docs.resolve("$pin.json"))
        val additions = """
            YUANHUB_DOCUMENTS_SHA256=$pin
            SHARE_MEDIA_CLEANUP_PAUSED=true
            SHARE_COS_ENABLED=true
            SHARE_COS_REGION=ap-shanghai
            SHARE_COS_BUCKET=example-1234567890
            SHARE_COS_SECRET_ID=fixture-id
            SHARE_COS_SECRET_KEY=fixture-key
            SHARE_COS_PUT_URL_TTL_SECONDS=600
            SHARE_COS_GET_URL_TTL_SECONDS=300
            SHARE_COS_CONTRIBUTION_DIRECT_UPLOAD=true
        """.trimIndent() + "\n"
        for (name in listOf("forward", "return", "drift")) {
            val target = profile(name)
            val base = """
                YUANHUB_INSTANCE_PROFILE=controlled
                SPRING_PROFILES_ACTIVE=prod
                SPRING_DATA_MONGODB_URI=${target.getValue("identity")}
                SHARE_MONGO_HUB_URI=${target.getValue("business")}
                SHARE_PRIVATE_MEDIA_DIR=${target.getValue("media")}
            """.trimIndent() + "\n"
            val original = privateFile(Path.of(target.getValue("profile")), base)
            val candidate = privateFile(root.resolve("$name.env"), base + additions)
            val copy = batch(name, config, target)
            val plan = copy.resolve("plan.json")
            val state = copy.resolve("state.json")
            val backup = copy.resolve("state.before-reapproval.json")
            val originalHash = sha(original)
            val planHash = sha(plan)
            val approved = sha(candidate)
            fun approve(expected: String, fails: Boolean = true, hash: String = sha(candidate)) = copy.runStep(
                "reapprove", expected, fails,
                listOf("--profile", candidate.toString(), "--original-sha256", originalHash, "--approved-sha256", hash),
            )
            copy.runStep("capture", "captured source")
            copy.runStep("restore", "restored source")
            copy.runStep("verify", "verified source")
            approve("cannot reapprove from verified")
            copy.runStep("select", "selected target")
            val snapshot = sha(state)
            if (name == "drift") {
                database(target, "business").getCollection("sub_accounts").insertOne(Document("userId", uid.toHexString()))
                approve("target business mismatch")
                copy.runStep("status", "blocked target")
                approve("cannot reapprove from blocked")
                copy.runStep("seal", "cannot seal", true)
                assertEquals(snapshot, sha(backup))
                continue
            }
            if (name == "forward") {
                approve("approval digest mismatch", hash = originalHash)
                Files.writeString(candidate, base.replace("prod", "dev") + additions)
                approve("byte-identical")
                Files.writeString(candidate, base + additions + "SHARE_JWT_SECRET=unexpected\n")
                approve("only approved")
                Files.writeString(candidate, base + additions.replace("PAUSED=true", "PAUSED=false"))
                approve("only approved")
                Files.writeString(candidate, base + additions + "SHARE_COS_ENABLED=true\n")
                approve("duplicate")
                Files.writeString(candidate, base + additions)
                assertEquals(snapshot, sha(state))
                assertTrue(Files.notExists(backup))
                copy.runStep("profile", original.toString())
                Files.writeString(backup, "unrelated")
                approve("conflicting approval evidence")
                assertEquals("unrelated", Files.readString(backup))
                Files.delete(backup)
                // Simulate a crash between linking the evidence and replacing state.json.
                Files.createLink(backup, state)
            }
            approve("TARGET_PROFILE_SHA256=$approved", false)
            assertEquals(snapshot, sha(backup))
            assertEquals(planHash, sha(plan))
            assertEquals(originalHash, sha(original))
            copy.runStep("status", "selected target")
            copy.runStep("profile", candidate.toString())
            approve("already reapproved")
            // The read-only guard accepts the new fingerprint, then refuses non-stage names.
            copy.runStep("smoke", "只允许两个不同的暂存库", true)
            if (name == "return") {
                copy.runStep("rollback", "rolled-back source")
                copy.runStep("profile", source.getValue("profile"))
                approve("cannot reapprove from rolled-back")
            } else {
                Files.writeString(candidate, base)
                copy.runStep("smoke", "批次输入已变化", true)
                copy.runStep("seal", "approval digest mismatch", true)
                Files.writeString(candidate, base + additions)
                Files.writeString(document, "{}")
                copy.runStep("seal", "invalid document bundle", true)
                Files.writeString(document, """{"approved":true}""")
                Files.writeString(original, base + "# changed\n")
                copy.runStep("profile", "byte-identical", true)
                Files.writeString(original, base)
                copy.runStep("seal", "sealed target")
                copy.runStep("profile", candidate.toString())
                approve("cannot reapprove from sealed")
                copy.runStep("rollback", "rollback blocked", true)
            }
            assertEquals(snapshot, sha(backup))
            assertEquals(1L, database(target, "business").getCollection("sub_accounts").countDocuments())
        }
        assertEquals(1L, users.countDocuments())
        assertEquals(1L, hub.getCollection("sub_accounts").countDocuments())
    }

    @Test
    fun legacyHandoffRequiresRelogin() {
        val source = profile("legacy")
        Files.createDirectory(root.resolve("legacy"))
        val identity = database(source, "identity")
        val users = identity.getCollection("maa_user")
        users.createIndex(Document("email", 1), IndexOptions().unique(true))
        val uid = ObjectId()
        users.insertOne(Document("_id", uid).append("email", "old@example.com"))
        val hub = database(source, "business")
        hub.getCollection("sub_accounts").insertOne(Document("userId", uid.toHexString()))
        val media = hub.getCollection("hub_media")
        media.createIndex(Document("ownerUserId", 1))
        media.insertOne(Document("ownerUserId", uid.toHexString()).append("feedbackTicketId", "ticket"))
        val sessions = hub.getCollection("login_session")
        sessions.createIndex(Document("expires", 1), IndexOptions().expireAfter(0L, TimeUnit.SECONDS))
        val live = Document("_id", "live").append("user", uid.toHexString())
            .append("expires", java.util.Date(System.currentTimeMillis() + 3600000))
        sessions.insertOne(live)
        sessions.insertOne(Document("_id", "expired").append("expires", java.util.Date(0)))
        val shared = (source - "identity") + mapOf(
            "sharedIdentity" to source.getValue("identity"),
            "sharedIdentityDatabase" to identity.name,
        )
        val target = profile("new")
        batch("strict", shared, target).runStep("capture", "missing shared identity collection", true)
        val config = shared + mapOf(
            "legacyIdentity" to true,
            "resetLoginSessions" to true,
            "legacyBusinessIndexes" to true,
        )
        val copy = batch("legacy", config, target)
        copy.runStep("capture", "captured source")
        sessions.deleteOne(Document("_id", "expired"))
        copy.runStep("restore", "restored source")
        val destination = database(target, "identity")
        assertEquals(users.find().first(), destination.getCollection("maa_user").find().first())
        for (name in listOf("yuanhub_choices", "yuanhub_choice_events", "yuanhub_registration")) {
            assertTrue(name in destination.listCollectionNames().toList())
            assertEquals(0L, destination.getCollection(name).countDocuments())
        }
        val business = database(target, "business")
        val newMedia = business.getCollection("hub_media")
        assertEquals(media.find().first(), newMedia.find().first())
        assertEquals(2, media.listIndexes().toList().size)
        assertEquals(3, newMedia.listIndexes().toList().size)
        assertTrue(newMedia.listIndexes().toList().any { it["name"] == "feedbackTicketId" })
        val drafts = business.getCollection("battle_panel_drafts")
        val revocations = business.getCollection("share_revocations")
        assertEquals(0L, drafts.countDocuments())
        assertEquals(0L, revocations.countDocuments())
        assertTrue(drafts.listIndexes().toList().any { it["unique"] == true && it["name"] == "battle_panel_draft_slot" })
        assertEquals(3, revocations.listIndexes().toList().size)
        assertTrue(revocations.listIndexes().toList().any { it["expireAfterSeconds"] == 0 })
        val fresh = business.getCollection("login_session")
        assertEquals(0L, fresh.countDocuments())
        assertEquals(sessions.listIndexes().toList(), fresh.listIndexes().toList())
        assertEquals(live, sessions.find().first())
        assertEquals(listOf("maa_user"), identity.listCollectionNames().toList())
        sessions.deleteOne(Document("_id", "live"))
        copy.runStep("verify", "source session drift", true)
        sessions.insertOne(live)
        fresh.insertOne(live)
        copy.runStep("verify", "target business mismatch", true)
        fresh.deleteOne(Document("_id", "live"))
        newMedia.dropIndex("feedbackTicketId")
        copy.runStep("verify", "target business mismatch", true)
        newMedia.createIndex(Document("feedbackTicketId", 1), IndexOptions().name("feedbackTicketId"))
        copy.runStep("verify", "verified source")
        copy.runStep("select", "selected target")
        val complete = batch("fresh", config, profile("fresh"))
        complete.runStep("capture", "captured source")
        complete.runStep("restore", "restored source")
        complete.runStep("verify", "verified source")
        complete.runStep("select", "selected target")
        complete.runStep("seal", "sealed target")
        hub.createCollection("share_revocations")
        batch("conflict", config, profile("conflict")).runStep("capture", "unexpected legacy business collections", true)
        hub.getCollection("share_revocations").drop()
        identity.createCollection("yuanhub_choice_events")
        copy.runStep("seal", "legacy identity requires only maa_user", true)
        copy.runStep("status", "blocked target")
        batch("partial", config, profile("partial")).runStep("capture", "legacy identity requires only maa_user", true)
    }

    @Test
    fun legacyActorsRequireExactBatchAndDocument() {
        val source = profile("actors")
        Files.createDirectory(root.resolve("actors"))
        val identity = database(source, "identity")
        val users = identity.getCollection("maa_user")
        users.createIndex(Document("email", 1), IndexOptions().unique(true))
        users.insertOne(Document("email", "account@example.com"))
        val shared = (source - "identity") + mapOf(
            "sharedIdentity" to source.getValue("identity"),
            "sharedIdentityDatabase" to identity.name,
            "legacyIdentity" to true,
        )
        val hub = database(source, "business")
        val actor = "migration:fixture"
        val name = "bond_catalogs"
        val history = hub.getCollection(name)
        history.insertOne(Document("history", listOf(Document("publishedBy", actor))))
        val target = profile("approved")
        fun proof(dest: Map<String, String>, collection: String, field: String): String {
            val database = database(dest, "business").name
            val raw = hub.getCollection(collection, RawBsonDocument::class.java).find().first()!!
            val hash = MessageDigest.getInstance("SHA-256")
            hash.update(listOf(database, collection, field, actor, "").joinToString("\u0000").toByteArray())
            hash.update(raw.byteBuffer.asNIO())
            return HexFormat.of().formatHex(hash.digest())
        }
        fun verify(label: String, dest: Map<String, String>, tokens: List<String>, expected: String, fails: Boolean) {
            val copy = batch(label, shared + ("legacyActorProofs" to tokens), dest)
            copy.runStep("capture", "captured source")
            copy.runStep("restore", "restored source")
            copy.runStep("verify", expected, fails)
        }
        val token = proof(target, name, "history.publishedBy")
        verify("other", profile("other"), listOf(token), "missing UID references", true)
        verify("approved", target, listOf(token), "verified source", false)
        val changed = profile("changed")
        val stale = proof(changed, name, "history.publishedBy")
        history.updateOne(Document(), Document("\$set", Document("extra", true)))
        verify("changed", changed, listOf(stale), "missing UID references", true)
        val media = hub.getCollection("hub_media")
        media.insertOne(Document("ownerUserId", actor).append("privateStorage", true).append("mime", "image/png"))
        val privateTarget = profile("private-target")
        val proofs = listOf(proof(privateTarget, name, "history.publishedBy"), proof(privateTarget, "hub_media", "ownerUserId"))
        verify("private", privateTarget, proofs, "\"hub_media\": 1", true)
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
