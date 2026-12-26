//! What only the browser can do. On the server each of these does nothing.

/// The address bar's fragment, including `#`.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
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

/// The site's own origin, such as `https://ipip-neo.spodeian.trade`.
pub fn origin() -> String {
    #[cfg(feature = "hydrate")]
    if let Ok(origin) = leptos::prelude::window().location().origin() {
        return origin;
    }
    shared::SITE.base_url.to_string()
}

/// Leaves this page for `url`, without adding to the history.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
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
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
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

/// Milliseconds since the Unix epoch.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
pub fn now_ms() -> f64 {
    #[cfg(feature = "hydrate")]
    return js_sys::Date::now();
    #[cfg(not(feature = "hydrate"))]
    0.0
}

/// Whether the window is large enough for scrolling over the question to step through them.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
pub fn roomy() -> bool {
    #[cfg(feature = "hydrate")]
    {
        let window = leptos::prelude::window();
        let size = |v: Result<leptos::wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64());
        size(window.inner_width()).is_some_and(|w| w >= 900.0)
            && size(window.inner_height()).is_some_and(|h| h >= 600.0)
    }
    #[cfg(not(feature = "hydrate"))]
    false
}

/// Whether a modal dialog is open.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
pub fn dialog_open() -> bool {
    #[cfg(feature = "hydrate")]
    return matches!(
        leptos::prelude::document().query_selector("dialog[open]"),
        Ok(Some(_))
    );
    #[cfg(not(feature = "hydrate"))]
    false
}

/// Goes to `url`.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
pub fn go(url: &str) {
    #[cfg(feature = "hydrate")]
    let _ = leptos::prelude::window().location().assign(url);
    #[cfg(not(feature = "hydrate"))]
    let _ = url;
}

/// Presses the kit's own theme or dyslexia button.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
pub fn press_preference(which: &str) {
    #[cfg(feature = "hydrate")]
    {
        use leptos::wasm_bindgen::JsCast;
        let selector = format!("[data-sk-pref=\"{which}\"]");
        if let Ok(Some(button)) = leptos::prelude::document().query_selector(&selector)
            && let Ok(button) = button.dyn_into::<web_sys::HtmlElement>()
        {
            button.click();
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = which;
}

/// Opens the `<details>` called `id` and scrolls to it. `false` if this page has none.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
pub fn reveal(id: &str) -> bool {
    #[cfg(feature = "hydrate")]
    if let Some(element) = leptos::prelude::document().get_element_by_id(id) {
        let _ = element.set_attribute("open", "");
        element.scroll_into_view();
        return true;
    }
    let _ = id;
    false
}

/// Hides or shows the site's header.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
pub fn hide_header(hide: bool) {
    #[cfg(feature = "hydrate")]
    if let Some(root) = leptos::prelude::document().document_element() {
        let _ = if hide {
            root.set_attribute("data-hide-header", "")
        } else {
            root.remove_attribute("data-hide-header")
        };
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = hide;
}

/// Whether a key was pressed in a form field, where it is not a shortcut.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
pub fn in_field(event: &leptos::ev::KeyboardEvent) -> bool {
    #[cfg(feature = "hydrate")]
    {
        use leptos::wasm_bindgen::JsCast;
        event
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|e| matches!(e.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT"))
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = event;
        false
    }
}
