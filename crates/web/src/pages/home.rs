use leptos::prelude::*;

use crate::browser;

#[component]
pub fn Home() -> impl IntoView {
    // Links shared from earlier versions point at `/#r=…`.
    Effect::new(|_| {
        let fragment = browser::fragment();
        if shared::shared_link(&fragment).is_some() {
            browser::replace_location(&format!("/results{fragment}"));
        }
    });
    view! {
        <p>
            "Rate how accurately 221 statements describe you, in about 10 to 15 minutes. A shorter "
            "112-item form is offered. Your answers are saved as you go, so you can stop and return."
        </p>
        <p class="actions">
            <a class="primary" href="/assessment">
                "Start or resume the assessment"
            </a>
            <a href="/results">"See your results"</a>
        </p>
        <h2>"What it measures"</h2>
        <p>
            "3 meta-traits, 6 traits and 28 facets, from Taxonomic Graph Analysis of the IPIP-NEO, "
            "which extends and refines the Big Five."
        </p>
        <p>
            <a href="/about">"How the scoring works and what it cannot tell you"</a>
        </p>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <p>
            <a href="/">"Go to the home page"</a>
        </p>
    }
}
