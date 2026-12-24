# Revisited IPIP-NEO Personality Assessment

[![CI & Test Suite](https://github.com/Spodeian/Revisited-IPIP-NEO/actions/workflows/ci.yml/badge.svg)](https://github.com/Spodeian/Revisited-IPIP-NEO/actions/workflows/ci.yml)
[![Deploy](https://github.com/Spodeian/Revisited-IPIP-NEO/actions/workflows/static.yml/badge.svg)](https://github.com/Spodeian/Revisited-IPIP-NEO/actions/workflows/static.yml)
[![License: PolyForm Noncommercial 1.0.0](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-blue.svg)](LICENSE.md)
[![Rust: 2024 Edition](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg)](https://www.rust-lang.org)

A psychometric assessment built with Rust: a pre-rendered [Leptos](https://leptos.dev) website on the Spodeian site kit, served as static files from Cloudflare Workers, plus Android and iOS apps that wrap the same pages in [Tauri](https://tauri.app). It administers a 221-item questionnaire in an order chosen to reduce standard error.

---

## 🔬 Academic Reference

This implementation is based on the Taxonomic Graph Analysis (TGA) methodology detailed in the following publication:
- **Article**: Samo, A., Garrido, L. E., Abad, F. J., Golino, H., McAbee, S. T., & Christensen, A. P. (2026). *Revisiting the IPIP-NEO personality hierarchy with taxonomic graph analysis*. European Journal of Personality, 40(2), 369–390.
- **DOI**: [10.1177/08902070251352590](https://doi.org/10.1177/08902070251352590)
- **Open Science Framework (OSF)**: [https://osf.io/hwpa9](https://osf.io/hwpa9)

---

## 🏛️ Architectural Structure

| Crate | What it holds |
|---|---|
| [`crates/shared`](crates/shared) | Items, keys, queue, scoring, saved state, imports and exports, and the site manifest. |
| [`crates/web`](crates/web) | The website's pages, pre-rendered at build time and hydrated in the browser. |
| [`crates/xtask`](crates/xtask) | Builds the website with the site kit. |
| [`crates/native`](crates/native) | The Android and iOS apps: a Tauri shell around the built website. |

---

## ✨ Features

- **Two protocols:** the Full Battery (221 items) and a Rapid Protocol (112 items) covering all 28 facets; switching keeps your answers.
- **Scoring:** 3 meta-traits, 6 traits and 28 facets with intervals, synthetic prior percentiles and plain-language descriptions.
- **Snapshots:** save up to 50 profiles on your device and compare them with your current scores.
- **Sharing and export:** a read-only share link, a text summary, CSV, JSON, compressed BSON, SVG and a printable report.
- **Private:** answers stay in your browser or app. The website has no server code.
- **Accessible:** light, dark and high-contrast themes, dyslexia-friendly text, and keyboard controls (1–5 to answer, arrows to move, Delete to clear, Ctrl/Cmd+Z to undo).

---

## 🛠️ Development

Rust comes from [`rust-toolchain.toml`](rust-toolchain.toml). The website also needs
[cargo-leptos](https://github.com/leptos-rs/cargo-leptos), a `wasm-bindgen` CLI matching
`Cargo.lock`, and [wrangler](https://developers.cloudflare.com/workers/wrangler/).

```bash
cargo run -p xtask -- build --env preview   # build into dist/public
wrangler dev --env preview                  # serve it locally
cargo run -p xtask -- css                   # regenerate public/kit.css
bash scripts/build-android.sh --debug --apk # Android app (needs the SDK and NDK)
bash scripts/build-ios.sh --debug           # iOS app (needs macOS with Xcode)
cargo test --workspace                      # Rust tests
cd e2e && npm ci && npx playwright test     # browser and accessibility tests
```

---

## 📦 Deployment

`bash deploy.sh` installs any missing build tools and builds the production site into
`dist/public`; [`wrangler.toml`](wrangler.toml) serves that folder. It is the build command for
Cloudflare, and [`static.yml`](.github/workflows/static.yml) runs it before deploying on pushes
to `main`.

---

## 📄 Licensing & Attribution

This repository combines three things under different terms:

- **The software** (the Rust/WASM code, queue engine and UI) is licensed under
  the [PolyForm Noncommercial License 1.0.0](LICENSE.md). You may use, change
  and share it for any noncommercial purpose. For a commercial license,
  contact [Spodeian](https://github.com/Spodeian). Earlier releases keep the
  license they were published under. This covers the software only, not the
  items or the research materials below.
- **The questionnaire items** come from the
  [International Personality Item Pool](https://ipip.ori.org) and are in the
  public domain.
- **The scoring keys and weights** (`Distilled Key.csv`, `Optimized_Keys.csv`)
  are derived from the materials of Samo et al. (2026) on the
  [Open Science Framework](https://osf.io/hwpa9), published under
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Any reuse must
  credit that work; see [ATTRIBUTION.md](ATTRIBUTION.md).
