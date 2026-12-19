#![allow(clippy::type_complexity)]
#![allow(clippy::collapsible_if)]

pub mod app;
pub mod storage_manager;
pub mod types;
pub mod ui;

pub use app::PersonalityApp;
pub use storage_manager::*;
pub use types::{ExportFormat, ScreenConstraints};

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use eframe::NativeOptions;
    let mut options = NativeOptions::default();
    // eframe saves nothing on Android without a file of its own.
    options.persistence_path = app.internal_data_path().map(|dir| dir.join("app.ron"));
    options.android_app = Some(app);
    eframe::run_native(
        "Revisited IPIP-NEO",
        options,
        Box::new(|cc| Ok(Box::new(PersonalityApp::new(cc)))),
    )
    .unwrap();
}

/// iOS entry point. Call it from the host app's `main`; it does not return.
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn ios_main() {
    let mut options = eframe::NativeOptions::default();
    // eframe has no default file on iOS.
    options.persistence_path =
        Some(spodeian_persist::resolve_app_data_dir("revisited-ipip-neo").join("app.ron"));
    if let Err(e) = eframe::run_native(
        "Revisited IPIP-NEO",
        options,
        Box::new(|cc| Ok(Box::new(PersonalityApp::new(cc)))),
    ) {
        eprintln!("Revisited IPIP-NEO failed to start: {e}");
    }
}
