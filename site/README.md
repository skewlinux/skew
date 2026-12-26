# Skew Linux showcase site

A small Go program that serves the Skew Linux website. Go standard library and
local JavaScript modules, with no build step, web fonts or third-party requests. Module:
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

## Desktop preview

The dock opens a layout tour, simulated terminal, screenshot viewer, wallpaper
picker and display settings. Drag the title bar to move a window, double-click
to maximize or restore, and press Escape to close. Type `help` in the terminal
to list its local demo commands. It never runs system commands. Appearance
preferences stay in the browser. Without JavaScript, the dock links to the
corresponding page or section and the layout previews still work.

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

The dock, layout preview, and window controls use the Skew M11 icons from
`themed/src/icons.rs` at `ca10016`. The SVG sprite in `static/dock/skew.svg`
uses the default corner radii. Its fills and strokes come from the wallpaper
scheme in `static/desktop.css`.

## Wallpaper collection

The gallery groups the entries in `wallpapers.json` by family. To refresh it,
copy `distro/wallpapers/manifest.json` to `site/wallpapers.json` and the matching
JPEGs from `distro/wallpapers/images/` to `site/static/brand/`. Rebuild the site
to embed both the catalog and the full-resolution downloads.
