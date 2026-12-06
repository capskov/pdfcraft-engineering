//! Help ▸ About: the framework's hosted About dialog over the app's info and the baked credits.

use craft::behavior::IconId;
use craft::ui::patterns::form_dialogs::{AboutImage, AboutInfo, AboutLink, AboutTab, HostedAbout};

use crate::PdfCraftApp;

/// Identify this derivative as independent; keep credit to upstream without its marks.
fn info() -> AboutInfo {
    AboutInfo::new(
        crate::ENGINEERING_NAME,
        tl!("An independent engineering edition based on upstream PdfCraft. MIT OR Apache-2.0."),
        pdfcraft_engine::build_info::version(),
    )
    .mark(AboutImage::svg(crate::ENGINEERING_NAME, crate::brand::MARK))
    .built_with("Rendering: hayro · UI: egui · Icons: Lucide (ISC/MIT) · Fonts: SIL OFL")
    .links([
        AboutLink::new(tl!("PDFCraft Engineering on GitHub").to_string(), "https://github.com/capskov/pdfcraft-engineering")
            .icon(IconId::new("code-xml")),
        AboutLink::new(tl!("Upstream PdfCraft").to_string(), pdfcraft_engine::links::GITHUB).icon(IconId::new("globe")),
    ])
}

impl PdfCraftApp {
    /// Opens the About window on `tab` (Help ▸ About, `help.about`).
    pub(crate) fn open_about(&mut self, tab: AboutTab) {
        crate::dialogs::host::open(self, HostedAbout::new(info(), crate::credits_data::credits()).tab(tab));
    }

    /// Opens the link the user activated in the About window, the way the `help.*` link commands do.
    pub(crate) fn about_pass(&mut self, _ctx: &egui::Context) {
        let Some(url) = self.dialogs.get_mut::<HostedAbout>().and_then(HostedAbout::take_link) else {
            return;
        };
        self.open_url(&url);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn about_distinguishes_engineering_and_upstream() {
        let info = super::info();
        assert_eq!(info.links.len(), 2);
        assert_eq!(info.links[0].url, "https://github.com/capskov/pdfcraft-engineering");
        assert_eq!(info.links[1].url, pdfcraft_engine::links::GITHUB);
    }
}
