//! The assessment on the page in front of the visitor, and its saved copy.

use std::time::Duration;

use leptos::prelude::*;
use shared::{
    AppState, SavedState, export_to_compressed_bson, prepare_loaded_state, store_options,
};
#[cfg(feature = "hydrate")]
use shared::{DEDICATED_STORAGE_KEY, LEGACY_APP_KEY};
use spodeian_persist::app_store::SaveOutcome;
#[cfg(feature = "hydrate")]
use spodeian_persist::{AppStore, StorageError};
use spodeian_persist::{StoreHandle, trigger_binary_download};

use crate::browser;

/// Whether edits can be made and are being kept.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The saved answers have not arrived; an answer now would be replaced by them.
    Loading,
    /// Edits are saved.
    Saving,
    /// Edits are kept for this visit only, so that unread saved answers are not overwritten.
    Unsaved,
    /// Someone else's results from a shared link: read only, nothing saved.
    Shared,
}

#[derive(Clone, Copy)]
pub struct Session {
    pub state: RwSignal<AppState>,
    pub status: RwSignal<Status>,
    /// What the visitor should be told about saving or their last action.
    pub notice: RwSignal<String>,
    /// "Saved", "Undone" or "Redone", shown for a moment.
    pub flash: RwSignal<&'static str>,
    /// Set once a save finds storage full: whether dropping old undo steps freed any room.
    pub full: RwSignal<Option<bool>>,
    /// When this visit's latest answers were given, in milliseconds.
    pub answered_at: RwSignal<Vec<f64>>,
    flashes: StoredValue<u32>,
    store: StoredValue<Option<StoreHandle<SavedState>>, LocalStorage>,
}

impl Session {
    /// Starts from an empty assessment, as the server renders it, then loads in the browser.
    pub fn start() -> Self {
        let session = Self {
            state: RwSignal::new(AppState::default()),
            status: RwSignal::new(Status::Loading),
            notice: RwSignal::new(String::new()),
            flash: RwSignal::new(""),
            full: RwSignal::new(None),
            answered_at: RwSignal::new(Vec::new()),
            flashes: StoredValue::new(0),
            store: StoredValue::new_local(None),
        };
        // Effects only run in the browser.
        Effect::new(move |_| session.open());
        session
    }

    fn open(self) {
        if let Some(shared) = shared::shared_link(&browser::fragment()) {
            self.state.update(|s| s.questionnaire = shared);
            self.status.set(Status::Shared);
            return;
        }
        let handle = StoreHandle::open(store_options(), move || {
            // Run after `open` has put the handle in place.
            set_timeout(move || self.receive(), Duration::ZERO);
        });
        self.store.set_value(Some(handle));
    }

    fn handle(self) -> Option<StoreHandle<SavedState>> {
        self.store.try_get_value().flatten()
    }

    /// Takes whatever the store has finished.
    fn receive(self) {
        let Some(store) = self.handle() else {
            return;
        };
        if let Some(loaded) = store.take_loaded() {
            match loaded {
                Ok(saved) => {
                    if let Some(SavedState(saved)) = saved {
                        let saved = prepare_loaded_state(saved);
                        // Only the egui build changed these, so a default means no
                        // choice was made and the browser's own preference stands.
                        let config = &saved.config;
                        if config.theme != shared::ThemeMode::default()
                            || config.dyslexia_friendly
                        {
                            browser::adopt_preferences(
                                config.theme.is_dark(),
                                config.theme.is_high_contrast(),
                                config.dyslexia_friendly,
                            );
                        }
                        self.state.set(saved);
                    }
                    self.status.set(Status::Saving);
                }
                Err(_) => self.give_up(
                    "Your saved assessment could not be read. It is kept, and new answers are not being saved: download a backup before closing.",
                ),
            }
        }
        let outcome = store.take_outcome();
        if matches!(outcome, Some(SaveOutcome::Saved)) && self.flash.get_untracked().is_empty() {
            self.announce("Saved");
        }
        if let Some(SaveOutcome::Failed(error)) = outcome {
            let full = error.to_string().contains("QuotaExceeded");

            // Retry only if dropping old undo steps made it smaller.
            let freed = full && self.compact();
            if full {
                self.full
                    .update(|was| *was = Some(freed || *was == Some(true)));
            }
            if freed {
                self.save();
            } else {
                self.notice
                    .set("Your last change could not be saved. Download a backup.".into());
            }
        }
    }

    /// Shows `what` for two seconds.
    pub fn announce(self, what: &'static str) {
        self.flash.set(what);
        self.flashes.update_value(|n| *n = n.wrapping_add(1));
        let mine = self.flashes.get_value();
        set_timeout(
            move || {
                if self.flashes.try_get_value() == Some(mine) {
                    self.flash.set("");
                }
            },
            Duration::from_secs(2),
        );
    }

    /// Records the current profile so that later results can be compared with it.
    pub fn snapshot(self) {
        self.edit(|s| {
            let label = format!("Snapshot {}", s.profile_history.len() + 1);
            let items = format!(
                "{} items, {}",
                s.questionnaire.answered_count(),
                s.questionnaire.admin_mode.short_label()
            );
            s.record_profile_snapshot(label, items);
        });
    }

    /// Downloads the compressed backup of the answers.
    pub fn backup(self) -> Result<(), String> {
        self.state.with_untracked(|s| {
            let bytes = export_to_compressed_bson(&s.questionnaire)?;
            trigger_binary_download(
                "ipip_neo_assessment_backup.bson",
                &bytes,
                "application/octet-stream",
            );
            Ok(())
        })
    }

    fn compact(self) -> bool {
        let steps =
            |s: &AppState| s.questionnaire.undo_stack.len() + s.questionnaire.redo_stack.len();
        let before = self.state.with_untracked(steps);
        self.state.update(|s| s.questionnaire.compact_history(30));
        self.state.with_untracked(steps) < before
    }

    /// Carries on without the saved copy, writing nothing over it.
    pub fn give_up(self, why: &str) {
        self.store.set_value(None);
        self.status.set(Status::Unsaved);
        self.notice.set(why.into());
    }

    fn save(self) {
        if let Some(store) = self.handle() {
            self.state
                .with_untracked(|s| store.queue_save(SavedState(s.clone())));
        }
    }

    /// Applies `change` and saves, unless the answers are still loading or are someone else's.
    pub fn edit(self, change: impl FnOnce(&mut AppState)) {
        if matches!(
            self.status.get_untracked(),
            Status::Loading | Status::Shared
        ) {
            return;
        }
        self.state.update(change);
        self.save();
    }

    /// Clears the answers, and the copies an upgrade kept in case of a rollback.
    #[cfg_attr(not(target_arch = "wasm32"), allow(clippy::missing_const_for_fn))]
    pub fn reset(self) {
        #[cfg(feature = "hydrate")]
        wasm_bindgen_futures::spawn_local(async move {
            let removed = remove_kept_copies().await;
            // Saved after the removal, which takes the current copy with it.
            self.edit(AppState::reset_questionnaire);
            if removed.is_err() {
                self.notice.set(
                    "Some old saved answers could not be removed. Clear this site's data in your browser."
                        .into(),
                );
            }
        });
    }

    /// Whether the controls that change answers should be off.
    pub fn locked(self) -> bool {
        matches!(self.status.get(), Status::Loading | Status::Shared)
    }
}

#[cfg(feature = "hydrate")]
async fn remove_kept_copies() -> Result<(), StorageError> {
    // The egui site's `localStorage` values are removed even if `AppStore` cannot read them.
    if let Ok(Some(storage)) = leptos::prelude::window().local_storage() {
        for key in [DEDICATED_STORAGE_KEY, LEGACY_APP_KEY] {
            let _ = storage.remove_item(key);
        }
    }
    let (mut store, _) = AppStore::<SavedState>::open_with(store_options()).await?;
    store.reset().await
}
