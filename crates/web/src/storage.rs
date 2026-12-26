//! What the browser does with the saved answers, and installing the site. The page's loader
//! sets the hooks these read, and sends [`CHANGED`] when one changes.

use leptos::ev::Custom;
use leptos::prelude::*;
use spodeian_persist::{
    StorageDiagnostics, query_storage_diagnostics, request_persistent_storage, trigger_pwa_install,
};

use crate::session::Session;

/// The loader's event for a change in storage or installation.
const CHANGED: &str = "ipip-storage";

/// The storage and installation facts, kept up to date.
pub fn use_diagnostics() -> RwSignal<StorageDiagnostics> {
    let diagnostics = RwSignal::new(StorageDiagnostics::default());
    Effect::new(move |_| {
        let read = move || diagnostics.set(query_storage_diagnostics());
        read();
        let changes =
            window_event_listener(Custom::<leptos::ev::CustomEvent>::new(CHANGED), move |_| {
                read()
            });
        on_cleanup(move || changes.remove());
    });
    diagnostics
}

fn persist_button(label: &'static str) -> impl IntoView {
    view! { <button type="button" on:click=move |_| request_persistent_storage()>{label}</button> }
}

/// A warning while the browser may drop the answers, or once it has run out of room.
#[component]
pub fn StorageBanner(session: Session, diagnostics: RwSignal<StorageDiagnostics>) -> impl IntoView {
    let dismissed = RwSignal::new(None::<(bool, Option<bool>)>);
    let state = move || {
        (
            diagnostics.with(|d| d.is_persisted == Some(false)),
            session.full.get(),
        )
    };
    let shown = move || {
        let now = state();
        (now.0 || now.1.is_some()) && dismissed.get() != Some(now)
    };
    view! {
        <Show when=shown>
            <div class="notice actions" role="alert">
                <span>
                    {move || match state() {
                        (true, None) => "This browser may clear your answers when it runs short of space.",
                        (true, Some(_)) => "This browser may clear your answers, and its storage is full.",
                        (false, Some(true)) => "Storage is full: older undo steps were dropped to make room.",
                        (false, _) => "Storage is full. Save a backup so that nothing is lost.",
                    }}
                </span>
                <button type="button" on:click=move |_| {
                    if let Err(error) = session.backup() {
                        session.notice.set(format!("No backup was made: {error}"));
                    }
                }>"Save a backup"</button>
                {persist_button("Keep my answers")}
                <button type="button" on:click=move |_| dismissed.set(Some(state()))>"Dismiss"</button>
            </div>
        </Show>
    }
}

/// Offered while the browser will install the site.
#[component]
pub fn InstallButton(diagnostics: RwSignal<StorageDiagnostics>) -> impl IntoView {
    view! {
        <Show when=move || diagnostics.with(|d| d.pwa_install_available)>
            <button type="button" on:click=move |_| trigger_pwa_install()>"Install app"</button>
        </Show>
    }
}

/// The storage and offline details, for finding out why something was not kept.
#[component]
pub fn Diagnostics(session: Session, diagnostics: RwSignal<StorageDiagnostics>) -> impl IntoView {
    let persisted = move || diagnostics.with(|d| d.is_persisted);
    let depth = move || {
        session.state.with(|s| {
            format!(
                "{} undo and {} redo steps kept",
                s.questionnaire.undo_stack.len(),
                s.questionnaire.redo_stack.len()
            )
        })
    };
    view! {
        <details id="diagnostics">
            <summary>"Storage and offline diagnostics"</summary>
            <ul>
                <li>
                    {move || match persisted() {
                        Some(true) => "Persistence: the browser has promised to keep your answers.",
                        Some(false) => "Persistence: best effort. The browser may clear this site's data when short of space.",
                        None => "Persistence: the browser does not say.",
                    }}
                </li>
                <li>{move || diagnostics.with(|d| format!("Storage: {}", d.backend.label()))}</li>
                <li>{depth}</li>
                <li>
                    {move || match session.full.get() {
                        Some(true) => "Storage was full; undo history was compacted.",
                        Some(false) => "Storage was full, and there was no undo history to drop.",
                        None => "Undo history is compacted only if storage fills.",
                    }}
                </li>
                <li>
                    {move || diagnostics.with(|d| if d.is_pwa_installed {
                        "Installed as an app."
                    } else if d.pwa_install_available {
                        "Not installed; this browser can install it."
                    } else {
                        "Works offline. Your browser's menu may offer to add it to your home screen."
                    })}
                </li>
            </ul>
            <div class="actions">
                <Show when=move || persisted() != Some(true)>{persist_button("Ask the browser to keep them")}</Show>
                <InstallButton diagnostics=diagnostics />
            </div>
        </details>
    }
}
