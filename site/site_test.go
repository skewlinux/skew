package main

import (
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

// fixtureDir builds a screenshots directory with the seeded file names, plus files that must never be served.
func fixtureDir(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	files := []string{
		"10-late-addition.webp",
		"01-desktop.png",
		"02-floating-vs-tiling.png",
		"03-system-menu.png",
		"07b-wallpaper.jpg",
		"README.md",
		"notes.txt",
		"04-tiling.PNG",
	}
	for _, name := range files {
		if err := os.WriteFile(filepath.Join(dir, name), []byte("fake image bytes for "+name), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.Mkdir(filepath.Join(dir, "05-folder.png"), 0o755); err != nil {
		t.Fatal(err)
	}
	// A secret next to the screenshots directory, to check that traversal cannot reach it.
	if err := os.WriteFile(filepath.Join(filepath.Dir(dir), "secret.txt"), []byte("secret"), 0o644); err != nil {
		t.Fatal(err)
	}
	return dir
}

func newTestServer(t *testing.T, dir string) *httptest.Server {
	t.Helper()
	handler, err := newHandler(dir)
	if err != nil {
		t.Fatal(err)
	}
	srv := httptest.NewServer(handler)
	t.Cleanup(srv.Close)
	return srv
}

func get(t *testing.T, srv *httptest.Server, path string) (*http.Response, string) {
	t.Helper()
	resp, err := http.Get(srv.URL + path)
	if err != nil {
		t.Fatal(err)
	}
	defer resp.Body.Close()
	body, err := io.ReadAll(resp.Body)
	if err != nil {
		t.Fatal(err)
	}
	return resp, string(body)
}

func TestIndexRendersMotto(t *testing.T) {
	srv := newTestServer(t, fixtureDir(t))
	resp, body := get(t, srv, "/")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("status = %d, want 200", resp.StatusCode)
	}
	if ct := resp.Header.Get("Content-Type"); !strings.HasPrefix(ct, "text/html") {
		t.Errorf("Content-Type = %q, want text/html", ct)
	}
	if !strings.Contains(body, "One system, every workflow.") {
		t.Error("index does not contain the motto")
	}
}

func TestIndexNotFoundForOtherPaths(t *testing.T) {
	srv := newTestServer(t, fixtureDir(t))
	if resp, _ := get(t, srv, "/nope"); resp.StatusCode != http.StatusNotFound {
		t.Errorf("status = %d, want 404", resp.StatusCode)
	}
}

func TestGalleryListsImagesInOrderWithCaptions(t *testing.T) {
	shots, err := listScreenshots(fixtureDir(t))
	if err != nil {
		t.Fatal(err)
	}
	var files, captions []string
	for _, s := range shots {
		files = append(files, s.File)
		captions = append(captions, s.Caption)
	}
	wantFiles := []string{"01-desktop.png", "02-floating-vs-tiling.png", "03-system-menu.png", "04-tiling.PNG", "07b-wallpaper.jpg", "10-late-addition.webp"}
	if !reflect.DeepEqual(files, wantFiles) {
		t.Errorf("files = %v\nwant    %v", files, wantFiles)
	}
	wantCaptions := []string{"Desktop", "Floating vs tiling", "System menu", "Tiling", "Wallpaper", "Late addition"}
	if !reflect.DeepEqual(captions, wantCaptions) {
		t.Errorf("captions = %v\nwant     %v", captions, wantCaptions)
	}
}

func TestGalleryRenderedInPage(t *testing.T) {
	srv := newTestServer(t, fixtureDir(t))
	_, body := get(t, srv, "/")
	first := strings.Index(body, "screenshots/01-desktop.png")
	second := strings.Index(body, "screenshots/02-floating-vs-tiling.png")
	if first < 0 || second < 0 || first > second {
		t.Fatalf("gallery images missing or out of order (%d, %d)", first, second)
	}
	if strings.Contains(body, "README.md") || strings.Contains(body, "notes.txt") {
		t.Error("non-image files appear in the page")
	}
	if !strings.Contains(body, "Floating vs tiling") {
		t.Error("derived caption missing from page")
	}
}

func TestScreenshotsServeOnlyListedImages(t *testing.T) {
	srv := newTestServer(t, fixtureDir(t))

	resp, body := get(t, srv, "/screenshots/01-desktop.png")
	if resp.StatusCode != http.StatusOK || body != "fake image bytes for 01-desktop.png" {
		t.Fatalf("listed image: status %d, body %q", resp.StatusCode, body)
	}
	if ct := resp.Header.Get("Content-Type"); ct != "image/png" {
		t.Errorf("Content-Type = %q, want image/png", ct)
	}

	rejected := []string{
		"/screenshots/README.md",
		"/screenshots/notes.txt",
		"/screenshots/05-folder.png",
		"/screenshots/missing.png",
		"/screenshots/..%2Fsecret.txt",
		"/screenshots/..%2F..%2Fsecret.txt",
		"/screenshots/%2e%2e%2fsecret.txt",
	}
	for _, path := range rejected {
		resp, body := get(t, srv, path)
		if resp.StatusCode == http.StatusOK {
			t.Errorf("%s: status 200, body %q; want it rejected", path, body)
		}
		if strings.Contains(body, "secret") || strings.Contains(body, "fake image") {
			t.Errorf("%s leaked content: %q", path, body)
		}
	}

	// Plain traversal is cleaned by the router before it reaches the handler: it must not succeed either.
	resp, body = get(t, srv, "/screenshots/../secret.txt")
	if resp.StatusCode == http.StatusOK || strings.Contains(body, "secret") {
		t.Errorf("plain traversal served content: status %d", resp.StatusCode)
	}
}

func TestHealthz(t *testing.T) {
	srv := newTestServer(t, fixtureDir(t))
	resp, body := get(t, srv, "/healthz")
	if resp.StatusCode != http.StatusOK || strings.TrimSpace(body) != "ok" {
		t.Errorf("healthz: status %d, body %q", resp.StatusCode, body)
	}
}

func TestStaticAssets(t *testing.T) {
	srv := newTestServer(t, fixtureDir(t))
	resp, _ := get(t, srv, "/static/styles.css")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("styles.css: status %d", resp.StatusCode)
	}
	if !strings.HasPrefix(resp.Header.Get("Content-Type"), "text/css") {
		t.Errorf("styles.css Content-Type = %q", resp.Header.Get("Content-Type"))
	}
	if cc := resp.Header.Get("Cache-Control"); !strings.Contains(cc, "max-age") {
		t.Errorf("styles.css Cache-Control = %q, want max-age", cc)
	}
	resp, body := get(t, srv, "/static/brand/skew-bird.svg")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "<svg") {
		t.Errorf("skew-bird.svg: status %d", resp.StatusCode)
	}
}

func TestSecurityHeaders(t *testing.T) {
	srv := newTestServer(t, fixtureDir(t))
	resp, _ := get(t, srv, "/")
	csp := resp.Header.Get("Content-Security-Policy")
	if !strings.Contains(csp, "default-src 'none'") || strings.Contains(csp, "http") {
		t.Errorf("Content-Security-Policy = %q", csp)
	}
	if !strings.Contains(csp, "script-src 'self';") || strings.Contains(csp, "unsafe-") {
		t.Errorf("expected only same-origin scripts, got %q", csp)
	}
	if resp.Header.Get("X-Content-Type-Options") != "nosniff" {
		t.Error("missing nosniff header")
	}
}

func TestMissingScreenshotsDirectoryIsEmptyGallery(t *testing.T) {
	srv := newTestServer(t, filepath.Join(t.TempDir(), "does-not-exist"))
	resp, body := get(t, srv, "/")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "No screenshots yet.") {
		t.Errorf("status %d, empty gallery message missing", resp.StatusCode)
	}
}

func TestExportWritesStaticSite(t *testing.T) {
	dir := fixtureDir(t)
	out := t.TempDir()
	if err := exportSite(out, dir); err != nil {
		t.Fatal(err)
	}
	index, err := os.ReadFile(filepath.Join(out, "index.html"))
	if err != nil {
		t.Fatalf("index.html not written: %v", err)
	}
	if !strings.Contains(string(index), "One system, every workflow.") {
		t.Error("exported index lacks the motto")
	}
	for _, rel := range []string{
		"guide/index.html",
		"wallpapers/index.html",
		"static/styles.css",
		"static/desktop.css",
		"static/desktop.js",
		"static/terminal.js",
		"static/tools.js",
		"static/dock/terminal.svg",
		"static/brand/skew-bird.svg",
		"static/brand/skew-lockup.svg",
		"static/brand/skew-wordmark.svg",
		"screenshots/01-desktop.png",
		"screenshots/10-late-addition.webp",
	} {
		if _, err := os.Stat(filepath.Join(out, rel)); err != nil {
			t.Errorf("export missing %s: %v", rel, err)
		}
	}
	for _, rel := range []string{"screenshots/README.md", "screenshots/notes.txt", "screenshots/05-folder.png", "secret.txt"} {
		if _, err := os.Stat(filepath.Join(out, rel)); err == nil {
			t.Errorf("export copied %s, which must not be published", rel)
		}
	}
}

func TestCaptionFor(t *testing.T) {
	cases := map[string]string{
		"01-desktop.png":            "Desktop",
		"02-floating-vs-tiling.png": "Floating vs tiling",
		"07b-wallpaper.jpg":         "Wallpaper",
		"gaming_mode-feedback.webp": "Gaming mode feedback",
		"  --  .png":                "  --  .png",
	}
	for file, want := range cases {
		if got := captionFor(file); got != want {
			t.Errorf("captionFor(%q) = %q, want %q", file, got, want)
		}
	}
}
