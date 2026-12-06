# PDFCraft Engineering development status

This independent engineering-focused derivative is pinned to upstream v0.23.2
(`1955e5635f37405e001a086eb00f06762d3296a7`). The `upstream-baseline`
branch is the unchanged reference. Work in `cap-engineering`; do not merge
upstream's imported experimental branches or rewrite the baseline.

## Implemented in source; NOT compiled or runtime-verified
- Viewer rail uses the existing single-page fit command and permanent page
  left/right rotation commands. These rotate the existing page selection or
  current page through the engine, not the raster. The temporary view rotation
  remains available through the normal menu. Confirm mouse-wheel steps exactly
  one page at full-page fit and scrolls within a zoomed page.
- Manual-upgrade policy: startup/manual update entry points, settings restore,
  preference checkbox, automation setter and updater tick are blocked. Added
  a replacement policy regression test. Audit packaging/installer paths and
  other direct update actions, run the full upstream test suite, and adapt any
  tests that assert the old update behavior without hiding regressions.
- Direction-only preview hint and small-crop OCR comparison implemented in
  `pdfcraft-ocr`. The module has tests for bounded OCR requests, cancellation,
  rejecting whole-page samples and unknown confidence. These are unrun.
  It is not yet exposed as a PDF command and does not edit a document.

## P0 next implementation
1. Build the unchanged baseline first and capture startup, first-page, zoom and
   page-management timings. Build the engineering branch and run targeted tests,
   rustfmt, clippy and full regression tests.
2. Replace upstream protected ArtCraft marks with independent name, icon,
   identifier, config paths, installer/product IDs; preserve MIT/Apache and all
   third-party notices. No distributable package until this is done.
3. Implement Acrobat-inspired light gray-blue compact toolbar, left thumbnail/
   bookmark panel by default, document tabs, right tools collapsed, filename-only
   recent list, no last-session restore by default. Use original Rust/egui
   components; no copied GPL source. Keep renderer/engine and CLI/MCP intact.
   Keep left/right permanent rotation and full-page fit prominent.
4. Page thumbnail right-click: delete, insert, extract, rotate, replace even
   when source and target page counts differ. Preserve undo, permissions,
   bookmarks and cross-document links as supported. Use existing engine edits.
5. Implement fast orientation pipeline described in FAST-ORIENTATION.md.
6. Keep reader, search, annotations, signature, measurement, printing,
   combine/split and crop. Hide low-frequency tools rather than deleting their
   core functionality. Profile stalls before changing rendering or cache paths.
7. Test real documents locally, using copies. Never commit confidential PDFs,
   customer data, credentials, machine paths or personal settings. Publish only
   after compile, test, branding and packaging checks. Windows x64 first, macOS
   native next. No benchmark claims before actual measurements.

## Branch management
The GitHub Import selected an upstream feature branch as default. Set
`cap-engineering` as the default in repository Settings before normal use.
Do not delete imported refs until the owner approves. Keep local changes small
and versioned; upstream fixes can replace local workarounds after retesting.
