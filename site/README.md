# Skew Linux showcase site

A small Go program that serves the Skew Linux website. Standard library only,
no JavaScript, no web fonts, no third-party requests. Module:
`github.com/skewlinux/skew/site`.

## Run

```bash
cd site
go run .                 # http://localhost:8080 (or $PORT, or -addr :9000)
go test ./...            # tests
go vet ./...
```

Endpoints: `/` (home), `/guide/` (nested session), `/wallpapers/` (downloads), `/static/...` (embedded CSS, brand SVGs, wallpaper),
`/screenshots/<file>` (gallery images only), `/healthz`.

## Export a static copy

```bash
go run . -export ./public
```

This writes `index.html`, `guide/`, `wallpapers/`, `static/` and `screenshots/` into `./public`. Upload that
folder to any static host. Nothing in it needs the Go server.

## Add screenshots

Drop `.png`, `.jpg` or `.webp` files into `screenshots/`. The server reads that
folder on every request, so the gallery updates without a restart. Files are
ordered by name, and the caption comes from the name: `02-floating-vs-tiling.png`
shows as "Floating vs tiling". The first image is selected when the screenshot
gallery opens. See `screenshots/README.md`.

Use `-screenshots DIR` to read images from another directory.

## Brand assets

`static/brand/` holds copies of `branding/svg/skew-*.svg`, unchanged. Do not
redraw them; to update, copy the new canonical files over.

## Wallpaper collection

The gallery groups the entries in `wallpapers.json` by family. To refresh it,
copy `distro/wallpapers/manifest.json` to `site/wallpapers.json` and the matching
JPEGs from `distro/wallpapers/images/` to `site/static/brand/`. Rebuild the site
to embed both the catalog and the full-resolution downloads.
