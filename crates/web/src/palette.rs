//! The command palette, opened with Ctrl or Cmd and K.

use leptos::ev;
use leptos::html::Dialog;
use leptos::prelude::*;
use shared::AdministrationMode;

use crate::browser;
use crate::session::Session;

#[derive(Clone, Copy)]
enum Command {
    View,
    Protocol,
    Snapshot,
    Theme,
    Dyslexia,
    Map,
    Export,
    Import,
    Help,
}

const COMMANDS: [(Command, &str); 9] = [
    (Command::View, "Switch between questions and results"),
    (
        Command::Protocol,
        "Switch between the full and rapid protocols",
    ),
    (Command::Snapshot, "Save a snapshot"),
    (Command::Theme, "Change theme"),
    (Command::Dyslexia, "Dyslexia-friendly text"),
    (Command::Map, "Open the item map"),
    (Command::Export, "Preview a JSON export"),
    (Command::Import, "Restore a backup"),
    (Command::Help, "Help, methods and limitations"),
];

/// Opens the section on this page, or goes to the page that has it.
fn show(id: &str, page: &str) {
    if !browser::reveal(id) {
        browser::go(&format!("{page}#{id}"));
    }
}

fn run(command: Command, session: Session) {
    match command {
        // Only the assessment has the item map.
        Command::View => browser::go(if browser::reveal("results-page") {
            "/assessment"
        } else {
            "/results"
        }),
        Command::Protocol => session.edit(|s| {
            let next = match s.questionnaire.admin_mode {
                AdministrationMode::Full221 => AdministrationMode::Rapid112,
                AdministrationMode::Rapid112 => AdministrationMode::Full221,
            };
            s.questionnaire.set_administration_mode(next);
        }),
        Command::Snapshot => session.snapshot(),
        Command::Theme => browser::press_preference("theme"),
        Command::Dyslexia => browser::press_preference("dyslexia"),
        Command::Map => show("item-map", "/assessment"),
        Command::Export => show("export-preview", "/results"),
        Command::Import => show("your-data", "/assessment"),
        Command::Help => browser::go("/about"),
    }
}

fn matching(query: &str) -> impl Iterator<Item = (Command, &'static str)> {
    let query = query.trim().to_lowercase();
    COMMANDS
        .into_iter()
        .filter(move |(_, name)| name.to_lowercase().contains(&query))
}

/// A button that opens the palette, and the palette itself.
#[component]
pub fn Palette(session: Session) -> impl IntoView {
    let dialog = NodeRef::<Dialog>::new();
    let query = RwSignal::new(String::new());
    let open = move || {
        query.set(String::new());
        if let Some(dialog) = dialog.get_untracked() {
            let _ = dialog.show_modal();
        }
    };
    let close = move || {
        if let Some(dialog) = dialog.get_untracked() {
            dialog.close();
        }
    };
    let choose = move |command| {
        close();
        run(command, session);
    };
    Effect::new(move |_| {
        let keys = window_event_listener(ev::keydown, move |e| {
            if (e.ctrl_key() || e.meta_key()) && e.key().eq_ignore_ascii_case("k") {
                e.prevent_default();
                if browser::dialog_open() {
                    close();
                } else {
                    open();
                }
            }
        });
        on_cleanup(move || keys.remove());
    });
    let list = move || {
        query.with(|q| {
            matching(q)
                .map(|(command, name)| {
                    view! { <li><button type="button" on:click=move |_| choose(command)>{name}</button></li> }
                })
                .collect_view()
        })
    };
    view! {
        <button type="button" aria-keyshortcuts="Control+K Meta+K" on:click=move |_| open()>
            "Commands"
        </button>
        <dialog node_ref=dialog class="palette" aria-label="Commands">
            <form on:submit=move |e| {
                e.prevent_default();
                if let Some((command, _)) = query.with_untracked(|q| matching(q).next()) {
                    choose(command);
                }
            }>
                <input
                    type="search"
                    aria-label="Filter commands"
                    autofocus
                    prop:value=move || query.get()
                    on:input=move |e| query.set(event_target_value(&e))
                />
            </form>
            <ul>{list}</ul>
            <button type="button" on:click=move |_| close()>"Close"</button>
        </dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_found_by_any_part_of_their_name() {
        assert_eq!(matching("").count(), COMMANDS.len());
        assert_eq!(matching(" THEME ").count(), 1);
        assert_eq!(matching("zzz").count(), 0);
    }
}
