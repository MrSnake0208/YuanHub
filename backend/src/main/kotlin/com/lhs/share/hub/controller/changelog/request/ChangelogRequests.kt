package com.lhs.share.hub.controller.changelog.request

import com.fasterxml.jackson.databind.JsonNode
import io.swagger.v3.oas.annotations.media.Schema
import jakarta.validation.constraints.NotBlank
import jakarta.validation.constraints.NotNull
import jakarta.validation.constraints.Size

data class ChangelogCreateRequest(
    @field:NotBlank @field:Size(max = 120) val title: String,
    @field:NotBlank @field:Size(max = 40) val versionLabel: String,
    @field:NotNull val body: JsonNode,
    @field:Schema(format = "date", description = "Beijing calendar date, defaults to today; future dates are not allowed")
    val releaseDate: String? = null,
    @field:Schema(description = "Show in Today reminders; defaults to true")
    val notify: Boolean? = null,
)

data class ChangelogDraftRequest(
    @field:NotBlank @field:Size(max = 120) val title: String,
    @field:NotBlank @field:Size(max = 40) val versionLabel: String,
    @field:NotNull val body: JsonNode,
    @field:NotNull val expectedVersion: Long?,
    @field:Schema(format = "date", description = "Beijing calendar date; omit to keep the current date")
    val releaseDate: String? = null,
    @field:Schema(description = "Show in Today reminders; omit to keep the current setting")
    val notify: Boolean? = null,
)

data class ChangelogVersionRequest(
    @field:NotNull val expectedVersion: Long?,
)

data class ChangelogRejectRequest(
    @field:NotNull val expectedVersion: Long?,
    @field:NotBlank @field:Size(max = 500) val reason: String,
)
