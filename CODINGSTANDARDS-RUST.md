# CODINGSTANDARDS-RUST.md — rivercrossing-rs

The canonical Rust standard is `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md`
(RS-1…RS-24). This file is a **project tightening**, not a replacement. Where the two differ,
the global standard wins unless this file explicitly tightens a rule.

## Deltas from the global standard (pulled 2026-11-29)

The global standard added a **Canonical Crates** table and a **Desktop GUI (craft-libs + egui)**
domain block. What binds this repo:

- **Canonical crates.** Prefer the table's crate over hand-rolled code; a non-canonical crate
  for a capability the table names is a recorded decision. The picks already match: `ureq`
  (sync HTTP, rustls), `rusqlite` (`bundled`), `thiserror`/`serde`/`serde_json`, `time` (the
  table's sanctioned alternative to `jiff`), `uuid`, `std::sync::OnceLock`. `minijinja`,
  `rodio`, `skrifa`/`krilla` and `craft-mcp-server` are domain capabilities the table does not
  name.
- **Banned crates.** `chrono` and `async-std` (RUSTSEC-2025-0052) as *direct* dependencies;
  `rusoto`, `serde_yaml`; `async-trait` (coverage gate); `once_cell`/`lazy_static` (use
  `OnceLock`/`LazyLock`); the `glow`/`egui_glow` **renderer feature**; any embedded
  webview/browser. A banned crate that arrives transitively gets a `deny.toml` `bans.skip`
  entry with its reason and never a `deny` that redlines the gate — `chrono` arrives only
  through `craft-ipc` and is recorded that way.
- **AccessKit.** Call `ctx.enable_accesskit()` exactly once at install (`ui/app.rs`) and give
  every input an accessible name.
- **Automation before screens.** The `Fixture` semantic tests (`-P unit`), the `egui_kittest`
  snapshots (`-P ui`) and the control channel are in place before any screen, and command
  targets are driven by frozen `Action` id, never a pixel.
- **Two real-window smokes** (`open_and_quit_smoke`, the control-channel smoke) under
  `xvfb-run`, outside the unit/ui sweeps. No third windowed suite.
- **Golden host.** One Linux/lavapipe host, per-OS thresholds, never per-OS goldens or skips.
- **RS-8 / RS-16 test tables.** `rstest` (`#[rstest]` with `#[case]`/`#[values]`) is the
  permitted table form; every case is its own nextest case. No `for`/`if` in a test body, no
  `#[ignore]`, no `cfg` gate on a test, no bare `return`.

Accepted deviations, with reasons:

- **Launch log.** `ui/logging.rs` is a small append-only launch log, not observability config;
  the Python oracle writes the same plain file, and adopting `tracing` would add a subscriber
  stack for one sink. A new logging dependency needs its own decision.
- **Explicit facade imports.** The workspace imports `craft::ui::…`/`craft::theme::…` by path
  rather than `use craft::prelude::*`, so each module's dependency surface stays visible to
  review and to the `cargo xtask layers` check.
- **`egui_glow` in `[patch.crates-io]`.** The patch list mirrors craft-libs' egui fork; no
  feature enables the glow renderer and cargo reports the patch unused.

## rivercrossing-rs specifics

- **License / headers.** GPL-3.0-only. Every `.rs` carries a single
  `// SPDX-License-Identifier: GPL-3.0-only` line and no other copyright/licence text
  (CODINGSTANDARDS-COPYRIGHT.md, SPDX-only default).
- **Workspace layout.** `crates/rivercrossing-*` (domain, UI-agnostic) →
  `crates/rivercrossing-ui-egui` (L6, the only crate allowed to depend on egui/eframe/winit) →
  `apps/rivercrossing` (thin binary). See `CODE_STRUCTURE.md`.
- **Layering.** Nothing below `rivercrossing-ui-egui` may depend on egui/eframe/winit/rfd —
  enforced by the `cargo xtask layers` check.
- **Authorship.** All `.rs` is written by the `tdd-rust-writer` agent, **sequentially** (one
  uncompilable module test file fails every other module's build). Test-first (RS-14).
- **Test categories.** Unit tests are the default. The EPIC-10 automation harness (R-87…R-92) adds,
  and only adds:
  - **Tier A — semantic:** `craft::ui::testing::Fixture` over `Rc<RefCell<RiverCrossingApp>>` in
    `crates/rivercrossing-ui-egui/src/**/tests.rs`; run by `cargo nextest run -P unit --locked`; no
    display, no GPU.
  - **Tier A-snapshot:** `egui_kittest` `Harness::new_ui` snapshot tests in
    `crates/rivercrossing-ui-egui/tests/ui/main.rs`; run by `cargo nextest run -P ui --locked`;
    `tests/ui/scenario.rs` is test-support, not production API.
  - **Tier B — real window:** exactly two manual smokes — `open_and_quit_smoke` and
    `control_channel_smoke` — run under `xvfb-run`, outside the `unit`/`ui` sweep.
  - **Tier C — Python parity:** shared JSON scenarios against the in-process Python oracle, on
    demand at EPIC-12 exit, never in the gate.

  No other functional, behavioural, acceptance, simulator or property suite. No `#[ignore]`, no
  skips, no `assert true`-style vacuous tests, `doctest = false`.
- **Coverage gate.** 90% line AND 90% branch, each alone (RS-13), scoped to the domain crates and
  the UI crate's production code.
  The egui view layer and thin entry points are excluded via `--ignore-filename-regex`
  (mirroring the Python `[tool.coverage.run] omit` list). The Rust paths, as wired in
  `scripts/validate-rust.sh`, are `(^|/)src/main\.rs`, `xtask/src/main\.rs`,
  `crates/rivercrossing-ui-egui/src/ui/app\.rs`, `crates/rivercrossing-ui-egui/src/ui/views/`,
  `crates/rivercrossing-ui-egui/src/ui/ids\.rs` and
  `crates/rivercrossing-wordpress/src/transport\.rs` (the WordPress network adapter — its agent
  policy is unit-tested, only the socket call is unreachable offline); every other file must hold
  90% of both. The
  automation production module (`crates/rivercrossing-ui-egui/src/ui/automation/`) stays **measured**
  — it is not on that list and the aggregate 90/90 holds with it; test-support under `tests/` (e.g.
  `tests/ui/scenario.rs`) is not measured, because the `unit` profile never runs it. The line floor
  is `llvm-cov report --fail-under-lines`; the branch floor is `scripts/branch-coverage.py` reading
  the report's JSON totals, because cargo-llvm-cov has no `--fail-under-branches`.
- **Snapshot (golden) policy.** One golden host — Linux with lavapipe; goldens live under
  `crates/rivercrossing-ui-egui/tests/snapshots` (`kittest.toml` `output_path = "tests/snapshots"`,
  package-relative). Platform variance is a per-OS threshold, never a second golden set or a skip:
  `[linux] threshold = 0.6` on the golden host and `[mac] threshold = 2.0`. Regenerate deliberately,
  on the golden host only, with `UPDATE_SNAPSHOTS=force cargo nextest run -P ui --locked`; review the
  diff and commit the new PNG. Missing glyphs panic by default — install the app fonts
  (`craft::ui::fonts::UiFonts`) and keep `allow_missing_glyphs` off. `*.diff.png`, `*.new.png` and
  `*.old.png` artifacts are git-ignored.
- **craft-libs pin.** One shared git `rev` across all `craft-*` deps; commit `Cargo.lock`; build
  `--locked`. The egui/winit `[patch.crates-io]` forks are repeated in this workspace (they do not
  propagate from craft-libs). Move the rev only in its own PR.
- **Banned crates.** See *Deltas from the global standard* above: `chrono` and `async-std` as
  direct dependencies, `rusoto`, `serde_yaml`, `async-trait` (coverage gate), `once_cell`/
  `lazy_static`, the glow renderer feature, and any embedded webview.

The per-PR gate is `scripts/validate-rust.sh`; the exact commands live there. It lists the test
categories (`nextest list`), checks `layers`, runs the `ui` stage and the release `cargo check`, and
ends with the unit + coverage stage.
