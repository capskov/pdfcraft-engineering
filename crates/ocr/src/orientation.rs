//! Bounded direction-only OCR. The caller supplies small, disjoint crops from a page;
//! never a full raster for OCR. This module returns evidence only, never edits a PDF.
//! No model confidence means no automatic recommendation, rather than inventing confidence.

use crate::{OcrError, OcrImage, RecognizeOptions, Recognizer};

/// Normalized region within the *displayed* page, with its separately rendered pixels.
pub struct Sample<'a> {
    pub region: [f32; 4],
    pub image: &'a OcrImage,
}

/// Maximum per-sample pixels and maximum area fraction of a displayed page.
pub const MAX_SAMPLE_PIXELS: u32 = 160_000;
pub const MAX_SAMPLE_AREA: f32 = 0.08;
pub const MAX_OCR_CALLS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectionResult {
    /// Both samples agree, in degrees clockwise relative to the displayed page.
    Agreed(u32),
    /// Not enough evidence, conflicting regions, budget or missing confidence.
    Uncertain,
    /// The caller requested cancellation.
    Cancelled,
}

fn valid(s: &Sample<'_>) -> bool {
    let [x0, y0, x1, y1] = s.region;
    s.region.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        && x1 > x0
        && y1 > y0
        && (x1 - x0) * (y1 - y0) <= MAX_SAMPLE_AREA
        && u64::from(s.image.width()) * u64::from(s.image.height()) <= u64::from(MAX_SAMPLE_PIXELS)
}
fn disjoint(a: [f32; 4], b: [f32; 4]) -> bool {
    a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]
}
fn rotated(image: &OcrImage, degrees: u32) -> Result<OcrImage, OcrError> {
    let w = image.width() as usize;
    let h = image.height() as usize;
    let (nw, nh) = if degrees % 180 == 0 { (w, h) } else { (h, w) };
    let mut rgba = vec![255; nw * nh * 4];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = match degrees {
                90 => (h - 1 - y, x),
                180 => (w - 1 - x, h - 1 - y),
                270 => (y, w - 1 - x),
                _ => (x, y),
            };
            let src = (y * w + x) * 4;
            let dst = (ny * nw + nx) * 4;
            rgba[dst..dst + 4].copy_from_slice(&image.rgba()[src..src + 4]);
        }
    }
    OcrImage::new(nw as u32, nh as u32, rgba)
}

// A confidence-weighted character count with a minimum of four legible characters.
// Missing confidence does not masquerade as an OCR score.
fn score(lines: &[crate::Line]) -> Option<f32> {
    let mut weighted = 0.0;
    let mut chars = 0usize;
    for word in lines.iter().flat_map(|l| &l.words) {
        let n = word.text.chars().filter(|c| c.is_alphanumeric()).count().min(32);
        if n == 0 {
            continue;
        }
        let conf = word.confidence?;
        if !conf.is_finite() {
            return None;
        }
        if conf >= 65.0 {
            weighted += n as f32 * conf / 100.0;
            chars += n;
        }
    }
    Some(if chars >= 4 { weighted } else { 0.0 })
}

/// Compare the suggested direction against its 180-degree opposite, in exactly two
/// independent crops. The cheap preview supplies the axis; an ambiguous axis should
/// be skipped instead of expanding into an unbounded search. At most four small OCR
/// requests; no full-page fallback, no output text layer. A single call cannot be
/// interrupted here: the caller must choose a bounded/cancellable recognizer and run
/// this off the UI thread. These thresholds are initial conservative heuristics.
pub fn verify_samples(
    candidate: u32,
    samples: &[Sample<'_>],
    reader: &dyn Recognizer,
    options: &RecognizeOptions,
    mut cancelled: impl FnMut() -> bool,
) -> Result<DirectionResult, OcrError> {
    if !matches!(candidate, 0 | 90 | 180 | 270) || samples.len() != 2 || !samples.iter().all(valid) || !disjoint(samples[0].region, samples[1].region)
    {
        return Ok(DirectionResult::Uncertain);
    }
    let opposite = (candidate + 180) % 360;
    let mut agreed = None;
    for sample in samples {
        let mut scores = [0.0; 2];
        for (i, angle) in [candidate, opposite].into_iter().enumerate() {
            if cancelled() {
                return Ok(DirectionResult::Cancelled);
            }
            let image = rotated(sample.image, angle)?;
            let lines = reader.recognize(&image, options)?;
            let Some(value) = score(&lines) else {
                return Ok(DirectionResult::Uncertain);
            };
            scores[i] = value;
        }
        let winner = if scores[0] >= scores[1] { 0 } else { 1 };
        if scores[winner] < 3.0 || scores[winner] < scores[1 - winner] * 1.5 + 1.0 {
            return Ok(DirectionResult::Uncertain);
        }
        let angle = [candidate, opposite][winner];
        if agreed.is_some_and(|prior| prior != angle) {
            return Ok(DirectionResult::Uncertain);
        }
        agreed = Some(angle);
    }
    if cancelled() {
        return Ok(DirectionResult::Cancelled);
    }
    Ok(agreed.map_or(DirectionResult::Uncertain, DirectionResult::Agreed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, Word};
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Fake {
        calls: AtomicUsize,
        confidence: bool,
    }
    impl Recognizer for Fake {
        fn id(&self) -> &'static str {
            "test"
        }
        fn available(&self) -> bool {
            true
        }
        fn languages(&self) -> Vec<(String, String)> {
            vec![]
        }
        fn recognize(&self, img: &OcrImage, _: &RecognizeOptions) -> Result<Vec<Line>, OcrError> {
            assert!(u64::from(img.width()) * u64::from(img.height()) <= u64::from(MAX_SAMPLE_PIXELS));
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            let word = Word::new("道路设计", [0.0, 0.0, 10.0, 10.0], "test");
            Ok(vec![Line { words: vec![if self.confidence { word.with_confidence(if n % 2 == 0 { 95.0 } else { 10.0 }) } else { word }] }])
        }
    }
    fn image() -> OcrImage {
        OcrImage::new(40, 40, vec![255; 40 * 40 * 4]).unwrap()
    }
    #[test]
    fn two_small_crops_have_a_four_call_budget() {
        let image = image();
        let reader = Fake { calls: AtomicUsize::new(0), confidence: true };
        let samples = [Sample { region: [0.0, 0.0, 0.2, 0.2], image: &image }, Sample { region: [0.8, 0.8, 1.0, 1.0], image: &image }];
        assert_eq!(verify_samples(90, &samples, &reader, &RecognizeOptions::default(), || false).unwrap(), DirectionResult::Agreed(90));
        assert_eq!(reader.calls.load(Ordering::SeqCst), MAX_OCR_CALLS);
    }
    #[test]
    fn reject_full_page_overlap_and_cancel_without_ocr() {
        let image = image();
        let reader = Fake { calls: AtomicUsize::new(0), confidence: true };
        let full = [Sample { region: [0.0, 0.0, 1.0, 1.0], image: &image }, Sample { region: [0.8, 0.8, 1.0, 1.0], image: &image }];
        assert_eq!(verify_samples(0, &full, &reader, &RecognizeOptions::default(), || false).unwrap(), DirectionResult::Uncertain);
        let small = [Sample { region: [0.0, 0.0, 0.2, 0.2], image: &image }, Sample { region: [0.8, 0.8, 1.0, 1.0], image: &image }];
        assert_eq!(verify_samples(0, &small, &reader, &RecognizeOptions::default(), || true).unwrap(), DirectionResult::Cancelled);
        assert_eq!(reader.calls.load(Ordering::SeqCst), 0);
    }
    #[test]
    fn absent_confidence_is_not_a_rotation_decision() {
        let image = image();
        let reader = Fake { calls: AtomicUsize::new(0), confidence: false };
        let samples = [Sample { region: [0.0, 0.0, 0.2, 0.2], image: &image }, Sample { region: [0.8, 0.8, 1.0, 1.0], image: &image }];
        assert_eq!(verify_samples(90, &samples, &reader, &RecognizeOptions::default(), || false).unwrap(), DirectionResult::Uncertain);
        assert_eq!(reader.calls.load(Ordering::SeqCst), 1);
    }
}
