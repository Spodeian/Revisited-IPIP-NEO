//! Framework-free [`AppStore`](spodeian_persist::AppStore) persistence contract and state
//! preparation for Revisited IPIP-NEO.

use crate::AppState;
use serde::{Deserialize, Serialize};
use spodeian_persist::{OpenOptions, StoreState};

/// Canonical store identifier used for IndexedDB (`<id>.state`) and native data directories.
pub const STORE_ID: &str = "revisited-ipip-neo";

/// Dedicated `localStorage` / file key written by v1.6.x egui builds.
pub const DEDICATED_STORAGE_KEY: &str = "revisited_ipip_neo_state";

/// Legacy `eframe::APP_KEY` fallback key.
pub const LEGACY_APP_KEY: &str = "app";

/// Legacy IndexedDB database written by `WebStateStore`.
pub const LEGACY_IDB_DATABASE: &str = "revisited-ipip-neo-state";

/// [`AppState`] wrapper implementing [`StoreState`] for schema-versioned persistence.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(transparent)]
pub struct SavedState(pub AppState);

impl StoreState for SavedState {
    const SCHEMA: u32 = 1;
}

/// Canonical [`OpenOptions`] declaring the primary store ID and all v1.6.x legacy locations.
#[must_use]
pub fn store_options() -> OpenOptions {
    OpenOptions::new(STORE_ID)
        // `with_legacy_keys` replaces the list, so it comes before the legacy database.
        .with_legacy_keys([DEDICATED_STORAGE_KEY, LEGACY_APP_KEY])
        .with_legacy_database(LEGACY_IDB_DATABASE, DEDICATED_STORAGE_KEY)
}

/// Rebuilds cached score accumulators and reveals results when all active items are answered.
#[must_use]
pub fn prepare_loaded_state(mut state: AppState) -> AppState {
    if state.questionnaire.unanswered_count() == 0 && !state.questionnaire.questions.is_empty() {
        state.questionnaire.show_results = true;
    }
    state.questionnaire.rebuild_cache();
    state
}
