package com.lhs.share.hub.controller.changelog.request

import com.fasterxml.jackson.annotation.JsonAlias
import com.fasterxml.jackson.annotation.JsonSetter
import com.fasterxml.jackson.annotation.Nulls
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
data class ReleaseChangelogDraftRequest(
    @param:JsonAlias("version_label") val versionLabel: String? = null,
    val title: String? = null,
    @param:JsonAlias("release_date") val releaseDate: String? = null,
    @param:JsonSetter(contentNulls = Nulls.FAIL) val sections: List<ReleaseChangelogSection>? = null,
    val notify: Boolean? = null,
)

data class ReleaseChangelogSection(
    val label: String? = null,
    @param:JsonSetter(contentNulls = Nulls.FAIL) val items: List<ReleaseChangelogItem>? = null,
)

data class ReleaseChangelogItem(
    val module: String? = null,
    val text: String? = null,
)
