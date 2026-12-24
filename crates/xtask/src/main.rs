//! `cargo run -p xtask -- build | serve | css | check | deploy | doctor`.

use std::path::Path;
use std::process::ExitCode;

use leptos::prelude::*;
use shared::SITE;
use spodeian_leptos_ui::site::render_document;
use spodeian_site::build::pipeline::Error;
use spodeian_site::build::xtask::{XtaskConfig, main_with};
use spodeian_site::manifest::PageDef;
use web::App;

/// Styles, the app manifest and the loader. The loader also registers the service worker and
/// drops the caches the egui build's worker left behind.
const HEAD: &str = "<link rel=\"stylesheet\" href=\"/kit.css\">\
    <link rel=\"stylesheet\" href=\"/site.css\">\
    <link rel=\"manifest\" href=\"/manifest.json\">\
    <meta name=\"theme-color\" content=\"#121212\">\
    <script type=\"module\">\
    import init, { hydrate } from '/pkg/web.js';\
    if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js');\
    if ('caches' in window) caches.keys().then(keys => keys\
    .filter(k => k.startsWith('ipip-neo-cache-')).forEach(k => caches.delete(k)));\
    await init({ module_or_path: '/pkg/web.wasm' });\
    hydrate();\
    </script>";

fn render(page: &PageDef) -> Result<String, Error> {
    let path = page.path.to_string();
    Ok(render_document(
        &SITE,
        HEAD,
        move || view! { <App path=path /> },
    ))
}

#[allow(clippy::print_stdout, clippy::print_stderr)] // The command's own output.
fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut config = XtaskConfig::new(&root, &SITE, &[]);
    // A plain stylesheet: there is no Sass step.
    config.css_path = config.root.join("public/kit.css");
    match main_with(&config, render) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_stylesheet_is_current() {
        assert_eq!(
            include_str!("../../../public/kit.css").replace("\r\n", "\n"),
            spodeian_site::build::xtask::emit_kit_scss(&SITE),
            "run `cargo run -p xtask -- css`"
        );
    }

    #[test]
    fn every_page_renders_its_heading() {
        for page in SITE.pages {
            let html = render(page).unwrap_or_default();
            assert!(html.contains("<h1"), "{}", page.path);
            assert!(html.contains(page.description), "{}", page.path);
        }
    }
}
