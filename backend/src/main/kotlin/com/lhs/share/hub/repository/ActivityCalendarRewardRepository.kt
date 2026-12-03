package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.ActivityCalendarRewardList
import com.lhs.share.hub.repository.entity.ActivityCalendarRewardRevision
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.stereotype.Repository

@Repository
class ActivityCalendarRewardRepository(@param:Qualifier("hubMongoTemplate") private val template: MongoTemplate) {
    fun find(eventId: String): ActivityCalendarRewardList? = template.findById(eventId, ActivityCalendarRewardList::class.java)

    fun findAll(eventIds: Collection<String>): List<ActivityCalendarRewardList> = if (eventIds.isEmpty()) {
        emptyList()
    } else {
        template.find(
            Query(Criteria.where("_id").`in`(eventIds)),
            ActivityCalendarRewardList::class.java,
        )
    }

    fun publishedEventIds(): Set<String> = template.findDistinct(
        Query(Criteria.where("groups.0").exists(true)),
        "_id",
        ActivityCalendarRewardList::class.java,
        String::class.java,
    ).toSet()

    fun save(value: ActivityCalendarRewardList): ActivityCalendarRewardList {
        val saved = template.save(value)
        val version = checkNotNull(saved.version)
        template.insert(
            ActivityCalendarRewardRevision(
                "${saved.eventId}:$version",
                saved.eventId,
                version,
                saved.text,
                saved.groups,
                saved.updatedBy,
                saved.updatedAt,
            ),
        )
        return saved
    }
}
