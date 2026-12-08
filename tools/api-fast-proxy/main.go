package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"log"
	"net"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"
)

func validateLoopbackListen(addr string) error {
	host, _, err := net.SplitHostPort(addr)
	if err != nil {
		return fmt.Errorf("invalid -listen address %q: %w", addr, err)
	}
	if host == "localhost" {
		return nil
	}
	ip := net.ParseIP(host)
	if ip == nil || !ip.IsLoopback() {
		return fmt.Errorf("-listen must bind to a loopback address, got %q", addr)
	}
	return nil
}

func main() {
	defaultPrivateReads := os.Getenv("YUANHUB_PRIVATE_READS") == "1"
	defaultFastWrites := os.Getenv("YUANHUB_FAST_WRITES") == "1"

	var (
		listenAddr            = flag.String("listen", "127.0.0.1:18786", "loopback listen address")
		originAddr            = flag.String("origin-addr", os.Getenv("YUANHUB_ORIGIN_ADDR"), "origin host:port to dial (or set YUANHUB_ORIGIN_ADDR)")
		originHost            = flag.String("origin-host", "api-hub.maayuan.top", "origin TLS SNI and HTTP Host header")
		probePath             = flag.String("probe-path", "/version", "lightweight probe path")
		poolSize              = flag.Int("pool-size", 4, "target healthy connection pool size")
		maxStreamsPerConn     = flag.Int("max-streams-per-conn", 6, "max concurrent HTTP/2 streams per slot")
		probeInterval         = flag.Duration("probe-interval", 2*time.Second, "minimum interval between serial probes")
		maxProbesPerMin       = flag.Int("max-probes-per-min", 10, "max candidate probes per 60s sliding window")
		probeConnectTimeout   = flag.Duration("probe-connect-timeout", 1200*time.Millisecond, "timeout for initial probe connect + TLS handshake")
		probeMaxMs            = flag.Int("probe-max-ms", 90, "max reused TTFB in milliseconds for candidate admission")
		fallbackProbeMaxMs    = flag.Int("fallback-probe-max-ms", 300, "max reused TTFB in ms for fallback slots; <= probe-max-ms disables")
		fallbackPoolSize      = flag.Int("fallback-pool-size", 2, "max fallback slots when no fast slot is ready")
		prewarmBeforeRetire   = flag.Duration("prewarm-before-retire", 2*time.Minute, "start screening replacements before TTL; 0 disables")
		maxExtraSlots         = flag.Int("max-extra-slots", 1, "extra fast slots allowed during prewarming")
		fallbackHeaderTimeout = flag.Duration("fallback-header-timeout", 950*time.Millisecond, "max wait for read response headers on a fallback slot")
		breakerThreshold      = flag.Int("breaker-threshold", 10, "consecutive probe failures before entering cooldown")
		breakerCooldown       = flag.Duration("breaker-cooldown", 90*time.Second, "initial circuit breaker cooldown duration")
		breakerRepeatCooldown = flag.Duration("breaker-repeat-cooldown", 120*time.Second, "cooldown duration if probe still fails after cooldown")
		slotMinTTL            = flag.Duration("slot-min-ttl", 30*time.Minute, "minimum slot lifetime before staggered rotation")
		slotJitterTTL         = flag.Duration("slot-jitter-ttl", 30*time.Minute, "random jitter added to slot-min-ttl")
		maintInterval         = flag.Duration("maint-interval", 15*time.Second, "background maintenance and keepalive scan interval")
		keepaliveIdle         = flag.Duration("keepalive-idle", 25*time.Second, "idle duration before sending keepalive GET /version")
		maxConsecFailures     = flag.Int("max-consec-failures", 4, "consecutive request/keepalive failures before retiring a slot")
		headerTimeout         = flag.Duration("header-timeout", 450*time.Millisecond, "max wait for upstream response headers")
		bodyIdleTimeout       = flag.Duration("body-idle-timeout", 5*time.Second, "max idle stall while streaming upstream response body")
		privateReads          = flag.Bool("private-reads", defaultPrivateReads, "enable authenticated read-only allowlist (or set YUANHUB_PRIVATE_READS=1)")
		fastWrites            = flag.Bool("fast-writes", defaultFastWrites, "enable Fast-Once non-retrying player write channel (or set YUANHUB_FAST_WRITES=1)")
		writeTimeout          = flag.Duration("write-timeout", 20*time.Second, "max total duration for a Fast-Once write request")
		maxWriteBody          = flag.Int64("max-write-body", defaultMaxWriteBodyBytes, "max request body size in bytes for Fast-Once writes")
		hedgeEnabled          = flag.Bool("hedge-enabled", false, "enable rate-limited hedging across two distinct slots")
		hedgeDelay            = flag.Duration("hedge-delay", 180*time.Millisecond, "delay before firing a hedged request on a second slot")
		hedgeHeaderTimeout    = flag.Duration("hedge-header-timeout", 320*time.Millisecond, "overall header timeout when hedging is active")
		hedgeMaxRatio         = flag.Float64("hedge-max-ratio", 0.10, "max fraction of fast-pool requests allowed to trigger hedging")
	)
	flag.Parse()

	host, port, err := net.SplitHostPort(*originAddr)
	if err != nil || host == "" || port == "" {
		log.Fatal("set -origin-addr or YUANHUB_ORIGIN_ADDR to the origin host:port")
	}

	if err := validateLoopbackListen(*listenAddr); err != nil {
		log.Fatal(err)
	}

	pool := NewPool(PoolConfig{
		OriginAddr:              *originAddr,
		OriginHost:              *originHost,
		ProbePath:               *probePath,
		PoolSize:                *poolSize,
		MaxStreamsPerConn:       *maxStreamsPerConn,
		ProbeInterval:           *probeInterval,
		MaxProbesPerMin:         *maxProbesPerMin,
		ProbeConnectTimeout:     *probeConnectTimeout,
		ProbeMaxLatency:         time.Duration(*probeMaxMs) * time.Millisecond,
		FallbackProbeMaxLatency: time.Duration(*fallbackProbeMaxMs) * time.Millisecond,
		FallbackPoolSize:        *fallbackPoolSize,
		PrewarmBeforeRetire:     *prewarmBeforeRetire,
		MaxExtraSlots:           *maxExtraSlots,
		BreakerThreshold:        *breakerThreshold,
		BreakerCooldown:         *breakerCooldown,
		BreakerRepeatCooldown:   *breakerRepeatCooldown,
		SlotMinTTL:              *slotMinTTL,
		SlotJitterTTL:           *slotJitterTTL,
		MaintInterval:           *maintInterval,
		KeepaliveIdle:           *keepaliveIdle,
		MaxConsecFailures:       *maxConsecFailures,
	})
	pool.Start()

	proxy := NewProxy(pool, ProxyConfig{
		OriginAddr:            *originAddr,
		OriginHost:            *originHost,
		PrivateReads:          *privateReads,
		FastWrites:            *fastWrites,
		HeaderTimeout:         *headerTimeout,
		FallbackHeaderTimeout: *fallbackHeaderTimeout,
		BodyIdleTimeout:       *bodyIdleTimeout,
		WriteTimeout:          *writeTimeout,
		MaxWriteBodyBytes:     *maxWriteBody,
		HedgeEnabled:          *hedgeEnabled,
		HedgeDelay:            *hedgeDelay,
		HedgeHeaderTimeout:    *hedgeHeaderTimeout,
		HedgeMaxRatio:         *hedgeMaxRatio,
	})

	srv := &http.Server{
		Addr:              *listenAddr,
		Handler:           proxy,
		ReadHeaderTimeout: 1500 * time.Millisecond,
		ReadTimeout:       5 * time.Second,
		// Keep server IdleTimeout longer than Nginx upstream keepalive_timeout (55s)
		// so Nginx closes idle loopback sockets first and avoids stale-keepalive 502s.
		IdleTimeout:    75 * time.Second,
		MaxHeaderBytes: 8192,
	}

	sigCh := make(chan os.Signal, 1)
	signal.Notify(sigCh, syscall.SIGINT, syscall.SIGTERM)
	shutdownDone := make(chan struct{})

	go func() {
		defer close(shutdownDone)
		sig, ok := <-sigCh
		if !ok {
			return
		}
		log.Printf("received signal %s, shutting down", sig)
		shutdownCtx, cancel := context.WithTimeout(context.Background(), 22*time.Second)
		defer cancel()
		_ = srv.Shutdown(shutdownCtx)
		proxy.Close()
		pool.Close()
	}()

	log.Printf("yuanhub api-fast-proxy listening on %s -> %s (%s), pool=%d, private_reads=%v, fast_writes=%v, hedge=%v",
		*listenAddr, *originAddr, *originHost, *poolSize, *privateReads, *fastWrites, *hedgeEnabled)

	err = srv.ListenAndServe()
	if err != nil && !errors.Is(err, http.ErrServerClosed) {
		signal.Stop(sigCh)
		close(sigCh)
		proxy.Close()
		pool.Close()
		log.Fatalf("server error: %v", err)
	}
	<-shutdownDone
}
