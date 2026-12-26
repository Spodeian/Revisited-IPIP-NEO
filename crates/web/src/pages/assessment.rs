use leptos::ev;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::Element;
use shared::{AdministrationMode, AppState, QuestionnaireState, Response, import_backup};

use crate::browser;
use crate::pages::results::LiveResults;
use crate::palette::Palette;
use crate::session::{Session, Status};
use crate::storage::{Diagnostics, InstallButton, StorageBanner, use_diagnostics};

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
    if session.locked() {
        return;
    }
    session.answered_at.update(|at| {
        at.push(browser::now_ms());
        if at.len() > 25 {
            at.remove(0);
        }
    });
    session.edit(|s| {
        s.questionnaire
            .answer_question(s.questionnaire.current_focus_idx, response);
    });
}

/// How long the rest will take at the pace of the latest answers, once there are three.
fn time_remaining(answered_at: &[f64], unanswered: usize) -> Option<String> {
    let (first, last) = (answered_at.first()?, answered_at.last()?);
    let elapsed = (last - first) / 1000.0;
    if unanswered == 0 || answered_at.len() < 3 || elapsed <= 0.5 {
        return None;
    }
    let per_item = (elapsed / (answered_at.len() - 1) as f64).clamp(1.0, 30.0);
    let seconds = (unanswered as f64 * per_item).round() as u64;
    Some(match seconds / 60 {
        0 => format!("~{seconds}s"),
        minutes => format!("~{minutes}m {}s", seconds % 60),
    })
}

/// What each answer counts for, as its hover text.
fn hint(response: Response, key: u8) -> String {
    format!(
        "{} ({:+.1} points). Press {key}",
        response.label(),
        response.to_score()
    )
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

fn undo(session: Session) {
    if !session.locked() && session.state.with_untracked(|s| s.questionnaire.can_undo()) {
        session.edit(|s| {
            s.questionnaire.undo();
        });
        session.announce("Undone");
    }
}

fn redo(session: Session) {
    if !session.locked() && session.state.with_untracked(|s| s.questionnaire.can_redo()) {
        session.edit(|s| {
            s.questionnaire.redo();
        });
        session.announce("Redone");
    }
}

fn on_key(session: Session, event: &ev::KeyboardEvent) {
    // Typing in a field, or keys pressed in a dialog, are not shortcuts.
    // The live results panel keeps the arrow keys for scrolling.
    let scrolling = event.key().starts_with("Arrow")
        && event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .is_some_and(|e| matches!(e.closest(".live"), Ok(Some(_))));
    if browser::in_field(&event) || scrolling || event.alt_key() || browser::dialog_open() {
        return;
    }
    let command = event.ctrl_key() || event.meta_key();
    let shift = event.shift_key();
    match event.key().as_str() {
        "z" if command && !shift => undo(session),
        "y" if command => redo(session),
        "Z" | "z" if command && shift => redo(session),
        _ if command => return,
        key @ ("1" | "2" | "3" | "4" | "5") => {
            if let Some(response) = key.parse::<usize>().ok().and_then(|n| RESPONSES.get(n - 1)) {
                answer(session, *response);
            }
        }
        "Delete" | "Backspace" => clear(session),
        "ArrowLeft" | "ArrowUp" if shift => {
            step(session, QuestionnaireState::navigate_previous_unanswered);
        }
        "ArrowLeft" | "ArrowUp" => step(session, QuestionnaireState::navigate_previous),
        "ArrowRight" | "ArrowDown" if shift => {
            step(session, QuestionnaireState::navigate_next_unanswered);
        }
        "ArrowRight" | "ArrowDown" => step(session, QuestionnaireState::skip_current),
        _ => return,
    }
    event.prevent_default();
}

#[component]
pub fn Assessment() -> impl IntoView {
    let session = Session::start();
    let now = Memo::new(move |_| session.state.with(|s| focus(&s.questionnaire)));
    let stalled = RwSignal::new(false);
    let diagnostics = use_diagnostics();
    let headerless = RwSignal::new(false);
    let live = RwSignal::new(false);
    let scroll = StoredValue::new((0.0_f64, 0.0_f64));
    let on_wheel = move |event: ev::WheelEvent| {
        // Ctrl or pinch zooms and a sideways swipe goes back: leave both to the browser.
        let zoom = event.ctrl_key() || event.meta_key();
        if zoom || event.delta_x().abs() >= event.delta_y().abs() || !browser::roomy() {
            return;
        }
        event.prevent_default();
        // A mouse in line mode reports about 3 per notch; a touchpad, many small pixel steps.
        let delta = event.delta_y() * if event.delta_mode() == 1 { 16.0 } else { 1.0 };
        let (mut travelled, mut last) = scroll.get_value();
        let now = browser::now_ms();
        if now - last > 350.0 {
            travelled += delta;
            if travelled.abs() > 40.0 {
                step(
                    session,
                    if travelled > 0.0 {
                        QuestionnaireState::skip_current
                    } else {
                        QuestionnaireState::navigate_previous
                    },
                );
                (travelled, last) = (0.0, now);
            }
        }
        scroll.set_value((travelled, last));
    };
    let remaining = move || {
        session
            .answered_at
            .with(|at| now.with(|f| time_remaining(at, f.total.saturating_sub(f.answered))))
    };
    Effect::new(move |_| {
        let keys = window_event_listener(ev::keydown, move |e| on_key(session, &e));
        on_cleanup(move || keys.remove());
        let fragment = browser::fragment();
        browser::reveal(fragment.trim_start_matches('#'));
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
        <StorageBanner session=session diagnostics=diagnostics />

        <div class="beside">
        <section class="card" aria-labelledby="question-heading" on:wheel=on_wheel>
            <h2 id="question-heading">
                {move || now.with(|f| format!("Item {}", f.number))}
            </h2>
            <p
                class="statement"
                aria-live="polite"
                title="Rate how accurately this statement describes you: choose the answer (1 to 5) that best reflects your usual behaviour."
            >
                {move || now.with(|f| f.text.clone())}
            </p>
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
                                title=hint(response, key)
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
                <button type="button" disabled=move || locked() || !now.with(|f| f.can_undo) on:click=move |_| undo(session)>
                    "Undo"
                </button>
                <button type="button" disabled=move || locked() || !now.with(|f| f.can_redo) on:click=move |_| redo(session)>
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
            <p class="meta">
                <span>{move || remaining().map(|t| format!("About {} left", t.trim_start_matches('~')))}</span>
                <span role="status">{move || session.flash.get()}</span>
            </p>
            <Show when=move || now.with(|f| f.complete)>
                <p class="actions">
                    <a class="primary" href="/results">"All answered: see your results"</a>
                </p>
            </Show>
        </section>
        <Show when=move || live.get()>
            <LiveResults session=session />
        </Show>
        </div>

        <div class="actions">
            <button
                type="button"
                class="live-toggle"
                aria-pressed=move || live.get().to_string()
                on:click=move |_| live.update(|on| *on = !*on)
            >
                "Live results"
            </button>
            <button
                type="button"
                on:click=move |_| {
                    headerless.update(|h| *h = !*h);
                    browser::hide_header(headerless.get_untracked());
                }
            >
                {move || if headerless.get() { "Show header" } else { "Hide header" }}
            </button>
            <InstallButton diagnostics=diagnostics />
            <Palette session=session />
        </div>

        <Protocol session=session />
        <ItemMap session=session />
        <YourData session=session />
        <Diagnostics session=session diagnostics=diagnostics />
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
        <details id="item-map" on:toggle=move |_| open.update(|o| *o = !*o)>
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
    let restore = move |name: &str, bytes: &[u8]| {
        session.edit(|s: &mut AppState| {
            outcome.set(match import_backup(&mut s.questionnaire, bytes) {
                Ok(count) => format!("Restored {count} answers from {name}."),
                Err(error) => format!("Could not read {name}. {error}."),
            });
        });
    };
    let backup = move |_| {
        if let Err(error) = session.backup() {
            outcome.set(format!("No backup was made: {error}"));
        }
    };

    view! {
        <details id="your-data">
            <summary>"Your data"</summary>
            <p>"Your answers are saved in this browser only."</p>
            <div class="actions">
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
                        session.reset();
                        confirming.set(false);
                    }>"Yes, clear them"</button>
                    <button type="button" on:click=move |_| confirming.set(false)>"Keep them"</button>
                </Show>
            </div>
        </details>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_left_follows_the_pace_of_the_latest_answers() {
        assert_eq!(time_remaining(&[0.0, 4000.0], 10), None);
        assert_eq!(time_remaining(&[0.0, 4000.0, 8000.0], 0), None);
        assert_eq!(
            time_remaining(&[0.0, 4000.0, 8000.0], 10).as_deref(),
            Some("~40s")
        );
        assert_eq!(
            time_remaining(&[0.0, 90_000.0, 180_000.0], 5).as_deref(),
            Some("~2m 30s")
        );
    }
}
