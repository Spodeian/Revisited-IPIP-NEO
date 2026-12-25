# Changelog

All notable changes to `Revisited IPIP-NEO` are documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and Semantic Versioning.

## [Unreleased]

### Documentation

- Every public item in the `shared` and `web` libraries is documented, and `missing_docs` is now an error in both.

### Fixed

- Answering a question you had gone back to now moves on to the next unanswered one after it,
  instead of jumping ahead past everything you had skipped.
- "Reset the assessment" on the website also removes the old copies of your answers that an
  upgrade keeps in the browser.

### Changed

- **The website is rebuilt as pre-rendered pages (Leptos on the Spodeian site kit)** with its own
  address for the assessment, results, about and privacy pages. The download is much smaller.
  Saved assessments, theme and dyslexia settings carry over.
- A shared link now opens read-only and leaves your own answers alone.
- The website is no longer published to GitHub Pages.

### Removed

- **The desktop, Android and iOS apps**: IPIP-NEO is now only the website, which works offline.
  Answers saved in an old app stay on that device; export them there and import the file on the
  website.
- From the website only: live results beside the questions on wide screens, mouse-scroll and
  up/down arrow navigation, the time-remaining estimate, the command palette (Ctrl+K), hover
  details on the statement and answer buttons, the storage warning banners and diagnostics
  window, the "Saved", "Undone" and "Redone" indicators, hiding the header, the Escape shortcut
  from results, the export text preview and the install button.

### Added

- The web app can be read and used with a screen reader: its controls are mirrored into the page, which now has a main landmark and a heading.

### Changed

- egui 0.38. On desktop the saved window size and position are forgotten once, the first time
  the new version runs. Other saved data is kept.
- The web app keeps your assessment in the shared `AppStore`. Earlier saves move across the
  first time it loads. **Rolling back past this release hides moved saves.**
- A save that cannot be read is now kept and reported, not replaced by an empty assessment.
- Open tabs reload after an update, so none keeps running a version that can no longer save.
- If loading your saved answers stalls, you can continue without saving. They are left as they are.

### Added
- Versioned `FullAssessmentReport` (`REPORT_SCHEMA_VERSION = 2` with v1 serde fallback) and privacy-preserving `ShareableSummaryReport` (`export_shareable_summary_json`).
- Swappable `NormParameters` / `NormSet` priors (`z_score`, `percentile_estimate`) and `construct_narrative` helpers.
- Facet-balanced `AdministrationMode::Rapid112` (112 items covering all 28 facets) toggleable without losing responses.
- Longitudinal `profile_history` (up to `MAX_PROFILE_HISTORY = 50`) and two-profile comparison view.
- `Ctrl+K` / `Cmd+K` `CommandPaletteWidget` integration (`spodeian-ui`) and `Dyslexia-Friendly Reading` toggle.
- Criterion benchmarks (`scoring_benchmarks.rs`) and `proptest` queue-machine verification (`39` tests).

### Changed
- Migrated multi-tier persistence to `spodeian-persist` and JSON/BSON export to `spodeian-export`.
- Clarified export labels to "printable HTML and SVG" and "compressed BSON (deflate)".
