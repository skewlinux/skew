package main

import (
	"bytes"
	"embed"
	"encoding/json"
	"fmt"
	"html/template"
	"io"
	"io/fs"
	"log/slog"
	"net/http"
	"os"
	"path"
	"regexp"
	"sort"
	"strings"
	"unicode"
	"unicode/utf8"
)

//go:embed templates/*.html
var templateFS embed.FS

//go:embed static
var staticFS embed.FS

// imageExtensions lists the only file types served from the screenshots directory.
var imageExtensions = map[string]bool{".png": true, ".jpg": true, ".webp": true}

// leadingOrder strips a filename's ordering prefix, such as "01-" or "07b-".
var leadingOrder = regexp.MustCompile(`^\d+[a-z]?-`)

// Shot is one screenshot in the gallery.
type Shot struct {
	File    string // file name inside the screenshots directory, e.g. 01-desktop.png
	URL     string // relative URL, works both when served and when exported
	Caption string // derived from the file name, e.g. "Desktop"
}

// captionFor derives a caption from a screenshot file name:
// "02-floating-vs-tiling.png" becomes "Floating vs tiling".
func captionFor(file string) string {
	base := strings.TrimSuffix(file, path.Ext(file))
	base = leadingOrder.ReplaceAllString(base, "")
	base = strings.NewReplacer("-", " ", "_", " ").Replace(base)
	base = strings.Join(strings.Fields(base), " ")
	if base == "" {
		return file
	}
	first, size := utf8.DecodeRuneInString(base)
	return string(unicode.ToUpper(first)) + base[size:]
}

// listScreenshots returns the image files in dir, sorted by file name.
// A missing directory is an empty gallery, not an error.
func listScreenshots(dir string) ([]Shot, error) {
	entries, err := os.ReadDir(dir)
	if err != nil {
		if os.IsNotExist(err) {
			return nil, nil
		}
		return nil, err
	}
	var shots []Shot
	for _, entry := range entries {
		if !entry.Type().IsRegular() || !imageExtensions[strings.ToLower(path.Ext(entry.Name()))] {
			continue
		}
		shots = append(shots, Shot{
			File:    entry.Name(),
			URL:     "screenshots/" + entry.Name(),
			Caption: captionFor(entry.Name()),
		})
	}
	sort.Slice(shots, func(i, j int) bool { return shots[i].File < shots[j].File })
	return shots, nil
}

//go:embed wallpapers.json
var wallpaperManifest []byte

type wallpaper struct {
	Slug   string
	Name   string
	Family string
}

type pageData struct {
	Motto      string
	Hero       *Shot
	Shots      []Shot
	Wallpapers map[string][]wallpaper
}

const motto = "One system, every workflow."

func buildPage(screenshotsDir string) (pageData, error) {
	shots, err := listScreenshots(screenshotsDir)
	if err != nil {
		return pageData{}, fmt.Errorf("list screenshots: %w", err)
	}
	data := pageData{Motto: motto}
	if len(shots) > 0 {
		data.Hero = &shots[0]
		data.Shots = shots[1:]
	}
	return data, nil
}

func parseTemplates() (*template.Template, error) {
	return template.ParseFS(templateFS, "templates/*.html")
}

// Directory names are shared by the HTTP routes and the static export.
var pages = map[string]string{
	"":           "index.html",
	"guide":      "guide.html",
	"wallpapers": "wallpapers.html",
}

func renderPage(tmpl *template.Template, name, screenshotsDir string) ([]byte, error) {
	var data pageData
	switch name {
	case "wallpapers.html":
		var images []wallpaper
		if err := json.Unmarshal(wallpaperManifest, &images); err != nil {
			return nil, fmt.Errorf("read wallpaper manifest: %w", err)
		}
		data.Wallpapers = make(map[string][]wallpaper)
		for _, image := range images {
			data.Wallpapers[image.Family] = append(data.Wallpapers[image.Family], image)
		}
	case "index.html":
		var err error
		data, err = buildPage(screenshotsDir)
		if err != nil {
			return nil, err
		}
	}
	var buf bytes.Buffer
	if err := tmpl.ExecuteTemplate(&buf, name, data); err != nil {
		return nil, fmt.Errorf("render %s: %w", name, err)
	}
	return buf.Bytes(), nil
}

// newHandler builds the HTTP handler. Screenshots are read from screenshotsDir on every request,
// so dropping a file into that directory updates the gallery without a restart.
func newHandler(screenshotsDir string) (http.Handler, error) {
	tmpl, err := parseTemplates()
	if err != nil {
		return nil, fmt.Errorf("parse templates: %w", err)
	}
	staticSub, err := fs.Sub(staticFS, "static")
	if err != nil {
		return nil, fmt.Errorf("static assets: %w", err)
	}

	mux := http.NewServeMux()

	for route, name := range pages {
		pattern := path.Join("/", route, "{$}")
		mux.HandleFunc("GET "+pattern, func(w http.ResponseWriter, r *http.Request) {
			page, err := renderPage(tmpl, name, screenshotsDir)
			if err != nil {
				slog.Error("render page", "name", name, "err", err)
				http.Error(w, "internal error", http.StatusInternalServerError)
				return
			}
			w.Header().Set("Content-Type", "text/html; charset=utf-8")
			w.Header().Set("Cache-Control", "no-cache")
			_, _ = w.Write(page)
		})
	}

	mux.Handle("GET /static/", withCache("public, max-age=86400",
		http.StripPrefix("/static/", http.FileServerFS(staticSub))))

	mux.HandleFunc("GET /screenshots/{name}", func(w http.ResponseWriter, r *http.Request) {
		serveScreenshot(w, r, screenshotsDir, r.PathValue("name"))
	})

	mux.HandleFunc("GET /healthz", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/plain; charset=utf-8")
		w.Header().Set("Cache-Control", "no-store")
		_, _ = io.WriteString(w, "ok\n")
	})

	return withSecurityHeaders(mux), nil
}

// serveScreenshot only serves names that appear in the directory listing, which rules out
// path traversal, sub-directories, and any file that is not a supported image.
func serveScreenshot(w http.ResponseWriter, r *http.Request, dir, name string) {
	shots, err := listScreenshots(dir)
	if err != nil {
		slog.Error("list screenshots", "err", err)
		http.Error(w, "internal error", http.StatusInternalServerError)
		return
	}
	for _, shot := range shots {
		if shot.File == name {
			w.Header().Set("Cache-Control", "no-cache")
			http.ServeFileFS(w, r, os.DirFS(dir), name)
			return
		}
	}
	http.NotFound(w, r)
}

func withCache(value string, next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Cache-Control", value)
		next.ServeHTTP(w, r)
	})
}

// withSecurityHeaders forbids anything but this origin, which keeps the page honest about making no third-party requests.
func withSecurityHeaders(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		h := w.Header()
		h.Set("Content-Security-Policy", "default-src 'none'; img-src 'self'; script-src 'self'; style-src 'self'; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
		h.Set("X-Content-Type-Options", "nosniff")
		h.Set("Referrer-Policy", "no-referrer")
		h.Set("X-Frame-Options", "DENY")
		next.ServeHTTP(w, r)
	})
}

// exportSite writes all pages, the static assets and the screenshots into dir,
// so the result can be hosted by any static file server.
func exportSite(dir, screenshotsDir string) error {
	tmpl, err := parseTemplates()
	if err != nil {
		return fmt.Errorf("parse templates: %w", err)
	}
	for route, name := range pages {
		page, err := renderPage(tmpl, name, screenshotsDir)
		if err != nil {
			return err
		}
		target := path.Join(dir, route)
		if err := os.MkdirAll(target, 0o755); err != nil {
			return err
		}
		if err := os.WriteFile(path.Join(target, "index.html"), page, 0o644); err != nil {
			return err
		}
	}

	if err := fs.WalkDir(staticFS, "static", func(name string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		data, err := fs.ReadFile(staticFS, name)
		if err != nil {
			return err
		}
		target := dir + "/" + name
		if err := os.MkdirAll(path.Dir(target), 0o755); err != nil {
			return err
		}
		return os.WriteFile(target, data, 0o644)
	}); err != nil {
		return fmt.Errorf("copy static assets: %w", err)
	}

	shots, err := listScreenshots(screenshotsDir)
	if err != nil {
		return err
	}
	if err := os.MkdirAll(dir+"/screenshots", 0o755); err != nil {
		return err
	}
	for _, shot := range shots {
		data, err := os.ReadFile(screenshotsDir + "/" + shot.File)
		if err != nil {
			return err
		}
		if err := os.WriteFile(dir+"/"+shot.URL, data, 0o644); err != nil {
			return err
		}
	}
	return nil
}
