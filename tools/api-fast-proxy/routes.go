package main

import (
	"mime"
	"net/http"
	"regexp"
	"strconv"
	"strings"
)

const (
	accelRedirectHeader      = "X-Accel-Redirect"
	accelFallbackTarget      = "@yuanhub_read_origin"
	defaultMaxWriteBodyBytes = 262144
)

// Explicit allowlist of client request headers forwarded to the origin,
// aligned with tools/api-read-canary/pool.mjs.
var forwardedRequestHeaders = []string{
	"Accept",
	"Accept-Encoding",
	"Accept-Language",
	"Access-Control-Request-Headers",
	"Access-Control-Request-Method",
	"Authorization",
	"Cache-Control",
	"Cookie",
	"If-Match",
	"If-Modified-Since",
	"If-None-Match",
	"If-Unmodified-Since",
	"Origin",
	"Pragma",
	"User-Agent",
	"X-Real-Ip",
	"X-Forwarded-For",
	"X-Forwarded-Host",
	"X-Forwarded-Proto",
	"X-Request-Id",
}

// Explicit allowlist of client request headers forwarded for Fast-Once write requests.
var forwardedWriteRequestHeaders = append(append([]string(nil), forwardedRequestHeaders...),
	"Content-Type",
	"Idempotency-Key",
)

// Hop-by-hop headers that must never be forwarded from origin to Nginx.
var hopByHopHeaders = map[string]struct{}{
	"Connection":          {},
	"Keep-Alive":          {},
	"Proxy-Authenticate":  {},
	"Proxy-Authorization": {},
	"Proxy-Connection":    {},
	"Te":                  {},
	"Trailer":             {},
	"Transfer-Encoding":   {},
	"Upgrade":             {},
}

var (
	// Public read-only routes: allowed anonymously (no Authorization/Cookie),
	// and also allowed with a valid single Bearer token when privateReads=true
	// (the proxy has zero response cache and forwards headers verbatim).
	publicReadPaths = []*regexp.Regexp{
		regexp.MustCompile(`^/v1/recruitment/catalog$`),
		regexp.MustCompile(`^/v1/operator/catalog$`),
		regexp.MustCompile(`^/v1/inventory/catalog$`),
		regexp.MustCompile(`^/hub/ledger/catalog$`),
		regexp.MustCompile(`^/v1/changelog$`),
		regexp.MustCompile(`^/v1/level/catalog(?:/[A-Za-z0-9._~%-]{1,128})?$`),
		regexp.MustCompile(`^/v1/beta/status$`),
		regexp.MustCompile(`^/v1/stronghold$`),
	}

	// Authenticated player read-only routes: allowed ONLY when privateReads=true
	// with a valid single Bearer Authorization header.
	// Explicitly excludes: all write methods, /v1/admin/* (except /v1/admin/access/me),
	// /open-api/*, /user/open-api/*, /user/operator-match/*, /user/integration-tokens/*,
	// /v1/notifications/events (SSE), */export, and */attachments/*.
	privateReadPaths = []*regexp.Regexp{
		// Global & sub-account metadata
		regexp.MustCompile(`^/v1/accounts(?:/[A-Za-z0-9_-]{1,128}/daily-zhuyu-preference)?$`),
		regexp.MustCompile(`^/v1/beta/me$`),
		regexp.MustCompile(`^/v1/admin/access/me$`),
		regexp.MustCompile(`^/v1/notifications(?:/unread-count)?$`),
		regexp.MustCompile(`^/user/info$`),

		// Operator roster & planner
		regexp.MustCompile(`^/v1/operator/(?:current|organization|reserve-workspace|annotations|growth-targets|training-workspace|custom-spend-templates|records|scan-reviews|resets)$`),
		regexp.MustCompile(`^/v1/operator/relationships(?:/catalog)?$`),
		regexp.MustCompile(`^/v1/operator/training-plans/[A-Za-z0-9_-]{1,128}/(?:stamina-schedule|daily-tasks)$`),
		regexp.MustCompile(`^/v1/operator/[A-Za-z0-9_-]{1,128}/milestones$`),

		// Star state, loadouts & presets
		regexp.MustCompile(`^/v1/star-state/(?:current|recovery-points|completion-context|plan-inheritance/pending)$`),
		regexp.MustCompile(`^/v1/star-state/completions/[A-Za-z0-9_-]{1,128}$`),
		regexp.MustCompile(`^/v1/star-loadout(?:-presets)?/current$`),

		// Inventory & mailbox reserve
		regexp.MustCompile(`^/v1/inventory/(?:current|records|acquired|acquired-summary|draw-resources|agent-favorites)$`),
		regexp.MustCompile(`^/v1/inventory/mailbox-reserve(?:/(?:history|daily-status))?$`),

		// Recruitment archive
		regexp.MustCompile(`^/v1/recruitment/(?:archive|events|batches|access/me)$`),

		// Activity calendar
		regexp.MustCompile(`^/v1/activity-calendar$`),
		regexp.MustCompile(`^/v1/activity-calendar/subscriptions(?:/(?:summary|[A-Za-z0-9_-]{1,128}))?$`),
		regexp.MustCompile(`^/v1/activity-calendar/private-items(?:/[A-Za-z0-9_-]{1,128})?$`),
		regexp.MustCompile(`^/v1/activity-calendar/suggestions/(?:mine|[A-Za-z0-9_-]{1,128})$`),

		// Achievements & bonds
		regexp.MustCompile(`^/v1/achievements/(?:catalog|archive)$`),
		regexp.MustCompile(`^/v1/achievements/suggestions(?:/(?:options|[A-Za-z0-9_-]{1,128}))?$`),
		regexp.MustCompile(`^/v1/bonds/(?:catalog|archive)$`),

		// Today, ledger plans, battle drafts & feedback center (no attachments)
		regexp.MustCompile(`^/v1/today/preferences/(?:desktop|mobile)$`),
		regexp.MustCompile(`^/hub/ledger/plan(?:/[A-Za-z0-9_-]{1,128})?$`),
		regexp.MustCompile(`^/v1/battle-drafts(?:/[A-Za-z0-9_-]{1,128})?$`),
		regexp.MustCompile(`^/v1/reports(?:/(?:access|[A-Za-z0-9_-]{1,128}))?$`),
	}

	bearerAuthRe        = regexp.MustCompile(`(?i)^Bearer [A-Za-z0-9._~-]+$`)
	sseAcceptRe         = regexp.MustCompile(`(?i)text/event-stream`)
	corsPreflightPathRe = regexp.MustCompile(`^/(?:v1|hub|user)/[A-Za-z0-9._~/%-]{1,256}$`)
	corsOriginRe        = regexp.MustCompile(`^https?://[^\s/]+$`)
	corsReqMethodRe     = regexp.MustCompile(`^(?:GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)$`)

	// Pure-compute POST routes allowed on the Fast-Once write channel.
	pureComputePostPaths = []*regexp.Regexp{
		regexp.MustCompile(`^/v1/operator/panel/(?:preview|current)$`),
		regexp.MustCompile(`^/v1/operator/(?:import|upgrades|resets)/preview$`),
		regexp.MustCompile(`^/v1/operator/(?:upgrades|resets)/[A-Za-z0-9_-]{1,128}/undo-preview$`),
		regexp.MustCompile(`^/v1/(?:achievements|bonds|recruitment)/import/preview$`),
		regexp.MustCompile(`^/v1/star/inventory-sync/preview$`),
		regexp.MustCompile(`^/v1/inventory/reward-annotations/preview$`),
		regexp.MustCompile(`^/hub/ledger/catalog/campaigns/preview$`),
	}

	// Authenticated player JSON write routes allowed on the Fast-Once write channel.
	// Explicitly excludes: /user/login|/register|/refresh|/logout|/password/*,
	// /v1/media/*, /v1/admin/*, /open-api/*, /user/open-api/*, /user/operator-match/*,
	// /user/integration-tokens/*, and /v1/reports/*/attachments/*.
	playerWritePaths = []*regexp.Regexp{
		// Accounts (share management stays on the normal authenticated route)
		regexp.MustCompile(`^/v1/accounts(?:/[A-Za-z0-9_-]{1,128}(?:/daily-zhuyu-preference)?)?$`),

		// Achievements & bonds
		regexp.MustCompile(`^/v1/achievements/(?:records/[A-Za-z0-9_-]{1,128}|batch|import/confirm|suggestions)$`),
		regexp.MustCompile(`^/v1/bonds/(?:records/[A-Za-z0-9_-]{1,128}|batch|battle/records/[A-Za-z0-9_-]{1,128}|battle/batch|import/confirm)$`),

		// Activity calendar
		regexp.MustCompile(`^/v1/activity-calendar/subscriptions/[A-Za-z0-9_-]{1,128}(?:/(?:completion|progress))?$`),
		regexp.MustCompile(`^/v1/activity-calendar/private-items(?:/[A-Za-z0-9_-]{1,128})?$`),
		regexp.MustCompile(`^/v1/activity-calendar/suggestions$`),

		// Inventory & mailbox reserve
		regexp.MustCompile(`^/v1/inventory/(?:draw-resources|agent-favorites/[A-Za-z0-9_-]{1,128}|import|reward-annotations|records/[A-Za-z0-9_-]{1,128}(?:/restore)?|mailbox-reserve(?:/(?:claim|sync))?)$`),

		// Operator roster & training plans
		regexp.MustCompile(`^/v1/operator/(?:import|scan-reviews|annotations/[A-Za-z0-9_-]{1,128}|growth-targets/[A-Za-z0-9_-]{1,128}|upgrades/execute|upgrades/[A-Za-z0-9_-]{1,128}/undo|current/[A-Za-z0-9_-]{1,128}|records/[A-Za-z0-9_-]{1,128}|custom-spend-templates|organization|reserve-workspace|relationships|training-workspace(?:/import-local)?|resets/execute|resets/[A-Za-z0-9_-]{1,128}/undo)$`),
		regexp.MustCompile(`^/v1/operator/training-plans/[A-Za-z0-9_-]{1,128}/(?:daily-tasks(?:/(?:reserve|[A-Za-z0-9_-]{1,128}))?|stamina-schedule|members/[A-Za-z0-9_-]{1,128}/remove)$`),
		regexp.MustCompile(`^/v1/operator/[A-Za-z0-9_-]{1,128}/milestones$`),

		// Recruitment archive
		regexp.MustCompile(`^/v1/recruitment/(?:commands|import/commit)$`),

		// Star state & loadouts
		regexp.MustCompile(`^/v1/star-state/(?:current|rebuild|completions|recovery-points/[A-Za-z0-9_-]{1,128}/restore|plan-inheritance/(?:confirm|discard))$`),
		regexp.MustCompile(`^/v1/star/inventory-sync$`),
		regexp.MustCompile(`^/v1/star-loadout(?:-presets)?/current$`),

		// Today, stronghold, ledger, battle drafts, notifications, reports, beta
		regexp.MustCompile(`^/v1/today/preferences/(?:desktop|mobile)$`),
		regexp.MustCompile(`^/v1/stronghold$`),
		regexp.MustCompile(`^/hub/ledger/plan(?:/[A-Za-z0-9_-]{1,128})?$`),
		regexp.MustCompile(`^/v1/battle-drafts(?:/[A-Za-z0-9_-]{1,128})?$`),
		regexp.MustCompile(`^/v1/notifications/(?:read-all|[A-Za-z0-9_-]{1,128}/read)$`),
		regexp.MustCompile(`^/v1/reports(?:/[A-Za-z0-9_-]{1,128}/(?:messages|status))?$`),
		regexp.MustCompile(`^/v1/beta/(?:join|waitlist)$`),
	}
)

func rawRequestURI(r *http.Request) string {
	if r.RequestURI != "" {
		return r.RequestURI
	}
	if r.URL != nil {
		return r.URL.RequestURI()
	}
	return ""
}

func extractCleanPath(uri string) (string, bool) {
	if uri == "" || uri[0] != '/' {
		return "", false
	}
	path := uri
	if idx := strings.IndexByte(path, '?'); idx >= 0 {
		path = path[:idx]
	}
	if strings.Contains(path, "//") || strings.Contains(path, "..") || strings.ContainsAny(path, "\r\n\\") {
		return "", false
	}
	return path, true
}

func hasNonEmptyHeader(h http.Header, key string) bool {
	for _, v := range h.Values(key) {
		if strings.TrimSpace(v) != "" {
			return true
		}
	}
	return false
}

func hasValidSingleBearer(h http.Header) bool {
	authVals := h.Values("Authorization")
	return len(authVals) == 1 && bearerAuthRe.MatchString(authVals[0])
}

func matchAny(path string, patterns []*regexp.Regexp) bool {
	for _, re := range patterns {
		if re.MatchString(path) {
			return true
		}
	}
	return false
}

// Exclude capability URLs and versioned mutations before both preflight and path sampling.
var sensitiveSharePath = regexp.MustCompile(`^/(?:v1/(?:accounts|operator|star)/share(?:/|$)|v1/accounts/[^/]+/game(?:-check)?$|user/share-revocation(?:/|$))`)

// EligibleRead returns true only for strictly allowlisted, zero-side-effect
// GET requests and standard CORS OPTIONS preflight requests. Everything else
// (including all writes, uploads, SSE, exports, admin APIs, and OpenAPI secret
// reads) must bypass directly to @yuanhub_read_origin.
func EligibleRead(r *http.Request, privateReads bool) bool {
	if r.Method != http.MethodGet && r.Method != http.MethodOptions {
		return false
	}
	if hasNonEmptyHeader(r.Header, "Range") ||
		hasNonEmptyHeader(r.Header, "Upgrade") ||
		len(r.TransferEncoding) > 0 ||
		hasNonEmptyHeader(r.Header, "Transfer-Encoding") {
		return false
	}
	if r.ContentLength != 0 {
		return false
	}
	for _, cl := range r.Header.Values("Content-Length") {
		trimmed := strings.TrimSpace(cl)
		if trimmed != "" && trimmed != "0" {
			return false
		}
	}
	for _, acc := range r.Header.Values("Accept") {
		if sseAcceptRe.MatchString(acc) {
			return false
		}
	}
	connVal := strings.TrimSpace(strings.Join(r.Header.Values("Connection"), ","))
	if connVal != "" && !strings.EqualFold(connVal, "close") && !strings.EqualFold(connVal, "keep-alive") {
		return false
	}

	path, ok := extractCleanPath(rawRequestURI(r))
	if !ok || sensitiveSharePath.MatchString(path) {
		return false
	}

	if r.Method == http.MethodOptions {
		originVals := r.Header.Values("Origin")
		acrmVals := r.Header.Values("Access-Control-Request-Method")
		if len(originVals) != 1 || len(acrmVals) != 1 {
			return false
		}
		if !corsOriginRe.MatchString(strings.TrimSpace(originVals[0])) ||
			!corsReqMethodRe.MatchString(strings.TrimSpace(acrmVals[0])) {
			return false
		}
		return corsPreflightPathRe.MatchString(path)
	}

	if matchAny(path, publicReadPaths) {
		if !hasNonEmptyHeader(r.Header, "Authorization") && !hasNonEmptyHeader(r.Header, "Cookie") {
			return true
		}
		return privateReads && hasValidSingleBearer(r.Header)
	}

	if !privateReads || !hasValidSingleBearer(r.Header) {
		return false
	}
	return matchAny(path, privateReadPaths)
}

func isWriteMethod(method string) bool {
	switch method {
	case http.MethodPost, http.MethodPut, http.MethodPatch, http.MethodDelete:
		return true
	default:
		return false
	}
}

// EligibleWrite returns true only for strictly allowlisted, single-shot
// authenticated player JSON (or empty-body) write requests and pure-compute
// POST preview/panel calls within maxBody.
func EligibleWrite(r *http.Request, fastWrites bool, maxBody int64) bool {
	if !fastWrites || !isWriteMethod(r.Method) {
		return false
	}
	if maxBody < 0 {
		return false
	}
	if hasNonEmptyHeader(r.Header, "Range") ||
		hasNonEmptyHeader(r.Header, "Upgrade") ||
		len(r.TransferEncoding) > 0 ||
		hasNonEmptyHeader(r.Header, "Transfer-Encoding") {
		return false
	}
	for _, acc := range r.Header.Values("Accept") {
		if sseAcceptRe.MatchString(acc) {
			return false
		}
	}
	connVal := strings.TrimSpace(strings.Join(r.Header.Values("Connection"), ","))
	if connVal != "" && !strings.EqualFold(connVal, "close") && !strings.EqualFold(connVal, "keep-alive") {
		return false
	}

	if r.ContentLength < 0 || r.ContentLength > maxBody {
		return false
	}
	clVals := r.Header.Values("Content-Length")
	if len(clVals) == 0 {
		if r.ContentLength != 0 {
			return false
		}
	} else {
		if len(clVals) != 1 {
			return false
		}
		parsedCL, err := strconv.ParseInt(strings.TrimSpace(clVals[0]), 10, 64)
		if err != nil || parsedCL < 0 || parsedCL != r.ContentLength {
			return false
		}
	}

	ctVals := r.Header.Values("Content-Type")
	if len(ctVals) > 1 {
		return false
	}
	if len(ctVals) == 0 || strings.TrimSpace(ctVals[0]) == "" {
		if r.ContentLength != 0 {
			return false
		}
	} else {
		mediaType, _, err := mime.ParseMediaType(ctVals[0])
		if err != nil || mediaType != "application/json" {
			return false
		}
	}

	if !hasValidSingleBearer(r.Header) {
		return false
	}

	path, ok := extractCleanPath(rawRequestURI(r))
	if !ok || sensitiveSharePath.MatchString(path) {
		return false
	}

	if r.Method == http.MethodPost && matchAny(path, pureComputePostPaths) {
		return true
	}
	return matchAny(path, playerWritePaths)
}
