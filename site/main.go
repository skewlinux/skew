// Command site serves the Skew Linux showcase website, or exports it as a
// static copy that can be hosted anywhere.
//
// Usage:
//
//	go run .                       # serve on :8080 (or $PORT)
//	go run . -addr :9000           # serve on another address
//	go run . -export ./public      # write a static copy to ./public
//
// The site makes no third-party requests: every asset is embedded in the
// binary or read from the screenshots directory.
package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"
)

func main() {
	defaultAddr := ":8080"
	if port := os.Getenv("PORT"); port != "" {
		defaultAddr = ":" + port
	}

	addr := flag.String("addr", defaultAddr, "listen address (default :8080, or :$PORT)")
	screenshots := flag.String("screenshots", "./screenshots", "directory of screenshots (read at runtime)")
	export := flag.String("export", "", "write a static copy of the site to this directory and exit")
	flag.Parse()

	logger := slog.New(slog.NewTextHandler(os.Stderr, nil))
	slog.SetDefault(logger)

	if *export != "" {
		if err := exportSite(*export, *screenshots); err != nil {
			fmt.Fprintln(os.Stderr, "export:", err)
			os.Exit(1)
		}
		slog.Info("exported static site", "dir", *export)
		return
	}

	if err := serve(*addr, *screenshots); err != nil {
		fmt.Fprintln(os.Stderr, "serve:", err)
		os.Exit(1)
	}
}

// serve runs the HTTP server until SIGINT or SIGTERM, then shuts down gracefully.
func serve(addr, screenshotsDir string) error {
	handler, err := newHandler(screenshotsDir)
	if err != nil {
		return err
	}

	srv := &http.Server{
		Addr:              addr,
		Handler:           handler,
		ReadHeaderTimeout: 10 * time.Second,
		IdleTimeout:       60 * time.Second,
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	errc := make(chan error, 1)
	go func() {
		slog.Info("listening", "addr", addr, "screenshots", screenshotsDir)
		errc <- srv.ListenAndServe()
	}()

	select {
	case err := <-errc:
		if errors.Is(err, http.ErrServerClosed) {
			return nil
		}
		return err
	case <-ctx.Done():
	}

	slog.Info("shutting down")
	shutdownCtx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	if err := srv.Shutdown(shutdownCtx); err != nil {
		return fmt.Errorf("shutdown: %w", err)
	}
	return nil
}
