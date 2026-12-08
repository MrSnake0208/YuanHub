package main

import (
	"context"
	"crypto/tls"
	"crypto/x509"
	"errors"
	"fmt"
	"io"
	"log"
	"maps"
	"math/rand"
	"net"
	"net/http"
	"net/url"
	"sync"
	"sync/atomic"
	"time"
)

var errSlotClosed = errors.New("screened slot connection closed")

const (
	emptyPoolProbeCooldown = 15 * time.Second
	slotTierFast           = "fast"
	slotTierFallback       = "fallback"
)

type AcquireStatus int

const (
	AcquireOK AcquireStatus = iota
	AcquireEmpty
	AcquireSaturated
)

type ReleaseOutcome int

const (
	ReleaseOK ReleaseOutcome = iota
	ReleaseNeutral
	ReleaseFailure
)

type PoolConfig struct {
	PrewarmBeforeRetire     time.Duration
	MaxExtraSlots           int
	FallbackProbeMaxLatency time.Duration
	FallbackPoolSize        int
	OriginAddr              string
	OriginHost              string
	ProbePath               string
	PoolSize                int
	MaxStreamsPerConn       int
	ProbeInterval           time.Duration
	MaxProbesPerMin         int
	ProbeConnectTimeout     time.Duration
	ProbeMaxLatency         time.Duration
	BreakerThreshold        int
	BreakerCooldown         time.Duration
	BreakerRepeatCooldown   time.Duration
	SlotMinTTL              time.Duration
	SlotJitterTTL           time.Duration
	MaintInterval           time.Duration
	KeepaliveIdle           time.Duration
	MaxConsecFailures       int
	RootCAs                 *x509.CertPool
}

func (c PoolConfig) withDefaults() PoolConfig {
	if c.OriginHost == "" {
		c.OriginHost = "api-hub.maayuan.top"
	}
	if c.ProbePath == "" {
		c.ProbePath = "/version"
	}
	if c.PoolSize <= 0 {
		c.PoolSize = 4
	}
	if c.MaxStreamsPerConn <= 0 {
		c.MaxStreamsPerConn = 6
	}
	if c.ProbeInterval <= 0 {
		c.ProbeInterval = 2 * time.Second
	}
	if c.MaxProbesPerMin <= 0 {
		c.MaxProbesPerMin = 10
	}
	if c.ProbeConnectTimeout <= 0 {
		c.ProbeConnectTimeout = 1200 * time.Millisecond
	}
	if c.ProbeMaxLatency <= 0 {
		c.ProbeMaxLatency = 90 * time.Millisecond
	}
	if c.BreakerThreshold <= 0 {
		c.BreakerThreshold = 10
	}
	if c.BreakerCooldown <= 0 {
		c.BreakerCooldown = 90 * time.Second
	}
	if c.BreakerRepeatCooldown <= 0 {
		c.BreakerRepeatCooldown = 120 * time.Second
	}
	if c.SlotMinTTL <= 0 {
		c.SlotMinTTL = 30 * time.Minute
	}
	if c.PrewarmBeforeRetire > 0 {
		if c.MaxExtraSlots <= 0 {
			c.MaxExtraSlots = 1
		}
		if c.PrewarmBeforeRetire >= c.SlotMinTTL {
			c.PrewarmBeforeRetire = c.SlotMinTTL / 2
		}
	}
	if c.FallbackProbeMaxLatency > c.ProbeMaxLatency {
		if c.FallbackPoolSize <= 0 {
			c.FallbackPoolSize = 2
		}
		c.FallbackPoolSize = min(c.FallbackPoolSize, c.PoolSize)
	}
	if c.SlotJitterTTL < 0 {
		c.SlotJitterTTL = 0
	}
	if c.MaintInterval <= 0 {
		c.MaintInterval = 15 * time.Second
	}
	if c.KeepaliveIdle <= 0 {
		c.KeepaliveIdle = 25 * time.Second
	}
	if c.MaxConsecFailures <= 0 {
		c.MaxConsecFailures = 2
	}
	return c
}

type Slot struct {
	tier         string
	id           uint64
	transport    *http.Transport
	dialed       atomic.Bool
	dialCount    atomic.Int32
	dead         atomic.Bool
	localAddr    atomic.Value // string
	proto        string
	protoMajor   int
	maxStreams   int
	probeLatency time.Duration
	createdAt    time.Time
	retireAt     time.Time

	// Fields below are guarded by Pool.mu.
	inFlight       int
	consecFailures int
	retireReason   string
	draining       bool
	closed         bool
	keepaliving    bool
	lastUsedAt     time.Time
}

func (s *Slot) IsFallback() bool { return s != nil && s.tier == slotTierFallback }

type SlotSnapshot struct {
	Tier           string `json:"tier"`
	Overdue        bool   `json:"overdue"`
	ID             uint64 `json:"id"`
	State          string `json:"state"`
	Proto          string `json:"proto"`
	ProbeMs        int64  `json:"probe_ms"`
	InFlight       int    `json:"in_flight"`
	MaxStreams     int    `json:"max_streams"`
	ConsecFailures int    `json:"consec_failures"`
	TTLRemainingS  int64  `json:"ttl_remaining_s"`
	LocalAddr      string `json:"local_addr,omitempty"`
}

type BreakerSnapshot struct {
	InCooldown          bool  `json:"in_cooldown"`
	Tripped             bool  `json:"tripped"`
	ConsecProbeFails    int   `json:"consec_probe_fails"`
	CooldownRemainingMs int64 `json:"cooldown_remaining_ms"`
	Trips               int64 `json:"trips"`
}

type emptyInterval struct {
	Start      time.Time `json:"start"`
	End        time.Time `json:"end"`
	DurationMs int64     `json:"duration_ms"`
	Reason     string    `json:"reason"`
}

type emptyWindow struct {
	seenNonEmpty  bool
	startedAt     time.Time
	reason        string
	count         int64
	totalDuration time.Duration
	recent        []emptyInterval
}

type emptyWindowSnapshot struct {
	Active            bool            `json:"active"`
	StartedAt         *time.Time      `json:"started_at"`
	CurrentDurationMs int64           `json:"current_duration_ms"`
	Count             int64           `json:"count"`
	TotalDurationMs   int64           `json:"total_duration_ms"`
	Recent            []emptyInterval `json:"recent"`
}

type emptyPoolSnapshot struct {
	Total emptyWindowSnapshot `json:"total"`
	Fast  emptyWindowSnapshot `json:"fast"`
}

type poolDiagnostics struct {
	SlotRetireReasons map[string]int64 `json:"slot_retire_reasons"`
	ProbeFailReasons  map[string]int64 `json:"probe_fail_reasons"`
}

type PoolSnapshot struct {
	FastReady       int               `json:"fast_ready"`
	FallbackReady   int               `json:"fallback_ready"`
	EmptyPool       emptyPoolSnapshot `json:"empty_pool"`
	Diagnostics     poolDiagnostics   `json:"diagnostics"`
	Ready           int               `json:"ready"`
	Draining        int               `json:"draining"`
	TargetPoolSize  int               `json:"target_pool_size"`
	InFlight        int               `json:"in_flight"`
	Breaker         BreakerSnapshot   `json:"breaker"`
	Slots           []SlotSnapshot    `json:"slots"`
	ProbesAttempted int64             `json:"probes_attempted"`
	ProbesSucceeded int64             `json:"probes_succeeded"`
	ProbesRejected  int64             `json:"probes_rejected"`
}

type Pool struct {
	cfg PoolConfig

	mu               sync.Mutex
	emptyTotal       emptyWindow
	emptyFast        emptyWindow
	diagnostics      poolDiagnostics
	slots            []*Slot
	rrCursor         int
	nextSlotID       uint64
	lastProbeAt      time.Time
	probeTimestamps  []time.Time
	consecProbeFails int
	breakerTripped   bool
	cooldownUntil    time.Time

	probeMu   sync.Mutex
	probeWake chan struct{}

	ctx    context.Context
	cancel context.CancelFunc
	wg     sync.WaitGroup

	probesAttempted atomic.Int64
	probesSucceeded atomic.Int64
	probesRejected  atomic.Int64
	breakerTrips    atomic.Int64
}

func NewPool(cfg PoolConfig) *Pool {
	cfg = cfg.withDefaults()
	ctx, cancel := context.WithCancel(context.Background())
	return &Pool{
		cfg:         cfg,
		diagnostics: poolDiagnostics{SlotRetireReasons: make(map[string]int64), ProbeFailReasons: make(map[string]int64)},
		probeWake:   make(chan struct{}, 1),
		ctx:         ctx,
		cancel:      cancel,
	}
}

func (p *Pool) Start() {
	p.wg.Add(2)
	go func() {
		defer p.wg.Done()
		p.probeLoop()
	}()
	go func() {
		defer p.wg.Done()
		p.maintLoop()
	}()
}

func (p *Pool) Close() {
	p.cancel()
	p.wg.Wait()

	var events poolEvents
	p.mu.Lock()
	now := time.Now()
	for len(p.slots) > 0 {
		s := p.slots[len(p.slots)-1]
		markDrainingLocked(s, "shutdown")
		p.removeSlotLocked(s, now, &events)
	}
	p.updateEmptyStateLocked(now, "shutdown", &events)
	p.mu.Unlock()
	events.flush()
}

func (p *Pool) signalProbe() {
	select {
	case p.probeWake <- struct{}{}:
	default:
	}
}

func (p *Pool) newCandidateSlot() *Slot {
	s := &Slot{tier: slotTierFast}
	tlsCfg := &tls.Config{
		ServerName:         p.cfg.OriginHost,
		InsecureSkipVerify: false,
		NextProtos:         []string{"h2", "http/1.1"},
		MinVersion:         tls.VersionTLS12,
		RootCAs:            p.cfg.RootCAs,
	}
	s.transport = &http.Transport{
		ForceAttemptHTTP2:   true,
		MaxConnsPerHost:     1,
		MaxIdleConns:        1,
		MaxIdleConnsPerHost: 1,
		IdleConnTimeout:     90 * time.Second,
		DisableCompression:  true,
		TLSClientConfig:     tlsCfg,
		DialContext: func(ctx context.Context, network, addr string) (net.Conn, error) {
			return nil, errSlotClosed
		},
		DialTLSContext: func(ctx context.Context, network, _ string) (net.Conn, error) {
			if !s.dialed.CompareAndSwap(false, true) {
				s.dead.Store(true)
				return nil, errSlotClosed
			}
			s.dialCount.Add(1)
			d := &tls.Dialer{
				NetDialer: &net.Dialer{
					Timeout:   p.cfg.ProbeConnectTimeout,
					KeepAlive: 30 * time.Second,
				},
				Config: tlsCfg.Clone(),
			}
			conn, err := d.DialContext(ctx, "tcp", p.cfg.OriginAddr)
			if err != nil {
				s.dead.Store(true)
				return nil, err
			}
			if tc, ok := conn.(*tls.Conn); ok {
				if local := tc.LocalAddr(); local != nil {
					s.localAddr.Store(local.String())
				}
			}
			return conn, nil
		},
	}
	return s
}

func (p *Pool) buildProbeRequest(ctx context.Context) (*http.Request, error) {
	u, err := url.ParseRequestURI(p.cfg.ProbePath)
	if err != nil {
		return nil, err
	}
	u.Scheme = "https"
	u.Host = p.cfg.OriginHost
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, u.String(), nil)
	if err != nil {
		return nil, err
	}
	req.Host = p.cfg.OriginHost
	return req, nil
}

func (p *Pool) probeLoop() {
	for p.ctx.Err() == nil {
		need, wait := p.nextProbeDelay(time.Now())
		if !need {
			select {
			case <-p.ctx.Done():
				return
			case <-p.probeWake:
				continue
			}
		}
		if wait > 0 {
			timer := time.NewTimer(wait)
			select {
			case <-p.ctx.Done():
				timer.Stop()
				return
			case <-timer.C:
			case <-p.probeWake:
				if !timer.Stop() {
					select {
					case <-timer.C:
					default:
					}
				}
				continue
			}
		}
		p.ProbeOnce(p.ctx)
	}
}

func (p *Pool) pruneProbeTimestampsLocked(now time.Time) {
	cutoff := now.Add(-time.Minute)
	keep := 0
	for _, ts := range p.probeTimestamps {
		if ts.After(cutoff) {
			p.probeTimestamps[keep] = ts
			keep++
		}
	}
	p.probeTimestamps = p.probeTimestamps[:keep]
}

// An overdue fast slot can bridge the time until a replacement qualifies.
// Admission rotates the old slot under the same lock as adding the new one.
func (p *Pool) readyLocked(s *Slot, now time.Time) bool {
	return !s.draining && !s.closed && !s.dead.Load() && (now.Before(s.retireAt) ||
		(p.cfg.PrewarmBeforeRetire > 0 && !s.IsFallback() && s.consecFailures == 0))
}

type readyCounts struct {
	fast, fallback, stableFast int
	earliestPrewarmAt          time.Time
}

func (p *Pool) readyCountsLocked(now time.Time) (c readyCounts) {
	for _, s := range p.slots {
		if !p.readyLocked(s, now) {
			continue
		}
		if s.IsFallback() {
			c.fallback++
			continue
		}
		c.fast++
		at := s.retireAt.Add(-p.cfg.PrewarmBeforeRetire)
		if now.Before(at) {
			c.stableFast++
			if c.earliestPrewarmAt.IsZero() || at.Before(c.earliestPrewarmAt) {
				c.earliestPrewarmAt = at
			}
		}
	}
	return c
}

func (p *Pool) needsProbeLocked(now time.Time) bool {
	c := p.readyCountsLocked(now)
	return c.fast < p.cfg.PoolSize || (p.cfg.PrewarmBeforeRetire > 0 &&
		c.stableFast < p.cfg.PoolSize && c.fast < p.cfg.PoolSize+p.cfg.MaxExtraSlots)
}

func (p *Pool) probeCooldownUntilLocked(ready int) time.Time {
	if ready == 0 {
		retryAt := p.lastProbeAt.Add(emptyPoolProbeCooldown)
		if retryAt.Before(p.cooldownUntil) {
			return retryAt
		}
	}
	return p.cooldownUntil
}

func (p *Pool) nextProbeDelay(now time.Time) (bool, time.Duration) {
	p.mu.Lock()
	defer p.mu.Unlock()

	c := p.readyCountsLocked(now)
	if !p.needsProbeLocked(now) {
		if p.cfg.PrewarmBeforeRetire > 0 && !c.earliestPrewarmAt.IsZero() {
			return true, c.earliestPrewarmAt.Sub(now)
		}
		return false, 0
	}
	if until := p.probeCooldownUntilLocked(c.fast + c.fallback); now.Before(until) {
		return true, until.Sub(now)
	}

	var wait time.Duration
	if !p.lastProbeAt.IsZero() {
		if d := p.cfg.ProbeInterval - now.Sub(p.lastProbeAt); d > wait {
			wait = d
		}
	}
	p.pruneProbeTimestampsLocked(now)
	if len(p.probeTimestamps) >= p.cfg.MaxProbesPerMin {
		if d := p.probeTimestamps[0].Add(time.Minute).Sub(now); d > wait {
			wait = d
		}
	}
	return true, wait
}

// ProbeOnce runs at most one serial candidate screening probe if the pool needs
// capacity and is outside breaker cooldown and rate limits. Returns true if a
// new screened slot was added to the pool.
func (p *Pool) ProbeOnce(ctx context.Context) bool {
	p.probeMu.Lock()
	defer p.probeMu.Unlock()

	var events poolEvents
	p.mu.Lock()
	now := time.Now()
	c := p.readyCountsLocked(now)
	p.pruneProbeTimestampsLocked(now)
	p.updateEmptyStateLocked(now, "probe", &events)
	if p.ctx.Err() != nil || ctx.Err() != nil || !p.needsProbeLocked(now) ||
		now.Before(p.probeCooldownUntilLocked(c.fast+c.fallback)) ||
		(!p.lastProbeAt.IsZero() && now.Sub(p.lastProbeAt) < p.cfg.ProbeInterval) || len(p.probeTimestamps) >= p.cfg.MaxProbesPerMin {
		p.mu.Unlock()
		events.flush()
		return false
	}
	allowFallback := p.cfg.FallbackProbeMaxLatency > p.cfg.ProbeMaxLatency &&
		c.fast == 0 && c.fallback < p.cfg.FallbackPoolSize
	p.probeTimestamps = append(p.probeTimestamps, now)
	p.mu.Unlock()
	events.flush()

	p.probesAttempted.Add(1)
	slot, result := p.screenCandidate(ctx, allowFallback)
	p.mu.Lock()
	finish := time.Now()
	p.lastProbeAt = finish
	c = p.readyCountsLocked(finish)
	if result.reason == "" {
		if p.ctx.Err() != nil || !p.needsProbeLocked(finish) ||
			(slot.IsFallback() && (c.fast > 0 || c.fallback >= p.cfg.FallbackPoolSize)) {
			result.reason = "pool_full_discard"
		}
	}
	if result.reason == "" {
		p.nextSlotID++
		slot.id = p.nextSlotID
		slot.createdAt = finish
		slot.lastUsedAt = finish
		jitter := time.Duration(0)
		if p.cfg.SlotJitterTTL > 0 {
			jitter = time.Duration(rand.Int63n(int64(p.cfg.SlotJitterTTL)))
		}
		slot.retireAt = finish.Add(p.cfg.SlotMinTTL + jitter)
		p.slots = append(p.slots, slot)
		if !slot.IsFallback() {
			p.rotateAfterAdmissionLocked(slot, finish, &events)
		}
		if p.breakerTripped {
			events.record("breaker_reset consec_fails=%d", p.consecProbeFails)
		}
		p.consecProbeFails = 0
		p.breakerTripped = false
		p.cooldownUntil = time.Time{}
		p.probesSucceeded.Add(1)
	} else {
		events.close = append(events.close, slot.transport)
		p.probesRejected.Add(1)
		if result.reason != "pool_full_discard" {
			p.consecProbeFails++
			if p.breakerTripped || p.consecProbeFails >= p.cfg.BreakerThreshold {
				cooldown := p.cfg.BreakerCooldown
				if p.breakerTripped {
					cooldown = p.cfg.BreakerRepeatCooldown
				}
				p.breakerTripped = true
				p.cooldownUntil = finish.Add(cooldown)
				p.breakerTrips.Add(1)
				events.record("breaker_trip consec_fails=%d retry_at=%s", p.consecProbeFails,
					p.probeCooldownUntilLocked(c.fast+c.fallback).Format(time.RFC3339Nano))
			}
		}
		p.diagnostics.ProbeFailReasons[result.reason]++
		errText := ""
		if result.err != nil {
			errText = result.err.Error()
		}
		events.record("probe_fail reason=%s ttfb_ms=%d status=%d allow_fallback=%v consec_fails=%d err=%q",
			result.reason, result.ttfb.Milliseconds(), result.status, allowFallback, p.consecProbeFails, errText)
	}
	p.updateEmptyStateLocked(finish, "probe", &events)
	p.mu.Unlock()
	events.flush()
	return result.reason == ""
}

func (p *Pool) rotateAfterAdmissionLocked(newSlot *Slot, now time.Time, events *poolEvents) {
	var fallback, nearExpiry *Slot
	for _, s := range p.slots {
		if s == newSlot || !p.readyLocked(s, now) {
			continue
		}
		if s.IsFallback() {
			if fallback == nil || s.retireAt.Before(fallback.retireAt) {
				fallback = s
			}
		} else if p.cfg.PrewarmBeforeRetire > 0 && !now.Before(s.retireAt.Add(-p.cfg.PrewarmBeforeRetire)) &&
			(nearExpiry == nil || s.retireAt.Before(nearExpiry.retireAt)) {
			nearExpiry = s
		}
	}
	old, reason := fallback, "replaced_by_fast"
	if old == nil {
		old, reason = nearExpiry, "prewarm_rotated"
	}
	if old != nil {
		markDrainingLocked(old, reason)
		if old.inFlight == 0 {
			p.removeSlotLocked(old, now, events)
		}
	}
}

func drainAndClose(body io.ReadCloser) {
	if body == nil {
		return
	}
	_, _ = io.Copy(io.Discard, io.LimitReader(body, 64*1024))
	_ = body.Close()
}

type probeResult struct {
	reason string
	status int
	ttfb   time.Duration
	err    error
}

func (p *Pool) probeStep(ctx context.Context, s *Slot, step string, timeout, limit time.Duration) probeResult {
	ctx, cancel := context.WithTimeout(ctx, timeout)
	defer cancel()
	errReason := step + "_err"
	if step == "step1" {
		errReason = "step1_dial_err"
	}
	req, err := p.buildProbeRequest(ctx)
	if err != nil {
		return probeResult{reason: errReason, err: err}
	}
	start := time.Now()
	resp, err := s.transport.RoundTrip(req)
	r := probeResult{ttfb: time.Since(start), err: err}
	if err != nil {
		r.reason = errReason
		if step != "step1" && s.dead.Load() {
			r.reason = step + "_dead"
		}
		return r
	}
	r.status = resp.StatusCode
	drainAndClose(resp.Body)
	switch {
	case r.status != http.StatusOK:
		r.reason = step + "_status"
	case s.dialCount.Load() != 1 || s.dead.Load():
		r.reason = step + "_dead"
	case limit > 0 && r.ttfb > limit:
		r.reason = step + "_slow"
	default:
		s.proto, s.protoMajor = resp.Proto, resp.ProtoMajor
	}
	return r
}

func (p *Pool) screenCandidate(ctx context.Context, allowFallback bool) (*Slot, probeResult) {
	s := p.newCandidateSlot()
	if r := p.probeStep(ctx, s, "step1", p.cfg.ProbeConnectTimeout, 0); r.reason != "" {
		return s, r
	}
	limit := p.cfg.ProbeMaxLatency
	if allowFallback {
		limit = p.cfg.FallbackProbeMaxLatency
	}
	timeout := min(limit+200*time.Millisecond, p.cfg.ProbeConnectTimeout)
	r := p.probeStep(ctx, s, "step2", timeout, limit)
	if r.reason != "" {
		return s, r
	}
	s.probeLatency = r.ttfb
	if r.ttfb > p.cfg.ProbeMaxLatency {
		r = p.probeStep(ctx, s, "step3", timeout, limit)
		if r.reason != "" {
			return s, r
		}
		s.tier = slotTierFallback
		s.probeLatency = max(s.probeLatency, r.ttfb)
	}
	s.maxStreams = 1
	if s.protoMajor == 2 {
		s.maxStreams = p.cfg.MaxStreamsPerConn
	}
	return s, r
}

// Acquire prefers fast slots, then fallback slots, breaking equal loads by round robin.
func (p *Pool) Acquire(excludeSlotID uint64) (*Slot, AcquireStatus) {
	return p.acquire(excludeSlotID, false)
}

// AcquireFast reserves a distinct fast slot for a hedge.
func (p *Pool) AcquireFast(excludeSlotID uint64) (*Slot, AcquireStatus) {
	return p.acquire(excludeSlotID, true)
}

func (p *Pool) acquire(excludeSlotID uint64, fastOnly bool) (*Slot, AcquireStatus) {
	var events poolEvents
	p.mu.Lock()
	now := time.Now()
	n := len(p.slots)
	var best *Slot
	status := AcquireEmpty
	reason := "acquire"
	bestIdx := -1
	for i := 0; i < n; i++ {
		idx := (p.rrCursor + i) % n
		s := p.slots[idx]
		if p.retireUnavailableLocked(s, now) {
			reason = s.retireReason
		}
		if s.draining || s.id == excludeSlotID || (fastOnly && s.IsFallback()) {
			continue
		}
		status = AcquireSaturated
		if s.inFlight >= s.maxStreams {
			continue
		}
		if best == nil || (best.IsFallback() && !s.IsFallback()) ||
			(best.IsFallback() == s.IsFallback() && s.inFlight < best.inFlight) {
			best, bestIdx = s, idx
		}
	}
	if best != nil {
		best.inFlight++
		p.rrCursor = (bestIdx + 1) % n
		status = AcquireOK
	}
	p.updateEmptyStateLocked(now, reason, &events)
	p.mu.Unlock()
	events.flush()
	if reason != "acquire" {
		p.signalProbe()
	}
	return best, status
}

func markDrainingLocked(s *Slot, reason string) {
	if !s.draining {
		s.draining = true
		s.retireReason = reason
	}
}

// A healthy overdue fast slot stays in use unless there is spare fast capacity.
func (p *Pool) retireUnavailableLocked(s *Slot, now time.Time) bool {
	if s.draining {
		return false
	}
	if s.dead.Load() {
		markDrainingLocked(s, "dead")
	} else if !now.Before(s.retireAt) && (!p.readyLocked(s, now) || p.readyCountsLocked(now).fast > p.cfg.PoolSize) {
		markDrainingLocked(s, "ttl")
	}
	return s.draining
}

// ReleaseNeutral preserves failure state (e.g. a client cancel or hedge loser).
func (p *Pool) Release(s *Slot, outcome ReleaseOutcome, dead bool) {
	if s != nil {
		p.finishUse(s, outcome, dead, false)
	}
}

func (p *Pool) finishUse(s *Slot, outcome ReleaseOutcome, dead, keepalive bool) {
	var events poolEvents
	p.mu.Lock()
	now := time.Now()
	if keepalive {
		s.keepaliving = false
	}
	if s.inFlight > 0 {
		s.inFlight--
	}
	expiredWithFailures := !now.Before(s.retireAt) && s.consecFailures > 0
	switch outcome {
	case ReleaseOK:
		s.consecFailures = 0
		s.lastUsedAt = now
	case ReleaseFailure:
		s.consecFailures++
	}
	if dead || s.dead.Load() {
		markDrainingLocked(s, "dead")
	} else if s.consecFailures >= p.cfg.MaxConsecFailures {
		reason := "req_consec_failures"
		if keepalive {
			reason = "keepalive_consec_failures"
		}
		markDrainingLocked(s, reason)
	} else if expiredWithFailures {
		markDrainingLocked(s, "ttl")
	} else {
		p.retireUnavailableLocked(s, now)
	}
	reason := "release"
	needProbe := s.draining
	if needProbe {
		reason = s.retireReason
		if s.inFlight == 0 && !s.closed {
			p.removeSlotLocked(s, now, &events)
		}
	}
	p.updateEmptyStateLocked(now, reason, &events)
	p.mu.Unlock()
	events.flush()
	if needProbe {
		p.signalProbe()
	}
}

// Collect only transition events under mu; never log or close a transport there.
type poolEvents struct {
	lines []string
	close []*http.Transport
}

func (e *poolEvents) record(format string, args ...any) {
	e.lines = append(e.lines, fmt.Sprintf(format, args...))
}

func (e *poolEvents) flush() {
	for _, tr := range e.close {
		tr.CloseIdleConnections()
	}
	for _, line := range e.lines {
		log.Printf("%s", line)
	}
	*e = poolEvents{}
}

func (p *Pool) removeSlotLocked(s *Slot, now time.Time, events *poolEvents) {
	for i, slot := range p.slots {
		if slot != s {
			continue
		}
		s.closed = true
		events.close = append(events.close, s.transport)
		copy(p.slots[i:], p.slots[i+1:])
		p.slots[len(p.slots)-1] = nil
		p.slots = p.slots[:len(p.slots)-1]
		if p.rrCursor >= len(p.slots) {
			p.rrCursor = 0
		}
		p.diagnostics.SlotRetireReasons[s.retireReason]++
		c := p.readyCountsLocked(now)
		local, _ := s.localAddr.Load().(string)
		events.record("slot_retire id=%d tier=%s reason=%s age_s=%d probe_ms=%d consec_failures=%d local=%s fast_ready=%d fallback_ready=%d",
			s.id, s.tier, s.retireReason, int64(now.Sub(s.createdAt).Seconds()), s.probeLatency.Milliseconds(),
			s.consecFailures, local, c.fast, c.fallback)
		return
	}
}

func (p *Pool) updateEmptyStateLocked(now time.Time, reason string, events *poolEvents) {
	c := p.readyCountsLocked(now)
	p.emptyTotal.observe("total", c.fast+c.fallback, now, reason, events)
	p.emptyFast.observe("fast", c.fast, now, reason, events)
}

func (w *emptyWindow) observe(kind string, ready int, now time.Time, reason string, events *poolEvents) {
	if ready == 0 {
		if w.seenNonEmpty && w.startedAt.IsZero() {
			w.startedAt, w.reason = now, reason
			events.record("empty_pool_start kind=%s at=%s reason=%s", kind, now.Format(time.RFC3339Nano), reason)
		}
		return
	}
	w.seenNonEmpty = true
	if w.startedAt.IsZero() {
		return
	}
	d := now.Sub(w.startedAt)
	w.count++
	w.totalDuration += d
	if len(w.recent) == 20 {
		copy(w.recent, w.recent[1:])
		w.recent = w.recent[:19]
	}
	w.recent = append(w.recent, emptyInterval{Start: w.startedAt, End: now, DurationMs: d.Milliseconds(), Reason: w.reason})
	events.record("empty_pool_end kind=%s start=%s end=%s duration_ms=%d reason=%s", kind,
		w.startedAt.Format(time.RFC3339Nano), now.Format(time.RFC3339Nano), d.Milliseconds(), w.reason)
	w.startedAt, w.reason = time.Time{}, ""
}

func (w *emptyWindow) snapshot(now time.Time) emptyWindowSnapshot {
	s := emptyWindowSnapshot{
		Count: w.count, TotalDurationMs: w.totalDuration.Milliseconds(),
		Recent: append([]emptyInterval{}, w.recent...),
	}
	if !w.startedAt.IsZero() {
		start := w.startedAt
		s.Active, s.StartedAt, s.CurrentDurationMs = true, &start, now.Sub(start).Milliseconds()
	}
	return s
}

func (p *Pool) maintLoop() {
	ticker := time.NewTicker(p.cfg.MaintInterval)
	defer ticker.Stop()
	for {
		select {
		case <-p.ctx.Done():
			return
		case <-ticker.C:
			p.RunMaintenance(p.ctx)
		}
	}
}

// RunMaintenance cleans up retired/dead slots and sends lightweight GET /version
// keepalives on healthy slots idle longer than KeepaliveIdle.
func (p *Pool) RunMaintenance(ctx context.Context) {
	var events poolEvents
	var keepaliveTargets []*Slot
	p.mu.Lock()
	now := time.Now()
	reason := "maintenance"
	for i := 0; i < len(p.slots); {
		s := p.slots[i]
		if p.retireUnavailableLocked(s, now) {
			reason = s.retireReason
		}
		if s.draining && s.inFlight == 0 {
			p.removeSlotLocked(s, now, &events)
			continue
		}
		if !s.draining && !s.keepaliving && s.inFlight == 0 && now.Sub(s.lastUsedAt) >= p.cfg.KeepaliveIdle {
			s.keepaliving = true
			s.inFlight++
			keepaliveTargets = append(keepaliveTargets, s)
		}
		i++
	}
	needProbe := p.needsProbeLocked(now)
	p.updateEmptyStateLocked(now, reason, &events)
	p.mu.Unlock()
	events.flush()
	if needProbe {
		p.signalProbe()
	}
	for _, s := range keepaliveTargets {
		kaLimit := max(2*p.cfg.ProbeMaxLatency, 200*time.Millisecond)
		if s.IsFallback() {
			kaLimit = max(2*p.cfg.FallbackProbeMaxLatency, 600*time.Millisecond)
		}
		ok, dead := p.keepaliveSlot(ctx, s, kaLimit)
		p.finishKeepalive(s, ok, dead)
	}
}

func (p *Pool) keepaliveSlot(ctx context.Context, s *Slot, limit time.Duration) (bool, bool) {
	reqCtx, cancel := context.WithTimeout(ctx, limit)
	defer cancel()
	req, err := p.buildProbeRequest(reqCtx)
	if err != nil {
		return false, false
	}
	start := time.Now()
	resp, err := s.transport.RoundTrip(req)
	elapsed := time.Since(start)
	if err != nil {
		return false, errors.Is(err, errSlotClosed) || s.dead.Load()
	}
	status := resp.StatusCode
	drainAndClose(resp.Body)
	if status != http.StatusOK || elapsed > limit || s.dead.Load() || s.dialCount.Load() != 1 {
		return false, s.dead.Load()
	}
	return true, false
}

func (p *Pool) finishKeepalive(s *Slot, ok bool, dead bool) {
	outcome := ReleaseFailure
	if ok {
		outcome = ReleaseOK
	}
	p.finishUse(s, outcome, dead, true)
}

func (p *Pool) Snapshot() PoolSnapshot {
	var events poolEvents
	p.mu.Lock()
	now := time.Now()

	snap := PoolSnapshot{
		Diagnostics: poolDiagnostics{SlotRetireReasons: maps.Clone(p.diagnostics.SlotRetireReasons),
			ProbeFailReasons: maps.Clone(p.diagnostics.ProbeFailReasons)},
		TargetPoolSize:  p.cfg.PoolSize,
		Slots:           make([]SlotSnapshot, 0, len(p.slots)),
		ProbesAttempted: p.probesAttempted.Load(),
		ProbesSucceeded: p.probesSucceeded.Load(),
		ProbesRejected:  p.probesRejected.Load(),
		Breaker: BreakerSnapshot{
			Tripped:          p.breakerTripped,
			ConsecProbeFails: p.consecProbeFails,
			Trips:            p.breakerTrips.Load(),
		},
	}

	reason := "unavailable"
	for _, s := range p.slots {
		state := "ready"
		if !p.readyLocked(s, now) {
			state = "draining"
			snap.Draining++
			switch {
			case s.draining:
				reason = s.retireReason
			case s.dead.Load():
				reason = "dead"
			default:
				reason = "ttl"
			}
		} else {
			snap.Ready++
			if s.IsFallback() {
				snap.FallbackReady++
			} else {
				snap.FastReady++
			}
		}
		snap.InFlight += s.inFlight
		ttlRem := int64(0)
		if now.Before(s.retireAt) {
			ttlRem = int64(s.retireAt.Sub(now).Seconds())
		}
		localAddr, _ := s.localAddr.Load().(string)
		snap.Slots = append(snap.Slots, SlotSnapshot{
			ID:             s.id,
			Tier:           s.tier,
			Overdue:        state == "ready" && !now.Before(s.retireAt),
			State:          state,
			Proto:          s.proto,
			ProbeMs:        s.probeLatency.Milliseconds(),
			InFlight:       s.inFlight,
			MaxStreams:     s.maxStreams,
			ConsecFailures: s.consecFailures,
			TTLRemainingS:  ttlRem,
			LocalAddr:      localAddr,
		})
	}

	if until := p.probeCooldownUntilLocked(snap.Ready); now.Before(until) {
		snap.Breaker.InCooldown = true
		snap.Breaker.CooldownRemainingMs = until.Sub(now).Milliseconds()
	}
	p.emptyTotal.observe("total", snap.Ready, now, reason, &events)
	p.emptyFast.observe("fast", snap.FastReady, now, reason, &events)
	snap.EmptyPool = emptyPoolSnapshot{Total: p.emptyTotal.snapshot(now), Fast: p.emptyFast.snapshot(now)}
	p.mu.Unlock()
	events.flush()
	return snap
}
