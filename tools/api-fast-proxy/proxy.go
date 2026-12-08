package main

import (
	"context"
	"crypto/tls"
	"crypto/x509"
	"encoding/json"
	"errors"
	"io"
	"net"
	"net/http"
	"net/textproto"
	"net/url"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

type ProxyConfig struct {
	OriginAddr            string
	OriginHost            string
	RootCAs               *x509.CertPool
	PrivateReads          bool
	FastWrites            bool
	HeaderTimeout         time.Duration
	FallbackHeaderTimeout time.Duration
	BodyIdleTimeout       time.Duration
	WriteTimeout          time.Duration
	MaxWriteBodyBytes     int64
	HedgeEnabled          bool
	HedgeDelay            time.Duration
	HedgeHeaderTimeout    time.Duration
	HedgeMaxRatio         float64
}

func (c ProxyConfig) withDefaults(pool *Pool) ProxyConfig {
	if pool != nil {
		if c.OriginAddr == "" {
			c.OriginAddr = pool.cfg.OriginAddr
		}
		if c.OriginHost == "" {
			c.OriginHost = pool.cfg.OriginHost
		}
		if c.RootCAs == nil {
			c.RootCAs = pool.cfg.RootCAs
		}
	}
	if c.OriginHost == "" {
		c.OriginHost = "api-hub.maayuan.top"
	}
	if c.HeaderTimeout <= 0 {
		c.HeaderTimeout = 220 * time.Millisecond
	}
	if c.FallbackHeaderTimeout <= 0 {
		c.FallbackHeaderTimeout = max(c.HeaderTimeout*2, 950*time.Millisecond)
	}
	if c.BodyIdleTimeout <= 0 {
		c.BodyIdleTimeout = 5 * time.Second
	}
	if c.WriteTimeout <= 0 {
		c.WriteTimeout = 20 * time.Second
	}
	if c.MaxWriteBodyBytes <= 0 {
		c.MaxWriteBodyBytes = defaultMaxWriteBodyBytes
	}
	if c.HedgeDelay <= 0 {
		c.HedgeDelay = 180 * time.Millisecond
	}
	if c.HedgeHeaderTimeout <= 0 {
		c.HedgeHeaderTimeout = 320 * time.Millisecond
	}
	if c.HedgeMaxRatio < 0 {
		c.HedgeMaxRatio = 0
	}
	if c.HedgeMaxRatio > 1 {
		c.HedgeMaxRatio = 1
	}
	return c
}

// hedgeTokenBucket caps hedge trigger rate strictly to <= ratio of fast-pool requests.
type hedgeTokenBucket struct {
	mu     sync.Mutex
	tokens float64
	ratio  float64
	max    float64
}

func newHedgeTokenBucket(ratio float64) *hedgeTokenBucket {
	return &hedgeTokenBucket{
		ratio: ratio,
		max:   5.0,
	}
}

func (b *hedgeTokenBucket) Deposit() {
	b.mu.Lock()
	b.tokens += b.ratio
	if b.tokens > b.max {
		b.tokens = b.max
	}
	b.mu.Unlock()
}

func (b *hedgeTokenBucket) HasToken() bool {
	b.mu.Lock()
	ok := b.tokens+1e-9 >= 1.0
	b.mu.Unlock()
	return ok
}

func (b *hedgeTokenBucket) TryConsume() bool {
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.tokens+1e-9 < 1.0 {
		return false
	}
	b.tokens -= 1.0
	if b.tokens < 0 {
		b.tokens = 0
	}
	return true
}

type proxyCounters struct {
	fast                   atomic.Int64
	fallbackServed         atomic.Int64
	fallbackHeaderTimeouts atomic.Int64
	origin                 atomic.Int64
	empty                  atomic.Int64
	saturated              atomic.Int64
	errFallback            atomic.Int64
	headerTimeouts         atomic.Int64
	headerErrors           atomic.Int64
	bodyIdleTimeouts       atomic.Int64
	bodyErrors             atomic.Int64
	clientCancelled        atomic.Int64
	upstreamAccelBlocked   atomic.Int64
	hedgesTriggered        atomic.Int64
	hedgesWon              atomic.Int64
	writeFast              atomic.Int64
	writeFallback          atomic.Int64
	writeErrors            atomic.Int64
	writeTimeouts          atomic.Int64
}

type Proxy struct {
	pool                   *Pool
	cfg                    ProxyConfig
	hedgeBucket            *hedgeTokenBucket
	writeFallbackTransport *http.Transport
	writeFallbackInFlight  atomic.Int64
	counters               proxyCounters
}

func newWriteFallbackTransport(cfg ProxyConfig) *http.Transport {
	tlsCfg := &tls.Config{
		ServerName:         cfg.OriginHost,
		InsecureSkipVerify: false,
		NextProtos:         []string{"h2", "http/1.1"},
		MinVersion:         tls.VersionTLS12,
		RootCAs:            cfg.RootCAs,
	}
	return &http.Transport{
		ForceAttemptHTTP2:  true,
		DisableKeepAlives:  true,
		DisableCompression: true,
		TLSClientConfig:    tlsCfg,
		DialTLSContext: func(ctx context.Context, network, _ string) (net.Conn, error) {
			d := &tls.Dialer{
				NetDialer: &net.Dialer{
					Timeout:   3 * time.Second,
					KeepAlive: 30 * time.Second,
				},
				Config: tlsCfg.Clone(),
			}
			return d.DialContext(ctx, network, cfg.OriginAddr)
		},
	}
}

func NewProxy(pool *Pool, cfg ProxyConfig) *Proxy {
	cfg = cfg.withDefaults(pool)
	return &Proxy{
		pool:                   pool,
		cfg:                    cfg,
		hedgeBucket:            newHedgeTokenBucket(cfg.HedgeMaxRatio),
		writeFallbackTransport: newWriteFallbackTransport(cfg),
	}
}

func (p *Proxy) Close() {
	if p.writeFallbackTransport != nil {
		p.writeFallbackTransport.CloseIdleConnections()
	}
}

type healthResponse struct {
	FastReady      int               `json:"fast_ready"`
	FallbackReady  int               `json:"fallback_ready"`
	EmptyPool      emptyPoolSnapshot `json:"empty_pool"`
	Diagnostics    poolDiagnostics   `json:"diagnostics"`
	Ready          int               `json:"ready"`
	Draining       int               `json:"draining"`
	TargetPoolSize int               `json:"target_pool_size"`
	InFlight       int               `json:"in_flight"`
	PrivateReads   bool              `json:"private_reads"`
	FastWrites     bool              `json:"fast_writes"`
	HedgeEnabled   bool              `json:"hedge_enabled"`
	Breaker        BreakerSnapshot   `json:"breaker"`
	Slots          []SlotSnapshot    `json:"slots"`
	Counters       healthCounters    `json:"counters"`
}

type healthCounters struct {
	FallbackServed         int64 `json:"fallback_served"`
	FallbackHeaderTimeouts int64 `json:"fallback_header_timeouts"`
	Fast                   int64 `json:"fast"`
	Origin                 int64 `json:"origin"`
	Empty                  int64 `json:"empty"`
	Saturated              int64 `json:"saturated"`
	Error                  int64 `json:"error"`
	HeaderTimeouts         int64 `json:"header_timeouts"`
	HeaderErrors           int64 `json:"header_errors"`
	BodyIdleTimeouts       int64 `json:"body_idle_timeouts"`
	BodyErrors             int64 `json:"body_errors"`
	ClientCancelled        int64 `json:"client_cancelled"`
	UpstreamAccelBlocked   int64 `json:"upstream_accel_blocked"`
	HedgesTriggered        int64 `json:"hedges_triggered"`
	HedgesWon              int64 `json:"hedges_won"`
	WriteFast              int64 `json:"write_fast"`
	WriteFallback          int64 `json:"write_fallback"`
	WriteErrors            int64 `json:"write_errors"`
	WriteTimeouts          int64 `json:"write_timeouts"`
	ProbesAttempted        int64 `json:"probes_attempted"`
	ProbesSucceeded        int64 `json:"probes_succeeded"`
	ProbesRejected         int64 `json:"probes_rejected"`
}

func (p *Proxy) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	if r.Method == http.MethodGet && r.URL.Path == "/health" && r.URL.RawQuery == "" {
		p.serveHealth(w)
		return
	}

	if p.cfg.FastWrites && isWriteMethod(r.Method) {
		p.serveWrite(w, r)
		return
	}

	if !EligibleRead(r, p.cfg.PrivateReads) {
		p.counters.origin.Add(1)
		writeAccelFallback(w)
		return
	}

	primarySlot, status := p.pool.Acquire(0)
	if status != AcquireOK {
		if status == AcquireSaturated {
			p.counters.saturated.Add(1)
		} else {
			p.counters.empty.Add(1)
		}
		writeAccelFallback(w)
		return
	}

	if p.cfg.HedgeEnabled && !primarySlot.IsFallback() {
		p.hedgeBucket.Deposit()
	}

	p.proxyWithHeaderTimeout(w, r, primarySlot)
}

func (p *Proxy) serveHealth(w http.ResponseWriter) {
	snap := p.pool.Snapshot()
	payload := healthResponse{
		Ready:          snap.Ready,
		FastReady:      snap.FastReady,
		FallbackReady:  snap.FallbackReady,
		EmptyPool:      snap.EmptyPool,
		Diagnostics:    snap.Diagnostics,
		Draining:       snap.Draining,
		TargetPoolSize: snap.TargetPoolSize,
		InFlight:       snap.InFlight + int(p.writeFallbackInFlight.Load()),
		PrivateReads:   p.cfg.PrivateReads,
		FastWrites:     p.cfg.FastWrites,
		HedgeEnabled:   p.cfg.HedgeEnabled,
		Breaker:        snap.Breaker,
		Slots:          snap.Slots,
		Counters: healthCounters{
			Fast:                   p.counters.fast.Load(),
			FallbackServed:         p.counters.fallbackServed.Load(),
			FallbackHeaderTimeouts: p.counters.fallbackHeaderTimeouts.Load(),
			Origin:                 p.counters.origin.Load(),
			Empty:                  p.counters.empty.Load(),
			Saturated:              p.counters.saturated.Load(),
			Error:                  p.counters.errFallback.Load(),
			HeaderTimeouts:         p.counters.headerTimeouts.Load(),
			HeaderErrors:           p.counters.headerErrors.Load(),
			BodyIdleTimeouts:       p.counters.bodyIdleTimeouts.Load(),
			BodyErrors:             p.counters.bodyErrors.Load(),
			ClientCancelled:        p.counters.clientCancelled.Load(),
			UpstreamAccelBlocked:   p.counters.upstreamAccelBlocked.Load(),
			HedgesTriggered:        p.counters.hedgesTriggered.Load(),
			HedgesWon:              p.counters.hedgesWon.Load(),
			WriteFast:              p.counters.writeFast.Load(),
			WriteFallback:          p.counters.writeFallback.Load(),
			WriteErrors:            p.counters.writeErrors.Load(),
			WriteTimeouts:          p.counters.writeTimeouts.Load(),
			ProbesAttempted:        snap.ProbesAttempted,
			ProbesSucceeded:        snap.ProbesSucceeded,
			ProbesRejected:         snap.ProbesRejected,
		},
	}
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	if snap.Ready > 0 {
		w.WriteHeader(http.StatusOK)
	} else {
		w.WriteHeader(http.StatusServiceUnavailable)
	}
	_ = json.NewEncoder(w).Encode(payload)
}

func writeAccelFallback(w http.ResponseWriter) {
	w.Header().Set(accelRedirectHeader, accelFallbackTarget)
	w.WriteHeader(http.StatusOK)
}

func (p *Proxy) buildOriginRequest(ctx context.Context, r *http.Request) (*http.Request, error) {
	outURL := &url.URL{
		Scheme:   "https",
		Host:     p.cfg.OriginHost,
		Path:     r.URL.Path,
		RawPath:  r.URL.RawPath,
		RawQuery: r.URL.RawQuery,
	}
	outReq, err := http.NewRequestWithContext(ctx, r.Method, outURL.String(), nil)
	if err != nil {
		return nil, err
	}
	outReq.Host = p.cfg.OriginHost
	for _, key := range forwardedRequestHeaders {
		vals := r.Header.Values(key)
		if len(vals) == 0 {
			continue
		}
		canon := textproto.CanonicalMIMEHeaderKey(key)
		copied := make([]string, len(vals))
		copy(copied, vals)
		outReq.Header[canon] = copied
	}
	return outReq, nil
}

const (
	attemptPending   int32 = 0
	attemptDelivered int32 = 1
	attemptAbandoned int32 = 2
)

type attemptResult struct {
	resp *http.Response
	err  error
}

type upstreamAttempt struct {
	slot        *Slot
	cancel      context.CancelFunc
	done        chan attemptResult
	state       atomic.Int32
	markFailure atomic.Bool
	cleanedUp   atomic.Bool
}

func (p *Proxy) startAttempt(r *http.Request, slot *Slot) (*upstreamAttempt, error) {
	// Never attach a header timeout to reqCtx, otherwise streaming resp.Body
	// would be aborted after headers arrive.
	reqCtx, reqCancel := context.WithCancel(r.Context())
	outReq, err := p.buildOriginRequest(reqCtx, r)
	if err != nil {
		reqCancel()
		return nil, err
	}

	att := &upstreamAttempt{
		slot:   slot,
		cancel: reqCancel,
		done:   make(chan attemptResult, 1),
	}

	go func() {
		resp, rtErr := slot.transport.RoundTrip(outReq)
		if att.state.CompareAndSwap(attemptPending, attemptDelivered) {
			att.done <- attemptResult{resp: resp, err: rtErr}
			return
		}
		// Main goroutine abandoned this attempt before RoundTrip finished.
		if resp != nil && resp.Body != nil {
			_ = resp.Body.Close()
		}
		att.cancel()
		p.finishAbandoned(slot, att.markFailure.Load(), rtErr)
	}()

	return att, nil
}

func (p *Proxy) abandonAttempt(att *upstreamAttempt, countAsFailure bool) {
	if att == nil {
		return
	}
	att.markFailure.Store(countAsFailure)
	att.cancel()
	if att.state.CompareAndSwap(attemptPending, attemptAbandoned) {
		// Worker goroutine owns closing any late resp.Body and releasing slot.
		return
	}
	if !att.cleanedUp.CompareAndSwap(false, true) {
		return
	}
	res := <-att.done
	if res.resp != nil && res.resp.Body != nil {
		_ = res.resp.Body.Close()
	}
	p.finishAbandoned(att.slot, countAsFailure, res.err)
}

func (p *Proxy) finishAbandoned(slot *Slot, countAsFailure bool, err error) {
	dead := slot.dead.Load() || errors.Is(err, errSlotClosed)
	if countAsFailure || dead {
		p.pool.Release(slot, ReleaseFailure, dead)
		return
	}
	if err != nil && !errors.Is(err, context.Canceled) {
		p.pool.Release(slot, ReleaseFailure, false)
		return
	}
	// Do not mark a cancelled hedge-loser or client-cancelled attempt as ReleaseOK,
	// so a stalling slot cannot silently reset its consecFailures or lastUsedAt.
	p.pool.Release(slot, ReleaseNeutral, false)
}

func (p *Proxy) proxyWithHeaderTimeout(w http.ResponseWriter, r *http.Request, primarySlot *Slot) {
	start := time.Now()
	primary, err := p.startAttempt(r, primarySlot)
	if err != nil {
		p.pool.Release(primarySlot, ReleaseNeutral, false)
		p.counters.headerErrors.Add(1)
		p.counters.errFallback.Add(1)
		writeAccelFallback(w)
		return
	}

	if primarySlot.IsFallback() {
		p.waitSingleAttempt(w, r, primary, p.cfg.FallbackHeaderTimeout)
		return
	}
	if !p.cfg.HedgeEnabled {
		p.waitSingleAttempt(w, r, primary, p.cfg.HeaderTimeout)
		return
	}

	// Phase 1: wait up to HedgeDelay (or HeaderTimeout if shorter) before considering hedge.
	phase1Dur := p.cfg.HedgeDelay
	canTryHedge := true
	if p.cfg.HeaderTimeout <= p.cfg.HedgeDelay {
		phase1Dur = p.cfg.HeaderTimeout
		canTryHedge = false
	}

	delayTimer := time.NewTimer(phase1Dur)
	select {
	case <-r.Context().Done():
		stopTimer(delayTimer)
		p.abandonAttempt(primary, false)
		p.counters.clientCancelled.Add(1)
		return
	case res := <-primary.done:
		stopTimer(delayTimer)
		primary.cleanedUp.Store(true)
		if res.err == nil {
			p.streamResponse(w, r, res.resp, primary.slot, primary.cancel)
			return
		}
		primary.cancel()
		p.pool.Release(primary.slot, ReleaseFailure, errors.Is(res.err, errSlotClosed))
		p.counters.headerErrors.Add(1)
		p.counters.errFallback.Add(1)
		writeAccelFallback(w)
		return
	case <-delayTimer.C:
	}

	if !canTryHedge {
		p.abandonAttempt(primary, true)
		p.counters.headerTimeouts.Add(1)
		p.counters.errFallback.Add(1)
		writeAccelFallback(w)
		return
	}

	// Try to launch a hedged request on a distinct healthy slot within the ratio budget.
	var secondary *upstreamAttempt
	if p.hedgeBucket.HasToken() {
		if secSlot, status := p.pool.AcquireFast(primarySlot.id); status == AcquireOK {
			if p.hedgeBucket.TryConsume() {
				secAtt, startErr := p.startAttempt(r, secSlot)
				if startErr != nil {
					p.pool.Release(secSlot, ReleaseNeutral, false)
				} else {
					secondary = secAtt
					p.counters.hedgesTriggered.Add(1)
				}
			} else {
				p.pool.Release(secSlot, ReleaseNeutral, false)
			}
		}
	}

	if secondary == nil {
		remaining := p.cfg.HeaderTimeout - time.Since(start)
		if remaining <= 0 {
			p.abandonAttempt(primary, true)
			p.counters.headerTimeouts.Add(1)
			p.counters.errFallback.Add(1)
			writeAccelFallback(w)
			return
		}
		p.waitSingleAttempt(w, r, primary, remaining)
		return
	}

	// Phase 2: race primary and secondary until HedgeHeaderTimeout from request start.
	totalBudget := p.cfg.HedgeHeaderTimeout
	if totalBudget < p.cfg.HeaderTimeout {
		totalBudget = p.cfg.HeaderTimeout
	}
	remaining := totalBudget - time.Since(start)
	if remaining <= 0 {
		p.abandonAttempt(primary, true)
		p.abandonAttempt(secondary, true)
		p.counters.headerTimeouts.Add(1)
		p.counters.errFallback.Add(1)
		writeAccelFallback(w)
		return
	}

	totalTimer := time.NewTimer(remaining)
	defer stopTimer(totalTimer)

	for primary != nil || secondary != nil {
		var pCh <-chan attemptResult
		var sCh <-chan attemptResult
		if primary != nil {
			pCh = primary.done
		}
		if secondary != nil {
			sCh = secondary.done
		}

		select {
		case <-r.Context().Done():
			p.abandonAttempt(primary, false)
			p.abandonAttempt(secondary, false)
			p.counters.clientCancelled.Add(1)
			return
		case <-totalTimer.C:
			p.abandonAttempt(primary, true)
			p.abandonAttempt(secondary, true)
			p.counters.headerTimeouts.Add(1)
			p.counters.errFallback.Add(1)
			writeAccelFallback(w)
			return
		case res := <-pCh:
			primary.cleanedUp.Store(true)
			pSlot, pCancel := primary.slot, primary.cancel
			primary = nil
			if res.err == nil {
				p.abandonAttempt(secondary, false)
				p.streamResponse(w, r, res.resp, pSlot, pCancel)
				return
			}
			pCancel()
			p.pool.Release(pSlot, ReleaseFailure, errors.Is(res.err, errSlotClosed))
			if secondary == nil {
				p.counters.headerErrors.Add(1)
				p.counters.errFallback.Add(1)
				writeAccelFallback(w)
				return
			}
		case res := <-sCh:
			secondary.cleanedUp.Store(true)
			sSlot, sCancel := secondary.slot, secondary.cancel
			secondary = nil
			if res.err == nil {
				p.counters.hedgesWon.Add(1)
				p.abandonAttempt(primary, false)
				p.streamResponse(w, r, res.resp, sSlot, sCancel)
				return
			}
			sCancel()
			p.pool.Release(sSlot, ReleaseFailure, errors.Is(res.err, errSlotClosed))
			if primary == nil {
				p.counters.headerErrors.Add(1)
				p.counters.errFallback.Add(1)
				writeAccelFallback(w)
				return
			}
		}
	}
}

func (p *Proxy) waitSingleAttempt(w http.ResponseWriter, r *http.Request, att *upstreamAttempt, timeout time.Duration) {
	timer := time.NewTimer(timeout)
	select {
	case <-r.Context().Done():
		stopTimer(timer)
		p.abandonAttempt(att, false)
		p.counters.clientCancelled.Add(1)
		return
	case <-timer.C:
		p.abandonAttempt(att, true)
		if att.slot.IsFallback() {
			p.counters.fallbackHeaderTimeouts.Add(1)
		}
		p.counters.headerTimeouts.Add(1)
		p.counters.errFallback.Add(1)
		writeAccelFallback(w)
		return
	case res := <-att.done:
		stopTimer(timer)
		att.cleanedUp.Store(true)
		if res.err != nil {
			att.cancel()
			p.pool.Release(att.slot, ReleaseFailure, errors.Is(res.err, errSlotClosed))
			p.counters.headerErrors.Add(1)
			p.counters.errFallback.Add(1)
			writeAccelFallback(w)
			return
		}
		p.streamResponse(w, r, res.resp, att.slot, att.cancel)
	}
}

func stopTimer(t *time.Timer) {
	if !t.Stop() {
		select {
		case <-t.C:
		default:
		}
	}
}

type idleTimeoutReader struct {
	r        io.Reader
	timeout  time.Duration
	timer    *time.Timer
	timedOut atomic.Bool
}

func newIdleTimeoutReader(r io.Reader, timeout time.Duration, cancel context.CancelFunc) *idleTimeoutReader {
	ir := &idleTimeoutReader{
		r:       r,
		timeout: timeout,
	}
	ir.timer = time.AfterFunc(timeout, func() {
		ir.timedOut.Store(true)
		cancel()
	})
	return ir
}

func (ir *idleTimeoutReader) Read(p []byte) (int, error) {
	n, err := ir.r.Read(p)
	if n > 0 && !ir.timedOut.Load() {
		ir.timer.Reset(ir.timeout)
	}
	return n, err
}

func (ir *idleTimeoutReader) Stop() {
	ir.timer.Stop()
}

type flushWriter struct {
	w http.ResponseWriter
	f http.Flusher
}

func (fw flushWriter) Write(p []byte) (int, error) {
	n, err := fw.w.Write(p)
	if n > 0 && fw.f != nil {
		fw.f.Flush()
	}
	return n, err
}

func (p *Proxy) streamResponse(w http.ResponseWriter, r *http.Request, resp *http.Response, slot *Slot, reqCancel context.CancelFunc) {
	p.streamResponseMode(w, r, resp, slot, reqCancel, false, nil)
}

func (p *Proxy) streamResponseMode(w http.ResponseWriter, r *http.Request, resp *http.Response, slot *Slot, reqCancel context.CancelFunc, isWrite bool, writeCtx context.Context) {
	outcome := ReleaseOK
	slotDead := false
	defer func() {
		_ = resp.Body.Close()
		reqCancel()
		if slot != nil {
			p.pool.Release(slot, outcome, slotDead || slot.dead.Load())
		}
	}()

	// Collect dynamic hop-by-hop header names declared in upstream Connection header.
	connHop := make(map[string]struct{})
	for _, connVal := range resp.Header.Values("Connection") {
		for _, tok := range strings.Split(connVal, ",") {
			if name := strings.TrimSpace(tok); name != "" {
				connHop[textproto.CanonicalMIMEHeaderKey(name)] = struct{}{}
			}
		}
	}

	dst := w.Header()
	for k, vals := range resp.Header {
		canon := textproto.CanonicalMIMEHeaderKey(k)
		if strings.EqualFold(canon, accelRedirectHeader) {
			p.counters.upstreamAccelBlocked.Add(1)
			continue
		}
		if _, skip := hopByHopHeaders[canon]; skip {
			continue
		}
		if _, skip := connHop[canon]; skip {
			continue
		}
		copied := make([]string, len(vals))
		copy(copied, vals)
		dst[canon] = copied
	}

	w.WriteHeader(resp.StatusCode)

	ir := newIdleTimeoutReader(resp.Body, p.cfg.BodyIdleTimeout, reqCancel)
	defer ir.Stop()

	flusher, _ := w.(http.Flusher)
	_, copyErr := io.Copy(flushWriter{w: w, f: flusher}, ir)
	if copyErr == nil {
		if isWrite {
			if slot != nil {
				p.counters.writeFast.Add(1)
			} else {
				p.counters.writeFallback.Add(1)
			}
		} else {
			p.counters.fast.Add(1)
			if slot.IsFallback() {
				p.counters.fallbackServed.Add(1)
			}
		}
		return
	}

	if ir.timedOut.Load() || (isWrite && writeCtx != nil && errors.Is(writeCtx.Err(), context.DeadlineExceeded)) {
		outcome = ReleaseFailure
		if isWrite {
			p.counters.writeTimeouts.Add(1)
		} else {
			p.counters.bodyIdleTimeouts.Add(1)
		}
	} else if r.Context().Err() != nil {
		outcome = ReleaseNeutral
		p.counters.clientCancelled.Add(1)
	} else {
		outcome = ReleaseFailure
		slotDead = errors.Is(copyErr, errSlotClosed)
		if isWrite {
			p.counters.writeErrors.Add(1)
		} else {
			p.counters.bodyErrors.Add(1)
		}
	}

	// Abort the response stream so Nginx does not treat a truncated chunked
	// body as complete.
	if r.Context().Err() == nil {
		panic(http.ErrAbortHandler)
	}
}

func writeJSONError(w http.ResponseWriter, status int, code, message string) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(map[string]string{
		"error":   code,
		"message": message,
	})
}

func (p *Proxy) buildWriteOriginRequest(ctx context.Context, r *http.Request, limitBody bool) (*http.Request, error) {
	outURL := &url.URL{
		Scheme:   "https",
		Host:     p.cfg.OriginHost,
		Path:     r.URL.Path,
		RawPath:  r.URL.RawPath,
		RawQuery: r.URL.RawQuery,
	}
	var body io.ReadCloser
	if r.Body != nil && r.Body != http.NoBody && (r.ContentLength > 0 || r.ContentLength < 0) {
		if limitBody {
			body = struct {
				io.Reader
				io.Closer
			}{
				Reader: io.LimitReader(r.Body, p.cfg.MaxWriteBodyBytes+1),
				Closer: r.Body,
			}
		} else {
			body = r.Body
		}
	}
	outReq, err := http.NewRequestWithContext(ctx, r.Method, outURL.String(), body)
	if err != nil {
		return nil, err
	}
	outReq.Host = p.cfg.OriginHost
	outReq.ContentLength = r.ContentLength
	outReq.GetBody = nil
	for _, key := range forwardedWriteRequestHeaders {
		vals := r.Header.Values(key)
		if len(vals) == 0 {
			continue
		}
		canon := textproto.CanonicalMIMEHeaderKey(key)
		copied := make([]string, len(vals))
		copy(copied, vals)
		outReq.Header[canon] = copied
	}
	return outReq, nil
}

func (p *Proxy) serveWrite(w http.ResponseWriter, r *http.Request) {
	eligible := EligibleWrite(r, p.cfg.FastWrites, p.cfg.MaxWriteBodyBytes)
	var slot *Slot
	if eligible {
		acquired, status := p.pool.Acquire(0)
		if status == AcquireOK {
			slot = acquired
		}
	}
	if slot == nil {
		p.writeFallbackInFlight.Add(1)
		defer p.writeFallbackInFlight.Add(-1)
	}

	reqCtx, reqCancel := context.WithTimeout(r.Context(), p.cfg.WriteTimeout)
	outReq, err := p.buildWriteOriginRequest(reqCtx, r, eligible)
	if err != nil {
		reqCancel()
		if slot != nil {
			p.pool.Release(slot, ReleaseNeutral, false)
		}
		p.counters.writeErrors.Add(1)
		writeJSONError(w, http.StatusBadGateway, "write_request_error", "invalid upstream write request")
		return
	}

	tr := p.writeFallbackTransport
	if slot != nil {
		tr = slot.transport
	}

	// Fast-Once invariant: strictly one RoundTrip, no hedging, no 220ms header timeout,
	// no X-Accel-Redirect fallback, and no second attempt on failure.
	resp, rtErr := tr.RoundTrip(outReq)
	if rtErr != nil {
		reqCancel()
		clientCancelled := r.Context().Err() != nil && !errors.Is(reqCtx.Err(), context.DeadlineExceeded)
		if slot != nil {
			if clientCancelled {
				p.pool.Release(slot, ReleaseNeutral, false)
			} else {
				p.pool.Release(slot, ReleaseFailure, errors.Is(rtErr, errSlotClosed) || slot.dead.Load())
			}
		}
		if clientCancelled {
			p.counters.clientCancelled.Add(1)
			return
		}
		if errors.Is(rtErr, context.DeadlineExceeded) || errors.Is(reqCtx.Err(), context.DeadlineExceeded) {
			p.counters.writeTimeouts.Add(1)
			writeJSONError(w, http.StatusGatewayTimeout, "write_timeout", "upstream write timed out")
		} else {
			p.counters.writeErrors.Add(1)
			writeJSONError(w, http.StatusBadGateway, "write_upstream_error", "upstream write failed")
		}
		return
	}

	p.streamResponseMode(w, r, resp, slot, reqCancel, true, reqCtx)
}
