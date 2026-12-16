package com.lhs.share.config.security

/** Match MVC's decoded route pattern, not a client supplied source, Origin or Referer. */
object BetaAccessPolicy {
    private val privateRoots = listOf(
        "/v1/accounts",
        "/v1/year-review",
        "/v1/battle-drafts",
        "/v1/battle-presets",
        "/v1/activity-calendar",
        "/v1/redeem-codes",
        "/v1/recruitment",
        "/v1/achievements",
        "/v1/bonds",
        "/v1/inventory",
        "/v1/operator",
        "/v1/star-state",
        "/v1/star-loadout",
        "/v1/star-loadout-presets",
        "/v1/star/inventory-sync",
        "/v1/star/share",
        "/hub/ledger/plan",
        "/hub/ledger/purchases",
    )

    fun requiresBeta(method: String, path: String): Boolean {
        if (method == "OPTIONS") return false
        if (method == "GET" &&
            path in
            setOf(
                "/v1/inventory/catalog",
                "/v1/operator/catalog",
                "/v1/recruitment/catalog",
                "/v1/achievements/catalog",
                "/v1/redeem-codes",
            )
        ) {
            return false
        }
        if (method == "GET" && Regex("/v1/(operator|star)/share/view/[^/]+").matches(path)) return false
        if (method == "POST" && path in setOf("/v1/operator/share/view", "/v1/star/share/view")) return false
        if ((method == "GET" || method == "HEAD") && path == "/v1/inventory/catalog/icons/{id}/{revision}.png") return false
        if (method == "POST" && path == "/user/open-api/token") return true
        if (method == "PATCH" && path.startsWith("/user/open-api/tokens/") && path.endsWith("/scopes")) return true
        return privateRoots.any { path == it || path.startsWith("$it/") }
    }
}
