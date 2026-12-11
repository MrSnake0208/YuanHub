package com.lhs.share.hub.controller.changelog.request

import com.fasterxml.jackson.annotation.JsonAlias
import com.fasterxml.jackson.annotation.JsonIgnoreProperties
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.annotation.JsonNaming

/**
 * Body of the release automation draft call.
 *
 * The service-wide naming strategy is snake_case; this endpoint re-declares camelCase for the
 * documented shape and still accepts the snake_case aliases. Unknown fields are rejected on
 * purpose: contributor handles stay out of the generated draft, and a caller that sends
 * `users` should get a clear error instead of a silent drop.
 */
@JsonNaming(PropertyNamingStrategies.LowerCamelCaseStrategy::class)
@JsonIgnoreProperties(ignoreUnknown = false)
data class ReleaseChangelogDraftRequest(
    @param:JsonAlias("version_label") val versionLabel: String? = null,
    val title: String? = null,
    @param:JsonAlias("release_date") val releaseDate: String? = null,
    val sections: List<ReleaseChangelogSection>? = null,
    val notify: Boolean? = null,
)

@JsonIgnoreProperties(ignoreUnknown = false)
data class ReleaseChangelogSection(
    val label: String? = null,
    val items: List<ReleaseChangelogItem>? = null,
)

@JsonIgnoreProperties(ignoreUnknown = false)
data class ReleaseChangelogItem(
    val module: String? = null,
    val text: String? = null,
)
