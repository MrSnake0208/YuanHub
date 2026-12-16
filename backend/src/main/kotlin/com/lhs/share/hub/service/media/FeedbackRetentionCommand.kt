package com.lhs.share.hub.service.media

import com.lhs.share.config.external.ShareProperties
import com.mongodb.ConnectionString
import com.mongodb.client.MongoClients
import org.springframework.data.mongodb.core.MongoTemplate
import java.nio.file.Files
import java.nio.file.Path
import java.time.Instant
import kotlin.system.exitProcess

object FeedbackRetentionCommand {
    @JvmStatic
    fun main(args: Array<String>) {
        try {
            run(args)
        } catch (error: Exception) {
            System.err.println("Retention operation stopped (${error.javaClass.simpleName}). Recheck the inventory before retrying.")
            exitProcess(1)
        }
    }

    private fun run(args: Array<String>) {
        val readOnly = args.isEmpty() || args.contentEquals(arrayOf("inspect"))
        require(readOnly || (args.size == 2 && args.first() == "apply"))
        fun required(key: String) = checkNotNull(System.getenv(key)).also { require(it.isNotBlank()) }
        val uri = ConnectionString(required("RETENTION_HUB_MONGO_URI"))
        val database = checkNotNull(uri.database)
        require(database == required("RETENTION_EXPECTED_DATABASE") && database !in setOf("local", "admin", "config"))
        val publicDir = required("SHARE_MEDIA_DIR")
        val privateDir = required("SHARE_PRIVATE_MEDIA_DIR")
        require(Path.of(publicDir).isAbsolute && Path.of(privateDir).isAbsolute)
        val root = mediaRoots(ShareProperties.Media(dir = publicDir, privateDir = privateDir)).second
        if (!readOnly) check(Files.isDirectory(root) && Path.of(privateDir).normalize() == root)
        MongoClients.create(uri).use { client ->
            val retention = FeedbackRetention(MongoTemplate(client, database), root)
            if (readOnly) {
                println(retention.inspect(Instant.now()))
            } else {
                val id = required("RETENTION_OBJECT_ID")
                check(required("RETENTION_CONFIRM") == "reviewed:$database:${args[1]}:$id")
                retention.retire(args[1], id, Instant.now())
                println("Requested retention action completed.")
            }
        }
    }
}
