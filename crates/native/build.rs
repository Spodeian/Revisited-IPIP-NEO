//! Generates Tauri's context for the phone targets, the only ones that link Tauri.

fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "android" || os == "ios" {
        tauri_build::build();
    }
}
