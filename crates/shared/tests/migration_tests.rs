use shared::{
    AdministrationMode, AppState, DEDICATED_STORAGE_KEY, LEGACY_APP_KEY, LEGACY_IDB_DATABASE,
    QuestionnaireState, Response, STORE_ID, SavedProfileSnapshot, SavedState, ThemeMode,
    prepare_loaded_state, store_options,
};
use spodeian_persist::AppStore;
use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

const V1_6_2_FIXTURE: &str = include_str!("fixtures/ipip_neo_v1_6_2.json");

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "ipip_neo_i1b_{label}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn block_on_ready<F: Future>(fut: F) -> F::Output {
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut fut = pin!(fut);
    match fut.as_mut().poll(&mut cx) {
        Poll::Ready(out) => out,
        Poll::Pending => panic!("native AppStore future should resolve immediately"),
    }
}

#[test]
fn migrates_v1_6_2_versioned_snapshot_from_dedicated_legacy_key() {
    let dir = TempDir::new("dedicated");
    let legacy_path = dir.0.join(format!("{DEDICATED_STORAGE_KEY}.json"));
    std::fs::write(&legacy_path, V1_6_2_FIXTURE).expect("write v1.6.2 fixture");

    let (_store, loaded) = block_on_ready(AppStore::<SavedState>::open_with(
        store_options().with_dir(&dir.0),
    ))
    .expect("open_with migrates v1.6.2 dedicated legacy file");
    let SavedState(raw_state) = loaded.expect("migrated state present");
    let resumed = prepare_loaded_state(raw_state);

    assert_eq!(resumed.config.theme, ThemeMode::HighContrastDark);
    assert!(resumed.config.dyslexia_friendly);
    assert_eq!(resumed.questionnaire.answered_count(), 3);
    assert_eq!(resumed.questionnaire.current_focus_idx, 3);
    assert!(!resumed.questionnaire.show_results);
    assert_eq!(resumed.profile_history.len(), 1);
    assert_eq!(resumed.profile_history[0].id, "snap-1-baseline");
    assert!(resumed.profile_history[0].meta_scores.is_empty());
    assert!(resumed.profile_history[0].trait_scores.is_empty());
    assert!(resumed.profile_history[0].facet_scores.is_empty());

    // Rebuilt accumulators must match fresh scoring of the same item responses.
    let mut fresh = QuestionnaireState {
        questions: resumed.questionnaire.questions.clone(),
        ..Default::default()
    };
    fresh.rebuild_cache();
    assert_eq!(resumed.questionnaire.facet_acc, fresh.facet_acc);
    assert_eq!(resumed.questionnaire.trait_acc, fresh.trait_acc);
    assert_eq!(resumed.questionnaire.meta_trait_acc, fresh.meta_trait_acc);

    let primary_path = dir.0.join(format!("{STORE_ID}.state.json"));
    assert!(primary_path.exists(), "primary store file written");
    assert!(
        !legacy_path.exists(),
        "dedicated legacy file removed after migration"
    );

    let (_reopened_store, reopened) = block_on_ready(AppStore::<SavedState>::open_with(
        store_options().with_dir(&dir.0),
    ))
    .expect("reopen migrated primary store");
    let SavedState(reopened_state) = reopened.expect("reopened state present");
    assert_eq!(reopened_state.questionnaire.answered_count(), 3);
    assert_eq!(reopened_state.config.theme, ThemeMode::HighContrastDark);
}

#[test]
fn migrates_bare_legacy_app_state_from_eframe_app_key() {
    let dir = TempDir::new("eframe_app");
    let envelope: serde_json::Value =
        serde_json::from_str(V1_6_2_FIXTURE).expect("parse fixture envelope");
    let bare_payload =
        serde_json::to_string_pretty(&envelope["payload"]).expect("serialize payload");
    let legacy_path = dir.0.join(format!("{LEGACY_APP_KEY}.json"));
    std::fs::write(&legacy_path, bare_payload).expect("write bare legacy app.json");

    let (_store, loaded) = block_on_ready(AppStore::<SavedState>::open_with(
        store_options().with_dir(&dir.0),
    ))
    .expect("open_with migrates bare app.json");
    let SavedState(resumed) = loaded.expect("migrated bare state present");
    let resumed = prepare_loaded_state(resumed);

    assert_eq!(resumed.questionnaire.answered_count(), 3);
    assert_eq!(resumed.config.theme, ThemeMode::HighContrastDark);
    assert!(dir.0.join(format!("{STORE_ID}.state.json")).exists());
    assert!(!legacy_path.exists());
}

#[test]
fn prepare_loaded_state_reveals_results_when_all_items_answered() {
    let mut state = AppState::default();
    for idx in 0..state.questionnaire.questions.len() {
        state.questionnaire.answer_question(idx, Response::Agree);
    }
    state.questionnaire.show_results = false;
    state.profile_history.push(SavedProfileSnapshot {
        id: "snap-full".to_owned(),
        label: "Full".to_owned(),
        timestamp_label: "2026-12-22".to_owned(),
        answered_questions: state.questionnaire.answered_count(),
        total_questions: state.questionnaire.questions.len(),
        admin_mode: AdministrationMode::Full221,
        url_code: String::new(),
        meta_scores: Vec::new(),
        trait_scores: Vec::new(),
        facet_scores: Vec::new(),
    });

    let prepared = prepare_loaded_state(state);
    assert!(prepared.questionnaire.show_results);
    assert_eq!(prepared.questionnaire.facet_acc.len(), 28);
    assert_eq!(prepared.questionnaire.trait_acc.len(), 6);
    assert_eq!(prepared.questionnaire.meta_trait_acc.len(), 3);
}

#[test]
fn store_options_declares_id_legacy_keys_and_idb_database() {
    let opts = store_options();
    assert_eq!(opts.id, STORE_ID);
    assert!(opts.legacy_keys.iter().any(|k| k == DEDICATED_STORAGE_KEY));
    assert!(opts.legacy_keys.iter().any(|k| k == LEGACY_APP_KEY));
    assert!(
        opts.legacy_keys
            .iter()
            .any(|k| k.contains(LEGACY_IDB_DATABASE) && k.contains(DEDICATED_STORAGE_KEY))
    );
}
