use leptos::ev;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::Element;
use shared::{
    AdministrationMode, AppState, QuestionnaireState, Response, export_to_compressed_bson,
    import_backup,
};
use spodeian_persist::{
    query_storage_diagnostics, request_persistent_storage, trigger_binary_download,
};

use crate::browser;
use crate::session::{Session, Status};

const RESPONSES: [Response; 5] = [
    Response::StronglyDisagree,
    Response::Disagree,
    Response::Neutral,
    Response::Agree,
    Response::StronglyAgree,
];

/// What the question card and its controls show.
#[derive(Clone, PartialEq)]
struct Focus {
    number: usize,
    text: String,
    response: Option<Response>,
    total: usize,
    answered: usize,
    can_undo: bool,
    can_redo: bool,
    complete: bool,
}

fn focus(q: &QuestionnaireState) -> Focus {
    let question = q.questions.get(q.current_focus_idx);
    Focus {
        number: q.current_focus_idx + 1,
        text: question.map(|q| q.text.clone()).unwrap_or_default(),
        response: question.and_then(|q| q.response),
        total: q.active_total_count(),
        answered: q.active_answered_count(),
        can_undo: q.can_undo(),
        can_redo: q.can_redo(),
        complete: q.is_completed(),
    }
}

fn answer(session: Session, response: Response) {
    session.edit(|s| {
        s.questionnaire
            .answer_question(s.questionnaire.current_focus_idx, response);
    });
}

fn clear(session: Session) {
    session.edit(|s| {
        s.questionnaire
            .clear_response(s.questionnaire.current_focus_idx);
    });
}

fn step(session: Session, change: fn(&mut QuestionnaireState)) {
    session.edit(|s| change(&mut s.questionnaire));
}

fn undo(q: &mut QuestionnaireState) {
    q.undo();
}

fn redo(q: &mut QuestionnaireState) {
    q.redo();
}

fn on_key(session: Session, event: &ev::KeyboardEvent) {
    // Typing in a field or pressing a button's own keys is not a shortcut.
    let in_field = event
        .target()
        .and_then(|t| t.dyn_into::<Element>().ok())
        .is_some_and(|e| matches!(e.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT"));
    if in_field || event.alt_key() {
        return;
    }
    let command = event.ctrl_key() || event.meta_key();
    let shift = event.shift_key();
    match event.key().as_str() {
        "z" if command && !shift => step(session, undo),
        "y" if command => step(session, redo),
        "Z" | "z" if command && shift => step(session, redo),
        _ if command => return,
        key @ ("1" | "2" | "3" | "4" | "5") => {
            if let Some(response) = key.parse::<usize>().ok().and_then(|n| RESPONSES.get(n - 1)) {
                answer(session, *response);
            }
        }
        "Delete" | "Backspace" => clear(session),
        "ArrowLeft" if shift => step(session, QuestionnaireState::navigate_previous_unanswered),
        "ArrowLeft" => step(session, QuestionnaireState::navigate_previous),
        "ArrowRight" if shift => step(session, QuestionnaireState::navigate_next_unanswered),
        "ArrowRight" => step(session, QuestionnaireState::skip_current),
        _ => return,
    }
    event.prevent_default();
}

#[component]
pub fn Assessment() -> impl IntoView {
    let session = Session::start();
    let now = Memo::new(move |_| session.state.with(|s| focus(&s.questionnaire)));
    let stalled = RwSignal::new(false);
    Effect::new(move |_| {
        let keys = window_event_listener(ev::keydown, move |e| on_key(session, &e));
        on_cleanup(move || keys.remove());
        set_timeout(move || stalled.set(true), std::time::Duration::from_secs(5));
    });
    let locked = move || session.locked();

    view! {
        <Show when=move || session.status.get() == Status::Loading>
            <p role="status">"Loading your saved answers…"</p>
            <Show when=move || stalled.get()>
                <p>"This is taking a while. Closing other tabs of this site may help."</p>
                <button
                    type="button"
                    on:click=move |_| {
                        session.give_up("Nothing is being saved: download a backup before closing.")
                    }
                >
                    "Continue without saving"
                </button>
            </Show>
        </Show>
        <p class="notice" role="status">{move || session.notice.get()}</p>

        <section class="card" aria-labelledby="question-heading">
            <h2 id="question-heading">
                {move || now.with(|f| format!("Item {}", f.number))}
            </h2>
            <p class="statement" aria-live="polite">{move || now.with(|f| f.text.clone())}</p>
            <div class="responses" role="group" aria-label="How accurately does this describe you?">
                {RESPONSES
                    .into_iter()
                    .zip(1..)
                    .map(|(response, key)| {
                        view! {
                            <button
                                type="button"
                                disabled=locked
                                aria-pressed=move || {
                                    (now.with(|f| f.response) == Some(response)).to_string()
                                }
                                aria-keyshortcuts=key.to_string()
                                on:click=move |_| answer(session, response)
                            >
                                <kbd aria-hidden="true">{key}</kbd>
                                " "
                                {response.label()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
            <div class="actions">
                <button type="button" disabled=locked on:click=move |_| step(session, QuestionnaireState::navigate_previous)>
                    "Previous"
                </button>
                <button type="button" disabled=locked on:click=move |_| step(session, QuestionnaireState::skip_current)>
                    "Skip"
                </button>
                <button type="button" disabled=locked on:click=move |_| step(session, QuestionnaireState::navigate_previous_unanswered)>
                    "Previous unanswered"
                </button>
                <button type="button" disabled=locked on:click=move |_| step(session, QuestionnaireState::navigate_next_unanswered)>
                    "Next unanswered"
                </button>
                <button type="button" disabled=move || locked() || now.with(|f| f.response.is_none()) on:click=move |_| clear(session)>
                    "Clear answer"
                </button>
                <button type="button" disabled=move || locked() || !now.with(|f| f.can_undo) on:click=move |_| step(session, undo)>
                    "Undo"
                </button>
                <button type="button" disabled=move || locked() || !now.with(|f| f.can_redo) on:click=move |_| step(session, redo)>
                    "Redo"
                </button>
            </div>
            <label class="progress">
                <span>
                    {move || now.with(|f| format!("{} of {} answered", f.answered, f.total))}
                </span>
                <progress
                    max=move || now.with(|f| f.total)
                    value=move || now.with(|f| f.answered)
                ></progress>
            </label>
            <Show when=move || now.with(|f| f.complete)>
                <p class="actions">
                    <a class="primary" href="/results">"All answered: see your results"</a>
                </p>
            </Show>
        </section>

        <Protocol session=session />
        <ItemMap session=session />
        <YourData session=session />
    }
}

#[component]
fn Protocol(session: Session) -> impl IntoView {
    let mode = move || session.state.with(|s| s.questionnaire.admin_mode);
    let choice = move |to: AdministrationMode| {
        view! {
            <label>
                <input
                    type="radio"
                    name="protocol"
                    disabled=move || session.locked()
                    prop:checked=move || mode() == to
                    on:change=move |_| session.edit(|s| s.questionnaire.set_administration_mode(to))
                />
                " "
                {to.label()}
            </label>
        }
    };
    view! {
        <fieldset>
            <legend>"Protocol"</legend>
            {choice(AdministrationMode::Full221)}
            {choice(AdministrationMode::Rapid112)}
        </fieldset>
    }
}

/// Every item with its answer, to jump to one. Built only while open.
#[component]
fn ItemMap(session: Session) -> impl IntoView {
    let open = RwSignal::new(false);
    let items = move || {
        session.state.with(|s| {
            let q = &s.questionnaire;
            q.questions
                .iter()
                .enumerate()
                .map(|(index, question)| {
                    let answer = question.response.map_or("unanswered", Response::label);
                    let name = format!("Item {}: {answer}", index + 1);
                    view! {
                        <button
                            type="button"
                            aria-label=name.clone()
                            title=format!("{name}. {}", question.text)
                            data-answer=question.response.map(Response::shortcut)
                            aria-current=(index == q.current_focus_idx).then_some("true")
                            on:click=move |_| session.edit(|s| s.questionnaire.current_focus_idx = index)
                        >
                            {index + 1}
                        </button>
                    }
                })
                .collect_view()
        })
    };
    view! {
        <details on:toggle=move |_| open.update(|o| *o = !*o)>
            <summary>"Item map"</summary>
            <div class="item-map">{move || open.get().then(items)}</div>
        </details>
    }
}

/// Importing, backing up, resetting and the browser's storage.
#[component]
fn YourData(session: Session) -> impl IntoView {
    let pasted = RwSignal::new(String::new());
    let outcome = RwSignal::new(String::new());
    let confirming = RwSignal::new(false);
    let persisted = RwSignal::new(None::<bool>);
    let restore = move |name: &str, bytes: &[u8]| {
        session.edit(|s: &mut AppState| {
            outcome.set(match import_backup(&mut s.questionnaire, bytes) {
                Ok(count) => format!("Restored {count} answers from {name}."),
                Err(error) => format!("Could not read {name}. {error}."),
            });
        });
    };
    let backup = move |_| {
        session
            .state
            .with_untracked(|s| match export_to_compressed_bson(&s.questionnaire) {
                Ok(bytes) => trigger_binary_download(
                    "ipip_neo_assessment_backup.bson",
                    &bytes,
                    "application/octet-stream",
                ),
                Err(error) => outcome.set(format!("No backup was made: {error}")),
            });
    };
    let check_storage = move || persisted.set(query_storage_diagnostics().is_persisted);

    view! {
        <details on:toggle=move |_| check_storage()>
            <summary>"Your data"</summary>
            <p>
                {move || match persisted.get() {
                    Some(true) => "This browser has promised to keep your answers.",
                    Some(false) => "This browser may clear your answers when it runs short of space. Keep a backup.",
                    None => "Your answers are saved in this browser only.",
                }}
            </p>
            <div class="actions">
                <Show when=move || persisted.get() == Some(false)>
                    <button type="button" on:click=move |_| {
                        request_persistent_storage();
                        set_timeout(check_storage, std::time::Duration::from_secs(1));
                    }>"Ask the browser to keep them"</button>
                </Show>
                <button type="button" on:click=backup>"Download a backup"</button>
            </div>
            <p>
                <label>
                    "Restore from a backup file (.bson, .json or .csv) "
                    <input
                        type="file"
                        accept=".bson,.json,.csv"
                        disabled=move || session.locked()
                        on:change=move |e| {
                            browser::read_chosen_file(&e, move |name, bytes| restore(&name, &bytes))
                        }
                    />
                </label>
            </p>
            <p>
                <label for="pasted">"Or paste CSV, JSON or base64 BSON"</label>
                <textarea id="pasted" rows="4" prop:value=move || pasted.get() on:input=move |e| pasted.set(event_target_value(&e))></textarea>
                <button
                    type="button"
                    disabled=move || session.locked() || pasted.with(|p| p.trim().is_empty())
                    on:click=move |_| restore("the pasted text", pasted.get_untracked().trim().as_bytes())
                >
                    "Restore pasted text"
                </button>
            </p>
            <p role="status">{move || outcome.get()}</p>
            <div class="actions">
                <Show
                    when=move || confirming.get()
                    fallback=move || view! {
                        <button type="button" disabled=move || session.locked() on:click=move |_| confirming.set(true)>
                            "Reset the assessment"
                        </button>
                    }
                >
                    <p>"Clear all answers and start again from the first item?"</p>
                    <button type="button" on:click=move |_| {
                        session.edit(AppState::reset_questionnaire);
                        confirming.set(false);
                    }>"Yes, clear them"</button>
                    <button type="button" on:click=move |_| confirming.set(false)>"Keep them"</button>
                </Show>
            </div>
        </details>
    }
}
