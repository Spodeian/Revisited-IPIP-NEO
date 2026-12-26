use base64::{Engine as _, engine::general_purpose::STANDARD};
use leptos::ev;
use leptos::prelude::*;
use shared::{
    QuestionnaireState, Row, encode_responses_to_url_code, export_shareable_summary_json,
    export_to_compressed_bson, export_to_csv, export_to_json, export_to_printable_html,
    export_to_svg, rows,
};
use spodeian_persist::{trigger_binary_download, trigger_text_download};

use crate::browser;
use crate::palette::Palette;
use crate::session::{Session, Status};

fn score_text(score: Option<f32>) -> String {
    score.map_or_else(|| "N/A".into(), |s| format!("{s:+.2}"))
}

/// A -1 to +1 track with the interval and the score. The same facts are in the table's text.
fn gauge(row: &Row) -> impl IntoView + use<> {
    let x = |s: f32| (s + 1.0) * 50.0;
    let marks = row
        .acc
        .normalized_score()
        .zip(row.interval())
        .map(|(score, (low, high))| {
            view! {
                <rect class="gauge-band" x=x(low) y="3" width=x(high) - x(low) height="6" />
                <circle class="gauge-score" cx=x(score) cy="6" r="4" />
            }
        });
    view! {
        <svg class="gauge" viewBox="-4 0 108 12" aria-hidden="true">
            <rect class="gauge-track" x="0" y="5" width="100" height="2" />
            <line class="gauge-zero" x1="50" y1="1" x2="50" y2="11" />
            {marks}
        </svg>
    }
}

fn result_row(row: Row, detailed: bool, baseline: Option<Option<f32>>) -> impl IntoView {
    let score = row.acc.normalized_score();
    let interval = row.interval().map_or_else(
        || "N/A".into(),
        |(low, high)| format!("{low:+.2} to {high:+.2}"),
    );
    let narrative = score.map(|_| {
        let percentile = row
            .acc
            .percentile_estimate(row.norms)
            .map(|p| view! { <p>{format!("Theoretical percentile: {p:.0}")}</p> });
        let text = row
            .acc
            .tier()
            .map(|tier| shared::construct_narrative(row.name, tier, row.description));
        view! { {percentile} <p>{text}</p> }
    });
    let details = detailed.then(|| {
        let a = row.acc;
        view! {
            <td>{score_text(a.standard_error())}</td>
            <td>{format!("{:+.2} / {:.2}", a.raw_score, a.total_abs_weight)}</td>
        }
    });
    let compared = baseline.map(|base| {
        view! {
            <td>{score_text(base)}</td>
            <td>{score_text(score.zip(base).map(|(now, then)| now - then))}</td>
        }
    });
    view! {
        <tr data-level=row.level.label()>
            <th scope="row">
                <details>
                    <summary>
                        <span class="level">{row.level.label()}</span>
                        " "
                        {row.name}
                    </summary>
                    <p>{row.description}</p>
                    {narrative}
                </details>
            </th>
            <td>{row.acc.tier().map_or("N/A", |t| t.label())}</td>
            <td>{score_text(score)}</td>
            <td>{interval}</td>
            <td>{gauge(&row)}</td>
            <td>{format!("{}/{}", row.acc.answered_count, row.acc.total_items)}</td>
            {details}
            {compared}
        </tr>
    }
}

#[derive(Clone, Copy)]
enum Format {
    Csv,
    Json,
    Bson,
    Svg,
    Html,
}

const FORMATS: [(Format, &str); 5] = [
    (Format::Csv, "CSV"),
    (Format::Json, "JSON"),
    (Format::Bson, "Compressed BSON"),
    (Format::Svg, "SVG graphic"),
    (Format::Html, "Printable report"),
];

/// The export as text; compressed BSON is shown as base64, which the site can restore.
fn content(format: Format, q: &QuestionnaireState) -> Result<String, String> {
    Ok(match format {
        Format::Csv => export_to_csv(q),
        Format::Json => export_to_json(q),
        Format::Bson => STANDARD.encode(export_to_compressed_bson(q)?),
        Format::Svg => export_to_svg(q),
        Format::Html => export_to_printable_html(q),
    })
}

fn download(format: Format, q: &QuestionnaireState) -> Result<(), String> {
    let (name, mime) = match format {
        Format::Csv => ("ipip_neo_tga_results.csv", "text/csv;charset=utf-8"),
        Format::Json => (
            "ipip_neo_tga_results.json",
            "application/json;charset=utf-8",
        ),
        Format::Bson => {
            trigger_binary_download(
                "ipip_neo_tga_results.bson",
                &export_to_compressed_bson(q)?,
                "application/octet-stream",
            );
            return Ok(());
        }
        Format::Svg => ("ipip_neo_tga_results.svg", "image/svg+xml;charset=utf-8"),
        Format::Html => ("ipip_neo_tga_report.html", "text/html;charset=utf-8"),
    };
    trigger_text_download(name, &content(format, q)?, mime);
    Ok(())
}

/// The text an export would hold, before downloading it.
#[component]
fn Preview(session: Session) -> impl IntoView {
    let open = RwSignal::new(false);
    let chosen = RwSignal::new(1_usize);
    let text = move || {
        let format = FORMATS.get(chosen.get()).map(|(f, _)| *f)?;
        open.get().then(|| {
            session
                .state
                .with(|s| content(format, &s.questionnaire).unwrap_or_else(|e| e))
        })
    };
    view! {
        <details id="export-preview" on:toggle=move |_| open.update(|o| *o = !*o)>
            <summary>"Preview an export"</summary>
            <label>
                "Format "
                <select on:change=move |e| chosen.set(event_target_value(&e).parse().unwrap_or(1))>
                    {FORMATS
                        .into_iter()
                        .enumerate()
                        .map(|(i, (_, name))| view! { <option value=i selected=i == 1>{name}</option> })
                        .collect_view()}
                </select>
            </label>
            <textarea readonly rows="12" aria-label="Export text" prop:value=text></textarea>
        </details>
    }
}

/// The scores beside the questions, on wide screens.
#[component]
pub fn LiveResults(session: Session) -> impl IntoView {
    let body = move || {
        session.state.with(|s| {
            rows(&s.questionnaire)
                .into_iter()
                .map(|row| {
                    view! {
                        <tr data-level=row.level.label()>
                            <th scope="row">{row.name}</th>
                            <td>{score_text(row.acc.normalized_score())}</td>
                            <td>{gauge(&row)}</td>
                            <td>{format!("{}/{}", row.acc.answered_count, row.acc.total_items)}</td>
                        </tr>
                    }
                })
                .collect_view()
        })
    };
    view! {
        <aside class="live scroll" tabindex="0" aria-label="Live results">
            <table>
                <thead>
                    <tr>
                        <th scope="col">"Construct"</th>
                        <th scope="col">"Score"</th>
                        <th scope="col">"Position"</th>
                        <th scope="col">"Answered"</th>
                    </tr>
                </thead>
                <tbody>{body}</tbody>
            </table>
        </aside>
    }
}

#[component]
pub fn Results() -> impl IntoView {
    let session = Session::start();
    let compare = RwSignal::new(None::<String>);
    let summary = Memo::new(move |_| {
        session.state.with(|s| {
            let q = &s.questionnaire;
            format!(
                "{}: {} of {} items answered.",
                q.admin_mode.label(),
                q.active_answered_count(),
                q.active_total_count()
            )
        })
    });
    let detailed = Memo::new(move |_| session.state.with(|s| s.questionnaire.show_detailed_stats));
    let table = move || {
        let detailed = detailed.get();
        session.state.with(|s| {
            let baseline = compare.with(|id| {
                s.profile_history
                    .iter()
                    .find(|p| Some(&p.id) == id.as_ref())
            });
            let body = rows(&s.questionnaire)
                .into_iter()
                .map(|row| {
                    let base = baseline.map(|b| row.baseline(b));
                    result_row(row, detailed, base)
                })
                .collect_view();
            view! {
                <table>
                    <caption>"Scores from -1 to +1. Open a name for what it means."</caption>
                    <thead>
                        <tr>
                            <th scope="col">"Construct"</th>
                            <th scope="col">"Tier"</th>
                            <th scope="col">"Score"</th>
                            <th scope="col">"Interval"</th>
                            <th scope="col">"Position"</th>
                            <th scope="col">"Answered"</th>
                            {detailed.then(|| view! {
                                <th scope="col">"Standard error"</th>
                                <th scope="col">"Raw sum / weight"</th>
                            })}
                            {baseline.map(|_| view! {
                                <th scope="col">"Snapshot"</th>
                                <th scope="col">"Change"</th>
                            })}
                        </tr>
                    </thead>
                    <tbody>{body}</tbody>
                </table>
            }
        })
    };

    Effect::new(move |_| {
        let keys = window_event_listener(ev::keydown, |e| {
            if e.key() == "Escape" && !browser::in_field(&e) && !browser::dialog_open() {
                browser::go("/assessment");
            }
        });
        on_cleanup(move || keys.remove());
        browser::reveal(browser::fragment().trim_start_matches('#'));
    });

    view! {
        <p id="results-page">{move || summary.get()}</p>
        <Show when=move || session.status.get() == Status::Shared>
            <p class="notice" role="note">
                "You are viewing shared results. Your own answers are untouched. "
                <a href="/results" rel="external">"See your own results"</a>
            </p>
        </Show>
        <p class="notice" role="status">{move || session.notice.get()}</p>
        <Actions session=session compare=compare />
        <Preview session=session />
        <Palette session=session />
        <div class="scroll" tabindex="0" role="region" aria-label="Results table">
            {table}
        </div>
    }
}

#[component]
fn Actions(session: Session, compare: RwSignal<Option<String>>) -> impl IntoView {
    let done = RwSignal::new(String::new());
    let loading = move || session.status.get() == Status::Loading;
    let say = move |what: &'static str| {
        move |ok: bool| {
            done.set(if ok {
                format!("{what} copied.")
            } else {
                "The browser did not allow copying.".into()
            });
        }
    };
    let share = move |_| {
        let code = session
            .state
            .with_untracked(|s| encode_responses_to_url_code(&s.questionnaire));
        browser::copy(
            format!("{}/results#r={code}", browser::origin()),
            say("Share link"),
        );
    };
    let copy_summary = move |_| {
        let json = session
            .state
            .with_untracked(|s| export_shareable_summary_json(&s.questionnaire));
        browser::copy(json, say("Summary without your answers"));
    };
    let snapshot = move |_| {
        session.snapshot();
        done.set("Snapshot saved.".into());
    };
    let delete = move |_| {
        if let Some(id) = compare.get_untracked() {
            session.edit(|s| s.profile_history.retain(|p| p.id != id));
            compare.set(None);
        }
    };
    let snapshots = move || {
        session.state.with(|s| {
            s.profile_history
                .iter()
                .map(|p| {
                    view! { <option value=p.id.clone()>{format!("{} ({})", p.label, p.timestamp_label)}</option> }
                })
                .collect_view()
        })
    };

    view! {
        <div class="actions">
            <button type="button" disabled=loading on:click=share>"Copy a share link"</button>
            <button type="button" disabled=loading on:click=copy_summary>"Copy a summary"</button>
            <button type="button" disabled=move || session.locked() on:click=snapshot>"Save a snapshot"</button>
        </div>
        <fieldset class="actions">
            <legend>"Download"</legend>
            {FORMATS
                .into_iter()
                .map(|(format, name)| {
                    view! {
                        <button type="button" disabled=loading on:click=move |_| {
                            if let Err(error) = session.state.with_untracked(|s| download(format, &s.questionnaire)) {
                                done.set(format!("Nothing was downloaded: {error}"));
                            }
                        }>{name}</button>
                    }
                })
                .collect_view()}
        </fieldset>
        <p role="status">{move || done.get()}</p>
        <p class="actions">
            <label>
                "Compare with "
                <select on:change=move |e| {
                    let id = event_target_value(&e);
                    compare.set((!id.is_empty()).then_some(id));
                }>
                    <option value="">"no snapshot"</option>
                    {snapshots}
                </select>
            </label>
            <Show when=move || compare.with(Option::is_some)>
                <button type="button" on:click=delete>"Delete this snapshot"</button>
            </Show>
            <label>
                <input
                    type="checkbox"
                    disabled=move || session.locked()
                    prop:checked=move || session.state.with(|s| s.questionnaire.show_detailed_stats)
                    on:change=move |e| {
                        let on = event_target_checked(&e);
                        session.edit(|s| s.questionnaire.show_detailed_stats = on);
                    }
                />
                " Show detailed statistics"
            </label>
        </p>
    }
}
