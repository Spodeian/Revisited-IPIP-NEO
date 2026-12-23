# Working in This Repository

> This file is identical in every repository. **Never edit it in place** in a downstream repo (`tools/local-ci.sh` verifies `tools/shared.sums`). Edit the shared source in `spodeian-core/shared/AGENTS.md` and deliver via `bash tools/shared.sh copy .` or a core bump PR. `CLAUDE.md` contains `@AGENTS.md`.

---

## 1. Orientation & Commands

Read in order before changing code:

1. Root `Cargo.toml` — `[workspace]`, `[workspace.dependencies]`, `[workspace.lints]`, `[workspace.metadata.spodeian]`.
2. `tools/repo.toml` and `tools/ci-steps.sh` — `kind`, `live_client_site`, `coverage` ratchet, `[classes]` path prefixes, `[[gap]]` entries and review dates.
3. `crates/shared` (where present) — `pub const SITE: SiteManifest`, shared domain models, validators, and API contracts.

```bash
git config core.hooksPath .githooks                  # once per clone
bash tools/local-ci.sh --quick                       # changed crates + reverse dependents (LOCAL_CI_SLOTS / $E2E_PORT; needs >= 15 GB free)
bash tools/local-ci.sh --quick --with "<step name>"  # include a slow step your change affects
bash tools/merge.sh <PR>                             # ONLY way to merge into dev (PR branch checked out & pushed)
bash tools/local-ci.sh                               # full suite required before main
cargo xtask check | build | serve | css | doctor     # in projects with crates/xtask
```

`bash tools/release.sh` promotes `dev` -> `main` and is **owner-only**.

---

## 2. Engineering Posture, Dependency Direction & Visibility

- **Smallest complete change:** verify the feature or abstraction must exist before adding code. Reuse in order: (1) existing workspace helpers, (2) foundation crates, (3) `core`/`alloc`/`std`, (4) already-installed dependencies. Never add a new dependency for a few lines of logic.
- **No speculative bloat:** no single-implementation traits, wrapper layers, config toggles, or "for later" hooks. Trace every caller, test, fixture, config, and export before editing. Mark intentional bounded shortcuts with `// shortcut: <limit>, <when to upgrade>`.
- **Dependency direction & lockstep versions:** foundation crates (`spodeian-core`, `egui-web-accesskit`, `egui-focus-recovery`) <- domain libraries <- apps & sites. Public repos **never** depend on private repos. Use **one** foundation git tag across the workspace `Cargo.lock`; `egui`/`eframe`, `leptos`, `wasm-bindgen`, and `rust-toolchain.toml` move only in ecosystem lockstep bumps, never ad-hoc per repo.
- **Public-repo & secret hygiene:** never name or link private repos, private crates, removed umbrella crates, or client organisations in shared files, public repos, rustdoc, `Cargo.toml`, or commit messages. Never write secrets, tokens, API keys, or personal data into code, fixtures, logs, issues, or PRs.

---

## 3. Portability Tiers, Agnosticism & Cargo Rules

Keep library logic independent of UI frameworks and async runtimes so crates compile across bare `wasm32`, AudioWorklets, Web Workers, browsers, Cloudflare Workers, CLIs, FFI, desktop, and mobile.

| Tier | Allowed environment & deps | Check |
|---|---|---|
| **0. Core (`#![no_std]`)** | `core` only + `default-features = false` (`thiserror`, `serde`, `bytemuck`, `zeroize`, `subtle`, optional `libm`). Zero heap, zero OS. | `cargo check --no-default-features` |
| **1. `no_std` + `alloc`** | Tier 0 + `alloc` + `default-features = false` (`serde_json`, `smallvec`, `bytes`, `sha2`, `crc32fast`, `miniz_oxide`, `ahash`, `tracing`). Sans-I/O codecs, parsers, scoring, pure-Rust HTML blocks. | `cargo check --no-default-features --features alloc` |
| **2. `std` agnostic library** | Tier 1 + `std`, `web-time`, `jiff`, `spodeian-parallel`. **Zero** `tokio`, `leptos`, `egui`, `eframe`, `web-sys`, `worker`, `reqwest`, `wgpu`, or `anyhow`. | `cargo tree` zero-leak check |
| **3. Opt-in adapters & runners** | Opt-in Cargo features (`web`, `server`, `native`, `build`, `wgpu`) or thin UI/adapter/binary crates (`crates/{web,egui-*,api,desktop,cli,xtask}`). | Feature-matrix & e2e CI |

### Canonical Feature Vocabulary

| Feature | Meaning | Default |
|---|---|---|
| `std` | Needs `std` (implies `alloc`); omit unless crate genuinely supports `no_std` | on |
| `alloc` | Heap types in `#![no_std]` crates; implied by `std` | on (Tier 1) |
| `web` | Browser DOM/Web APIs via `web-sys` (always paired with `cfg(target_arch = "wasm32")`) | off |
| `build` | Native filesystem and build-time tooling | off |
| `server` | Worker / HTTP API server handlers and adapters | off |
| `accounts` | Passkeys, sessions, moderation, publish-on-write (implies `server`) | off |
| `client` / `native` | Typed `ApiClient` transport (`fetch` in browser, `reqwest` natively) | off |
| `ssr` / `hydrate` / `csr` | Leptos render modes, forwarded 1:1 (mutually exclusive browser modes) | off |
| `site` / `surface` / `accesskit` | Kit shell, embedded surface runner, AccessKit wiring | off |
| `dyslexia-font` | Embed accessible typeface in egui crates | on |
| `serde` | `Serialize` / `Deserialize` impls | on |
| `parallel` | Native `rayon` data parallelism (`spodeian-parallel`; sequential on `wasm32`) | on |
| `wgpu` / `glow` | Graphics backend | `wgpu` on |

### Cargo & Target Rules

- **No `default = ["full"]` or heavy defaults:** libraries enable only universal capabilities by default. Frameworks, runtimes, HTTP clients, GPU backends, FFI bridges, and CLIs stay opt-in or in Tier 3 crates. `serde` is explicit and default-on in data/kit crates.
- **Root `default-features = false`:** `[workspace.dependencies]` declares `thiserror = "2.0"`, `serde`, `serde_json`, `tracing`, `bytemuck`, `zeroize`, `subtle`, `smallvec`, `bytes`, `sha2`, and `ahash` with `default-features = false`; enable `/alloc` or `/std` only in crates whose tier requires them.
- **No fake `std` features:** declare `std` only when line 1 of `src/lib.rs` is `#![cfg_attr(not(feature = "std"), no_std)]` and CI checks `--no-default-features`.
- **`wasm32` is four targets:** browser main thread (DOM), Web Worker (no DOM), AudioWorklet/bare wasm, and Cloudflare Worker (`workerd`). Gate browser DOM deps (`web-sys`, `tracing-web`) on **both** `feature = "web"` (or `hydrate`/`csr`) **and** `cfg(target_arch = "wasm32")`. Static HTML shells and content `Block`s render in pure Rust (`core::fmt::Write`) without `leptos`.
- **Leptos feature gate:** app/web crates enable no render mode by default and enforce `#[cfg(all(feature = "csr", feature = "hydrate"))] compile_error!(...)`. **Never** pass `--all-features` to Leptos crates (including `clippy`, IDE settings, or `[package.metadata.docs.rs]`, which sets `features = ["ssr"]`).
- **Naming, MSRV, profiles & linker:** crate directory matches `[package] name` (`crates/api` -> `api`; `crates/egui-<name>` -> `egui-<name>`, never `web`). `[workspace.package]` sets `rust-version` and `readme = "README.md"`. `[profile.release]` uses `lto = "fat"`, `codegen-units = 1`, `strip = "debuginfo"` (**never** `strip = true` in `wasm32` workspaces) and `wasm-opt -Oz`; `[profile.preview]` (`inherits = "release"`) uses `opt-level = "s"`, `lto = "thin"`, `codegen-units = 16` and `wasm-opt -Os`; `[profile.bench]` (`inherits = "release"`) uses `lto = "thin"`, `codegen-units = 4`; `[profile.dev]` and `[profile.test]` set `debug = "line-tables-only"` with aligned `[profile.{dev,test}.package."*"] opt-level = 1` (`rust-lld.exe` on Windows; testing builds use `--test --skip-check` without LTO or `wasm-opt`).

---

## 4. Crate Anatomy, Function Signatures, Types & Errors

Every library crate opens `src/lib.rs` with four uniform blocks in order:

```rust
#![cfg_attr(not(feature = "std"), no_std)]
#![deny(missing_docs)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

//! Crate summary.
//! **Tier:** 1 (`no_std` + `alloc`) | **Stability:** Stable | **Contexts:** const, build, browser, worker, native

#[cfg(feature = "web")]
pub mod web;

/// Crate error type.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ExampleError {
    /// Invalid input supplied by caller.
    #[error("invalid input: {0}")]
    Invalid(&'static str),
}

/// Crate result alias.
pub type Result<T, E = ExampleError> = core::result::Result<T, E>;
```

- **Parameter order:** `(1) execution/UI target (ui | ctx | dist), (2) &SiteManifest / config, (3) read-only domain inputs, (4) mutable state or open: &mut bool last`. Pass `&SITE` explicitly (`pub const SITE`, never `static`), no hidden globals.
- **Symmetric shell names:** Leptos (`PascalCase`) <-> egui (`snake_case`): `SiteNav`/`site_top_bar`, `PrefsControls`/`prefs_menu`, `SiteFooter`/`about_window`, `Draft`/`draft`, `AccountMenu`/`account_menu`, `EguiSurface`/`run_surface`.
- **Borrow at boundaries without bloat:** take `&str` (never `&String`), `&[T]` / `impl IntoIterator` (never `&Vec<T>`), `&Path` — or a thin `#[inline]` `impl AsRef<Path>` outer fn calling a non-generic `&Path` inner fn. Take `impl Into<String>` only when unconditionally storing owned text.
- **No boolean traps or tuple soup:** at most one `bool` parameter (only when obvious from the function name); >= 2 `bool`s, >= 3 adjacent `&str`s, or > 3-element public tuples become a named struct with `const` defaults or a 2-variant enum.
- **Parse, don't validate:** wrap invariants in private-field newtypes (`const fn` or `try_from`/`new`) and enforce them on deserialisation (`#[serde(try_from = "...")]` or clamping `#[serde(from = "...")]`). Validators return `Result<Validated, ValidationError>`, never `Result<_, String>`.
- **`#[must_use]` & `#[non_exhaustive]`:** mark `#[must_use]` on pure functions, constructors, `with_*` builders, predicates, and non-`Result` outcomes. Mark `#[non_exhaustive]` on public error enums and extensible config/report/diagnostic structs (paired with `#[serde(default)]` when `Deserialize`).
- **Errors & zero panics:** one `#[non_exhaustive]` `thiserror` 2.0 enum per library/`shared` crate; never `Result<_, String>`, `&'static str`, or raw `JsValue` in cross-platform APIs. `anyhow` (`.context(...)`) is permitted **only** in executable `[[bin]]` crates. Swallow-and-log wrappers end in `*_or_log`. Zero `.unwrap()`, `.expect()`, or unchecked slice indexing outside tests (`unsafe_code = "deny"` everywhere except explicit FFI crates with `undocumented_unsafe_blocks = "deny"` and `// SAFETY:` comments).
- **Item docs:** every public item states `**Stability: Stable | Experimental**` and `**Contexts: ...**`.

---

## 5. Rust Idioms, Execution Contexts & Helper Discipline

- **Parallelism (`spodeian-parallel`):** always route `rayon` through `spodeian-parallel` in `wasm32`-capable crates. Use only for batch work >= ~100 us (`par_map_min` / `par_for_each_min`); never in micro-loops, 60 fps UI frames, or Workers. Preserve stable sort fallback (`[T]::sort`), align `Send`/`Sync` bounds across targets, and respect `LOCAL_CI_SLOTS`.
- **Serialisation (`serde` boundary profiles):**

  | Profile | Used for | Attributes & rules |
  |---|---|---|
  | **1. `const` manifests** | `SiteManifest`, `PageDef`, `Brand`, `FaqItem` | `Copy`, `&'static`, no `Deserialize` (`Serialize` only if emitted at build) |
  | **2. Trust boundaries & config** | API bodies, `tools/repo.toml`, `[workspace.metadata.spodeian]` | `#[serde(deny_unknown_fields, rename_all = "...")]` + validation |
  | **3. Persisted state** | `AppState`, `Preferences`, `VersionedSnapshot<T>` | `#[serde(default, rename_all = "snake_case")]`, never `deny_unknown_fields`; kebab-case token enums with PascalCase `#[serde(alias)]` |
  | **4. Hybrid static/loaded** | Reports, diagnostics, findings | `Cow<'static, str>` for zero-alloc static construction + JSON round-trips |

  Secrets **never** implement `Serialize`.
- **`async` & sans-I/O:** keep codecs, parsers, scoring, and validation synchronous; wrap only I/O suspension or timers in `async`. Libraries never pick a runtime (`futures` primitives + `!Send` `async fn` in traits + `spodeian_site::rt`). Never block or `fsync` on a UI caller thread (`eframe::App::ui` never waits). In egui, use `spodeian_ui::task::Task<T>` (cancels on `Drop`, calls `ctx.request_repaint()`) for work, and `StoreHandle<T>` for state (native saves still write on the calling thread, so save when something changed, never every frame); in Leptos, use `LocalResource`/`Suspense`; always `.await` async writes (e.g. clipboard) before announcing completion.
- **Worker isolation:** handlers take `http::Request` + live/preview effect traits and return `http::Response`. Never store request/user state in `static`, `thread_local!`, or `OnceCell` inside `server` crates (including telemetry ring buffers). Never benchmark inside a Worker request (clock only advances across I/O).
- **`const`, `mut` & borrow splitting:** satisfy `clippy::missing_const_for_fn` on constructors, enum projections, byte sniffers, palette lookups, `SITE` validation (`const _: () = SITE.validate();`), and value builders (`pub const fn with_*(mut self, ...) -> Self`). Use `&mut self` only on stateful runtime machines. Split egui structs by borrow domain (`state`, `shell`, `ui`, `services`) to pass narrow `&` / `&mut` borrows with zero 60 fps `.clone()` workarounds and zero duplicated filter/config fields. No `thread_local!` store singletons; key web egui surfaces by `canvas_id`; pass each Leptos signal via context or props, never both.
- **Time, RNG, logging, slices & secrets:** use `web_time::{Instant, SystemTime}`, `jiff` (store UTC, format in `Brand.time_zone`; avoid bundling full TZ DB in browser builds), and `getrandom` 0.3 (`wasm_js`); `std::time::{Instant, SystemTime}`, `instant`, and `chrono` are banned. Emit structured diagnostics via `tracing` (`print_stdout`, `print_stderr`, `dbg_macro` denied outside CLI/`xtask`/utilities/tests). Use checked `bytemuck` (`Pod`/`Zeroable`) or array reads over `.try_into().unwrap()`, `bytes::Bytes` for zero-copy buffers, and `SmallVec` only on measured hot inner paths. Wrap secrets in `ZeroizeOnDrop` with redacted `Debug` and `subtle::ConstantTimeEq`.
- **Banned proc-macro sugar:** **no** `async-trait`, `static_assertions` (use Rust 2024 `const _: ()` assertions), `bon`, `derive_builder`, `strum`, or `derive_more`.

---

## 6. Placement, Site Kit, Security, Styles & Storage

- **Execution placement:** build time first -> browser/device second -> Worker **only** with a declared `Trust` reason (`Secret`, `Authority`, `SharedWrite`, `Private`, `Inbound`, or `Serve(prefix)` for published static R2 files). Shared validation runs in browser for UX and again in Worker for authority.
- **Worker & preview safety:** `API_MODE` (`live` | `preview` | `off`) fails closed. `[env.preview]` uses distinct D1/KV/R2/DO IDs and `xtask seed` fixtures (never production data; preview mail goes only to preview KV outbox, never logs). `/api/v1/...` routes return RFC 9457 `problem+json`, enforce `Origin` + `__Host-` `SameSite=Lax` cookies, per-site Turnstile + honeypot + rate limits, escape user text (`rel="nofollow ugc"`), and obey `worker-budget-kb`.
- **Hydration, islands & embedded surfaces:** SSR output matches initial browser render (defaults first; saved prefs applied in browser `Effect` after pre-paint `<head>` script). Dual island/component items use `#[prop(optional)]` (never `#[prop(default = ...)]`), small `serde` props, and no shared cross-island signals. Embedded egui surfaces lazy-load on scroll, communicate via `spodeian_site::web::bridge`, and keep Tab/Escape/skip-link focus exit + AccessKit.
- **Drafts, styles & storage:** `Draft`/`draft` and `draft: true` pages fail to compile under `--cfg spodeian_production`, backed by `guard` and `finalise` HTML/JSON/JS/`.wasm` scans. Generated `_kit.scss` / `public/kit.css` (`xtask css`) is committed; zero raw hex/`rgb()` outside `--brand-*`; all 4 themes pass WCAG 2.2 AA contrast + axe. Storage keeps T0 (sync prefs), T1 (`AppStore<T>` `VersionedSnapshot` + schema fixtures), T2 (derived cache), and T3 (SW precache, never `/api/*`) strictly separate; brochure sites omit `AppStore` (except `{id}.u.{user}` when accounts are enabled, wiped on sign-out).

---

## 7. Testing, Coverage & Documentation Truth

| Class (`tools/repo.toml`) | Changed-line coverage | Additional requirements |
|---|---|---|
| **critical** | **90%** | Failure paths tested; `proptest` on codecs, parsers, migrations, maths; `cargo mutants --in-diff` at release |
| **standard** | **80%** | Rustdoc example for each new public foundation API |
| **surface** | — | Deterministic e2e/smoke per main flow; axe clean in all 4 themes |
| **experiment** | — | Compiles cleanly; at least one test passes |

- **Coverage ratchet:** repo `coverage` in `tools/repo.toml` may drop by at most 1 point at release. Untestable lines carry `// no-cover: <reason>`; unbuilt critical files carry `// no-cover-file: <reason>`. Never lower targets to bypass coverage.
- **Test discipline & efficiency:** tests ship in the same PR as code; bug fixes include a test that fails without the fix; naming any removed/weakened test in the PR description. Tests must be deterministic (no fixed sleeps, no live network, seeded RNG, `$E2E_PORT`); mark flaky tests `#[ignore = "flaky: <ID>"]` immediately and never retry into a pass. Test public behaviour at the cheapest failing level (unit -> integration -> browser). Keep at most **one** integration test binary per crate (`tests/integration.rs` + submodules; gate `wasm32`-only modules with `#[cfg(target_arch = "wasm32")]`), never pass `--all-targets` to `nextest`/`llvm-cov` (`clippy --all-targets` checks benches/examples), and keep Playwright suites `fullyParallel: true` with `.lock-hash`-guarded `npm ci`, condition polling (`expect.poll`) instead of `waitForTimeout`/`networkidle`, and in-page theme/viewport checks on a single route load.
- **Documentation truth:** every repo maintains `README.md`, `CHANGELOG.md`, `LICENSE*`, `AGENTS.md`, `CLAUDE.md` (`@AGENTS.md`), per-crate `README.md` in library workspaces, and `ARCHITECTURE.md` in templates/multi-crate apps (no `DOCUMENTATION_STANDARDS.md`). `[workspace.lints.rustdoc]` denies broken/private intra-doc links; `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` and library doctests must pass (`doctest = false` is forbidden). Root `README.md` matches `[workspace] members`, relative Markdown links resolve on disk, and non-template repos retain zero template boilerplate.

---

## 8. Git, Worktrees, Commits, Pull Requests & Merging

- **Worktrees & branches:** branch off `dev` (`main` only where no `dev` exists) in an isolated worktree (`../_worktrees/<repo>--<branch>`). Leave `CARGO_TARGET_DIR` unset. Never disturb or commit someone else's uncommitted work.
- **Commits (`.githooks/commit-msg`):** `type(scope): subject` <= 72 chars (`feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `ci`, `build`, `chore`, `revert`). `feat`, `fix`, and `perf` require a non-trailer body explaining *why* (`Refs: <ID>` goes in body). Use `!` plus a `BREAKING CHANGE: <action>` line for breaking changes. Keep one logical change per commit; leave no `wip` commits on `dev`; after review, add commits instead of rewriting history.
- **Pull requests:** one purpose; aim under 400 changed lines (state why above 800). Fill every heading verbatim (`## What and why`, `## Risk and undo`, `## Not checked`, `## Deploys`, `## Review needed` starting `yes` or `no`). Update `CHANGELOG.md` under *Unreleased* for user/dependent-visible changes. Use merge commits only, never squash.
- **Independent review (`## Review needed: yes`):** required for `critical` paths, foundation public API, `live_client_site = true`, or any check/tooling file (`tools/`, `.githooks/`, `.cargo/`, `rust-toolchain.toml`, `deny.toml`, `.github/`). A reviewer who did not write the code ends a PR comment with `Reviewed <commit>: pass`; post-review edits invalidate prior approval.
- **Hard prohibitions:**
  - Never run `gh pr merge`, push directly to `dev` or `main`, pass `--no-verify` or `--delete-branch`, or hand-post CI statuses.
  - Never deploy to `production` (previews only) or delete any branch without proving `git merge-base --is-ancestor <branch> origin/dev`.
  - **Owner-only gates:** `bash tools/release.sh` (`dev` -> `main`), production deploys, crates.io publishing, repo visibility/settings changes, and secret/token creation.
