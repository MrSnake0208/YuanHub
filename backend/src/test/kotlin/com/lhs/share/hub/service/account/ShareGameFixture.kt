package com.lhs.share.hub.service.account

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.service.sharing.ShareIdentity
import com.lhs.share.hub.service.sharing.SharePolicy
import com.lhs.share.hub.service.sharing.ShareVersions
import io.mockk.every
import io.mockk.mockk

/** Test a real version round trip around an already authenticated fixture account. */
internal fun shareGamePolicy(repository: SubAccountRepository): SharePolicy {
    val settings = FeatureSettings.resolve(emptyMap())
    val identity = mockk<ShareIdentity> { every { validSession(any()) } returns true }
    return SharePolicy(repository, settings, ShareStateStore(settings, null), identity, ShareVersions(ShareProperties(), settings))
}

internal fun SubAccountService.checkedGameChange(userId: String, id: String, game: String) =
    update(userId, id, null, game, gameVersion = checkGameChange(userId, id, null, game).version)
