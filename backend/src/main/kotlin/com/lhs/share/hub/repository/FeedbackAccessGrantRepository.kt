package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.FeedbackAccessGrant
import org.springframework.data.mongodb.repository.MongoRepository
import org.springframework.data.mongodb.repository.Query

interface FeedbackAccessGrantRepository : MongoRepository<FeedbackAccessGrant, String> {
    @Query(
        "{'\$or': [{'ownerAreas': {'\$in': ?0}}, {'receiveAreas': {'\$in': ?0}}, {'manageAreas': {'\$in': ?0}}, " +
            "{'feedbackRoles': 'OPERATOR', 'operatorAreas': {'\$in': ?0}}]}",
    )
    fun findInAreas(areas: Set<String>): List<FeedbackAccessGrant>

    fun findByReceiveAreasContaining(area: String): List<FeedbackAccessGrant>

    fun findByManageAreasContaining(area: String): List<FeedbackAccessGrant>
    fun findByOwnerAreasContaining(area: String): List<FeedbackAccessGrant>
    fun findByOperatorAreasContaining(area: String): List<FeedbackAccessGrant>
}
