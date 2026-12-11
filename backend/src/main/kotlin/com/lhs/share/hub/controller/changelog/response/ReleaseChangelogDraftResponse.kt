package com.lhs.share.hub.controller.changelog.response

data class ReleaseChangelogDraftResult(
    val status: String,
    val id: String? = null,
    val versionLabel: String? = null,
)

data class ReleaseChangelogDraftResponse(
    val status: String,
    val id: String? = null,
    val versionLabel: String? = null,
) {
    companion object {
        fun of(result: ReleaseChangelogDraftResult): ReleaseChangelogDraftResponse =
            ReleaseChangelogDraftResponse(result.status, result.id, result.versionLabel)
    }
}
