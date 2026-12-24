//! What only the browser can do. On the server each of these does nothing.

/// The address bar's fragment, including `#`.
pub fn fragment() -> String {
    #[cfg(feature = "hydrate")]
    {
        leptos::prelude::window()
            .location()
            .hash()
            .unwrap_or_default()
    }
    #[cfg(not(feature = "hydrate"))]
    String::new()
}

/// The origin to put in shared links, such as `https://ipip-neo.spodeian.trade`.
pub fn origin() -> String {
    #[cfg(feature = "hydrate")]
    if let Ok(origin) = leptos::prelude::window().location().origin()
        && is_public_origin(&origin)
    {
        return origin;
    }
    shared::SITE.base_url.to_string()
}

/// Whether others can open links to `origin`: not so in the phone apps.
#[cfg(any(feature = "hydrate", test))]
fn is_public_origin(origin: &str) -> bool {
    origin.starts_with("http") && !origin.ends_with("//tauri.localhost")
}

/// Leaves this page for `url`, without adding to the history.
pub fn replace_location(url: &str) {
    #[cfg(feature = "hydrate")]
    let _ = leptos::prelude::window().location().replace(url);
    #[cfg(not(feature = "hydrate"))]
    let _ = url;
}

/// Copies `text`, then calls `done` with whether it worked.
pub fn copy(text: String, done: impl FnOnce(bool) + 'static) {
    #[cfg(feature = "hydrate")]
    {
        let written = leptos::prelude::window()
            .navigator()
            .clipboard()
            .write_text(&text);
        wasm_bindgen_futures::spawn_local(async move {
            done(wasm_bindgen_futures::JsFuture::from(written).await.is_ok());
        });
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = text;
        done(false);
    }
}

/// Reads the file chosen in `event`'s file input, then calls `done` with its name and bytes.
pub fn read_chosen_file(event: &leptos::ev::Event, done: impl FnOnce(String, Vec<u8>) + 'static) {
    #[cfg(feature = "hydrate")]
    {
        let input: web_sys::HtmlInputElement = leptos::prelude::event_target(event);
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        // So that choosing the same file again is another change.
        input.set_value("");
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(buffer) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                done(file.name(), js_sys::Uint8Array::new(&buffer).to_vec());
            }
        });
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = (event, done);
}

/// Carries preferences saved by the egui build into the kit's, unless the kit has its own.
pub fn adopt_preferences(dark: bool, high_contrast: bool, dyslexia: bool) {
    #[cfg(feature = "hydrate")]
    {
        use spodeian_tokens::ThemeMode;

        let site = &shared::SITE;
        let stored = leptos::prelude::window()
            .local_storage()
            .ok()
            .flatten()
            .and_then(|s| s.get_item(&format!("{}.prefs", site.id)).ok().flatten());
        if stored.is_some() {
            return;
        }
        let mut prefs = spodeian_site::web::load_web(site.id);
        prefs.theme = Some(match (dark, high_contrast) {
            (true, false) => ThemeMode::Dark,
            (false, false) => ThemeMode::Light,
            (true, true) => ThemeMode::HighContrastDark,
            (false, true) => ThemeMode::HighContrastLight,
        });
        prefs.dyslexia = dyslexia;
        spodeian_site::web::save_web(site.id, &prefs, None);
        spodeian_site::web::apply_for_site(site, &prefs);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = (dark, high_contrast, dyslexia);
}

#[cfg(test)]
mod tests {
    use super::is_public_origin;

    #[test]
    fn links_shared_from_the_phone_apps_point_at_the_website() {
        assert!(is_public_origin("https://ipip-neo.spodeian.trade"));
        assert!(is_public_origin("http://localhost:8787"));
        assert!(!is_public_origin("http://tauri.localhost"));
        assert!(!is_public_origin("tauri://localhost"));
        assert!(!is_public_origin("null"));
    }
}
