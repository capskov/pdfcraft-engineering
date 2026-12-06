# Windows validation

This page records completed checks, not performance promises. Test inputs were
generated from scratch. No user PDFs, engineering plans or debug logs are shipped.

## Desktop development build

On Windows x64 with the software DX12 adapter:

- A 500-page landscape vector fixture opened twice. The first rendered page
  took about 1.4–1.5 s from process launch in those two runs. The last page
  showed with no render error. Saving a 90° rotation kept all 500 pages and
  preserved the checked page's text and vector strokes in an independent PDF
  parser. A clean restart did not restore the previous session.
- A separate 500-page text-direction fixture corrected 341 pages, left 46
  deliberately ambiguous pages unchanged and retained 113 upright pages. The
  preview took 0.67 s in one development-build run. Nothing changed before
  confirmation. Verification after save checked the rotation of every page.
- Replacing three pages with either two or ten produced five or thirteen
  pages from a six-page input. Undo restored six pages. The reopened PDFs
  had the expected text and vector geometry and retained the paired page's
  original annotation.
- Four OCR direction tests passed, including crop bounds, uncertainty and
  cancellation. The native mixed-direction check exercised text geometry,
  not the optional Tesseract scan fallback.

These are targeted checks on synthetic fixtures, not a test of every tool or
of every type of drawing on a hardware GPU. The timings are not an upstream
speed comparison. Treat optimization and release-package checks separately.
