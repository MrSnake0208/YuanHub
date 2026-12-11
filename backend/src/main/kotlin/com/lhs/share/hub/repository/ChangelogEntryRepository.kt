package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.CHANGELOG_TIME_ZONE
import com.lhs.share.hub.repository.entity.ChangelogEntry
import org.springframework.data.domain.Pageable
import org.springframework.data.mongodb.repository.Aggregation
import org.springframework.data.mongodb.repository.MongoRepository
import org.springframework.data.mongodb.repository.Query

private const val PUBLIC_FILTER = "{ 'publishedRevision': { '\$ne': null }, 'withdrawnAt': null, " +
    "'publishedRevision.notify': { '\$nin': ?0 } }"

interface ChangelogEntryRepository : MongoRepository<ChangelogEntry, String> {
    // Match the stored ISO date format so legacy and new revisions sort together.
    @Aggregation(
        pipeline = [
            "{ '\$match': $PUBLIC_FILTER }",
            "{ '\$addFields': { 'sortReleaseDate': { '\$ifNull': [ '\$publishedRevision.releaseDate', " +
                "{ '\$dateToString': { 'date': '\$publishedRevision.publishedAt', 'format': '%Y-%m-%d', " +
                "'timezone': '$CHANGELOG_TIME_ZONE' } } ] } } }",
            "{ '\$sort': { 'sortReleaseDate': -1, 'publishedRevision.publishedAt': -1, '_id': -1 } }",
        ],
    )
    fun findPublicEntries(excludedNotifyValues: List<Boolean>, pageable: Pageable): List<ChangelogEntry>

    @Query(value = PUBLIC_FILTER, count = true)
    fun countPublicEntries(excludedNotifyValues: List<Boolean>): Long

    // Release drafts are idempotent per version label across every revision state.
    // The caller passes both the `v`-prefixed and bare spellings of the same version.
    @Query(
        value = "{ '\$or': [ { 'workingRevision.versionLabel': { '\$in': ?0 } }, " +
            "{ 'publishedRevision.versionLabel': { '\$in': ?0 } } ] }",
        exists = true,
    )
    fun existsByVersionLabelIn(versionLabels: List<String>): Boolean
}
