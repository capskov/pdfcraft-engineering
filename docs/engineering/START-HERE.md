# PDFCraft Engineering development status

This independent engineering-focused derivative is pinned to upstream v0.23.2
(`1955e5635f37405e001a086eb00f06762d3296a7`). The `upstream-baseline`
branch is the unchanged reference. Make downstream changes on `cap-engineering`;
do not merge experimental imported branches or rewrite the baseline.

## Engineering changes

- The compact light gray-blue reader starts with thumbnails on the left and
  the tools pane closed. The document toolbar exposes fit-one-page and real
  left/right PDF page rotation. Fit-one-page uses the existing single-page
  wheel behaviour; zooming in allows normal page panning again.
- The recent-files list shows filenames. New profiles do not reopen the last
  session. Upgrades are manual; the app must not poll for, download or apply
  upstream updates. The engineering profile does not overwrite upstream settings.
- Page operations reuse the PDF engine: insert, delete, extract, rotate,
  duplicate, reorder, and replace. Replacement pairs pages in order and
  preserves the original page objects and annotations for those pairs. When
  the ranges differ, the confirmation shows the resulting page count;
  unmatched original pages are removed or surplus source pages are inserted.
  Removed pages cannot keep their original destinations.
- Page direction checks text direction first, and can use tightly bounded
  local crop recognition on unclear scanned pages with a supported local OCR
  installation. No whole-page OCR is used on this path. Review a preview
  before changing pages. Uncertain pages stay unchanged, and one Undo
  reverses the batch. See [direction limits](FAST-ORIENTATION.md).
- Ordinary OCR, comments, signatures, measurement, printing, search,
  bookmarks, page assembly and object editing use the upstream components.
  Do not replace the renderer or PDF writer for a toolbar change.

## Publish gate

See [Windows x64 portable build](WINDOWS-PORTABLE.md). A build is not a release:
compile the baseline and engineering source separately, test the actual
packaged executable and verify its SHA-256. On copies or synthetic inputs:

- Confirm first open, page navigation and saving a 500-page vector PDF.
  Reopen the saved file in a separate parser and verify orientation, text
  and vector geometry.
- Check whole-page scrolling, zoom/pan, refit, left/right permanent
  rotation, thumbnail context menu and reorder.
- Test insert/delete/extract, replacement 3→2 and 3→10, save/reopen and undo;
  verify what happens to annotations and destinations on retained pages.
- Check clear rotations, ambiguous/blank/mixed pages, cancellations and
  revision changes. Include pages with and without existing text.
- Verify settings and updater behaviour on a clean profile and one with stale
  settings. Smoke-test common upstream functions that were not changed.
- Record timings only when actually measured and label hardware/profile,
  test document type and the measurement method.

Never publish customer PDFs, work drawings, profile files, machine paths,
credentials, signing material or logs containing document names. Use only
synthetic or explicitly public, appropriately licensed test fixtures.
Native macOS packaging remains a separate verification step.
