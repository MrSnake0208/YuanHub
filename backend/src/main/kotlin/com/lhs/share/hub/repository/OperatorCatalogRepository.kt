package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.AvatarCrop
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.PortraitCrop
import org.springframework.data.mongodb.repository.MongoRepository
import org.springframework.data.mongodb.repository.Query
import org.springframework.data.mongodb.repository.Update

interface OperatorCatalogRepository : MongoRepository<OperatorCatalogEntity, String> {
    @Query("{ 'operatorId': ?0, 'xinzhiLink': null }")
    @Update("{ '\$set': { 'xinzhiLink': ?1 } }")
    fun fillXinzhiLink(operatorId: String, link: String)

    @Query("{ 'operatorId': ?0, 'portraitLink': null }")
    @Update(pipeline = ["{ '\$set': { 'portraitLink': ?1, 'portraitCrop': { '\$ifNull': ['\$portraitCrop', ?2] } } }"])
    fun fillPortraitLink(operatorId: String, link: String, crop: PortraitCrop)

    @Query("{ 'operatorId': ?0, 'avatarLink': null }")
    @Update(pipeline = ["{ '\$set': { 'avatarLink': ?1, 'avatarCrop': { '\$ifNull': ['\$avatarCrop', ?2] } } }"])
    fun fillAvatarLink(operatorId: String, link: String, crop: AvatarCrop)

    fun findByOperatorId(operatorId: String): OperatorCatalogEntity?
    fun findAllByOperatorIdIn(operatorIds: Collection<String>): List<OperatorCatalogEntity>
    fun findAllByOrderByOperatorIdAsc(): List<OperatorCatalogEntity>
}
