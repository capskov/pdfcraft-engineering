//! Optional local Tesseract fallback for bitmap scans. Projection picks the axis only; two
//! separated small regions must agree with real recognition confidence before any edit.

use pdfcraft_ocr::orientation::{DirectionResult, MAX_SAMPLE_PIXELS, Sample, verify_samples};
use pdfcraft_ocr::tesseract::TesseractCli;
use pdfcraft_ocr::{OcrImage, RecognizeOptions, Recognizer, preprocess::fast_orientation_hint, tesseract};
use pdfcraft_render::{PageDirection, PageRenderer, RenderRequest, RenderWarning, Tile};

pub(super) struct ScanCheck {
    lookup: Option<Option<TesseractCli>>,
    options: RecognizeOptions,
}

impl ScanCheck {
    pub(super) fn new(language: &str) -> Self {
        Self { lookup: None, options: RecognizeOptions { language: language.to_owned() } }
    }

    pub(super) fn direction(
        &mut self,
        renderer: &mut PageRenderer,
        page: usize,
        (w, h): (f32, f32),
        mut stop: impl FnMut() -> bool,
    ) -> Option<PageDirection> {
        if stop() || !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
            return None;
        }
        let reader = self
            .lookup
            .get_or_insert_with(|| {
                let reader = TesseractCli::for_direction()?;
                let expected = tesseract::language_code(&self.options.language);
                reader.languages().iter().any(|(code, _)| code == expected).then_some(reader)
            })
            .as_ref()?;
        if stop() {
            return None;
        }
        let preview = image(renderer, RenderRequest { page, scale: 768.0 / w.max(h), preview: true, ..Default::default() })?;
        let candidate = fast_orientation_hint(&preview)?;
        let regions = regions(&preview, candidate)?;
        // A four-by-four tile occupies ~6.25% of the page. The high-resolution render is
        // clipped to the individual tile; the whole-page preview is never passed to OCR.
        let scale = (1_400.0 / w.max(h)).clamp(0.01, 4.0);
        let mut crops = Vec::with_capacity(2);
        for region in regions {
            if stop() {
                return None;
            }
            let [x0, y0, x1, y1] = region;
            let x = (x0 * w * scale).floor() as u32;
            let y = (y0 * h * scale).floor() as u32;
            let tw = ((x1 * w * scale).ceil() as u32).checked_sub(x)?;
            let th = ((y1 * h * scale).ceil() as u32).checked_sub(y)?;
            if tw < 28 || th < 28 || tw.checked_mul(th)? > MAX_SAMPLE_PIXELS {
                return None;
            }
            crops.push(image(renderer, RenderRequest { page, scale, tile: Some(Tile { x, y, w: tw, h: th }), ..Default::default() })?);
        }
        let samples = [Sample { region: regions[0], image: &crops[0] }, Sample { region: regions[1], image: &crops[1] }];
        let result = verify_samples(candidate, &samples, reader, &self.options, &mut stop).ok()?;
        match result {
            DirectionResult::Agreed(turn) => Some(PageDirection::Correction(turn as u16)),
            _ => None,
        }
    }
}

fn image(renderer: &mut PageRenderer, req: RenderRequest) -> Option<OcrImage> {
    let result = renderer.render(req);
    if result.error.is_some() || result.warnings.contains(&RenderWarning::ContentTruncated) {
        return None;
    }
    OcrImage::new(result.width, result.height, result.rgba.to_vec()).ok()
}

/// Pick two ink-bearing cells from opposite halves, perpendicular to the candidate's
/// baseline, so one caption can't decide a page's rotation. Ignore the outermost pixels
/// of each cell for scoring so heavy scan borders don't dominate.
fn regions(preview: &OcrImage, candidate: u32) -> Option<[[f32; 4]; 2]> {
    let (w, h) = (preview.width() as usize, preview.height() as usize);
    let mut best: [Option<(usize, [f32; 4])>; 4] = [None; 4];
    for gy in 0..4 {
        for gx in 0..4 {
            let (x0, y0, x1, y1) = (gx * w / 4 + 2, gy * h / 4 + 2, (gx + 1) * w / 4 - 2, (gy + 1) * h / 4 - 2);
            let mut ink = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let offset = (y * w + x) * 4;
                    let pixel = &preview.rgba()[offset..offset + 4];
                    if pixel[3] >= 224 && u32::from(pixel[0]) + u32::from(pixel[1]) + u32::from(pixel[2]) < 465 {
                        ink += 1;
                    }
                }
            }
            let area = (x1 - x0) * (y1 - y0);
            if ink * 100 < area || ink * 4 > area {
                continue;
            }
            let band = if candidate.is_multiple_of(180) { gy } else { gx };
            let region = [gx as f32 / 4.0, gy as f32 / 4.0, (gx + 1) as f32 / 4.0, (gy + 1) as f32 / 4.0];
            let baseline_length = if candidate.is_multiple_of(180) { w } else { h };
            let ink_score = ink.min(area / 8) * 8 / baseline_length;
            if best[band].is_none_or(|(prior, _)| prior < ink_score) {
                best[band] = Some((ink_score, region));
            }
        }
    }
    // Only compare non-adjacent bands. Scoring may favour a logo or halftone; the
    // confidence and margin gates in verify_samples then leave the page unchanged.
    [(0, 2), (0, 3), (1, 3)]
        .into_iter()
        .filter_map(|(i, j)| {
            let (a, region_a) = best[i]?;
            let (b, region_b) = best[j]?;
            Some((a.min(b), [region_a, region_b]))
        })
        .max_by_key(|&(score, _)| score)
        .map(|(_, samples)| samples)
}
