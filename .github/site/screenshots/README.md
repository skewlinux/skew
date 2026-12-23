# Screenshots

The only folder the website reads screenshots from. Files are served at
`/screenshots/<file>` and listed in the gallery in filename order.

- Accepted: `.png`, `.jpg`, `.webp`. Other files here are ignored and never served.
- Caption: derived from the filename, without the extension and without a leading
  number. `03-system-menu.png` becomes "System menu".
- Keep each file under about 600 KB. Crop out any black padding from the capture.
- Use real screenshots of the Skew UI only.
- The first file in name order is the large image at the top of the page.

Current files: `01-desktop.png` (crop of the Debian-built desktop, 1280x800),
`02-floating-vs-tiling.png` (docs/images/m1-floating-vs-tiling.png),
`03-system-menu.png`, `04-tiling.png`, `05-component-gallery.png`,
`06-live-theme-light.png` (captures from the development session).
