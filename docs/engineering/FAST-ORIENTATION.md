# Fast permanent orientation: direction only (P0)

Goal: hundreds of pages without full-page OCR, no searchable text layer, no
raster replacement. A normal landscape engineering drawing is not an error.

Current source:
- `crates/ocr/src/preprocess.rs::fast_orientation_hint`: projection-only
  suggestion, maximum 1024 pixels on the long edge; no OCR. None means
  ambiguous or upright, not a confirmed orientation.
- `crates/ocr/src/orientation.rs::verify_samples`: two disjoint samples,
  each <= 8% of displayed page area and <= 160,000 pixels; compare candidate
  and 180-degree opposite; at most four recognizer calls per page, reject
  missing confidence and conflict. Only directional evidence, no page edits.
  Initial heuristic thresholds have not been calibrated. The default ocrs
  recognizer does not provide word confidence; use a supported confidence or
  orientation classifier, or show uncertain rather than inventing a score.
  No whole-page OCR fallback. Tests are authored but unrun.

Remaining integration:
- Prefer bounded existing text orientation evidence when available, including
  scanned PDFs with text layers. For other pages use a low-resolution preview
  then separately render small text crops (header/footer/title block or text
  clusters); select independent regions, not solely page aspect ratio.
- Bound total rendered pixels, per-page CPU/wall time, number of OCR calls,
  memory and worker concurrency; cancel between pages and calls; choose
  recognizer with explicit per-call timeout or cancellation. Never run regular
  full OCR, even if uncertain. Report reason when skipping.
- Preview current/selected/all-page recommendations; do not rotate blank pages,
  unclear text, vertical writing, mixed orientation drawings or conflicting
  samples on heuristic alone. Confirm changes and check edit generation.
  Apply existing RotatePages edit, using a verified atomic compound transaction
  and undo path; preserve effective /Rotate, original content, page boxes,
  annotations, signatures and permissions. Save only on explicit request.
- Test Chinese and English, upside-down and sideways scans, mixed sizes,
  upright/landscape/vertical engineering drawings, blank pages, rotated pages
  and existing text layers. Include 20/100/500-page timing, memory, skip/error,
  false rotation, OCR call count and total OCR pixels; compare against ordinary
  OCR locally, asserting zero full-page recognition in orientation path.
