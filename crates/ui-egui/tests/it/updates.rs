//! Engineering policy: manual upgrades only, including stale preferences and UI automation.
use crate::control::{info, services_asking};
use crate::support::AppHarness as _;
use craft::host::Host;
use craft::update::stack_dialogs::{UpdateCheckDialog, UpdatePromptDialog};
use egui_kittest::Harness;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::settings::import_json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

#[test]
fn engineering_update_policy_blocks_network_and_stale_preferences() {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let count = count.clone();
        let host = Arc::new(Host::builder(info()).build());
        let mut app = PdfCraftApp::with_host(
            host,
            services_asking(Some(Arc::new(move || {
                count.fetch_add(1, SeqCst);
                Ok(None)
            }))),
        );
        app.set_startup_update_check(true);
        app.apply_settings(&import_json(r#"{"update_check_at_start": true}"#).0);
        app
    });
    h.run_steps(3);
    assert_eq!(h.state().settings_snapshot().layout.update_check_at_start, Some(false));
    assert!(h.execute("help.check_updates"));
    for _ in 0..10 {
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(calls.load(SeqCst), 0);
    assert!(!h.state().dialogs.is_open::<UpdateCheckDialog>());
    assert!(!h.state().dialogs.is_open::<UpdatePromptDialog>());
}
