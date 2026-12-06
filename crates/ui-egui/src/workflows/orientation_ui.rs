//! Page-direction analysis runs away from the UI and edits only after confirmation.

use std::sync::Arc;

use craft::ui::dialog::{DialogResult, dialog_id};
use craft::ui::patterns::form_dialogs::{DialogFields, HostedParamDialog, Param, ParamDialog};
use pdfcraft_engine::EditError;
use pdfcraft_engine::orientation::DirectionReport;

use super::job_count::JobCount;
use crate::PdfCraftApp;
use crate::notices::{self, ProgressKey, ProgressNotice};

const KEY: &str = "page-direction-preview";

impl PdfCraftApp {
    pub(crate) fn start_page_direction(&mut self, ctx: &egui::Context) {
        let Some((_, id)) = self.active_ids() else { return };
        if self.page_direction_run.is_some() || self.page_direction_preview.is_some() {
            self.notify_tr("A page direction check is already open.");
            return;
        }
        if !self.commit_form_typing(ctx) {
            return;
        }
        let Some((i, _)) = self.active_ids().filter(|&(_, active)| active == id) else { return };
        // An explicit thumbnail selection checks that selection. Otherwise, check every page.
        let job = match self.session.orientation_job(id, &self.views[i].selected.items) {
            Ok(job) => job,
            Err(e) => return self.notify(e.to_string()),
        };
        let count = Arc::new(JobCount::default());
        count.set(0, job.total());
        self.page_direction_run = Some(count.clone());
        let wake = self.wake.clone();
        let lang = self.ocr_draft.language.clone();
        self.page_directions.submit(id, Default::default(), move |_| {
            job.run_for_language(&lang, |done, total| {
                count.set(done, total);
                wake.wake();
                !count.cancelled()
            })
        });
        self.post_page_direction_progress();
    }

    pub(crate) fn cancel_page_direction(&mut self) {
        if let Some(count) = &self.page_direction_run {
            count.cancel();
            self.post_page_direction_progress();
        }
    }

    fn post_page_direction_progress(&mut self) {
        let Some(count) = &self.page_direction_run else { return };
        let (done, total) = count.read();
        let cancelling = count.cancelled();
        let label = if cancelling {
            tl!("Cancelling…").to_owned()
        } else {
            crate::i18n::fmt(tl!("Checked {d} of {t} pages"), &[("d", &done.to_string()), ("t", &total.to_string())])
        };
        let fraction = done as f32 / total.max(1) as f32;
        notices::set_progress(self, ProgressKey::PageDirection, ProgressNotice { label, fraction, cancellable: !cancelling });
    }

    pub(crate) fn poll_page_direction(&mut self, ctx: &egui::Context) {
        let Some(count) = &self.page_direction_run else { return };
        let Some(finished) = self.page_directions.try_recv() else {
            if count.take_change().is_some() {
                self.post_page_direction_progress();
            }
            return;
        };
        let cancelled = count.cancelled();
        self.page_direction_run = None;
        notices::end_progress(self, ProgressKey::PageDirection);
        match finished.result {
            _ if cancelled => self.notify_tr("Page direction check cancelled. No pages changed."),
            Ok(report) => self.show_page_direction_report(ctx, report),
            Err(EditError::Cancelled) => self.notify_tr("Page direction check cancelled. No pages changed."),
            Err(e) => self.notify(e.to_string()),
        }
    }

    fn show_page_direction_report(&mut self, ctx: &egui::Context, report: DirectionReport) {
        if self.active_ids().is_none_or(|(_, id)| id != report.document()) {
            return self.notify_tr("The active document changed. Run the page direction check again on its original tab.");
        }
        let changed: usize = report.corrections().iter().map(|(_, pages)| pages.len()).sum();
        let has_unresolved_scans = report.unresolved_scans > 0;
        let summary = crate::i18n::fmt(
            tl!("Pages to rotate: {n} · Already upright: {u} · Unclear, unchanged: {s} · Not checked: {b}"),
            &[
                ("n", &changed.to_string()),
                ("u", &report.upright.to_string()),
                ("s", &report.uncertain.to_string()),
                ("b", &report.unchecked.to_string()),
            ],
        );
        let groups: Vec<_> = report
            .corrections()
            .iter()
            .filter(|(_, pages)| !pages.is_empty())
            .map(|(degrees, pages)| {
                let mut numbers = pages.iter().take(18).map(|page| (page + 1).to_string()).collect::<Vec<_>>().join(", ");
                if pages.len() > 18 {
                    numbers.push_str(", …");
                }
                (format!("{degrees}°"), numbers)
            })
            .collect();
        let dialog = HostedParamDialog::new(ctx, KEY, DialogFields::new(), move |_| {
            let mut rows = vec![Param::read_only_text("summary", String::new(), summary.clone()).full_width()];
            if has_unresolved_scans {
                rows.push(Param::read_only_text(
                    "scans",
                    String::new(),
                    tl!("Scans without a text layer are left as-is unless two small samples agree. This check needs local Tesseract and the selected OCR language."),
                ).full_width());
            }
            if changed > 0 {
                for (i, (angle, numbers)) in groups.iter().enumerate() {
                    let key = ["direction0", "direction1", "direction2"][i];
                    rows.push(Param::read_only_text(key, angle.clone(), numbers.clone()).full_width());
                }
                rows.push(
                    Param::read_only_text("save", String::new(), tl!("Rotation is saved with the PDF. You can undo all changes in one step."))
                        .full_width(),
                );
            } else {
                rows.push(Param::read_only_text("empty", String::new(), tl!("No pages had a clear direction that needed correction.")).full_width());
            }
            let button = if changed == 0 { tl!("OK") } else { tl!("Rotate pages") };
            ParamDialog::new(KEY, tl!("Page direction"), rows).ok_label(button.into())
        });
        self.dialogs.open(dialog);
        self.page_direction_preview = Some(report);
    }

    pub(crate) fn page_direction_pass(&mut self, ctx: &egui::Context) {
        let Some(answer) = self.dialogs.take_by_id::<HostedParamDialog>(dialog_id(KEY)) else { return };
        let Some(report) = self.page_direction_preview.take() else { return };
        if !matches!(answer, DialogResult::Ok(_)) {
            return;
        }
        if self.active_ids().is_none_or(|(_, id)| id != report.document()) {
            return self.notify_tr("The active document changed. Run the page direction check again on its original tab.");
        }
        if !self.commit_form_typing(ctx) {
            return;
        }
        if self.active_ids().is_none_or(|(_, id)| id != report.document()) {
            return self.notify_tr("The active document changed. Run the page direction check again on its original tab.");
        }
        match report.into_edit(&self.session) {
            Ok(Some(edit)) => {
                self.apply_edit(ctx, edit);
            }
            Ok(None) => {}
            Err(e) => self.notify(e.to_string()),
        }
    }
}
