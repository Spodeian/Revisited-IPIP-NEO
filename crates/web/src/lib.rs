#![deny(missing_docs)]

//! The site's views: the same on the server and in the browser.
// As in `spodeian-leptos-ui`: `view!` always uses what a component returns.
#![allow(clippy::must_use_candidate)]
// Hydrating the nested view types overflows the default.
#![recursion_limit = "256"]

#[cfg(all(feature = "ssr", feature = "hydrate"))]
compile_error!("`ssr` and `hydrate` are different builds; enable one");

mod browser;
mod pages;
mod palette;
mod session;
mod storage;

use leptos::prelude::*;
use shared::SITE;
use spodeian_leptos_ui::site::{PageMeta, SiteShell};

/// The page at `path`; a trailing slash is ignored.
#[component]
pub fn App(
    /// The request path of the page to render.
    path: String,
) -> impl IntoView {
    let trimmed = path.trim_end_matches('/');
    let path = if trimmed.is_empty() { "/" } else { trimmed };
    let page = SITE
        .pages
        .iter()
        .find(|p| p.path == path)
        .or_else(|| SITE.page("404"));
    page.map(|page| {
        let body = match page.id {
            "home" => pages::home::Home().into_any(),
            "assessment" => pages::assessment::Assessment().into_any(),
            "results" => pages::results::Results().into_any(),
            "about" => pages::about::About().into_any(),
            "privacy" => pages::about::Privacy().into_any(),
            _ => pages::home::NotFound().into_any(),
        };
        view! {
            <SiteShell site=&SITE current=page.path.to_string()>
                <PageMeta site=&SITE page=page />
                <h1>{page.title}</h1>
                <p>{page.description}</p>
                {body}
            </SiteShell>
        }
    })
}

/// Called by the loader in each page's head.
#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    let path = leptos::prelude::window()
        .location()
        .pathname()
        .unwrap_or_default();
    leptos::mount::hydrate_body(move || view! { <App path=path.clone() /> });
}
