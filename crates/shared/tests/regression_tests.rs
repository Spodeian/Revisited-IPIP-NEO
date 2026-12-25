use std::collections::BTreeMap;

use shared::{
    AdministrationMode, AppState, FullAssessmentReport, QuestionnaireState, Response,
    decode_responses_from_url_code, encode_responses_to_url_code, export_to_csv, export_to_json,
    export_to_printable_html, import_responses_from_csv, import_responses_from_json,
};

#[test]
fn test_state_serialization_roundtrip() {
    let mut state = AppState::default();
    state.questionnaire.answer_question(0, Response::Agree);
    state
        .questionnaire
        .answer_question(5, Response::StronglyDisagree);
    state.questionnaire.skip_current();

    let json = serde_json::to_string(&state).expect("Serialize AppState");
    let mut loaded: AppState = serde_json::from_str(&json).expect("Deserialize AppState");
    loaded.questionnaire.rebuild_cache();

    assert_eq!(loaded.questionnaire.answered_count(), 2);
    assert_eq!(
        loaded.questionnaire.questions[0].response,
        Some(Response::Agree)
    );
    assert_eq!(
        loaded.questionnaire.questions[5].response,
        Some(Response::StronglyDisagree)
    );
    assert_eq!(loaded.questionnaire.pending_queue.len(), 219);
}

#[test]
fn test_clear_and_modify_answer() {
    let mut state = QuestionnaireState::from_embedded_data();
    state.answer_question(0, Response::StronglyDisagree);
    assert_eq!(state.answered_count(), 1);

    // Modify answer to Strongly Agree
    state.answer_question(0, Response::StronglyAgree);
    assert_eq!(state.answered_count(), 1);
    assert_eq!(state.questions[0].response, Some(Response::StronglyAgree));

    // Clear answer
    state.clear_response(0);
    assert_eq!(state.answered_count(), 0);
    assert_eq!(state.questions[0].response, None);
    assert_eq!(state.pending_queue.len(), 221);
}

#[test]
fn test_export_generation() {
    let mut state = QuestionnaireState::from_embedded_data();
    state.answer_question(0, Response::Agree);

    let csv = export_to_csv(&state);
    assert!(csv.contains("# CONSTRUCT SCORES"));
    assert!(csv.contains("# ITEM RESPONSES"));

    let json = export_to_json(&state);
    assert!(json.contains("\"total_questions\": 221"));
    assert!(json.contains("\"answered_questions\": 1"));

    let html = export_to_printable_html(&state);
    assert!(html.contains("Revisited IPIP-NEO (TGA) Personality Assessment Report"));
    assert!(html.contains("Hierarchical Psychometric Breakdown"));
}

#[test]
fn test_import_responses_from_json_roundtrip() {
    let mut state = QuestionnaireState::from_embedded_data();
    state.answer_question(0, Response::StronglyAgree);
    state.answer_question(10, Response::Disagree);
    state.answer_question(50, Response::Neutral);

    let json_data = export_to_json(&state);

    // Create a fresh un-answered state
    let mut new_state = QuestionnaireState::from_embedded_data();
    assert_eq!(new_state.answered_count(), 0);

    let imported_count =
        import_responses_from_json(&mut new_state, &json_data).expect("Import JSON successfully");
    assert_eq!(imported_count, 3);
    assert_eq!(new_state.answered_count(), 3);
    assert_eq!(
        new_state.questions[0].response,
        Some(Response::StronglyAgree)
    );
    assert_eq!(new_state.questions[10].response, Some(Response::Disagree));
    assert_eq!(new_state.questions[50].response, Some(Response::Neutral));
}

#[test]
fn test_import_responses_from_csv_roundtrip() {
    let mut state = QuestionnaireState::from_embedded_data();
    state.answer_question(0, Response::Agree);
    state.answer_question(20, Response::StronglyDisagree);

    let csv_data = export_to_csv(&state);

    // Create a fresh un-answered state
    let mut new_state = QuestionnaireState::from_embedded_data();
    assert_eq!(new_state.answered_count(), 0);

    let imported_count =
        import_responses_from_csv(&mut new_state, &csv_data).expect("Import CSV successfully");
    assert_eq!(imported_count, 2);
    assert_eq!(new_state.answered_count(), 2);
    assert_eq!(new_state.questions[0].response, Some(Response::Agree));
    assert_eq!(
        new_state.questions[20].response,
        Some(Response::StronglyDisagree)
    );
}

#[test]
fn test_encode_decode_url_code_roundtrip() {
    let mut state = QuestionnaireState::from_embedded_data();
    state.answer_question(0, Response::StronglyAgree);
    state.answer_question(1, Response::StronglyDisagree);
    state.answer_question(15, Response::Agree);
    state.answer_question(100, Response::Neutral);
    state.answer_question(220, Response::Disagree);

    let url_code = encode_responses_to_url_code(&state);
    assert!(!url_code.is_empty());
    assert!(
        url_code.len() < 200,
        "Compact URL code must be under 200 characters"
    );

    let mut new_state = QuestionnaireState::from_embedded_data();
    assert_eq!(new_state.answered_count(), 0);

    let decoded_count = decode_responses_from_url_code(&mut new_state, &url_code)
        .expect("Decode URL code successfully");
    assert_eq!(decoded_count, 5);
    assert_eq!(new_state.answered_count(), 5);
    assert_eq!(
        new_state.questions[0].response,
        Some(Response::StronglyAgree)
    );
    assert_eq!(
        new_state.questions[1].response,
        Some(Response::StronglyDisagree)
    );
    assert_eq!(new_state.questions[15].response, Some(Response::Agree));
    assert_eq!(new_state.questions[100].response, Some(Response::Neutral));
    assert_eq!(new_state.questions[220].response, Some(Response::Disagree));
}

#[test]
fn scoring_parity_all_neutral_is_exact_zero() {
    let mut state = QuestionnaireState::from_embedded_data();
    for i in 0..state.questions.len() {
        state.answer_question(i, Response::Neutral);
    }
    let norms = shared::NormSet::theoretical_tga();
    for m in shared::MetaTrait::ALL {
        let acc = state.meta_trait_acc[&m];
        let s = acc.normalized_score().expect("meta score");
        assert!(s.abs() < 1e-4, "{m:?} = {s}");
        assert_eq!(acc.tier(), Some(shared::ScoreTier::Average));
        let z = acc.z_score(norms.for_meta_trait(m)).expect("z");
        let p = acc
            .percentile_estimate(norms.for_meta_trait(m))
            .expect("pct");
        assert!(z.is_finite() && p > 0.0 && p < 100.0);
    }
    for t in shared::Trait::ALL {
        let acc = state.trait_acc[&t];
        let s = acc.normalized_score().expect("trait score");
        assert!(s.abs() < 1e-4, "{t:?} = {s}");
        assert_eq!(acc.tier(), Some(shared::ScoreTier::Average));
    }
    for f in shared::Facet::ALL {
        let acc = state.facet_acc[&f];
        let s = acc.normalized_score().expect("facet score");
        assert!(s.abs() < 1e-4, "{f:?} = {s}");
        assert_eq!(acc.tier(), Some(shared::ScoreTier::Average));
    }
}

#[test]
fn scoring_parity_extreme_mirror_symmetry() {
    let mut agree = QuestionnaireState::from_embedded_data();
    let mut disagree = QuestionnaireState::from_embedded_data();
    for i in 0..agree.questions.len() {
        agree.answer_question(i, Response::StronglyAgree);
        disagree.answer_question(i, Response::StronglyDisagree);
    }
    for m in shared::MetaTrait::ALL {
        let s5 = agree.meta_trait_acc[&m].normalized_score().unwrap();
        let s1 = disagree.meta_trait_acc[&m].normalized_score().unwrap();
        assert!((s5 + s1).abs() < 1e-4, "{m:?}: {s5} + {s1}");
    }
    for t in shared::Trait::ALL {
        let s5 = agree.trait_acc[&t].normalized_score().unwrap();
        let s1 = disagree.trait_acc[&t].normalized_score().unwrap();
        assert!((s5 + s1).abs() < 1e-4, "{t:?}: {s5} + {s1}");
    }
    for f in shared::Facet::ALL {
        let s5 = agree.facet_acc[&f].normalized_score().unwrap();
        let s1 = disagree.facet_acc[&f].normalized_score().unwrap();
        assert!((s5 + s1).abs() < 1e-4, "{f:?}: {s5} + {s1}");
    }
}

#[test]
fn scoring_parity_fixed_pattern_golden_and_rebuild_equivalence() {
    let pattern = [
        Response::StronglyDisagree,
        Response::Disagree,
        Response::Neutral,
        Response::Agree,
        Response::StronglyAgree,
    ];
    let mut state = QuestionnaireState::from_embedded_data();
    for i in 0..state.questions.len() {
        state.answer_question(i, pattern[i % 5]);
    }

    let snap_inc = state.snapshot_construct_scores();
    state.rebuild_cache();
    let snap_reb = state.snapshot_construct_scores();
    assert_eq!(snap_inc, snap_reb);

    // JSON round-trip preserves exact construct scores.
    let json = export_to_json(&state);
    let mut from_json = QuestionnaireState::from_embedded_data();
    assert_eq!(
        import_responses_from_json(&mut from_json, &json).unwrap(),
        221
    );
    assert_eq!(from_json.snapshot_construct_scores(), snap_inc);

    // URL-code round-trip preserves exact construct scores.
    let url_code = encode_responses_to_url_code(&state);
    let mut from_url = QuestionnaireState::from_embedded_data();
    assert_eq!(
        decode_responses_from_url_code(&mut from_url, &url_code).unwrap(),
        221
    );
    assert_eq!(from_url.snapshot_construct_scores(), snap_inc);

    // Lock deterministic non-trivial MetaTrait scores against accidental drift.
    let expected_meta = [0.097_560_87_f32, 0.020_202_035, 0.1];
    let meta_scores: Vec<f32> = shared::MetaTrait::ALL
        .iter()
        .map(|m| state.meta_trait_acc[m].normalized_score().unwrap())
        .collect();
    assert!(
        meta_scores
            .iter()
            .all(|s| s.is_finite() && (-1.0..=1.0).contains(s))
    );
    for (got, expected) in meta_scores.iter().zip(expected_meta.iter()) {
        assert!(
            (got - expected).abs() < 1e-6,
            "got={got}, expected={expected}"
        );
    }
}

#[test]
fn scoring_parity_rapid_112_covers_all_constructs() {
    let mut state = QuestionnaireState::from_embedded_data();
    state.set_administration_mode(shared::AdministrationMode::Rapid112);
    let active = state.active_question_indices();
    assert_eq!(active.len(), 112);
    for (k, idx) in active.into_iter().enumerate() {
        let r = if k % 2 == 0 {
            Response::Agree
        } else {
            Response::Disagree
        };
        state.answer_question(idx, r);
    }
    let snap_inc = state.snapshot_construct_scores();
    state.rebuild_cache();
    assert_eq!(state.snapshot_construct_scores(), snap_inc);

    for m in shared::MetaTrait::ALL {
        let s = state.meta_trait_acc[&m]
            .normalized_score()
            .expect("rapid meta");
        assert!(s.is_finite());
    }
    for t in shared::Trait::ALL {
        let s = state.trait_acc[&t].normalized_score().expect("rapid trait");
        assert!(s.is_finite());
    }
    for f in shared::Facet::ALL {
        let s = state.facet_acc[&f].normalized_score().expect("rapid facet");
        assert!(s.is_finite());
    }
}

/// Scores by answer set, then by construct.
type Scores = BTreeMap<String, BTreeMap<String, Option<f32>>>;

/// The choice (0 to 4) an answer set gives an item, or `None` to leave it unanswered.
type Pick = fn(usize) -> Option<usize>;

/// Fixed answer sets, scored: the reference the Leptos rewrite must reproduce (plan I1a).
fn parity_scores() -> Scores {
    const ALL: [Response; 5] = [
        Response::StronglyDisagree,
        Response::Disagree,
        Response::Neutral,
        Response::Agree,
        Response::StronglyAgree,
    ];
    let sets: [(&str, AdministrationMode, Pick); 5] = [
        ("all-agree", AdministrationMode::Full221, |_| Some(3)),
        ("cycle", AdministrationMode::Full221, |i| Some(i % 5)),
        ("scattered", AdministrationMode::Full221, |i| {
            Some((i * 7 + i / 11) % 5)
        }),
        ("partial", AdministrationMode::Full221, |i| {
            (i % 3 == 0).then_some(i % 4)
        }),
        ("rapid", AdministrationMode::Rapid112, |i| {
            Some((i * 3 + 1) % 5)
        }),
    ];
    sets.into_iter()
        .map(|(name, mode, pick)| {
            let mut state = QuestionnaireState::from_embedded_data();
            state.set_administration_mode(mode);
            for i in state.active_question_indices() {
                if let Some(choice) = pick(i) {
                    state.answer_question(i, ALL[choice]);
                }
            }
            let report = FullAssessmentReport::from_state(&state);
            let scores = [report.meta_traits, report.traits, report.facets]
                .into_iter()
                .flatten()
                .map(|c| (format!("{}: {}", c.level, c.name), c.normalized_score))
                .collect();
            (name.to_string(), scores)
        })
        .collect()
}

#[test]
fn every_construct_score_matches_the_recorded_engine() {
    let actual = parity_scores();
    // After an intended scoring change: UPDATE_PARITY=1 cargo test -p shared
    if std::env::var_os("UPDATE_PARITY").is_some() {
        std::fs::write(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/score_parity.json"
            ),
            serde_json::to_string_pretty(&actual).unwrap() + "\n",
        )
        .unwrap();
        return;
    }
    let expected: Scores =
        serde_json::from_str(include_str!("fixtures/score_parity.json")).unwrap();
    assert_eq!(actual.len(), expected.len());
    for (set, scores) in &expected {
        assert_eq!(actual[set].len(), scores.len(), "{set}");
        for (construct, want) in scores {
            let got = actual[set][construct];
            let close = match (got, want) {
                (Some(got), Some(want)) => (got - want).abs() < 1e-5,
                (got, want) => got.is_none() && want.is_none(),
            };
            assert!(close, "{set} / {construct}: {got:?}, recorded {want:?}");
        }
    }
}

#[test]
fn answering_after_going_back_moves_to_the_following_question() {
    let mut state = shared::QuestionnaireState::from_embedded_data();
    for i in 0..5 {
        state.answer_question(i, Response::Agree);
    }
    for _ in 0..30 {
        state.skip_current();
    }
    for _ in 0..30 {
        state.navigate_previous();
    }
    assert_eq!(state.current_focus_idx, 5);

    state.answer_question(5, Response::Agree);
    assert_eq!(state.current_focus_idx, 6);

    // Changing an answer through "Clear answer" moves on from there too.
    state.navigate_previous();
    state.clear_response(5);
    state.answer_question(5, Response::Disagree);
    assert_eq!(state.current_focus_idx, 6);

    // After the last question, the earliest one still unanswered comes next.
    let last = state.total_questions() - 1;
    state.answer_question(last, Response::Neutral);
    assert_eq!(state.current_focus_idx, 6);
}
