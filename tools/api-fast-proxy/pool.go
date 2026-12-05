package main

import (
	"context"
	"crypto/tls"
	"crypto/x509"
	"errors"
	"io"
	"math/rand"
	"net"
	"net/http"
	"net/url"
	"sync"
	"sync/atomic"
	"time"
)

var errSlotClosed = errors.New("screened slot connection closed")

const emptyPoolProbeCooldown = 15 * time.Second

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
	OriginAddr            string
	OriginHost            string
	ProbePath             string
	PoolSize              int
	MaxStreamsPerConn     int
	ProbeInterval         time.Duration
	MaxProbesPerMin       int
	ProbeConnectTimeout   time.Duration
	ProbeMaxLatency       time.Duration
	BreakerThreshold      int
	BreakerCooldown       time.Duration
	BreakerRepeatCooldown time.Duration
	SlotMinTTL            time.Duration
	SlotJitterTTL         time.Duration
	MaintInterval         time.Duration
	KeepaliveIdle         time.Duration
	MaxConsecFailures     int
	RootCAs               *x509.CertPool
}

func (c PoolConfig) withDefaults() PoolConfig {
	if c.OriginAddr == "" {
		c.OriginAddr = "origin.invalid:443"
	}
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
	draining       bool
	closed         bool
	keepaliving    bool
	lastUsedAt     time.Time
}

type SlotSnapshot struct {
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

type PoolSnapshot struct {
	Ready           int             `json:"ready"`
	Draining        int             `json:"draining"`
	TargetPoolSize  int             `json:"target_pool_size"`
	InFlight        int             `json:"in_flight"`
	Breaker         BreakerSnapshot `json:"breaker"`
	Slots           []SlotSnapshot  `json:"slots"`
	ProbesAttempted int64           `json:"probes_attempted"`
	ProbesSucceeded int64           `json:"probes_succeeded"`
	ProbesRejected  int64           `json:"probes_rejected"`
}

type Pool struct {
	cfg PoolConfig

	mu               sync.Mutex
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
		cfg:       cfg,
		probeWake: make(chan struct{}, 1),
		ctx:       ctx,
		cancel:    cancel,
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

	p.mu.Lock()
	toClose := make([]*http.Transport, 0, len(p.slots))
	for _, s := range p.slots {
		if !s.closed {
			s.closed = true
			s.draining = true
			toClose = append(toClose, s.transport)
		}
	}
	p.slots = nil
	p.mu.Unlock()

	for _, tr := range toClose {
		tr.CloseIdleConnections()
	}
}

func (p *Pool) signalProbe() {
	select {
	case p.probeWake <- struct{}{}:
	default:
	}
}

func (p *Pool) newCandidateSlot() *Slot {
	s := &Slot{}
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
	for {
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

func (p *Pool) healthyCountLocked(now time.Time) int {
	count := 0
	for _, s := range p.slots {
		if !s.draining && !s.dead.Load() && now.Before(s.retireAt) {
			count++
		}
	}
	return count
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

	ready := p.healthyCountLocked(now)
	if ready >= p.cfg.PoolSize {
		return false, 0
	}
	if until := p.probeCooldownUntilLocked(ready); now.Before(until) {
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
// new fast slot was added to the pool.
func (p *Pool) ProbeOnce(ctx context.Context) bool {
	p.probeMu.Lock()
	defer p.probeMu.Unlock()

	now := time.Now()
	p.mu.Lock()
	if p.ctx.Err() != nil || ctx.Err() != nil {
		p.mu.Unlock()
		return false
	}
	ready := p.healthyCountLocked(now)
	if ready >= p.cfg.PoolSize {
		p.mu.Unlock()
		return false
	}
	if now.Before(p.probeCooldownUntilLocked(ready)) {
		p.mu.Unlock()
		return false
	}
	if !p.lastProbeAt.IsZero() && now.Sub(p.lastProbeAt) < p.cfg.ProbeInterval {
		p.mu.Unlock()
		return false
	}
	p.pruneProbeTimestampsLocked(now)
	if len(p.probeTimestamps) >= p.cfg.MaxProbesPerMin {
		p.mu.Unlock()
		return false
	}
	p.probeTimestamps = append(p.probeTimestamps, now)
	p.mu.Unlock()

	p.probesAttempted.Add(1)
	slot, ok := p.screenCandidate(ctx)
	finish := time.Now()

	var discard *http.Transport
	p.mu.Lock()
	p.lastProbeAt = finish
	if ok && p.ctx.Err() == nil && p.healthyCountLocked(finish) < p.cfg.PoolSize {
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
		p.consecProbeFails = 0
		p.breakerTripped = false
		p.cooldownUntil = time.Time{}
		p.probesSucceeded.Add(1)
		p.mu.Unlock()
		return true
	}
	if slot != nil {
		discard = slot.transport
	}
	if !ok {
		p.probesRejected.Add(1)
		p.consecProbeFails++
		if p.breakerTripped {
			p.cooldownUntil = finish.Add(p.cfg.BreakerRepeatCooldown)
			p.breakerTrips.Add(1)
		} else if p.consecProbeFails >= p.cfg.BreakerThreshold {
			p.breakerTripped = true
			p.cooldownUntil = finish.Add(p.cfg.BreakerCooldown)
			p.breakerTrips.Add(1)
		}
	}
	p.mu.Unlock()

	if discard != nil {
		discard.CloseIdleConnections()
	}
	return false
}

func drainAndClose(body io.ReadCloser) {
	if body == nil {
		return
	}
	_, _ = io.Copy(io.Discard, io.LimitReader(body, 64*1024))
	_ = body.Close()
}

func (p *Pool) screenCandidate(ctx context.Context) (*Slot, bool) {
	s := p.newCandidateSlot()

	// Step 1: initial connect + TLS handshake + warm GET /version.
	ctx1, cancel1 := context.WithTimeout(ctx, p.cfg.ProbeConnectTimeout)
	req1, err := p.buildProbeRequest(ctx1)
	if err != nil {
		cancel1()
		return s, false
	}
	resp1, err := s.transport.RoundTrip(req1)
	if err != nil {
		cancel1()
		return s, false
	}
	status1 := resp1.StatusCode
	drainAndClose(resp1.Body)
	cancel1()

	if status1 != http.StatusOK || s.dialCount.Load() != 1 || s.dead.Load() {
		return s, false
	}

	// Step 2: reused connection GET /version to measure real TTFB.
	step2Timeout := p.cfg.ProbeMaxLatency + 200*time.Millisecond
	if step2Timeout > p.cfg.ProbeConnectTimeout {
		step2Timeout = p.cfg.ProbeConnectTimeout
	}
	ctx2, cancel2 := context.WithTimeout(ctx, step2Timeout)
	req2, err := p.buildProbeRequest(ctx2)
	if err != nil {
		cancel2()
		return s, false
	}
	start := time.Now()
	resp2, err := s.transport.RoundTrip(req2)
	ttfb := time.Since(start)
	if err != nil {
		cancel2()
		return s, false
	}
	status := resp2.StatusCode
	proto := resp2.Proto
	protoMajor := resp2.ProtoMajor
	drainAndClose(resp2.Body)
	cancel2()

	if status != http.StatusOK || ttfb > p.cfg.ProbeMaxLatency || s.dialCount.Load() != 1 || s.dead.Load() {
		return s, false
	}

	s.proto = proto
	s.protoMajor = protoMajor
	s.probeLatency = ttfb
	if protoMajor == 2 {
		s.maxStreams = p.cfg.MaxStreamsPerConn
	} else {
		s.maxStreams = 1
	}
	return s, true
}

// Acquire picks a healthy, non-draining slot with available stream capacity
// using round-robin cursor + least in-flight streams. If excludeSlotID != 0,
// that slot is skipped (used by hedging to guarantee a distinct TCP connection).
func (p *Pool) Acquire(excludeSlotID uint64) (*Slot, AcquireStatus) {
	now := time.Now()
	p.mu.Lock()

	n := len(p.slots)
	if n == 0 {
		p.mu.Unlock()
		return nil, AcquireEmpty
	}

	hasHealthy := false
	retiredAny := false
	var best *Slot
	bestIdx := -1
	start := p.rrCursor % n

	for i := 0; i < n; i++ {
		idx := (start + i) % n
		s := p.slots[idx]
		if s.id == excludeSlotID {
			continue
		}
		if s.draining || s.dead.Load() {
			continue
		}
		if !now.Before(s.retireAt) {
			s.draining = true
			retiredAny = true
			continue
		}
		hasHealthy = true
		if s.inFlight >= s.maxStreams {
			continue
		}
		if best == nil || s.inFlight < best.inFlight {
			best = s
			bestIdx = idx
		}
	}

	var status AcquireStatus
	if best != nil {
		best.inFlight++
		p.rrCursor = (bestIdx + 1) % n
		status = AcquireOK
	} else if hasHealthy {
		status = AcquireSaturated
	} else {
		status = AcquireEmpty
	}
	p.mu.Unlock()

	if retiredAny {
		p.signalProbe()
	}
	return best, status
}

// Release returns a slot after a request completes.
// ReleaseOK resets consecFailures and refreshes lastUsedAt;
// ReleaseNeutral preserves failure state (used for client cancel / hedge loser);
// ReleaseFailure increments consecFailures and drains once >= MaxConsecFailures.
func (p *Pool) Release(s *Slot, outcome ReleaseOutcome, dead bool) {
	if s == nil {
		return
	}
	now := time.Now()
	var toClose *http.Transport
	needProbe := false

	p.mu.Lock()
	if s.inFlight > 0 {
		s.inFlight--
	}
	switch outcome {
	case ReleaseOK:
		s.consecFailures = 0
		s.lastUsedAt = now
	case ReleaseFailure:
		s.consecFailures++
		if dead || s.dead.Load() || s.consecFailures >= p.cfg.MaxConsecFailures {
			s.draining = true
			needProbe = true
		}
	case ReleaseNeutral:
		// Do not clear prior consecFailures or refresh lastUsedAt on a cancelled/uncompleted attempt.
	}
	if dead || s.dead.Load() || !now.Before(s.retireAt) {
		s.draining = true
		needProbe = true
	}
	if s.draining && s.inFlight == 0 && !s.closed {
		s.closed = true
		toClose = s.transport
		p.removeSlotLocked(s)
		needProbe = true
	}
	p.mu.Unlock()

	if toClose != nil {
		toClose.CloseIdleConnections()
	}
	if needProbe {
		p.signalProbe()
	}
}

func (p *Pool) removeSlotLocked(target *Slot) {
	for i, s := range p.slots {
		if s == target {
			copy(p.slots[i:], p.slots[i+1:])
			p.slots[len(p.slots)-1] = nil
			p.slots = p.slots[:len(p.slots)-1]
			if len(p.slots) == 0 {
				p.rrCursor = 0
			} else if p.rrCursor >= len(p.slots) {
				p.rrCursor = 0
			}
			return
		}
	}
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
	now := time.Now()
	var toClose []*http.Transport
	var keepaliveTargets []*Slot
	needProbe := false

	p.mu.Lock()
	remaining := p.slots[:0]
	for _, s := range p.slots {
		if s.dead.Load() || !now.Before(s.retireAt) {
			s.draining = true
		}
		if s.draining && s.inFlight == 0 && !s.closed {
			s.closed = true
			toClose = append(toClose, s.transport)
			continue
		}
		remaining = append(remaining, s)
		if !s.draining && !s.keepaliving && s.inFlight == 0 && now.Sub(s.lastUsedAt) >= p.cfg.KeepaliveIdle {
			s.keepaliving = true
			s.inFlight++
			keepaliveTargets = append(keepaliveTargets, s)
		}
	}
	clear(p.slots[len(remaining):])
	p.slots = remaining
	if len(p.slots) == 0 {
		p.rrCursor = 0
	} else if p.rrCursor >= len(p.slots) {
		p.rrCursor = 0
	}
	if p.healthyCountLocked(now) < p.cfg.PoolSize {
		needProbe = true
	}
	p.mu.Unlock()

	for _, tr := range toClose {
		tr.CloseIdleConnections()
	}

	kaLimit := 2 * p.cfg.ProbeMaxLatency
	if kaLimit < 200*time.Millisecond {
		kaLimit = 200 * time.Millisecond
	}
	for _, s := range keepaliveTargets {
		ok, dead := p.keepaliveSlot(ctx, s, kaLimit)
		p.finishKeepalive(s, ok, dead)
	}

	if needProbe {
		p.signalProbe()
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
	now := time.Now()
	var toClose *http.Transport
	needProbe := false

	p.mu.Lock()
	s.keepaliving = false
	if s.inFlight > 0 {
		s.inFlight--
	}
	if ok {
		s.consecFailures = 0
		s.lastUsedAt = now
	} else {
		s.consecFailures++
		if dead || s.dead.Load() || s.consecFailures >= p.cfg.MaxConsecFailures {
			s.draining = true
			needProbe = true
		}
	}
	if dead || s.dead.Load() || !now.Before(s.retireAt) {
		s.draining = true
		needProbe = true
	}
	if s.draining && s.inFlight == 0 && !s.closed {
		s.closed = true
		toClose = s.transport
		p.removeSlotLocked(s)
		needProbe = true
	}
	p.mu.Unlock()

	if toClose != nil {
		toClose.CloseIdleConnections()
	}
	if needProbe {
		p.signalProbe()
	}
}

func (p *Pool) Snapshot() PoolSnapshot {
	now := time.Now()
	p.mu.Lock()
	defer p.mu.Unlock()

	snap := PoolSnapshot{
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

	for _, s := range p.slots {
		state := "ready"
		if s.draining || s.dead.Load() || !now.Before(s.retireAt) {
			state = "draining"
			snap.Draining++
		} else {
			snap.Ready++
		}
		snap.InFlight += s.inFlight
		ttlRem := int64(0)
		if now.Before(s.retireAt) {
			ttlRem = int64(s.retireAt.Sub(now).Seconds())
		}
		localAddr, _ := s.localAddr.Load().(string)
		snap.Slots = append(snap.Slots, SlotSnapshot{
			ID:             s.id,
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
	return snap
}
