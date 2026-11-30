package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.PanelContribution
import com.lhs.share.hub.repository.entity.PanelContributionSubmission
import org.springframework.data.domain.Pageable
import org.springframework.data.domain.Slice
import org.springframework.data.mongodb.repository.MongoRepository

interface PanelContributionRepository : MongoRepository<PanelContribution, String>

interface PanelContributionSubmissionRepository : MongoRepository<PanelContributionSubmission, String> {
    fun findByIdAndOwnerUserId(id: String, ownerUserId: String): PanelContributionSubmission?
    fun findByOwnerUserIdOrderByCreatedAtDescIdDesc(ownerUserId: String, page: Pageable): Slice<PanelContributionSubmission>
    fun findByStatusOrderByCreatedAtDescIdDesc(status: String, page: Pageable): Slice<PanelContributionSubmission>
}
