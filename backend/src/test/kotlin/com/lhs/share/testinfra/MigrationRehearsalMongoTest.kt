package com.lhs.share.testinfra

import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.mongodb.client.model.IndexOptions
import org.bson.Document
import org.bson.types.ObjectId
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
    @Test
    fun offlineHandoff() {
        val root = Files.createTempDirectory(Files.createDirectories(Path.of("build/test-data")), "handoff-").toAbsolutePath()
        val owned = mutableListOf<String>()
        val json = jacksonObjectMapper()
        val client = TestMongo.client()

        fun allocate(): String {
            val name = TestMongo.database("handoff")
            owned.add(name)
            return TestMongo.uri(name).also { check(TestMongo.isOwnedUri(it)) }
        }

        fun profile(name: String): Map<String, String> {
            val config = mapOf(
                "identity" to allocate(),
                "business" to allocate(),
                "media" to root.resolve(name).toString(),
            )
            val path = Files.writeString(root.resolve("$name.json"), json.writeValueAsString(config))
            return config + ("profile" to path.toString())
        }

        fun collection(side: Map<String, String>, role: String) =
            client.getDatabase(side.getValue(role).substringAfterLast('/').substringBefore('?')).getCollection(role)

        try {
            val source = profile("source")
            val uid = ObjectId()
            val identities = collection(source, "identity")
            identities.createIndex(Document("uid", 1), IndexOptions().unique(true))
            identities.insertOne(Document("uid", uid).append("disabled", false))
            val business = collection(source, "business")
            business.insertOne(Document("owner", uid).append("value", 1234567890123456L).append("file", "private/a.bin"))
            val bytes = byteArrayOf(0, 1, -1)
            Files.write(Files.createDirectories(root.resolve("source/private")).resolve("a.bin"), bytes)
            for (name in listOf("return", "forward", "unexpected")) {
                val batch = Files.createDirectory(
                    root.resolve("batch-$name"),
                    PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")),
                )
                val target = profile(name)
                val plan = batch.resolve("plan.json")
                Files.writeString(plan, json.writeValueAsString(mapOf("source" to source, "target" to target)))
                Files.setPosixFilePermissions(plan, PosixFilePermissions.fromString("rw-------"))

                fun step(action: String, expected: String, fails: Boolean = false): String {
                    val confirm = when (action) {
                        "rollback" -> "no-writes"
                        "seal" -> "before-first-write"
                        else -> "offline-independent"
                    }
                    val log = batch.resolve("step.log")
                    val process = ProcessBuilder("../migration.sh", action, batch.toString(), "--confirm", confirm)
                        .redirectErrorStream(true).redirectOutput(log.toFile()).start()
                    check(process.waitFor(90, TimeUnit.SECONDS)) { "migration timeout" }
                    val output = Files.readString(log)
                    assertEquals(fails, process.exitValue() != 0, "$action: $output")
                    assertTrue(output.contains(expected), "$action: $output")
                    return output.trim()
                }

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
        } finally {
            client.use { owned.forEach { name -> TestMongo.dropDatabase(it, name) } }
            root.toFile().deleteRecursively()
        }
    }
}
