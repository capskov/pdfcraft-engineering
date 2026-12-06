//! A geometry-only pass over genuine PDF text glyphs. Unlike ordinary text extraction, this
//! keeps no strings, builds no line layout and never rasterizes a page or starts OCR.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use craft_pdf::{
    interpret::{
        BlendMode, ClipPath, Context, Device, GlyphDrawMode, Image, InterpreterCache, InterpreterSettings, InterpreterWarning, Paint, PathDrawMode,
        SoftMask, TransformExt, font::Glyph, hayro_cmap::BfString, interpret_page,
    },
    syntax::Pdf,
};
use kurbo::{Affine, BezPath, Point, Rect, Shape};

const GRID: usize = 8;
const MIN_GLYPHS: usize = 24;
const MIN_REGION_GLYPHS: usize = 6;
const MAX_GLYPHS: usize = 50_000;

/// Direction evidence from the displayed PDF text, without OCR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageDirection {
    /// These pages can be candidates for a separate, bounded scan direction check.
    NoText,
    /// Genuine but ambiguous text, or an incomplete read. Do not guess from image geometry.
    Uncertain,
    /// The clockwise correction that would make the text upright.
    Correction(u16),
}

/// Buckets store support across the page, not text or its contents. Repeated marks in one area
/// cannot outvote text on the rest of the page.
struct Votes {
    page: Rect,
    clips: Vec<Rect>,
    grid: [[usize; 5]; GRID * GRID],
    seen: usize,
    annotations: bool,
    has_scan: bool,
}

impl Votes {
    fn new(page: Rect) -> Self {
        Self { page, clips: Vec::new(), grid: [[0; 5]; GRID * GRID], seen: 0, annotations: false, has_scan: false }
    }

    fn record(&mut self, point: Point, vote: usize) {
        if !self.clips.last().unwrap_or(&self.page).contains(point) {
            return;
        }
        let axis = |value: f64, start: f64, span: f64| (((value - start) / span) * GRID as f64) as usize;
        let x = axis(point.x, self.page.x0, self.page.width()).min(GRID - 1);
        let y = axis(point.y, self.page.y0, self.page.height()).min(GRID - 1);
        self.grid[y * GRID + x][vote] += 1;
    }

    fn result(&self) -> Option<u16> {
        if self.seen > MAX_GLYPHS {
            return None;
        }
        let mut totals = [0; 5];
        for cell in &self.grid {
            for (total, &n) in totals.iter_mut().zip(cell) {
                *total += n.min(80);
            }
        }
        let top = (0..4).max_by_key(|&vote| totals[vote])?;
        let other = totals.iter().sum::<usize>() - totals[top];
        if totals[top] < MIN_GLYPHS || other.saturating_mul(12) > totals[top] {
            return None;
        }
        // A title block, one label or an isolated group of dimensions is not enough. Require
        // independently supported bands separated in the direction across the text lines.
        let band = |cell| if top % 2 == 0 { cell / GRID } else { cell % GRID };
        let mut bands = [0; GRID];
        for (i, counts) in self.grid.iter().enumerate() {
            bands[band(i)] += counts[top].min(80);
            if counts.iter().enumerate().any(|(dir, &n)| dir != top && n >= MIN_REGION_GLYPHS) {
                return None; // don't outvote a real block of conflicting or vertical text
            }
        }
        let first = bands.iter().position(|&n| n >= MIN_REGION_GLYPHS)?;
        let last = bands.iter().rposition(|&n| n >= MIN_REGION_GLYPHS)?;
        (last >= first + 2).then_some([0, 270, 180, 90][top])
    }
}

impl<'a> Device<'a> for Votes {
    fn set_soft_mask(&mut self, _: Option<SoftMask<'a>>) {}
    fn set_blend_mode(&mut self, _: BlendMode) {}
    fn draw_path(&mut self, _: &BezPath, _: Affine, _: &Paint<'a>, _: &PathDrawMode) {}
    fn draw_image(&mut self, image: Image<'a, '_>, transform: Affine) {
        if self.annotations {
            return;
        }
        let bounds = transform.transform_rect_bbox(Rect::new(0.0, 0.0, image.width().into(), image.height().into()));
        let visible = self.clips.last().unwrap_or(&self.page).intersect(bounds);
        self.has_scan |= visible.width() > self.page.width() * 0.70 && visible.height() > self.page.height() * 0.70;
    }
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}
    fn pop_transparency_group(&mut self) {}
    fn begin_annotations(&mut self) {
        self.annotations = true;
    }
    fn push_clip_path(&mut self, clip: &ClipPath) {
        self.clips.push(self.clips.last().unwrap_or(&self.page).intersect(clip.path.bounding_box()));
    }
    fn pop_clip_path(&mut self) {
        self.clips.pop();
    }

    fn draw_glyph(&mut self, glyph: &Glyph<'a>, transform: Affine, glyph_transform: Affine, _: &Paint<'a>, _: &GlyphDrawMode) {
        if self.annotations {
            return;
        }
        self.seen = self.seen.saturating_add(1);
        if self.seen > MAX_GLYPHS {
            return;
        }
        let valid = match glyph.as_unicode() {
            Some(BfString::Char(c)) => c.is_alphabetic(),
            Some(BfString::String(s)) => s.chars().take(8).any(char::is_alphabetic),
            None => false,
        };
        if !valid {
            return;
        }
        let [a, b, c, d, x, y] = (transform * glyph_transform).as_coeffs();
        if ![a, b, c, d, x, y].iter().all(|n| n.is_finite()) {
            return;
        }
        let n = a.hypot(b);
        let m = c.hypot(d);
        if n <= 1e-6 || m <= 1e-6 {
            return;
        }
        let vote = if matches!(glyph, Glyph::Outline(g) if g.is_vertical()) || (a * d - b * c) / (n * m) > -0.94 {
            4 // upright vertical writing, mirrored or highly skewed glyphs are not rotation evidence
        } else if a / n >= 0.98 && -d / m >= 0.98 {
            0
        } else if b / n >= 0.98 && c / m >= 0.98 {
            1
        } else if -a / n >= 0.98 && d / m >= 0.98 {
            2
        } else if -b / n >= 0.98 && -c / m >= 0.98 {
            3
        } else {
            4
        };
        self.record(Point::new(x, y), vote);
    }
}

pub(crate) fn correction(pdf: &Pdf, page: usize, settings: &InterpreterSettings) -> PageDirection {
    correction_inner(pdf, page, settings).unwrap_or(PageDirection::Uncertain)
}

fn correction_inner(pdf: &Pdf, page: usize, settings: &InterpreterSettings) -> Option<PageDirection> {
    let p = pdf.pages().get(page)?;
    let (w, h) = p.render_dimensions();
    let initial = p.initial_transform(true).to_kurbo();
    let c = p.intersected_crop_box();
    let crop = initial.transform_rect_bbox(Rect::new(c.x0, c.y0, c.x1, c.y1));
    if !(crop.width() > 0.0 && crop.height() > 0.0) {
        return None;
    }
    let cache = InterpreterCache::new();
    let incomplete = Arc::new(AtomicBool::new(false));
    let flag = incomplete.clone();
    let inner = settings.warning_sink.clone();
    let settings = InterpreterSettings {
        warning_sink: Arc::new(move |warning| {
            if matches!(warning, InterpreterWarning::ContentTruncated) {
                flag.store(true, Ordering::Relaxed);
            }
            inner(warning);
        }),
        ..settings.clone()
    };
    let mut ctx = Context::new(initial, Rect::new(0.0, 0.0, f64::from(w), f64::from(h)), &cache, p.xref(), settings);
    let mut dev = Votes::new(crop);
    interpret_page(p, &mut ctx, &mut dev);
    if incomplete.load(Ordering::Relaxed) {
        None
    } else if dev.seen == 0 && dev.has_scan {
        Some(PageDirection::NoText)
    } else {
        dev.result().map(PageDirection::Correction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_consistent_direction_needs_separated_text_bands() {
        for (direction, expected) in [0, 270, 180, 90].into_iter().enumerate() {
            let mut v = Votes::new(Rect::new(0.0, 0.0, 800.0, 800.0));
            let pos = |across, along| if direction % 2 == 0 { Point::new(along, across) } else { Point::new(across, along) };
            for i in 0..20 {
                v.record(pos(700.0, 20.0 + f64::from(i) * 3.0), direction);
            }
            assert_eq!(v.result(), None, "one label");
            for i in 0..20 {
                v.record(pos(300.0, 20.0 + f64::from(i) * 3.0), direction);
            }
            assert_eq!(v.result(), Some(expected));
            for i in 0..6 {
                v.record(pos(150.0, 20.0 + f64::from(i) * 3.0), (direction + 1) % 4);
            }
            assert_eq!(v.result(), None, "mixed directions");
        }
    }
}
