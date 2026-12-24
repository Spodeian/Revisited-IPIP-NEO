#![deny(missing_docs)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

//! The Android and iOS apps: a Tauri shell around the pre-rendered website.
//! **Tier:** 3 (runner) | **Stability:** Experimental | **Contexts:** native (Android, iOS)

/// Whether the app's own window keeps an address. Web and mail links leave for the system
/// browser, as a phone app has no address bar to come back with.
///
/// **Stability: Experimental**
///
/// **Contexts: native**
#[must_use]
pub fn stays_in_app(scheme: &str, host: Option<&str>) -> bool {
    !matches!(scheme, "http" | "https" | "mailto") || host == Some("tauri.localhost")
}

// A private module, because Tauri's macro adds an exported function without documentation
// beside `run`, which the crate's `missing_docs` would refuse on iOS.
#[cfg(any(target_os = "android", target_os = "ios"))]
mod entry {
    #![allow(missing_docs)]

    use super::stays_in_app;

    /// Starts the app and does not return until it closes.
    #[cfg_attr(mobile, tauri::mobile_entry_point)]
    pub fn run() {
        use tauri_plugin_opener::OpenerExt;

        spodeian_telemetry::init_default();

        let external_links = tauri::plugin::Builder::<tauri::Wry>::new("external-links")
            .on_navigation(|webview, url| {
                let stays = stays_in_app(url.scheme(), url.host_str());
                if !stays && let Err(e) = webview.opener().open_url(url.as_str(), None::<&str>) {
                    tracing::warn!("Could not open a link in the browser: {e}");
                }
                stays
            })
            .build();

        if let Err(e) = tauri::Builder::default()
            // Links are handled above, so the pages get no script and no permission for it.
            .plugin(
                tauri_plugin_opener::Builder::new()
                    .open_js_links_on_click(false)
                    .build(),
            )
            .plugin(external_links)
            .run(tauri::generate_context!())
        {
            tracing::error!("The app stopped: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::stays_in_app;

    #[test]
    fn only_the_apps_own_pages_stay_in_the_window() {
        assert!(stays_in_app("tauri", Some("localhost")));
        assert!(stays_in_app("http", Some("tauri.localhost")));
        assert!(stays_in_app("blob", None));
        assert!(!stays_in_app("https", Some("doi.org")));
        assert!(!stays_in_app("mailto", None));
    }
}
