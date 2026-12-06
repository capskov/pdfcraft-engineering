//! Analyze page direction on a snapshot and apply only confirmed evidence as one page edit.

use std::sync::Arc;

use pdfcraft_render::{PageDirection, PageRenderer, RenderConfig};

#[cfg(not(target_arch = "wasm32"))]
mod scans;

use crate::{DocId, Edit, EditError, Session};

const MAX_PAGES: usize = 5_000;

pub struct OrientationJob {
    doc: DocId,
    generation: u64,
    bytes: Arc<Vec<u8>>,
    config: RenderConfig,
    pages: Vec<usize>,
    #[cfg(not(target_arch = "wasm32"))]
    sizes: Vec<(f32, f32)>,
}

pub struct DirectionReport {
    doc: DocId,
    generation: u64,
    turns: [Vec<usize>; 3],
    pub uncertain: usize,
    pub unchecked: usize,
    pub upright: usize,
    pub unresolved_scans: usize,
}

impl DirectionReport {
    pub fn document(&self) -> DocId {
        self.doc
    }

    pub fn corrections(&self) -> [(u16, &[usize]); 3] {
        [(90, &self.turns[0]), (180, &self.turns[1]), (270, &self.turns[2])]
    }

    fn record(&mut self, page: usize, direction: PageDirection) {
        match direction {
            PageDirection::Correction(0) => self.upright += 1,
            PageDirection::Correction(90) => self.turns[0].push(page),
            PageDirection::Correction(180) => self.turns[1].push(page),
            PageDirection::Correction(270) => self.turns[2].push(page),
            _ => {
                self.uncertain += 1;
                self.unresolved_scans += usize::from(direction == PageDirection::NoText);
            }
        }
    }

    /// Refuse results from another document revision, and let the normal Edit transaction
    /// enforce assembly permissions again. A batch produces one revision and one undo step.
    pub fn into_edit(self, session: &Session) -> Result<Option<Edit>, EditError> {
        let doc = session.get(self.doc).ok_or(EditError::NoDocument)?;
        if doc.edit_generation() != self.generation {
            return Err(EditError::Invalid("The document changed after checking page direction. Check it again.".into()));
        }
        let edits: Vec<_> = self
            .turns
            .into_iter()
            .zip([90, 180, 270])
            .filter_map(|(pages, degrees)| (!pages.is_empty()).then_some(Edit::RotatePages { pages, degrees }))
            .collect();
        Ok((!edits.is_empty()).then(|| Edit::Batch { label: "Correct page direction".into(), edits }))
    }
}

impl Session {
    pub fn orientation_job(&self, id: DocId, pages: &[usize]) -> Result<OrientationJob, EditError> {
        let doc = self.get(id).ok_or(EditError::NoDocument)?;
        if let Some(reason) = &doc.read_only_reason {
            return Err(EditError::ReadOnly(reason.clone()));
        }
        if !doc.allows_assembly() {
            return Err(EditError::NotPermitted("rotating pages"));
        }
        if doc.is_signed() {
            return Err(EditError::Invalid("Automatic page rotation is disabled for signed documents.".into()));
        }
        let count = doc.info.pages.len();
        let mut pages = if pages.is_empty() {
            (0..count.min(MAX_PAGES + 1)).collect::<Vec<_>>()
        } else {
            if pages.len() > MAX_PAGES || pages.iter().any(|&page| page >= count) {
                return Err(EditError::Invalid("Choose at most 5,000 valid pages at a time.".into()));
            }
            pages.to_vec()
        };
        pages.sort_unstable();
        pages.dedup();
        if pages.len() > MAX_PAGES {
            return Err(EditError::Invalid("Choose at most 5,000 valid pages at a time.".into()));
        }
        Ok(OrientationJob {
            doc: id,
            generation: doc.edit_generation(),
            bytes: doc.bytes.clone(),
            config: doc.config.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            sizes: pages.iter().map(|&i| (doc.info.pages[i].width, doc.info.pages[i].height)).collect(),
            pages,
        })
    }
}

impl OrientationJob {
    pub fn total(&self) -> usize {
        self.pages.len()
    }

    pub fn run(self, mut progress: impl FnMut(usize, usize) -> bool) -> Result<DirectionReport, EditError> {
        self.run_for_language("en", &mut progress)
    }

    pub fn run_for_language(self, _language: &str, mut progress: impl FnMut(usize, usize) -> bool) -> Result<DirectionReport, EditError> {
        let total = self.total();
        if !progress(0, total) {
            return Err(EditError::Cancelled);
        }
        crate::guard(move || {
            #[cfg(not(target_arch = "wasm32"))]
            let started = std::time::Instant::now();
            let mut renderer = PageRenderer::new(self.bytes, self.config);
            #[cfg(not(target_arch = "wasm32"))]
            let mut raster_pending = Vec::new();
            let mut out = DirectionReport {
                doc: self.doc,
                generation: self.generation,
                turns: Default::default(),
                uncertain: 0,
                unchecked: 0,
                upright: 0,
                unresolved_scans: 0,
            };
            let mut done = 0;
            for (i, page) in self.pages.into_iter().enumerate() {
                #[cfg(not(target_arch = "wasm32"))]
                if started.elapsed() >= std::time::Duration::from_secs(30) {
                    out.unchecked = total - i;
                    break;
                }
                let evidence = renderer.page_direction_correction(page);
                // Check vector pages first so scores on a few slow bitmap scans cannot deny
                // the rest of a mixed document its inexpensive text-layer analysis.
                #[cfg(not(target_arch = "wasm32"))]
                if evidence == PageDirection::NoText {
                    raster_pending.push((page, self.sizes[i]));
                    if !progress(done, total) {
                        return Err(EditError::Cancelled);
                    }
                    continue;
                }
                #[cfg(target_arch = "wasm32")]
                let _ = (&mut renderer, i);
                out.record(page, evidence);
                done += 1;
                if !progress(done, total) {
                    return Err(EditError::Cancelled);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let mut scans = scans::ScanCheck::new(_language);
                for (page, size) in raster_pending {
                    if started.elapsed() >= std::time::Duration::from_secs(30) {
                        out.unchecked = total - done;
                        break;
                    }
                    let mut cancelled = false;
                    let direction = scans
                        .direction(&mut renderer, page, size, || {
                            cancelled |= !progress(done, total);
                            cancelled || started.elapsed() >= std::time::Duration::from_secs(30)
                        })
                        .unwrap_or(PageDirection::NoText);
                    if cancelled {
                        return Err(EditError::Cancelled);
                    }
                    out.record(page, direction);
                    done += 1;
                    if !progress(done, total) {
                        return Err(EditError::Cancelled);
                    }
                }
                for bucket in &mut out.turns {
                    bucket.sort_unstable();
                }
            }
            Ok(out)
        })
        .map_err(EditError::Invalid)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_direction_is_rotated_once_and_survives_save_and_reopen() {
        let mut s = Session::new();
        let text = "Engineering drawing description for checking the reading direction.\n".repeat(35);
        let bytes = s.create_from_text("Direction acceptance fixture", &text).unwrap();
        let id = s.open("direction.pdf".into(), None, bytes, None).unwrap();
        s.apply(id, Edit::RotatePages { pages: vec![0], degrees: 90 }).unwrap();
        let report = s.orientation_job(id, &[0]).unwrap().run(|_, _| true).unwrap();
        assert_eq!(report.corrections()[2].1, &[0]);
        let edit = report.into_edit(&s).unwrap().unwrap();
        s.apply(id, edit).unwrap();
        assert_eq!(s.get(id).unwrap().info.pages[0].rotation, 0);
        let bytes = s.save_bytes(id).unwrap();
        let reopened = s.open("reopened.pdf".into(), None, bytes, None).unwrap();
        assert_eq!(s.get(reopened).unwrap().info.pages[0].rotation, 0);
        s.undo(id).unwrap();
        assert_eq!(s.get(id).unwrap().info.pages[0].rotation, 90);
    }

    #[test]
    fn a_stale_or_cancelled_check_cannot_make_edits() {
        let mut s = Session::new();
        let id = s.open("direction.pdf".into(), None, Arc::new(crate::tests::fixture(2)), None).unwrap();
        let job = s.orientation_job(id, &[]).unwrap();
        assert!(matches!(job.run(|_, _| false), Err(EditError::Cancelled)));
        let report = s.orientation_job(id, &[]).unwrap().run(|_, _| true).unwrap();
        assert_eq!(report.uncertain, 2, "an isolated page label isn't enough evidence");
        s.apply(id, Edit::RotatePages { pages: vec![0], degrees: 90 }).unwrap();
        assert!(report.into_edit(&s).is_err());
    }
}
