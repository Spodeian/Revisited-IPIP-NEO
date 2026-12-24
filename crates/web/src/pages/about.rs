use leptos::prelude::*;

#[component]
pub fn About() -> impl IntoView {
    view! {
        <h2>"Taxonomic Graph Analysis"</h2>
        <ul>
            <li>"Each question carries a continuous loading at every level of the hierarchy."</li>
            <li>"Redundant questions were pruned from the original 300 items to a distilled 221."</li>
            <li>"Questions are ordered so that the standard error falls quickly."</li>
        </ul>
        <h2>"Scoring and intervals"</h2>
        <p>
            "Weighted Likert responses from -1 to +1 add up into each construct through signed "
            "weights, divided by the sum of their sizes. The standard error is"
        </p>
        <pre>"SE = (√(Σ wᵢ²) / Σ |wᵢ|) × 0.5"</pre>
        <p>
            "Intervals are 3 SE for meta-traits (about 99.7% coverage), 2 SE for traits (95%) and "
            "1 SE for facets (68%), kept within -1 to +1."
        </p>
        <h2>"Protocols"</h2>
        <p>
            "Full asks all 221 items. Rapid asks a fixed, facet-balanced set of 112 across all 28 "
            "facets. Switching keeps every answer."
        </p>
        <h2>"Norms and limitations"</h2>
        <p>
            "Percentiles use a theoretical zero-centred Gaussian prior (mean 0, SD 0.40), not "
            "measured population norms."
        </p>
        <p>{shared::NON_CLINICAL_LIMITATIONS_NOTICE}</p>
        <h2>"Keyboard shortcuts"</h2>
        <ul>
            <li>"1 to 5: answer, from Strongly Disagree to Strongly Agree"</li>
            <li>"Left arrow: previous question. Right arrow: skip to the end of the queue"</li>
            <li>"Shift with an arrow: previous or next unanswered question"</li>
            <li>"Delete or Backspace: clear the answer"</li>
            <li>"Ctrl or Cmd with Z: undo. With Y, or Shift and Z: redo"</li>
        </ul>
        <h2>"Reference"</h2>
        <p>
            "Samo, A., Garrido, L. E., Abad, F. J., Golino, H., McAbee, S. T., & Christensen, A. P. "
            "(2026). Revisiting the IPIP-NEO personality hierarchy with taxonomic graph analysis. "
            "European Journal of Personality, 40(2), 369–390. "
            <a href="https://doi.org/10.1177/08902070251352590">"doi:10.1177/08902070251352590"</a>
        </p>
        <p>{format!("Version {}", env!("CARGO_PKG_VERSION"))}</p>
    }
}

#[component]
pub fn Privacy() -> impl IntoView {
    view! {
        <p>
            "This site runs in your browser. Your answers, scores and exports are never sent to a "
            "server, and there is no account."
        </p>
        <h2>"What is stored on your device"</h2>
        <ul>
            <li>"Your answers and saved snapshots, in this browser's database."</li>
            <li>"Your theme and reading preferences."</li>
            <li>"A copy of the site itself, so that it works offline."</li>
        </ul>
        <h2>"Removing it"</h2>
        <p>
            "Reset on the assessment page clears your answers. Clearing this site's data in your "
            "browser settings removes everything."
        </p>
        <h2>"Sharing"</h2>
        <p>
            "A share link holds your answers in the part of the address after #, which browsers do "
            "not send to servers. Anyone you give the link to can read your results."
        </p>
    }
}
