# Fast permanent orientation: direction only

Choose **Pages → Check page direction**. With no explicit thumbnail selection it
checks the document; otherwise it checks only the selected thumbnails. Preview
the proposed corrections and confirm them as one undoable edit. Save the PDF to
make the correction permanent. Signed documents and unclear pages are left alone.

## How it works

- The first pass counts the direction of existing PDF glyphs without assembling
  text, rasterizing pages, or running OCR. Evidence must agree in separated
  regions. Mixed or vertical text, unreadable pages and sparse labels are not
  enough to infer a turn. Landscape page dimensions alone are never evidence.
- For bitmap-only scans, the optional locally installed Tesseract uses the
  language selected in Recognize Text. If the program or that language is
  unavailable, bitmap-only pages are left unchanged. No model is downloaded.
- A low-resolution overview can suggest an axis, but is never sent to OCR.
  Two independently rendered, disjoint crops (each at most 8% and 160,000
  pixels) must confidently agree after comparing candidate and opposite
  directions. At most four calls per page with a 1.25-second timeout per call.
  There is no regular OCR fallback or searchable text layer output.
- One background job at a time. Cancellation is checked between calls and the
  desktop run stops starting new pages after 30 seconds. Large jobs can be
  split by selecting page ranges in the thumbnail panel. The program never
  edits unchecked pages or applies stale results to a changed document.

Broader threshold tuning and measured 20/100/500-page workloads with English,
Chinese, scans and engineering drawings are still needed before claiming a
recognition rate or speedup.
