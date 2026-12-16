package main

import (
	"bytes"
	"compress/gzip"
	"context"
	"crypto/x509"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

func newTestOrigin(t *testing.T, h http.Handler) (*httptest.Server, *x509.CertPool) {
	t.Helper()
	srv := httptest.NewUnstartedServer(h)
	srv.EnableHTTP2 = true
	srv.StartTLS()
	t.Cleanup(srv.Close)

	roots := x509.NewCertPool()
	roots.AddCert(srv.Certificate())
	return srv, roots
}

func newTestPoolConfig(srv *httptest.Server, roots *x509.CertPool) PoolConfig {
	return PoolConfig{
		OriginAddr:            srv.Listener.Addr().String(),
		OriginHost:            "example.com",
		ProbePath:             "/version",
		PoolSize:              1,
		MaxStreamsPerConn:     6,
		ProbeInterval:         5 * time.Millisecond,
		MaxProbesPerMin:       60,
		ProbeConnectTimeout:   1 * time.Second,
		ProbeMaxLatency:       100 * time.Millisecond,
		BreakerThreshold:      3,
		BreakerCooldown:       120 * time.Millisecond,
		BreakerRepeatCooldown: 250 * time.Millisecond,
		SlotMinTTL:            5 * time.Minute,
		SlotJitterTTL:         0,
		MaintInterval:         1 * time.Hour,
		KeepaliveIdle:         1 * time.Hour,
		MaxConsecFailures:     2,
		RootCAs:               roots,
	}
}

func newRawHTTPClient() *http.Client {
	return &http.Client{
		Transport: &http.Transport{
			DisableCompression: true,
		},
		Timeout: 5 * time.Second,
	}
}

func TestSlotSingleDialGuarantee(t *testing.T) {
	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte("ok"))
	}))

	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()

	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("expected initial probe to succeed")
	}

	slot, st := pool.Acquire(0)
	if st != AcquireOK || slot == nil {
		t.Fatalf("expected AcquireOK, got status=%v", st)
	}
	if slot.dialCount.Load() != 1 {
		t.Fatalf("expected dialCount=1 after 2-step probe, got %d", slot.dialCount.Load())
	}
	if slot.protoMajor != 2 || slot.maxStreams != 6 {
		t.Fatalf("expected HTTP/2 with maxStreams=6, got proto=%s maxStreams=%d", slot.proto, slot.maxStreams)
	}

	req1, _ := http.NewRequest(http.MethodGet, "https://example.com/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2", nil)
	req1.Host = "example.com"
	resp1, err := slot.transport.RoundTrip(req1)
	if err != nil {
		t.Fatalf("unexpected error on live slot: %v", err)
	}
	drainAndClose(resp1.Body)
	if slot.dialCount.Load() != 1 {
		t.Fatalf("expected dialCount to stay 1 after reused request, got %d", slot.dialCount.Load())
	}
	pool.Release(slot, ReleaseOK, false)

	// Sever the origin connection completely; subsequent requests MUST NEVER redial.
	origin.CloseClientConnections()
	origin.Close()

	slot2, st2 := pool.Acquire(0)
	if st2 != AcquireOK || slot2 != slot {
		t.Fatalf("expected to re-acquire same slot before disconnect is observed, got %v", st2)
	}

	var lastErr error
	for i := 0; i < 2; i++ {
		req, _ := http.NewRequest(http.MethodGet, "https://example.com/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2", nil)
		req.Host = "example.com"
		resp, rtErr := slot2.transport.RoundTrip(req)
		if resp != nil {
			drainAndClose(resp.Body)
		}
		lastErr = rtErr
		if errors.Is(rtErr, errSlotClosed) {
			break
		}
	}
	if !errors.Is(lastErr, errSlotClosed) {
		t.Fatalf("expected errSlotClosed when transport attempts redial, got %v", lastErr)
	}
	if slot2.dialCount.Load() != 1 {
		t.Fatalf("slot must never dial more than once, got dialCount=%d", slot2.dialCount.Load())
	}
	if !slot2.dead.Load() {
		t.Fatal("expected slot to be marked dead after redial attempt")
	}

	pool.Release(slot2, ReleaseFailure, errors.Is(lastErr, errSlotClosed))
	if snap := pool.Snapshot(); snap.Ready != 0 {
		t.Fatalf("expected dead slot to drain and be removed, ready=%d", snap.Ready)
	}
}

func TestPoolProbeRTTScreening(t *testing.T) {
	var slowMode atomic.Bool
	slowMode.Store(true)
	var versionCalls atomic.Int32

	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			n := versionCalls.Add(1)
			if slowMode.Load() && n%2 == 0 {
				time.Sleep(90 * time.Millisecond)
			}
			w.WriteHeader(http.StatusOK)
			_, _ = w.Write([]byte(`{"version":"1"}`))
			return
		}
		w.WriteHeader(http.StatusNotFound)
	}))

	cfg := newTestPoolConfig(origin, roots)
	cfg.ProbeMaxLatency = 40 * time.Millisecond
	pool := NewPool(cfg)
	defer pool.Close()

	if pool.ProbeOnce(context.Background()) {
		t.Fatal("expected slow candidate probe to be rejected")
	}
	if snap := pool.Snapshot(); snap.Ready != 0 || snap.ProbesRejected != 1 {
		t.Fatalf("expected ready=0 rejected=1, got ready=%d rejected=%d", snap.Ready, snap.ProbesRejected)
	}

	time.Sleep(10 * time.Millisecond)
	slowMode.Store(false)

	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("expected fast candidate probe to succeed")
	}
	snap := pool.Snapshot()
	if snap.Ready != 1 || len(snap.Slots) != 1 {
		t.Fatalf("expected 1 ready slot, got ready=%d slots=%d", snap.Ready, len(snap.Slots))
	}
	if snap.Slots[0].Proto != "HTTP/2.0" || snap.Slots[0].MaxStreams != 6 {
		t.Fatalf("unexpected slot metadata: %+v", snap.Slots[0])
	}
}

func TestProxyHeaderTimeoutFallback(t *testing.T) {
	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		select {
		case <-r.Context().Done():
			return
		case <-time.After(220 * time.Millisecond):
			w.WriteHeader(http.StatusOK)
			_, _ = w.Write([]byte("too-late"))
		}
	}))

	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe failed")
	}

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost:      "example.com",
		HeaderTimeout:   60 * time.Millisecond,
		BodyIdleTimeout: 500 * time.Millisecond,
	})
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	resp, err := newRawHTTPClient().Get(proxySrv.URL + "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2")
	if err != nil {
		t.Fatalf("proxy request failed: %v", err)
	}
	defer resp.Body.Close()

	if resp.StatusCode != http.StatusOK {
		t.Fatalf("expected 200 for X-Accel-Redirect fallback, got %d", resp.StatusCode)
	}
	if got := resp.Header.Get(accelRedirectHeader); got != accelFallbackTarget {
		t.Fatalf("expected %s=%s, got %q", accelRedirectHeader, accelFallbackTarget, got)
	}
	if proxy.counters.headerTimeouts.Load() != 1 || proxy.counters.errFallback.Load() != 1 {
		t.Fatalf("expected headerTimeouts=1 errFallback=1, got %d/%d",
			proxy.counters.headerTimeouts.Load(), proxy.counters.errFallback.Load())
	}

	// Ensure abandoned goroutine releases slot cleanly with no leak.
	deadline := time.Now().Add(300 * time.Millisecond)
	for time.Now().Before(deadline) {
		if pool.Snapshot().InFlight == 0 {
			return
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Fatalf("expected slot inFlight to return to 0, got %d", pool.Snapshot().InFlight)
}

func TestProxyFastHeaderSlowBodyStreaming(t *testing.T) {
	var stallBody atomic.Bool
	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		flusher, _ := w.(http.Flusher)
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusOK)
		if flusher != nil {
			flusher.Flush()
		}

		if stallBody.Load() {
			_, _ = w.Write([]byte("partial-"))
			if flusher != nil {
				flusher.Flush()
			}
			select {
			case <-r.Context().Done():
				return
			case <-time.After(350 * time.Millisecond):
				_, _ = w.Write([]byte("never"))
			}
			return
		}

		chunks := []string{"chunk1-", "chunk2-", "chunk3-", "chunk4"}
		for i, c := range chunks {
			if i > 0 {
				time.Sleep(45 * time.Millisecond)
			}
			_, _ = w.Write([]byte(c))
			if flusher != nil {
				flusher.Flush()
			}
		}
	}))

	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe failed")
	}

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost:      "example.com",
		HeaderTimeout:   70 * time.Millisecond,
		BodyIdleTimeout: 160 * time.Millisecond,
	})
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	// Part 1: headers arrive immediately, body streams for ~135ms (> 70ms HeaderTimeout).
	// Must complete without being killed by HeaderTimeout.
	resp, err := newRawHTTPClient().Get(proxySrv.URL + "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2")
	if err != nil {
		t.Fatalf("streaming request failed: %v", err)
	}
	body, readErr := io.ReadAll(resp.Body)
	resp.Body.Close()
	if readErr != nil {
		t.Fatalf("failed reading streamed body: %v", readErr)
	}
	if resp.Header.Get(accelRedirectHeader) != "" {
		t.Fatalf("unexpected fallback header: %q", resp.Header.Get(accelRedirectHeader))
	}
	if string(body) != "chunk1-chunk2-chunk3-chunk4" {
		t.Fatalf("unexpected streamed body: %q", string(body))
	}
	if proxy.counters.fast.Load() != 1 {
		t.Fatalf("expected fast=1, got %d", proxy.counters.fast.Load())
	}

	// Part 2: body stalls longer than BodyIdleTimeout -> watchdog aborts stream.
	stallBody.Store(true)
	resp2, err := newRawHTTPClient().Get(proxySrv.URL + "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2")
	if err == nil {
		body2, readErr2 := io.ReadAll(resp2.Body)
		resp2.Body.Close()
		if readErr2 == nil && strings.Contains(string(body2), "never") {
			t.Fatalf("expected stalled body to be aborted before completion, got %q", string(body2))
		}
	}

	deadline := time.Now().Add(400 * time.Millisecond)
	for time.Now().Before(deadline) {
		if proxy.counters.bodyIdleTimeouts.Load() == 1 && pool.Snapshot().InFlight == 0 {
			return
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Fatalf("expected bodyIdleTimeouts=1 and inFlight=0, got timeouts=%d inFlight=%d",
		proxy.counters.bodyIdleTimeouts.Load(), pool.Snapshot().InFlight)
}

func TestProxyNonAllowlistedAndWriteBypass(t *testing.T) {
	var originHits atomic.Int32
	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		originHits.Add(1)
		w.WriteHeader(http.StatusOK)
	}))

	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe failed")
	}

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost:   "example.com",
		PrivateReads: false,
	})
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()
	client := newRawHTTPClient()

	cases := []struct {
		name    string
		method  string
		path    string
		headers map[string]string
	}{
		{
			name:   "POST write request",
			method: http.MethodPost,
			path:   "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2",
		},
		{
			name:   "non-allowlisted GET (admin queue)",
			method: http.MethodGet,
			path:   "/v1/admin/feedback/queue",
		},
		{
			name:    "SSE notifications stream rejected",
			method:  http.MethodGet,
			path:    "/v1/notifications/events",
			headers: map[string]string{"Authorization": "Bearer abc123"},
		},
		{
			name:    "attachment download rejected",
			method:  http.MethodGet,
			path:    "/v1/reports/rpt_1/attachments/med_1",
			headers: map[string]string{"Authorization": "Bearer abc123"},
		},
		{
			name:    "export endpoint rejected",
			method:  http.MethodGet,
			path:    "/v1/operator/export?account_id=acc_1",
			headers: map[string]string{"Authorization": "Bearer abc123"},
		},
		{
			name:    "GET with Range",
			method:  http.MethodGet,
			path:    "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2",
			headers: map[string]string{"Range": "bytes=0-10"},
		},
		{
			name:    "GET with SSE Accept",
			method:  http.MethodGet,
			path:    "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2",
			headers: map[string]string{"Accept": "text/event-stream"},
		},
		{
			name:    "anonymous catalog with Authorization when privateReads=false",
			method:  http.MethodGet,
			path:    "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2",
			headers: map[string]string{"Authorization": "Bearer abc123"},
		},
		{
			name:    "anonymous catalog with Cookie",
			method:  http.MethodGet,
			path:    "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2",
			headers: map[string]string{"Cookie": "sid=xyz"},
		},
		{
			name:    "private read while disabled",
			method:  http.MethodGet,
			path:    "/v1/operator/organization?account_id=acc_1",
			headers: map[string]string{"Authorization": "Bearer abc123"},
		},
	}

	for _, tc := range cases {
		req, _ := http.NewRequest(tc.method, proxySrv.URL+tc.path, nil)
		for k, v := range tc.headers {
			req.Header.Set(k, v)
		}
		resp, err := client.Do(req)
		if err != nil {
			t.Fatalf("%s: request error: %v", tc.name, err)
		}
		resp.Body.Close()
		if got := resp.Header.Get(accelRedirectHeader); got != accelFallbackTarget {
			t.Fatalf("%s: expected fallback %q, got %q", tc.name, accelFallbackTarget, got)
		}
	}

	if originHits.Load() != 0 {
		t.Fatalf("expected 0 origin hits for bypassed requests, got %d", originHits.Load())
	}

	// Direct unit checks for framing headers that Go's http.Client normalizes.
	for _, tc := range []struct {
		name string
		mod  func(r *http.Request)
	}{
		{"Upgrade header", func(r *http.Request) { r.Header.Set("Upgrade", "websocket") }},
		{"Transfer-Encoding header", func(r *http.Request) { r.Header.Set("Transfer-Encoding", "chunked") }},
		{"Non-zero Content-Length", func(r *http.Request) { r.ContentLength = 12; r.Header.Set("Content-Length", "12") }},
		{"Disallowed Connection token", func(r *http.Request) { r.Header.Set("Connection", "keep-alive, upgrade") }},
	} {
		req := httptest.NewRequest(http.MethodGet, "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2", nil)
		tc.mod(req)
		if EligibleRead(req, true) {
			t.Fatalf("%s: expected EligibleRead=false", tc.name)
		}
	}
}

func TestShareRoutesRemainOnOrigin(t *testing.T) {
	for _, path := range []string{
		"/v1/operator/share/view/abc123", "/v1/star/share/view/xyz789", "/v1/operator/share/view", "/v1/star/share/view",
		"/v1/operator/share", "/v1/operator/share/regenerate", "/v1/accounts/share", "/v1/accounts/share/regenerate",
		"/v1/accounts/share/v2", "/v1/accounts/share/v2/confirm-view", "/v1/accounts/acc_a/game",
		"/v1/accounts/acc_a/game-check", "/user/share-revocation/confirm",
	} {
		for _, method := range []string{"GET", "POST", "PATCH", "PUT", "DELETE", "OPTIONS"} {
			r := httptest.NewRequest(method, path, nil)
			if method == "OPTIONS" {
				r.Header.Set("Origin", "https://example.com")
				r.Header.Set("Access-Control-Request-Method", "POST")
			}
			for _, auth := range []string{"", "Bearer test"} {
				if auth != "" {
					r.Header.Set("Authorization", auth)
				}
				if EligibleRead(r, true) || EligibleWrite(r, true, defaultMaxWriteBodyBytes) {
					t.Fatalf("share request went through the fast path: %s %s", method, path)
				}
			}
		}
	}
}

func TestRoutesPrivateReadsAllowlist(t *testing.T) {
	validPublicPaths := []string{
		"/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2",
		"/v1/operator/catalog",
		"/v1/inventory/catalog",
		"/hub/ledger/catalog",
		"/v1/changelog",
		"/v1/level/catalog",
		"/v1/level/catalog/main-1-1",
		"/v1/beta/status",
		"/v1/stronghold",
	}
	for _, path := range validPublicPaths {
		anonReq := httptest.NewRequest(http.MethodGet, path, nil)
		if !EligibleRead(anonReq, false) {
			t.Fatalf("public path %s must be allowed anonymously", path)
		}
		authedReq := httptest.NewRequest(http.MethodGet, path, nil)
		authedReq.Header.Set("Authorization", "Bearer tok_123.abc~-")
		if EligibleRead(authedReq, false) {
			t.Fatalf("public path %s with Bearer must wait for privateReads=true", path)
		}
		if !EligibleRead(authedReq, true) {
			t.Fatalf("public path %s with Bearer must be allowed when privateReads=true", path)
		}
	}

	validPrivatePaths := []string{
		"/v1/accounts",
		"/v1/accounts/acc_01-A/daily-zhuyu-preference",
		"/v1/beta/me",
		"/v1/admin/access/me",
		"/v1/notifications",
		"/v1/notifications/unread-count",
		"/user/info",
		"/v1/operator/current?account_id=acc_01-A",
		"/v1/operator/organization?account_id=acc_01-A",
		"/v1/operator/reserve-workspace?account_id=acc_01-A",
		"/v1/operator/training-workspace?account_id=acc_01-A",
		"/v1/operator/training-plans/plan_1/daily-tasks",
		"/v1/operator/char_01/milestones",
		"/v1/star-state/current?account_id=acc_01-A",
		"/v1/star-loadout/current?account_id=acc_01-A",
		"/v1/star-loadout-presets/current",
		"/v1/star-state/completion-context?account_id=acc_01-A",
		"/v1/star-state/plan-inheritance/pending?account_id=acc_01-A",
		"/v1/recruitment/archive?account_id=acc_01-A",
		"/v1/recruitment/events?account_id=acc_01-A",
		"/v1/recruitment/batches?account_id=acc_01-A",
		"/v1/recruitment/access/me",
		"/v1/inventory/current?account_id=acc_01-A",
		"/v1/inventory/current?account_id=acc_01-A&entity_type=item",
		"/v1/inventory/records?account_id=acc_01-A",
		"/v1/inventory/draw-resources?account_id=acc_01-A",
		"/v1/inventory/mailbox-reserve/daily-status?account_id=acc_01-A",
		"/v1/achievements/catalog?game=%E5%A6%82%E9%B8%A2",
		"/v1/achievements/archive?account_id=acc_01-A",
		"/v1/bonds/catalog?game=%E4%BB%A3%E5%8F%B7%E9%B8%A2",
		"/v1/bonds/archive?account_id=acc_01-A",
		"/v1/activity-calendar?from=2026-01-01&to=2026-01-31",
		"/v1/activity-calendar/subscriptions/summary",
		"/v1/activity-calendar/private-items",
		"/v1/today/preferences/desktop",
		"/v1/today/preferences/mobile",
		"/hub/ledger/plan",
		"/hub/ledger/plan/plan_123",
		"/v1/battle-drafts",
		"/v1/battle-drafts/draft_1",
		"/v1/reports",
		"/v1/reports/rpt_1",
		"/v1/reports/access",
	}

	excludedPrivatePaths := []string{
		"/v1/notifications/events",
		"/v1/reports/rpt_1/attachments/med_1",
		"/v1/operator/export?account_id=acc_01-A",
		"/v1/inventory/export?account_id=acc_01-A",
		"/v1/recruitment/export?account_id=acc_01-A",
		"/v1/admin/beta",
		"/v1/admin/audit-logs",
		"/open-api/operator/current",
		"/user/open-api/tokens/tok_1/secret",
		"/v1/operator/../admin/beta",
	}
	for _, path := range excludedPrivatePaths {
		req := httptest.NewRequest(http.MethodGet, path, nil)
		req.Header.Set("Authorization", "Bearer tok_123.abc~-")
		if EligibleRead(req, true) {
			t.Fatalf("excluded path %s must never be eligible", path)
		}
	}

	for _, path := range validPrivatePaths {
		req := httptest.NewRequest(http.MethodGet, path, nil)
		req.Header.Set("Authorization", "Bearer tok_123.abc~-")
		if EligibleRead(req, false) {
			t.Fatalf("path %s must be rejected when privateReads=false", path)
		}
		if !EligibleRead(req, true) {
			t.Fatalf("path %s must be allowed when privateReads=true with Bearer", path)
		}

		// Invalid or duplicate Authorization must be rejected.
		reqBad := httptest.NewRequest(http.MethodGet, path, nil)
		reqBad.Header.Set("Authorization", "Basic dXNlcjpwYXNz")
		if EligibleRead(reqBad, true) {
			t.Fatalf("path %s must reject Basic auth", path)
		}
		reqDup := httptest.NewRequest(http.MethodGet, path, nil)
		reqDup.Header.Add("Authorization", "Bearer tok1")
		reqDup.Header.Add("Authorization", "Bearer tok2")
		if EligibleRead(reqDup, true) {
			t.Fatalf("path %s must reject duplicate Authorization headers", path)
		}
	}

	// End-to-end forwarding check: allowlisted headers forwarded, non-allowlisted stripped.
	var gotHost, gotAuth, gotCookie, gotForbidden string
	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		gotHost = r.Host
		gotAuth = r.Header.Get("Authorization")
		gotCookie = r.Header.Get("Cookie")
		gotForbidden = r.Header.Get("X-Unlisted-Header")
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte(`{"ok":true}`))
	}))

	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe failed")
	}

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost:   "example.com",
		PrivateReads: true,
	})
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	req, _ := http.NewRequest(http.MethodGet, proxySrv.URL+"/v1/today/preferences/desktop", nil)
	req.Header.Set("Authorization", "Bearer private-jwt.123")
	req.Header.Set("Cookie", "theme=dark")
	req.Header.Set("X-Unlisted-Header", "should-not-forward")

	resp, err := newRawHTTPClient().Do(req)
	if err != nil {
		t.Fatalf("request error: %v", err)
	}
	defer resp.Body.Close()

	if resp.StatusCode != http.StatusOK || resp.Header.Get(accelRedirectHeader) != "" {
		t.Fatalf("expected direct fast response, status=%d accel=%q", resp.StatusCode, resp.Header.Get(accelRedirectHeader))
	}
	if gotHost != "example.com" || gotAuth != "Bearer private-jwt.123" || gotCookie != "theme=dark" || gotForbidden != "" {
		t.Fatalf("unexpected forwarded headers: host=%q auth=%q cookie=%q forbidden=%q",
			gotHost, gotAuth, gotCookie, gotForbidden)
	}
}

func TestPoolBreakerCooldown(t *testing.T) {
	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusServiceUnavailable)
	}))

	cfg := newTestPoolConfig(origin, roots)
	cfg.BreakerThreshold = 3
	cfg.BreakerCooldown = 120 * time.Millisecond
	cfg.BreakerRepeatCooldown = 250 * time.Millisecond
	cfg.ProbeInterval = 5 * time.Millisecond

	pool := NewPool(cfg)
	defer pool.Close()

	for i := 0; i < 3; i++ {
		if i > 0 {
			time.Sleep(10 * time.Millisecond)
		}
		if pool.ProbeOnce(context.Background()) {
			t.Fatal("expected probe failure")
		}
	}

	snap := pool.Snapshot()
	if !snap.Breaker.InCooldown || !snap.Breaker.Tripped || snap.Breaker.Trips != 1 {
		t.Fatalf("expected breaker in cooldown after 3 fails: %+v", snap.Breaker)
	}
	if snap.ProbesAttempted != 3 {
		t.Fatalf("expected 3 attempts, got %d", snap.ProbesAttempted)
	}

	// Probe during cooldown must be skipped without hitting origin.
	time.Sleep(10 * time.Millisecond)
	if pool.ProbeOnce(context.Background()) {
		t.Fatal("expected probe to be skipped during cooldown")
	}
	if pool.Snapshot().ProbesAttempted != 3 {
		t.Fatalf("expected probe attempts to remain 3 during cooldown, got %d", pool.Snapshot().ProbesAttempted)
	}

	// Empty pool during cooldown must immediately bypass with zero wait.
	proxy := NewProxy(pool, ProxyConfig{OriginHost: "example.com"})
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	start := time.Now()
	resp, err := newRawHTTPClient().Get(proxySrv.URL + "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2")
	if err != nil {
		t.Fatalf("request failed: %v", err)
	}
	resp.Body.Close()
	if got := resp.Header.Get(accelRedirectHeader); got != accelFallbackTarget {
		t.Fatalf("expected immediate fallback, got %q", got)
	}
	if time.Since(start) > 100*time.Millisecond {
		t.Fatalf("expected zero-wait fallback on empty pool, took %v", time.Since(start))
	}

	// After initial cooldown expires, another failed probe must trigger the longer repeat cooldown.
	time.Sleep(135 * time.Millisecond)
	if pool.ProbeOnce(context.Background()) {
		t.Fatal("expected post-cooldown probe to fail")
	}
	snap2 := pool.Snapshot()
	if !snap2.Breaker.InCooldown || snap2.Breaker.Trips != 2 || snap2.Breaker.CooldownRemainingMs < 150 {
		t.Fatalf("expected repeat cooldown ~250ms and trips=2, got %+v", snap2.Breaker)
	}
}

func TestProxyHedgeWinnerAndLoserCancel(t *testing.T) {
	var catalogCalls atomic.Int32
	var primaryCanceled atomic.Bool

	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		n := catalogCalls.Add(1)
		if n == 1 {
			// Primary request stalls until cancelled by hedge winner.
			select {
			case <-r.Context().Done():
				primaryCanceled.Store(true)
				return
			case <-time.After(400 * time.Millisecond):
				w.WriteHeader(http.StatusOK)
				_, _ = w.Write([]byte("slow-primary"))
				return
			}
		}
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte("fast-hedge"))
	}))

	cfg := newTestPoolConfig(origin, roots)
	cfg.PoolSize = 2
	pool := NewPool(cfg)
	defer pool.Close()

	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe 1 failed")
	}
	time.Sleep(10 * time.Millisecond)
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe 2 failed")
	}
	if snap := pool.Snapshot(); snap.Ready != 2 {
		t.Fatalf("expected 2 ready slots for hedging, got %d", snap.Ready)
	}

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost:         "example.com",
		HeaderTimeout:      200 * time.Millisecond,
		BodyIdleTimeout:    500 * time.Millisecond,
		HedgeEnabled:       true,
		HedgeDelay:         40 * time.Millisecond,
		HedgeHeaderTimeout: 300 * time.Millisecond,
		HedgeMaxRatio:      1.0,
	})
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	resp, err := newRawHTTPClient().Get(proxySrv.URL + "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2")
	if err != nil {
		t.Fatalf("hedged request failed: %v", err)
	}
	body, _ := io.ReadAll(resp.Body)
	resp.Body.Close()

	if resp.StatusCode != http.StatusOK || string(body) != "fast-hedge" {
		t.Fatalf("expected fast-hedge winner, status=%d body=%q", resp.StatusCode, string(body))
	}
	if proxy.counters.hedgesTriggered.Load() != 1 || proxy.counters.hedgesWon.Load() != 1 {
		t.Fatalf("expected hedgesTriggered=1 hedgesWon=1, got %d/%d",
			proxy.counters.hedgesTriggered.Load(), proxy.counters.hedgesWon.Load())
	}

	deadline := time.Now().Add(300 * time.Millisecond)
	for time.Now().Before(deadline) {
		if primaryCanceled.Load() && pool.Snapshot().InFlight == 0 {
			return
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Fatalf("expected loser primary to be canceled and inFlight=0, canceled=%v inFlight=%d",
		primaryCanceled.Load(), pool.Snapshot().InFlight)
}

func TestHedgeTokenBucketRatio(t *testing.T) {
	b := newHedgeTokenBucket(0.10)
	consumed := 0
	for i := 0; i < 25; i++ {
		b.Deposit()
		if b.TryConsume() {
			consumed++
		}
	}
	if consumed != 2 {
		t.Fatalf("expected exactly 2 hedges over 25 requests at 10%% ratio, got %d", consumed)
	}
}

func TestProxyGzipPassthroughAndBlockUpstreamAccelRedirect(t *testing.T) {
	var gzBuf bytes.Buffer
	gw := gzip.NewWriter(&gzBuf)
	_, _ = gw.Write([]byte(`{"items":["a","b","c"],"version":42}`))
	_ = gw.Close()
	rawGzip := gzBuf.Bytes()

	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		w.Header().Set("Content-Encoding", "gzip")
		w.Header().Set("ETag", `"cat-v42"`)
		w.Header().Set("Cache-Control", "public, max-age=60")
		w.Header().Set("X-Accel-Redirect", "/internal/should-never-pass")
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write(rawGzip)
	}))

	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe failed")
	}

	proxy := NewProxy(pool, ProxyConfig{OriginHost: "example.com"})
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	req, _ := http.NewRequest(http.MethodGet, proxySrv.URL+"/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2&_rev=a1-b2", nil)
	req.Header.Set("Accept-Encoding", "gzip")
	resp, err := newRawHTTPClient().Do(req)
	if err != nil {
		t.Fatalf("request failed: %v", err)
	}
	body, _ := io.ReadAll(resp.Body)
	resp.Body.Close()

	if resp.StatusCode != http.StatusOK {
		t.Fatalf("expected 200, got %d", resp.StatusCode)
	}
	if resp.Header.Get("Content-Encoding") != "gzip" {
		t.Fatalf("expected Content-Encoding: gzip, got %q", resp.Header.Get("Content-Encoding"))
	}
	if resp.Header.Get("ETag") != `"cat-v42"` {
		t.Fatalf("expected ETag preserved, got %q", resp.Header.Get("ETag"))
	}
	if resp.Header.Get("X-Accel-Redirect") != "" {
		t.Fatalf("upstream X-Accel-Redirect must be stripped, got %q", resp.Header.Get("X-Accel-Redirect"))
	}
	if !bytes.Equal(body, rawGzip) {
		t.Fatalf("expected raw gzip bytes preserved verbatim (len=%d), got len=%d", len(rawGzip), len(body))
	}
	if proxy.counters.upstreamAccelBlocked.Load() != 1 {
		t.Fatalf("expected upstreamAccelBlocked=1, got %d", proxy.counters.upstreamAccelBlocked.Load())
	}

	// Verify /health JSON endpoint.
	hResp, err := newRawHTTPClient().Get(proxySrv.URL + "/health")
	if err != nil {
		t.Fatalf("/health request failed: %v", err)
	}
	defer hResp.Body.Close()
	if hResp.StatusCode != http.StatusOK {
		t.Fatalf("expected /health 200 when ready=1, got %d", hResp.StatusCode)
	}
	var health healthResponse
	if err := json.NewDecoder(hResp.Body).Decode(&health); err != nil {
		t.Fatalf("failed decoding /health json: %v", err)
	}
	if health.Ready != 1 || health.Counters.Fast != 1 || health.Counters.UpstreamAccelBlocked != 1 {
		t.Fatalf("unexpected /health payload: %+v", health)
	}
}

func TestProxyHTTP1MaxStreamsAndHopByHopStripping(t *testing.T) {
	srv := httptest.NewUnstartedServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		w.Header().Set("Connection", "X-Custom-Hop")
		w.Header().Set("X-Custom-Hop", "drop-me")
		w.Header().Set("X-Keep-Me", "preserved")
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte(`{"proto":"h1"}`))
	}))
	srv.EnableHTTP2 = false
	srv.StartTLS()
	defer srv.Close()

	roots := x509.NewCertPool()
	roots.AddCert(srv.Certificate())

	pool := NewPool(newTestPoolConfig(srv, roots))
	defer pool.Close()
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("HTTP/1.1 TLS probe failed")
	}

	snap := pool.Snapshot()
	if snap.Ready != 1 || snap.Slots[0].MaxStreams != 1 {
		t.Fatalf("expected HTTP/1.1 slot with maxStreams=1, got %+v", snap.Slots)
	}

	proxy := NewProxy(pool, ProxyConfig{OriginHost: "example.com"})
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	resp, err := newRawHTTPClient().Get(proxySrv.URL + "/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2")
	if err != nil {
		t.Fatalf("request failed: %v", err)
	}
	defer resp.Body.Close()

	if resp.StatusCode != http.StatusOK {
		t.Fatalf("expected 200, got %d", resp.StatusCode)
	}
	if resp.Header.Get("X-Custom-Hop") != "" {
		t.Fatalf("expected hop-by-hop X-Custom-Hop stripped, got %q", resp.Header.Get("X-Custom-Hop"))
	}
	if resp.Header.Get("X-Keep-Me") != "preserved" {
		t.Fatalf("expected X-Keep-Me preserved, got %q", resp.Header.Get("X-Keep-Me"))
	}
}

func TestProxyFastWriteHappyPathAndBodyPreserved(t *testing.T) {
	type capturedReq struct {
		method      string
		path        string
		contentType string
		contentLen  int64
		idemKey     string
		auth        string
		forbidden   string
		body        string
	}
	var mu sync.Mutex
	var last capturedReq

	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		raw, _ := io.ReadAll(r.Body)
		mu.Lock()
		last = capturedReq{
			method:      r.Method,
			path:        r.URL.RequestURI(),
			contentType: r.Header.Get("Content-Type"),
			contentLen:  r.ContentLength,
			idemKey:     r.Header.Get("Idempotency-Key"),
			auth:        r.Header.Get("Authorization"),
			forbidden:   r.Header.Get("X-Unlisted-Write-Header"),
			body:        string(raw),
		}
		mu.Unlock()
		w.Header().Set("Content-Type", "application/json")
		w.Header().Set("X-Trace-Write", "ok")
		w.Header().Set("X-Accel-Redirect", "/internal/blocked")
		w.WriteHeader(http.StatusCreated)
		_, _ = w.Write([]byte(`{"ok":true,"method":"` + r.Method + `"}`))
	}))

	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe failed")
	}

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost:   "example.com",
		PrivateReads: true,
		FastWrites:   true,
	})
	defer proxy.Close()
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	client := newRawHTTPClient()
	cases := []struct {
		method string
		path   string
		body   string
		ct     string
		idem   string
	}{
		{http.MethodPost, "/v1/operator/panel/preview", `{"operators":["a","b"]}`, "application/json; charset=utf-8", "idem-post-1"},
		{http.MethodPut, "/v1/today/preferences/desktop", `{"compact":true}`, "application/json", "idem-put-2"},
		{http.MethodPatch, "/v1/accounts/acc_1", `{"name":"updated"}`, "Application/JSON; charset=utf-8", "idem-patch-3"},
		{http.MethodDelete, "/v1/battle-drafts/draft_9", "", "", "idem-del-4"},
	}

	for _, tc := range cases {
		var bodyReader io.Reader
		if tc.body != "" {
			bodyReader = strings.NewReader(tc.body)
		}
		req, _ := http.NewRequest(tc.method, proxySrv.URL+tc.path, bodyReader)
		req.Header.Set("Authorization", "Bearer write-tok.123")
		req.Header.Set("Idempotency-Key", tc.idem)
		req.Header.Set("X-Unlisted-Write-Header", "strip-me")
		if tc.ct != "" {
			req.Header.Set("Content-Type", tc.ct)
		}

		resp, err := client.Do(req)
		if err != nil {
			t.Fatalf("%s %s: request failed: %v", tc.method, tc.path, err)
		}
		respBody, _ := io.ReadAll(resp.Body)
		resp.Body.Close()

		if resp.StatusCode != http.StatusCreated {
			t.Fatalf("%s %s: expected 201, got %d", tc.method, tc.path, resp.StatusCode)
		}
		if resp.Header.Get(accelRedirectHeader) != "" {
			t.Fatalf("%s %s: unexpected X-Accel-Redirect %q", tc.method, tc.path, resp.Header.Get(accelRedirectHeader))
		}
		if resp.Header.Get("X-Trace-Write") != "ok" {
			t.Fatalf("%s %s: expected X-Trace-Write preserved, got %q", tc.method, tc.path, resp.Header.Get("X-Trace-Write"))
		}
		expectedResp := `{"ok":true,"method":"` + tc.method + `"}`
		if string(respBody) != expectedResp {
			t.Fatalf("%s %s: unexpected response body %q", tc.method, tc.path, string(respBody))
		}
		mu.Lock()
		got := last
		mu.Unlock()
		if got.method != tc.method || got.path != tc.path || got.body != tc.body ||
			got.contentType != tc.ct || got.idemKey != tc.idem ||
			got.auth != "Bearer write-tok.123" || got.forbidden != "" ||
			got.contentLen != int64(len(tc.body)) {
			t.Fatalf("%s %s: origin received mismatched request: %+v", tc.method, tc.path, got)
		}
	}

	hResp, err := client.Get(proxySrv.URL + "/health")
	if err != nil {
		t.Fatalf("/health failed: %v", err)
	}
	defer hResp.Body.Close()
	var health healthResponse
	if err := json.NewDecoder(hResp.Body).Decode(&health); err != nil {
		t.Fatalf("decode /health failed: %v", err)
	}
	if !health.FastWrites || health.Counters.WriteFast != int64(len(cases)) || health.Counters.WriteFallback != 0 {
		t.Fatalf("unexpected /health write counters: %+v", health)
	}
}

func TestProxyFastWriteNeverRetriesOnDisconnectOrTimeout(t *testing.T) {
	// Part A: Origin receives write body and severs connection before sending response headers.
	var disconnectHits atomic.Int32
	var disconnectSrvPtr atomic.Pointer[httptest.Server]
	disconnectSrv, rootsA := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		disconnectHits.Add(1)
		_, _ = io.ReadAll(r.Body)
		if srv := disconnectSrvPtr.Load(); srv != nil {
			srv.CloseClientConnections()
		}
	}))
	disconnectSrvPtr.Store(disconnectSrv)

	poolA := NewPool(newTestPoolConfig(disconnectSrv, rootsA))
	defer poolA.Close()
	if !poolA.ProbeOnce(context.Background()) {
		t.Fatal("probe A failed")
	}

	proxyA := NewProxy(poolA, ProxyConfig{
		OriginHost:   "example.com",
		FastWrites:   true,
		WriteTimeout: 2 * time.Second,
	})
	defer proxyA.Close()
	proxySrvA := httptest.NewServer(proxyA)
	defer proxySrvA.Close()

	reqA, _ := http.NewRequest(http.MethodPost, proxySrvA.URL+"/v1/accounts", strings.NewReader(`{"name":"once"}`))
	reqA.Header.Set("Authorization", "Bearer tok-a")
	reqA.Header.Set("Content-Type", "application/json")
	reqA.Header.Set("Idempotency-Key", "idem-no-retry-1")

	respA, err := newRawHTTPClient().Do(reqA)
	if err != nil {
		t.Fatalf("disconnect test request failed: %v", err)
	}
	bodyA, _ := io.ReadAll(respA.Body)
	respA.Body.Close()

	if disconnectHits.Load() != 1 {
		t.Fatalf("Fast-Once VIOLATION: expected exactly 1 origin hit on disconnect, got %d", disconnectHits.Load())
	}
	if respA.StatusCode != http.StatusBadGateway {
		t.Fatalf("expected 502 Bad Gateway on disconnect, got %d (%s)", respA.StatusCode, string(bodyA))
	}
	if respA.Header.Get(accelRedirectHeader) != "" {
		t.Fatalf("writes must NEVER emit X-Accel-Redirect, got %q", respA.Header.Get(accelRedirectHeader))
	}
	if !strings.Contains(respA.Header.Get("Content-Type"), "application/json") || respA.Header.Get("Cache-Control") != "no-store" {
		t.Fatalf("expected application/json + Cache-Control: no-store, got ct=%q cc=%q",
			respA.Header.Get("Content-Type"), respA.Header.Get("Cache-Control"))
	}
	var errPayloadA map[string]string
	if err := json.Unmarshal(bodyA, &errPayloadA); err != nil || errPayloadA["error"] == "" {
		t.Fatalf("expected valid JSON error response, got %q (err=%v)", string(bodyA), err)
	}
	if proxyA.counters.writeErrors.Load() != 1 || proxyA.counters.writeFast.Load() != 0 {
		t.Fatalf("expected writeErrors=1 writeFast=0, got %d/%d",
			proxyA.counters.writeErrors.Load(), proxyA.counters.writeFast.Load())
	}
	if snap := poolA.Snapshot(); snap.Breaker.Tripped || snap.Breaker.Trips != 0 {
		t.Fatalf("write failure must NOT trip read pool breaker: %+v", snap.Breaker)
	}

	// Part B: Origin exceeds WriteTimeout -> 504 Gateway Timeout, single hit, no 220ms header timeout.
	var timeoutHits atomic.Int32
	originB, rootsB := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		n := timeoutHits.Add(1)
		if n == 1 {
			// Slower than HeaderTimeout (20ms) but faster than WriteTimeout (90ms): must succeed.
			time.Sleep(40 * time.Millisecond)
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusOK)
			_, _ = w.Write([]byte(`{"ok":true}`))
			return
		}
		select {
		case <-r.Context().Done():
			return
		case <-time.After(300 * time.Millisecond):
			w.WriteHeader(http.StatusOK)
		}
	}))

	poolB := NewPool(newTestPoolConfig(originB, rootsB))
	defer poolB.Close()
	if !poolB.ProbeOnce(context.Background()) {
		t.Fatal("probe B failed")
	}

	proxyB := NewProxy(poolB, ProxyConfig{
		OriginHost:    "example.com",
		FastWrites:    true,
		HeaderTimeout: 20 * time.Millisecond,
		WriteTimeout:  90 * time.Millisecond,
		HedgeEnabled:  true,
		HedgeDelay:    10 * time.Millisecond,
		HedgeMaxRatio: 1.0,
	})
	defer proxyB.Close()
	proxySrvB := httptest.NewServer(proxyB)
	defer proxySrvB.Close()

	// Verify 40ms write is NOT aborted by 20ms HeaderTimeout or hedged.
	reqFastEnough, _ := http.NewRequest(http.MethodPost, proxySrvB.URL+"/v1/operator/panel/preview", strings.NewReader(`{}`))
	reqFastEnough.Header.Set("Authorization", "Bearer tok-b")
	reqFastEnough.Header.Set("Content-Type", "application/json")
	respFastEnough, err := newRawHTTPClient().Do(reqFastEnough)
	if err != nil {
		t.Fatalf("write > HeaderTimeout failed: %v", err)
	}
	respFastEnough.Body.Close()
	if respFastEnough.StatusCode != http.StatusOK {
		t.Fatalf("expected write to ignore short HeaderTimeout and return 200, got %d", respFastEnough.StatusCode)
	}
	if proxyB.counters.hedgesTriggered.Load() != 0 {
		t.Fatalf("writes must NEVER trigger hedging, got %d", proxyB.counters.hedgesTriggered.Load())
	}

	// Now trigger WriteTimeout (90ms).
	reqTimeout, _ := http.NewRequest(http.MethodPost, proxySrvB.URL+"/v1/accounts", strings.NewReader(`{"name":"slow"}`))
	reqTimeout.Header.Set("Authorization", "Bearer tok-b")
	reqTimeout.Header.Set("Content-Type", "application/json")
	reqTimeout.Header.Set("Idempotency-Key", "idem-timeout-2")

	respB, err := newRawHTTPClient().Do(reqTimeout)
	if err != nil {
		t.Fatalf("timeout test request failed: %v", err)
	}
	bodyB, _ := io.ReadAll(respB.Body)
	respB.Body.Close()

	if timeoutHits.Load() != 2 {
		t.Fatalf("Fast-Once VIOLATION: expected exactly 1 origin hit for timed-out write (total 2), got %d", timeoutHits.Load())
	}
	if respB.StatusCode != http.StatusGatewayTimeout {
		t.Fatalf("expected 504 Gateway Timeout, got %d (%s)", respB.StatusCode, string(bodyB))
	}
	if respB.Header.Get(accelRedirectHeader) != "" {
		t.Fatalf("timed-out write must NEVER emit X-Accel-Redirect, got %q", respB.Header.Get(accelRedirectHeader))
	}
	if !strings.Contains(respB.Header.Get("Content-Type"), "application/json") || respB.Header.Get("Cache-Control") != "no-store" {
		t.Fatalf("expected application/json + Cache-Control: no-store on 504, got ct=%q cc=%q",
			respB.Header.Get("Content-Type"), respB.Header.Get("Cache-Control"))
	}
	if proxyB.counters.writeTimeouts.Load() != 1 || proxyB.counters.hedgesTriggered.Load() != 0 {
		t.Fatalf("expected writeTimeouts=1 hedgesTriggered=0, got %d/%d",
			proxyB.counters.writeTimeouts.Load(), proxyB.counters.hedgesTriggered.Load())
	}
	if snap := poolB.Snapshot(); snap.Breaker.Tripped || snap.Breaker.Trips != 0 || snap.InFlight != 0 {
		t.Fatalf("write timeout must not trip breaker or leak inFlight: %+v", snap)
	}
}

func TestProxyFastWriteEmptyPoolDirectFallbackPreservesMethodAndBody(t *testing.T) {
	var hits atomic.Int32
	var mu sync.Mutex
	var gotMethod, gotBody, gotCT, gotIdem, gotAuth string
	var gotCL int64

	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		hits.Add(1)
		raw, _ := io.ReadAll(r.Body)
		mu.Lock()
		gotMethod = r.Method
		gotBody = string(raw)
		gotCT = r.Header.Get("Content-Type")
		gotIdem = r.Header.Get("Idempotency-Key")
		gotAuth = r.Header.Get("Authorization")
		gotCL = r.ContentLength
		mu.Unlock()
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte(`{"fallback":true,"bytes":` + strconv.Itoa(len(raw)) + `}`))
	}))

	// Empty pool: zero ProbeOnce calls, Ready == 0.
	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost: "example.com",
		FastWrites: true,
	})
	defer proxy.Close()
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	payload := `{"account_id":"acc_1","items":[1,2,3]}`
	req, _ := http.NewRequest(http.MethodPost, proxySrv.URL+"/v1/operator/panel/preview", strings.NewReader(payload))
	req.Header.Set("Authorization", "Bearer fallback-tok")
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("Idempotency-Key", "idem-empty-pool")

	resp, err := newRawHTTPClient().Do(req)
	if err != nil {
		t.Fatalf("empty-pool write failed: %v", err)
	}
	respBody, _ := io.ReadAll(resp.Body)
	resp.Body.Close()

	if resp.StatusCode != http.StatusOK {
		t.Fatalf("expected 200, got %d", resp.StatusCode)
	}
	if resp.Header.Get(accelRedirectHeader) != "" {
		t.Fatalf("empty-pool write must NEVER use X-Accel-Redirect, got %q", resp.Header.Get(accelRedirectHeader))
	}
	if hits.Load() != 1 {
		t.Fatalf("expected 1 origin hit, got %d", hits.Load())
	}
	mu.Lock()
	m1, b1, ct1, i1, a1, cl1 := gotMethod, gotBody, gotCT, gotIdem, gotAuth, gotCL
	mu.Unlock()
	if m1 != http.MethodPost || b1 != payload || ct1 != "application/json" ||
		i1 != "idem-empty-pool" || a1 != "Bearer fallback-tok" || cl1 != int64(len(payload)) {
		t.Fatalf("origin received corrupted fallback write: method=%q cl=%d ct=%q idem=%q auth=%q body=%q",
			m1, cl1, ct1, i1, a1, b1)
	}
	if !strings.Contains(string(respBody), `"fallback":true`) {
		t.Fatalf("unexpected response body: %q", string(respBody))
	}
	if proxy.counters.writeFallback.Load() != 1 || proxy.counters.writeFast.Load() != 0 {
		t.Fatalf("expected writeFallback=1 writeFast=0, got %d/%d",
			proxy.counters.writeFallback.Load(), proxy.counters.writeFast.Load())
	}

	// Non-allowlisted write reaching Go (e.g. multipart upload) must also forward directly via writeFallbackTransport, never X-Accel-Redirect.
	mpBody := "--b\r\nContent-Disposition: form-data; name=\"f\"\r\n\r\nhi\r\n--b--\r\n"
	mpReq, _ := http.NewRequest(http.MethodPost, proxySrv.URL+"/v1/media/upload", strings.NewReader(mpBody))
	mpReq.Header.Set("Authorization", "Bearer fallback-tok")
	mpReq.Header.Set("Content-Type", "multipart/form-data; boundary=b")
	mpResp, err := newRawHTTPClient().Do(mpReq)
	if err != nil {
		t.Fatalf("non-allowlisted write fallback failed: %v", err)
	}
	mpResp.Body.Close()
	if mpResp.StatusCode != http.StatusOK || mpResp.Header.Get(accelRedirectHeader) != "" {
		t.Fatalf("expected direct fallback 200 without X-Accel-Redirect, got status=%d accel=%q",
			mpResp.StatusCode, mpResp.Header.Get(accelRedirectHeader))
	}
	mu.Lock()
	m2, b2 := gotMethod, gotBody
	mu.Unlock()
	if m2 != http.MethodPost || b2 != mpBody || proxy.counters.writeFallback.Load() != 2 {
		t.Fatalf("multipart fallback mismatch: method=%q writeFallback=%d", m2, proxy.counters.writeFallback.Load())
	}
}

func TestRoutesWriteAllowlistAndExclusions(t *testing.T) {
	newWriteReq := func(method, path, body, ct string) *http.Request {
		var rdr io.Reader
		if body != "" {
			rdr = strings.NewReader(body)
		}
		req := httptest.NewRequest(method, path, rdr)
		req.Header.Set("Authorization", "Bearer tok_123.abc~-")
		if body != "" {
			req.Header.Set("Content-Length", strconv.Itoa(len(body)))
		}
		if ct != "" {
			req.Header.Set("Content-Type", ct)
		}
		return req
	}

	allowedPureCompute := []string{
		"/v1/operator/panel/preview",
		"/v1/operator/panel/current",
		"/v1/operator/import/preview",
		"/v1/operator/upgrades/preview",
		"/v1/operator/resets/preview",
		"/v1/operator/upgrades/upg_1/undo-preview",
		"/v1/operator/resets/rst_1/undo-preview",
		"/v1/achievements/import/preview",
		"/v1/bonds/import/preview",
		"/v1/recruitment/import/preview",
		"/v1/star/inventory-sync/preview",
		"/v1/inventory/reward-annotations/preview",
		"/hub/ledger/catalog/campaigns/preview",
	}
	for _, p := range allowedPureCompute {
		req := newWriteReq(http.MethodPost, p, `{"x":1}`, "application/json; charset=utf-8")
		if EligibleWrite(req, false, defaultMaxWriteBodyBytes) {
			t.Fatalf("%s must be rejected when fastWrites=false", p)
		}
		if !EligibleWrite(req, true, defaultMaxWriteBodyBytes) {
			t.Fatalf("POST %s must be allowed when fastWrites=true", p)
		}
		if EligibleWrite(newWriteReq(http.MethodDelete, p, "", ""), true, defaultMaxWriteBodyBytes) {
			t.Fatalf("DELETE %s pure-compute path must not be allowed", p)
		}
	}

	allowedWrites := []struct {
		method string
		path   string
		body   string
		ct     string
	}{
		{http.MethodPost, "/v1/accounts", `{"name":"main"}`, "application/json"},
		{http.MethodPut, "/v1/accounts/acc_01", `{"name":"sub"}`, "Application/JSON; charset=utf-8"},
		{http.MethodDelete, "/v1/accounts/acc_01", "", ""},
		{http.MethodPut, "/v1/accounts/acc_01/daily-zhuyu-preference", `{"enabled":true}`, "application/json"},
		{http.MethodPut, "/v1/achievements/records/ach_1", `{"done":true}`, "application/json"},
		{http.MethodPost, "/v1/achievements/batch", `{"items":[]}`, "application/json"},
		{http.MethodPost, "/v1/achievements/import/confirm", `{"items":[]}`, "application/json"},
		{http.MethodPost, "/v1/achievements/suggestions", `{"text":"hi"}`, "application/json"},
		{http.MethodPut, "/v1/bonds/records/bond_1", `{}`, "application/json"},
		{http.MethodPost, "/v1/bonds/batch", `{}`, "application/json"},
		{http.MethodPut, "/v1/bonds/battle/records/b_1", `{}`, "application/json"},
		{http.MethodPost, "/v1/bonds/battle/batch", `{}`, "application/json"},
		{http.MethodPost, "/v1/bonds/import/confirm", `{}`, "application/json"},
		{http.MethodPut, "/v1/activity-calendar/subscriptions/sub_1", `{}`, "application/json"},
		{http.MethodPut, "/v1/activity-calendar/subscriptions/sub_1/completion", `{}`, "application/json"},
		{http.MethodPatch, "/v1/activity-calendar/subscriptions/sub_1/progress", `{}`, "application/json"},
		{http.MethodPost, "/v1/activity-calendar/private-items", `{}`, "application/json"},
		{http.MethodDelete, "/v1/activity-calendar/private-items/item_1", "", ""},
		{http.MethodPost, "/v1/activity-calendar/suggestions", `{}`, "application/json"},
		{http.MethodPut, "/v1/inventory/draw-resources", `{}`, "application/json"},
		{http.MethodPut, "/v1/inventory/agent-favorites/ag_1", `{}`, "application/json"},
		{http.MethodPost, "/v1/inventory/import", `{}`, "application/json"},
		{http.MethodPut, "/v1/inventory/reward-annotations", `{}`, "application/json"},
		{http.MethodPut, "/v1/inventory/records/rec_1", `{}`, "application/json"},
		{http.MethodPost, "/v1/inventory/records/rec_1/restore", "", ""},
		{http.MethodPut, "/v1/inventory/mailbox-reserve", `{}`, "application/json"},
		{http.MethodPost, "/v1/inventory/mailbox-reserve/claim", `{}`, "application/json"},
		{http.MethodPost, "/v1/inventory/mailbox-reserve/sync", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/import", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/scan-reviews", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/annotations/op_1", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/growth-targets/op_1", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/upgrades/execute", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/upgrades/upg_1/undo", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/current/op_1", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/records/rec_1", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/custom-spend-templates", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/organization", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/reserve-workspace", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/relationships", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/training-workspace", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/training-workspace/import-local", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/resets/execute", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/resets/rst_1/undo", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/training-plans/plan_1/daily-tasks", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/training-plans/plan_1/daily-tasks/reserve", `{}`, "application/json"},
		{http.MethodDelete, "/v1/operator/training-plans/plan_1/daily-tasks/task_1", "", ""},
		{http.MethodPut, "/v1/operator/training-plans/plan_1/stamina-schedule", `{}`, "application/json"},
		{http.MethodPost, "/v1/operator/training-plans/plan_1/members/m_1/remove", `{}`, "application/json"},
		{http.MethodPut, "/v1/operator/op_1/milestones", `{}`, "application/json"},
		{http.MethodPost, "/v1/recruitment/commands", `{}`, "application/json"},
		{http.MethodPost, "/v1/recruitment/import/commit", `{}`, "application/json"},
		{http.MethodPut, "/v1/star-state/current", `{}`, "application/json"},
		{http.MethodPost, "/v1/star-state/rebuild", `{}`, "application/json"},
		{http.MethodPost, "/v1/star-state/completions", `{}`, "application/json"},
		{http.MethodPost, "/v1/star-state/recovery-points/rp_1/restore", "", ""},
		{http.MethodPost, "/v1/star-state/plan-inheritance/confirm", `{}`, "application/json"},
		{http.MethodPost, "/v1/star-state/plan-inheritance/discard", `{}`, "application/json"},
		{http.MethodPost, "/v1/star/inventory-sync", `{}`, "application/json"},
		{http.MethodPut, "/v1/star-loadout/current", `{}`, "application/json"},
		{http.MethodPut, "/v1/star-loadout-presets/current", `{}`, "application/json"},
		{http.MethodPut, "/v1/today/preferences/desktop", `{}`, "application/json"},
		{http.MethodPut, "/v1/today/preferences/mobile", `{}`, "application/json"},
		{http.MethodPut, "/v1/stronghold", `{}`, "application/json"},
		{http.MethodPost, "/hub/ledger/plan", `{}`, "application/json"},
		{http.MethodDelete, "/hub/ledger/plan/plan_1", "", ""},
		{http.MethodPost, "/v1/battle-drafts", `{}`, "application/json"},
		{http.MethodPatch, "/v1/battle-drafts/draft_1", `{}`, "application/json"},
		{http.MethodPost, "/v1/notifications/read-all", "", ""},
		{http.MethodPost, "/v1/notifications/notif_1/read", "", ""},
		{http.MethodPost, "/v1/reports", `{}`, "application/json"},
		{http.MethodPost, "/v1/reports/rpt_1/messages", `{}`, "application/json"},
		{http.MethodPatch, "/v1/reports/rpt_1/status", `{}`, "application/json"},
		{http.MethodPost, "/v1/beta/join", `{}`, "application/json"},
		{http.MethodPost, "/v1/beta/waitlist", `{}`, "application/json"},
	}
	for _, tc := range allowedWrites {
		req := newWriteReq(tc.method, tc.path, tc.body, tc.ct)
		if !EligibleWrite(req, true, defaultMaxWriteBodyBytes) {
			t.Fatalf("%s %s must be allowed by EligibleWrite", tc.method, tc.path)
		}
	}

	excludedPaths := []string{
		"/user/login",
		"/user/register",
		"/user/refresh",
		"/user/logout",
		"/user/password/reset",
		"/v1/media/upload",
		"/v1/media/med_1",
		"/v1/admin/beta",
		"/v1/admin/audit-logs",
		"/open-api/operator/current",
		"/user/open-api/tokens",
		"/user/operator-match/run",
		"/user/integration-tokens/create",
		"/v1/reports/rpt_1/attachments/med_1",
		"/v1/operator/../admin/beta",
	}
	for _, p := range excludedPaths {
		req := newWriteReq(http.MethodPost, p, `{"x":1}`, "application/json")
		if EligibleWrite(req, true, defaultMaxWriteBodyBytes) {
			t.Fatalf("excluded path %s must be rejected by EligibleWrite", p)
		}
	}

	// Framing, Content-Type, and size exclusions.
	if EligibleWrite(newWriteReq(http.MethodPost, "/v1/accounts", "--b\r\n", "multipart/form-data; boundary=b"), true, defaultMaxWriteBodyBytes) {
		t.Fatal("multipart/form-data must be rejected")
	}
	oversized := strings.Repeat("a", defaultMaxWriteBodyBytes+1)
	if EligibleWrite(newWriteReq(http.MethodPost, "/v1/accounts", oversized, "application/json"), true, defaultMaxWriteBodyBytes) {
		t.Fatal("body > 256 KiB must be rejected")
	}
	chunkedReq := newWriteReq(http.MethodPost, "/v1/accounts", `{}`, "application/json")
	chunkedReq.TransferEncoding = []string{"chunked"}
	chunkedReq.Header.Set("Transfer-Encoding", "chunked")
	chunkedReq.ContentLength = -1
	chunkedReq.Header.Del("Content-Length")
	if EligibleWrite(chunkedReq, true, defaultMaxWriteBodyBytes) {
		t.Fatal("chunked request must be rejected")
	}
	missingCL := newWriteReq(http.MethodPost, "/v1/accounts", `{"a":1}`, "application/json")
	missingCL.Header.Del("Content-Length")
	if EligibleWrite(missingCL, true, defaultMaxWriteBodyBytes) {
		t.Fatal("non-empty body without Content-Length header must be rejected")
	}
	missingCT := newWriteReq(http.MethodPost, "/v1/accounts", `{"a":1}`, "")
	if EligibleWrite(missingCT, true, defaultMaxWriteBodyBytes) {
		t.Fatal("non-empty body without Content-Type must be rejected")
	}
	noAuth := newWriteReq(http.MethodPost, "/v1/accounts", `{"a":1}`, "application/json")
	noAuth.Header.Del("Authorization")
	if EligibleWrite(noAuth, true, defaultMaxWriteBodyBytes) {
		t.Fatal("missing Bearer auth must be rejected")
	}
}

func TestProxyFastWriteEmptyBodyIdempotencyKeyNeverRetriesAndCountsInFlight(t *testing.T) {
	var hits atomic.Int32
	inHandler := make(chan struct{}, 1)
	releaseHandler := make(chan struct{})
	var srvPtr atomic.Pointer[httptest.Server]

	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		n := hits.Add(1)
		if n == 1 {
			// Hold first fallback write so we can verify /health counts top-level in_flight.
			inHandler <- struct{}{}
			<-releaseHandler
			w.WriteHeader(http.StatusNoContent)
			return
		}
		// Second empty-body write with Idempotency-Key on the reused fallback connection:
		// sever the connection before headers to verify Go net/http does NOT auto-retry.
		if srv := srvPtr.Load(); srv != nil {
			srv.CloseClientConnections()
		}
	}))
	srvPtr.Store(origin)

	// Empty pool forces writeFallbackTransport (which allows dialing new conns,
	// so net/http WOULD auto-retry if outReq.isReplayable() were true).
	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost:   "example.com",
		FastWrites:   true,
		WriteTimeout: 2 * time.Second,
	})
	defer proxy.Close()
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	client := newRawHTTPClient()

	// 1. In-flight fallback write must be reflected in /health top-level in_flight.
	done1 := make(chan error, 1)
	go func() {
		req, _ := http.NewRequest(http.MethodDelete, proxySrv.URL+"/v1/battle-drafts/draft_1", nil)
		req.Header.Set("Authorization", "Bearer tok-idem")
		req.Header.Set("Idempotency-Key", "idem-inflight-1")
		resp, err := client.Do(req)
		if err == nil {
			resp.Body.Close()
		}
		done1 <- err
	}()

	<-inHandler
	hResp, err := client.Get(proxySrv.URL + "/health")
	if err != nil {
		t.Fatalf("/health failed: %v", err)
	}
	var h healthResponse
	_ = json.NewDecoder(hResp.Body).Decode(&h)
	hResp.Body.Close()
	if h.InFlight != 1 {
		close(releaseHandler)
		t.Fatalf("expected /health in_flight=1 during writeFallbackTransport request, got %d", h.InFlight)
	}
	close(releaseHandler)
	if err := <-done1; err != nil {
		t.Fatalf("first fallback write failed: %v", err)
	}

	// 2. Empty-body POST with Idempotency-Key hitting reused fallback conn that disconnects:
	// must hit origin exactly once (hits goes 1 -> 2, NEVER 3).
	req2, _ := http.NewRequest(http.MethodPost, proxySrv.URL+"/v1/notifications/read-all", nil)
	req2.Header.Set("Authorization", "Bearer tok-idem")
	req2.Header.Set("Idempotency-Key", "idem-empty-no-retry")
	resp2, err := client.Do(req2)
	if err != nil {
		t.Fatalf("second write request failed: %v", err)
	}
	resp2.Body.Close()
	if resp2.StatusCode != http.StatusBadGateway {
		t.Fatalf("expected 502 on severed empty-body write, got %d", resp2.StatusCode)
	}
	if hits.Load() != 2 {
		t.Fatalf("Fast-Once VIOLATION: empty-body write with Idempotency-Key was retried! hits=%d (want 2)", hits.Load())
	}

	hResp2, err := client.Get(proxySrv.URL + "/health")
	if err != nil {
		t.Fatalf("/health after completion failed: %v", err)
	}
	var h2 healthResponse
	_ = json.NewDecoder(hResp2.Body).Decode(&h2)
	hResp2.Body.Close()
	if h2.InFlight != 0 {
		t.Fatalf("expected /health in_flight=0 after writes finish, got %d", h2.InFlight)
	}
}

func TestProxyCorsOptionsPreflightFastPath(t *testing.T) {
	// Verify /v1/accounts/{id}/events SSE path is excluded from privateReadPaths.
	sseAcctReq := httptest.NewRequest(http.MethodGet, "/v1/accounts/acc_1/events", nil)
	sseAcctReq.Header.Set("Authorization", "Bearer tok_123")
	if EligibleRead(sseAcctReq, true) {
		t.Fatal("SSE path /v1/accounts/acc_1/events must be excluded from EligibleRead")
	}

	// Bare OPTIONS without Origin / Access-Control-Request-Method must be rejected.
	bareOpt := httptest.NewRequest(http.MethodOptions, "/v1/operator/annotations", nil)
	if EligibleRead(bareOpt, true) {
		t.Fatal("bare OPTIONS without CORS headers must be rejected")
	}

	var gotMethod, gotOrigin, gotReqMethod, gotReqHeaders string
	origin, roots := newTestOrigin(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/version" {
			w.WriteHeader(http.StatusOK)
			return
		}
		gotMethod = r.Method
		gotOrigin = r.Header.Get("Origin")
		gotReqMethod = r.Header.Get("Access-Control-Request-Method")
		gotReqHeaders = r.Header.Get("Access-Control-Request-Headers")
		w.Header().Set("Access-Control-Allow-Origin", gotOrigin)
		w.Header().Set("Access-Control-Allow-Methods", "GET,POST,PUT,DELETE,PATCH,OPTIONS")
		w.Header().Set("Access-Control-Max-Age", "7200")
		w.WriteHeader(http.StatusOK)
	}))

	pool := NewPool(newTestPoolConfig(origin, roots))
	defer pool.Close()
	if !pool.ProbeOnce(context.Background()) {
		t.Fatal("probe failed")
	}

	proxy := NewProxy(pool, ProxyConfig{
		OriginHost:   "example.com",
		PrivateReads: true,
		FastWrites:   true,
	})
	defer proxy.Close()
	proxySrv := httptest.NewServer(proxy)
	defer proxySrv.Close()

	req, _ := http.NewRequest(http.MethodOptions, proxySrv.URL+"/v1/operator/annotations", nil)
	req.Header.Set("Origin", "https://hub.maayuan.com")
	req.Header.Set("Access-Control-Request-Method", "GET")
	req.Header.Set("Access-Control-Request-Headers", "authorization, content-type")

	resp, err := newRawHTTPClient().Do(req)
	if err != nil {
		t.Fatalf("OPTIONS preflight failed: %v", err)
	}
	resp.Body.Close()

	if resp.StatusCode != http.StatusOK || resp.Header.Get(accelRedirectHeader) != "" {
		t.Fatalf("expected direct fast 200 without X-Accel-Redirect, status=%d accel=%q",
			resp.StatusCode, resp.Header.Get(accelRedirectHeader))
	}
	if gotMethod != http.MethodOptions || gotOrigin != "https://hub.maayuan.com" ||
		gotReqMethod != "GET" || gotReqHeaders != "authorization, content-type" {
		t.Fatalf("origin received mismatched OPTIONS preflight: method=%q origin=%q acrm=%q acrh=%q",
			gotMethod, gotOrigin, gotReqMethod, gotReqHeaders)
	}
	if resp.Header.Get("Access-Control-Allow-Origin") != "https://hub.maayuan.com" ||
		resp.Header.Get("Access-Control-Max-Age") != "7200" {
		t.Fatalf("CORS response headers not preserved: acao=%q maxage=%q",
			resp.Header.Get("Access-Control-Allow-Origin"), resp.Header.Get("Access-Control-Max-Age"))
	}
	if proxy.counters.fast.Load() != 1 {
		t.Fatalf("expected fast=1 for OPTIONS preflight, got %d", proxy.counters.fast.Load())
	}
}
