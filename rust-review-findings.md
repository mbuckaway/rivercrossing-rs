# Rust Code Review Report
_Generated: 2026-12-03 | Project: rivercrossing-rs | Type: cargo-workspace_

## Executive Summary

A full-workspace review with the updated `rust-review` skill (supermoon fan-out: 9 non-overlapping
batches × 5 dimensions = 45 read-only reviewer units, then a skeptic wave over every critical/high
finding). It produced **219 findings**; the skeptic wave refuted **8**, leaving **211 in scope**:

| Severity | Count |
|---|---|
| Critical | 1 |
| High | 3 |
| Medium | 124 |
| Low | 83 |
| **Total** | **211** |

The critical finding is a live credential exposure: `PublishForm` derives `Debug`/`Clone` while
holding the WordPress application password, and `AppState`'s derived `Debug` reaches it — the store's
`AppSettings` already redacts the same field. The three high findings are an O(records × payload) line
scan in the CSV reader, an untested `CsvIoError::Standings` refusal, and four mock expectations with
no argument matcher.

The eight refuted findings were all rule misapplications rather than defects: five "lost error
source" claims where the standard explicitly permits exposing a cause through `Display`, two test
assertions that already discriminate the behaviour they name, and one `_ =>` arm whose explicit arms
already cover every variant that writes a status.

## Detection Results

| Attribute | Value |
|---|---|
| Project Type | `cargo-workspace` (virtual `[workspace]`, 14 members: 12 crates + `apps/rivercrossing` + `xtask`) |
| Source roots | `crates/*/src`, `apps/*/src`, `xtask/src` (132,694 lines, 323 files) |
| Test roots | `crates/*/src/**/tests.rs`, `crates/rivercrossing-ui-egui/tests/ui/`, `apps/rivercrossing/tests/` |
| Toolchain | `rust-toolchain.toml` channel `stable`, edition 2024; dated nightly for branch coverage |
| Async | No — `sync`; no tokio, no `async fn` |
| Workspace lints | `[lints] workspace = true` on every member |
| Miri | Not needed — no `unsafe` block anywhere in the tree |

## Phase Execution

| Phase | Dimension | Units | Findings |
|---|---|---|---|
| 1+2 Code Standards & Ownership | `standards` | 9 | 51 |
| 3 Error Handling & Security | `security` | 9 | 44 |
| 4a Performance (sync rules) | `performance` | 9 | 41 |
| 4c Simplification | `simplification` | 9 | 36 |
| 5 Test Quality (RS-1…RS-24) | `tests` | 9 | 47 |
| — Skeptic verification | material findings | 4 | 8 refuted |

Batch coverage: B1 cards/hands/standings 20, B2 ride 15, B3 roster/rider-issues 17, B4 csvio 17,
B5 store 20, B6 htmlexport/pdfexport/wordpress 39, B7 ui-egui state 30, B8 ui-egui render 32,
B9 apps/xtask/tooling 29.

## Findings

### Critical

| File:line | Category | Description |
|---|---|---|
| `crates/rivercrossing-ui-egui/src/ui/presenters/publish_wordpress.rs:63` | secret-in-debug | `PublishForm` derives `Debug`/`Clone`/`PartialEq` while holding the WordPress application password as a plain `String` (:70); `PublishStart` (state/exports.rs:135) and `AppState` (state.rs:374) derive `Debug` over it and hold it in `publish… |

### High

| File:line | Category | Description |
|---|---|---|
| `crates/rivercrossing-csvio/src/wire.rs:58` | quadratic-scan | `record_line` re-scans the payload prefix from byte 0 for every record (`count_line_breaks` over `payload[..=position]`), making parsing O(records × payload) — a 16 MiB file (the documented cap, `preview.rs:41`) multiplies out to ~10^12 byt… |
| `crates/rivercrossing-csvio/src/export.rs:165` | missing-negative-test | The documented `CsvIoError::Standings` refusal ("when a non-empty card set has no hand name", also :89 and :287) is never produced through `hand_name(...)?` in any test; the only coverage is a direct `CsvIoError::from(StandingsError::EmptyH… |
| `crates/rivercrossing-ui-egui/src/ui/publish_job/tests.rs:135` | mock-no-args | `expect_find().times(1).returning(..)` carries no `.with(..)` matcher (same at :97, :175, :229); mockall then accepts any base URL/credential/slug, so a wrong lookup argument still passes (RS-11, Testing Requirements — Mock argument verific… |

### Medium

| File:line | Category | Description |
|---|---|---|
| `crates/rivercrossing-hands/src/eval.rs:216` | magic-number | The rank-slot count is an inline literal `15` (`[u8; 15]`, `[0; 15]`) even though `HIGHEST_RANK_VALUE = 14` already names the bound; the same literal is repeated at eval.rs:227 and best.rs:248/295/307 (Language Standard and Forbidden Constr… |
| `crates/rivercrossing-hands/src/self_test.rs:464` | magic-number | `(2..=14)` spells the rank range as literals while `LOWEST_RANK_VALUE`/`HIGHEST_RANK_VALUE` are available `pub(crate)` in the same crate (Language Standard and Forbidden Constructs — `const` over magic values) |
| `crates/rivercrossing-standings/src/hand_name.rs:247` | sentinel-value | `table.get(index).copied().unwrap_or_default()` returns `""` as the "no such rank" sentinel, so an out-of-range rank silently renders a truncated name ("Pair — ") instead of the `MalformedHand` error every sibling helper returns (Types — `O… |
| `crates/rivercrossing-hands/src/error.rs:7` | missing-non-exhaustive | public `HandsError` is not `#[non_exhaustive]`, so adding a failure variant breaks exhaustive matches at the crate boundary (CODINGSTANDARDS-RUST.md API Design / Error Handling and Panics) |
| `crates/rivercrossing-hands/src/vectors.rs:46` | missing-non-exhaustive | public `VectorParseError` is not `#[non_exhaustive]`, so a new parse-failure variant is a breaking change for its callers (CODINGSTANDARDS-RUST.md API Design) |
| `crates/rivercrossing-standings/src/error.rs:12` | missing-non-exhaustive | public `StandingsError` is not `#[non_exhaustive]`, so extending the refusal set is a breaking change for callers that match it (CODINGSTANDARDS-RUST.md API Design) |
| `crates/rivercrossing-hands/src/eval.rs:514` | hot-loop-allocation | `FillSearch::keep_best_pick` re-scores every fill leaf through the allocating evaluator, and `visit` enumerates combinations with repetition (`self.visit(index, …)`), so a partial hand of one natural plus three jokers forces C(43,3) ≈ 12 00… |
| `crates/rivercrossing-standings/src/rank.rs:164` | unnecessary-clone | `resolved_runs` deep-clones every `EntryResult` into `keyed` (three `String`s plus four `Vec`s per row) although `rank` already deep-cloned the whole field at line 47 and drops each group immediately after the call at line 52; taking the gr… |
| `crates/rivercrossing-hands/src/self_test/tests.rs:232` | non-deterministic-test | `test_whole_field_meets_the_requirement` asserts a wall-clock budget (`elapsed < 1.0`) over the 180×12 field — a timing check inside a unit test, which the Test types table places in `functional` ("A timing check never belongs in unit, beca… |
| `crates/rivercrossing-hands/src/eval/tests.rs:227` | multi-act-test | `test_eval5_kickers_order_pairs_and_trips` evaluates four different hands (pair with jack, pair with ten, trips with two, trips with three) in one body and asserts six values — four Acts, so a failure does not name the single case that brok… |
| `crates/rivercrossing-ride/src/error.rs:7` | missing-non-exhaustive | `RideError` is a public error enum with no `#[non_exhaustive]`, so every added variant is a breaking change for the store/UI crates that match on it; API Design mandates `#[non_exhaustive]` on each public enum and error type, and phase 2 sc… |
| `crates/rivercrossing-ride/src/engine/mod.rs:61` | sentinel-value | `CrossingResult` encodes its two outcomes as `accepted: bool` + `reason: Option<String>` while the success-only fields keep defaults on a refusal (`lap: 0`, `lap_time: 0.0`, `entry_plate: None`), so contradictory states are representable an… |
| `crates/rivercrossing-ride/src/engine/lifecycle.rs:339` | lost-error-source | `map_err(\|error\| illegal(error.to_string()))` collapses `CardsError` (which callers could branch on: `ShoeEmpty` vs `ShoeClosed` vs `InvalidConfig`) into the free-text `RideError::IllegalState`, destroying the typed cause and mis-categori… |
| `crates/rivercrossing-ride/src/engine/results.rs:186` | unnecessary-clone | `duplicate_crossings()` clones each crossing's entry-id `String` into the `BTreeMap` key and clones every crossing into its group; the review panel's `is_duplicate` calls it once per row per render, so a ride with a few thousand crossings a… |
| `crates/rivercrossing-ride/src/engine/tests.rs:2692` | non-deterministic-test | `assert!(elapsed.as_secs_f64() / 100.0 < 0.1, ...)` measures wall-clock time with `std::time::Instant` inside a unit test; a timing check is non-deterministic and never belongs in the unit category (Test types table, "performance" row; RS-1… |
| `crates/rivercrossing-ride/src/engine/replay.rs:259` | missing-branch-test | `payload_text`'s documented non-string arm `Some(other) => Ok(other.to_string())` ("a stored number round-trips as the digits") has no test — every replay test supplies JSON strings, and the similar `payload_u32` string-parse-error arm (:29… |
| `crates/rivercrossing-roster/src/types.rs:65` | missing-newtype | `Entry` stores its stable identity as a bare `pub key: String` even though `EntryId` exists for exactly that value, and `Entry::new`/`Entry::restored` (types.rs:90, types.rs:107) take `plate`, `display_name` and `key` as three adjacent `imp… |
| `crates/rivercrossing-roster/src/roster.rs:646` | clone-to-satisfy-borrowck | `plates::plates_in_use_owned(&self.entries)` clones the entire plate namespace into `BTreeSet<String>` solely because the borrowed `plates_in_use` set would still be live when `&mut self.entries[index]` is taken at roster.rs:657/720/767. Th… |
| `crates/rivercrossing-roster/src/error.rs:17` | missing-non-exhaustive | `pub enum RosterError` is a public error enum without `#[non_exhaustive]`; phase-3 §3 requires every public error enum to carry it, and downstream crates (`rivercrossing-ui-egui` presenters, `store`, `csvio`) match on its variants, so addin… |
| `crates/rivercrossing-roster/src/names.rs:103` | quadratic-recompute | `near_duplicate_groups` recomputes and re-allocates `team_name_key(first)` for every already-seen group on every new name, so grouping is O(n²) string builds (each key allocates 3 intermediate `String`s); storing the key alongside each grou… |
| `crates/rivercrossing-roster/src/plates.rs:331` | collect-then-loop | `recompute_pooled_plate` collects every rider plate into a temporary `Vec<&str>` only to run `min_by` over it; the collection is unnecessary — `entry.riders.iter().filter_map(...).min_by(...)` yields the same lowest plate with no allocation… |
| `crates/rivercrossing-roster/src/roster.rs:432` | missing-branch-test | `create_team_entry_of_one`'s `shape_and_validate(...)?` error site has no test: the method is only exercised with valid plates, so its documented `PlateShape` (blank/non-numeric) and `DuplicatePlate` refusals never run through this public p… |
| `crates/rivercrossing-roster/src/logos.rs:62` | missing-boundary-test | The documented `available_cards` case "an exclude code outside codes removes nothing" (staged card from another deck) is untested; every test passes an in-deck exclude or `None` (RS-4 boundary/Option case, Testing Requirements — RS-4). |
| `crates/rivercrossing-roster/src/names/tests.rs:12` | missing-boundary-test | `collapse_fold`, `canonical_person_name` and `rider_name_key` have no non-ASCII letter case (the module doc claims parity for Latin-1 names and calls out the sharp-s expansion), yet the case tables hold only ASCII text; RS-4 requires one mu… |
| `crates/rivercrossing-csvio/src/commit.rs:621` | sentinel-value | `plate_of` returns `""` to mean "no plate", conflating absence with an empty lookup key that callers pass to `resolve_plate`/`Owner::Move`; return `Option<&str>` and branch on `None` (Types, Integers and Arithmetic; Phase 2 §5 sentinel rule… |
| `crates/rivercrossing-csvio/src/error.rs:14` | missing-non-exhaustive | Public error enum `CsvIoError` is not `#[non_exhaustive]`, so adding a variant is a breaking change for downstream crates. (Error Handling and Panics / API Design, PHASE3 §3) |
| `crates/rivercrossing-csvio/src/wire.rs:59` | unnecessary-clone | every field is copied out of the already-owned `csv::StringRecord` into a fresh `Vec<String>` — one heap allocation per cell instead of the record's single backing buffer — duplicating the whole payload; keep the `StringRecord` or borrow it… |
| `crates/rivercrossing-csvio/src/preview.rs:783` | collect-then-loop | `relay_composition_changed` materialises two `Vec<String>` (with `Rider::full_name` allocating a `String` per rider) purely to compare them with `!=`, once per previewed entry and again per committed entry; compare the two iterators with `I… |
| `crates/rivercrossing-csvio/src/preview.rs:133` | duplicate-data-model | `PreviewParts` is field-for-field identical to `Assembly` (preview.rs:448, same three `Vec` fields) and only exists to be destructured straight back into the preview fields; reuse `Assembly` as the single result type and delete the duplicat… |
| `crates/rivercrossing-csvio/src/export.rs:139` | missing-branch-test | `index_by_plate` documents "the first row for a plate wins" but every export test supplies unique plates (`test_export_finished_roster_ignores_extra_placed_rows` uses plate "99"); the `or_insert` repeat-plate branch — which decides which `P… |
| `crates/rivercrossing-store/src/lib.rs:24` | duplicate-public-path | Every module is `pub mod` (lines 13–22) and its items are also re-exported at the crate root (lines 24–31), so items like `StoreError`, `AppSettings`, `PreviousSession` have two public paths — consumers already use both (`rivercrossing_stor… |
| `crates/rivercrossing-store/src/paths.rs:52` | magic-number | The DB directory hard-codes `"RiverCrossing"` while `APP_DIRECTORY` (line 11) holds the same literal for the config directory; renaming the const silently splits the database and settings into different app directories (Language Standard: f… |
| `crates/rivercrossing-store/src/engine_load.rs:613` | predictable-temp-file | the ride logo is written to a fixed, guessable name (`rivercrossing-ride-<id>.png`) in the shared system temp dir and opened with `create(true).write(true).truncate(true)` (lines 614-618, no `create_new`, no mode), so on a multi-user host a… |
| `crates/rivercrossing-store/src/settings.rs:286` | world-readable-secret-file | the settings payload — which carries `wp_password`, a live WordPress Application Password — is written with `std::fs::write` at the default umask (0644) inside a `create_dir_all`-made 0755 directory, so any local user can read the credentia… |
| `crates/rivercrossing-store/src/error.rs:18` | missing-non-exhaustive | the public, crate-boundary error enum `StoreError` is not `#[non_exhaustive]`, so adding a variant is a breaking change for downstream matches (Error Handling and Panics; SOURCES [9], [38]). |
| `crates/rivercrossing-store/src/error.rs:38` | double-rendered-cause | the `source` field is interpolated into `#[error(...)]` while thiserror also exposes it through `source()`, so any report that walks the chain prints the cause twice; same defect in `InvalidConfig` (line 84), `InvalidShoe` (line 90) and `In… |
| `crates/rivercrossing-store/src/error.rs:22` | error-message-style | the `SchemaVersionMismatch` text is two sentences starting uppercase and ending with a period ("Database schema version … Rename or delete the database file to continue."); `#[error]` text must be lowercase, concise and without trailing pun… |
| `crates/rivercrossing-store/src/store/mod.rs:908` | per-row-sql-prepare | `save_roster` re-writes the whole roster (DELETE + INSERT) per mutation and `insert_roster_rider` calls `conn.execute`, which compiles the INSERT for every rider (~200 compiles for a 175-rider ride); prepare the statement once outside the l… |
| `crates/rivercrossing-htmlexport/src/render.rs:115` | clone-to-satisfy-borrowck | `poster_payload` clones the whole `ExportInput` — `placed: Vec<Placed>`, every `EntryResult` string/card vector and the `team_logos` map — only to overwrite one field with `BTreeMap::new()`; pass the logo map (or a flag) to `build_payload`… |
| `crates/rivercrossing-pdfexport/src/geometry.rs:210` | bool-parameter | `page_size(letter: bool)` selects Letter/A4 through an unreadable `true`/`false` that also propagates into `PdfInput.letter`, `report_pages` and `poster_pages`; model the paper choice as an enum (`PageFormat::{Letter, A4}` or exposing `LETT… |
| `crates/rivercrossing-pdfexport/src/layout.rs:1217` | sentinel-value | `Op::Image { h: 0.0 }` means "keep the PNG's own aspect" and the writer tests the float sentinel with `h == INTRINSIC_ASPECT` (writer.rs:224); absence of an explicit height should be `Option<f32>` (or an enum), not `0.0` (Types: `Option` ov… |
| `crates/rivercrossing-wordpress/src/pages.rs:47` | sentinel-value | `PageDraft.parent: i64` uses `0` to mean "no parent page", next to a correctly modelled `page_id: Option<i64>`; use `Option<i64>` so a caller cannot confuse parent 0 with a real id (Types: `Option` over sentinels; phase2 §5). |
| `crates/rivercrossing-htmlexport/src/error.rs:13` | missing-non-exhaustive | public `ExportError` is not `#[non_exhaustive]`, so a later variant is a breaking change for every caller (API Design; phase 3 §3) |
| `crates/rivercrossing-pdfexport/src/error.rs:10` | missing-non-exhaustive | public `PdfError` is not `#[non_exhaustive]` (API Design; phase 3 §3) |
| `crates/rivercrossing-wordpress/src/error.rs:10` | missing-non-exhaustive | public `WordPressError` is not `#[non_exhaustive]` (API Design; phase 3 §3) |
| `crates/rivercrossing-wordpress/src/transport.rs:25` | tls-downgrade-on-redirect | `agent_config` never sets `https_only(true)`, so the `require_https` gate covers only the first URL while ureq follows up to 10 redirects (default `https_only: false`), allowing an https→http downgrade that serves a plaintext, forgeable res… |
| `crates/rivercrossing-pdfexport/src/error.rs:27` | double-rendered-cause | `#[error("io: {0}")]` on `Io(#[from] std::io::Error)` both prints the cause and exposes it via `source()`, so a chain walker prints the io message twice (Error Handling and Panics: render through `Display` or `source()`, never both) |
| `crates/rivercrossing-pdfexport/src/report.rs:99` | predictable-temp-file | the temporary sibling is the fixed `<name>.tmp`, written with `std::fs::write` (report.rs:70), which follows symlinks and truncates: a pre-planted symlink in the export directory clobbers an arbitrary user file, and two concurrent exports t… |
| `crates/rivercrossing-pdfexport/src/fonts.rs:69` | font-reparse-per-measurement | `text_width` rebuilds the `FontRef` (table directory + cmap + glyph-metrics resolver) on every call, and the layout calls it ~10k times per report (every cell at layout.rs:919, every card at :1110, every hand at :1162-1163, and 3× per word… |
| `crates/rivercrossing-htmlexport/src/record.rs:59` | dead-code | `from_record` and its ~20 helpers (lines 59-70, 311-519) have no non-test caller — only `record/tests.rs` and `render/tests.rs` read a record — so ~250 lines of parser ship in the public API solely for the round-trip test; gate the reader b… |
| `crates/rivercrossing-wordpress/src/error/tests.rs:33` | multi-act-test | one test builds and renders all five error variants (five Acts, one array assertion), so a regression names no case; split into rstest cases (RS-8, single-act tests) |
| `crates/rivercrossing-wordpress/src/pages/tests.rs:159` | multi-act-test | three independent slug lookups share one test and one shared `expected` value, so a failure cannot be attributed to the case that broke (RS-8) |
| `crates/rivercrossing-wordpress/src/discover/tests.rs:94` | multi-act-test | three discovery results are asserted in a single test body with one Act expression (RS-8) |
| `crates/rivercrossing-wordpress/src/json/tests.rs:65` | multi-act-test | one test covers two different functions (`as_object` and `as_array`) with four calls and two assertion blocks (RS-8) |
| `crates/rivercrossing-wordpress/src/http/tests.rs:152` | multi-act-test | the GET and the POST request are built, asserted and asserted again in one test, so a failure does not identify which method broke (RS-8) |
| `crates/rivercrossing-htmlexport/src/env/tests.rs:440` | multi-act-test | the poster and WordPress-poster contexts are rendered and compared in one test (two Acts) instead of a case parameter (RS-8) |
| `crates/rivercrossing-htmlexport/src/record/tests.rs:139` | branching-test-body | the rstest body selects its fixture with a `match` on the case name, adding branching the allowed rstest/`#[case]` form exists to avoid; pass the record text as the case argument (RS-8/RS-16) |
| `crates/rivercrossing-pdfexport/src/geometry/tests.rs:142` | multi-act-test | `page_size(true)` and `page_size(false)` are both called and asserted in one test; the same two-act shape recurs across the constant tests in this file (RS-8) |
| `crates/rivercrossing-pdfexport/src/layout.rs:634` | missing-boundary-test | `wrap` is tested with a limit far above the text and a limit far below it, but never with `max_width_pt` exactly equal to the candidate width, so the RS-4 range-limit boundary (`limit == exact size`) is unverified |
| `crates/rivercrossing-ui-egui/src/ui/presenters/corrections.rs:395` | stringly-typed-enum | `held_status` returns `&'static str` drawn from four display constants and `card_text_for` then branches on `status == VOID_STATUS`; the closed status set is modelled as strings, and the same pattern at presenters/data_source.rs:583/597 end… |
| `crates/rivercrossing-ui-egui/src/ui/publish_job.rs:99` | stringly-typed-enum | `start.form.kind == "podium"` selects the fragment, but `PublishForm.kind`/`status` (presenters/publish_wordpress.rs:78, :80) are unvalidated `String`s documented only as "one of [the choice] values"; a value outside the table silently rend… |
| `crates/rivercrossing-ui-egui/src/ui/presenters/console.rs:48` | contradictory-bools | `EntryOutcome` carries `keep_field` and `cleared` as separate bools that are exact opposites in every constructor (both `false` in `silent`/`notice_only`), so the three-way field decision is encoded as two fields that can contradict; `keep_… |
| `crates/rivercrossing-ui-egui/src/ui/automation/channel.rs:36` | secret-in-debug | `ControlConfig` derives `Debug` over `token: String` (:40), the 64-hex credential the control server authenticates with; a debug print of the config leaks the session token (Observability, Configuration and Secrets) |
| `crates/rivercrossing-ui-egui/src/ui/worker.rs:350` | lost-error-source | the typed `rivercrossing-store::StoreError` is collapsed with `error.to_string()` before crossing the reply channel (`Reply` alias at :268), so the UI can no longer branch on `NotFound` vs I/O/JSON failure; the same `map_err(\|e\| e.to_stri… |
| `crates/rivercrossing-ui-egui/src/ui/presenters/data_source.rs:423` | hot-loop-clone | `FeedContext::entry` calls `Roster::entry`, which builds a fresh `EntrySnapshot` (clones the plate, display name and every rider) — and `crossing_row` (line 453) does it once per crossing per repaint, so a 3,000-crossing ride clones tens of… |
| `crates/rivercrossing-ui-egui/src/ui/presenters/data_source.rs:400` | hot-loop-clone | `FeedContext::new` recomputes `held_crossings()` and `duplicate_crossings()` (line 406) on every repaint; both clone each held/duplicated `Crossing`, and `held_crossings` linearly scans all crossings per held card (O(held × crossings)). It… |
| `crates/rivercrossing-ui-egui/src/ui/presenters/data_source.rs:265` | unnecessary-clone | `counters` calls `RosterView::entries`, materialising a deep `EntrySnapshot` (every rider cloned) per entry and calling `held_crossings()` (line 267) just to read two counts, on every repaint. Count over `roster.entries()` and the engine's… |
| `crates/rivercrossing-ui-egui/src/ui/presenters/audit.rs:114` | hot-loop-allocation | `filter` clones every surviving `AuditRowModel` into a new `Vec` on each call, and `filtered_audit` (state.rs:2496) invokes it on every repaint while the audit dialog is open; with a search active it also lowercases two cells per row (lines… |
| `crates/rivercrossing-ui-egui/src/ui/presenters/riders.rs:289` | hot-loop-allocation | `row_matches` lowercases the search term on every call; `RiderEditorModel::visible` (state.rs:195) calls it once per row on every repaint while the editor is open, allocating a `String` per row whenever a search is typed. Lowercase the need… |
| `crates/rivercrossing-ui-egui/src/ui/presenters/rider_issues.rs:150` | hot-loop-recompute | `actions` calls `find_issue`, which reruns the full `checks::rider_issues` advisory scan (allocating every issue and its formatted message) on every repaint while the issues dialog has a selected row. Gate on the row's kind alone, or cache… |
| `crates/rivercrossing-ui-egui/src/ui/state.rs:207` | needless-datamodel | `TeamEditorRow` duplicates `presenters::teams::TeamRowEntry` (teams.rs:165) and `team_rows` (state.rs:3041) is a pure field copy — use `teams::TeamRowEntry` directly. |
| `crates/rivercrossing-ui-egui/src/ui/action/effect.rs:10` | needless-datamodel | `Effect` mirrors `spec::Target` variant-for-variant, `dispatch::effect` (dispatch.rs:29) only renames each case and `AppState::apply` (state.rs:761) re-matches it — have `dispatch` return `Target` and delete the second enum and both matches… |
| `crates/rivercrossing-ui-egui/src/ui/state/tests.rs:3848` | multi-act-test | `test_confirm_quit_and_finish_and_quit_close_the_app` packs two independent cases into one test, with a second Arrange/Act for `finish_and_quit` after the first assertions; a failure cannot name the case (RS-8) |
| `crates/rivercrossing-ui-egui/src/ui/state/tests.rs:1227` | multi-act-test | `test_finish_and_reopen_post_the_notice` chains two Acts (`finish_ride`, then `reopen_ride`) with assertions after each instead of one Arrange/Act/Assert per case (RS-8) |
| `crates/rivercrossing-ui-egui/src/ui/state/tests.rs:3968` | non-deterministic-test | `test_startup_backup_queues_once_and_marks_the_hour` passes the real `OffsetDateTime::now_utc()` into `due_hourly_backup`; if the wall-clock hour rolls over between `startup_backup()` and this call the assertion fails — pass a fixed instant… |
| `crates/rivercrossing-ui-egui/src/ui/state.rs:2746` | missing-negative-test | the `"Open a crossing first"` guard in `submit_void_card` (and `submit_crossing_number` at :2766) and `"This crossing has no credited card"` at :2749 have no test; both existing tests only submit after `open_void_card`/`open_crossing_number… |
| `crates/rivercrossing-ui-egui/src/ui/automation/channel.rs:186` | missing-negative-test | the `ui.command` malformed-params branch (`"ui.command needs a string `name`"`) has no unit test; `channel/tests.rs` covers only `dimension`/`resize`, though `command_reply` is a pure function over `AppState` (RS-5) |
| `crates/rivercrossing-ui-egui/src/ui/state/tests.rs:2066` | missing-negative-test | `test_preview_csv_given_a_missing_file_refuses` asserts only `result.is_err()` plus `errors.is_some()`; the exact refusal is never asserted, so a wrong variant/message passes — same pattern at :3108 and :4216 (RS-5) |
| `crates/rivercrossing-ui-egui/src/ui/presenters/setup.rs:492` | missing-boundary-test | `parse_cap`'s declared `CAP_MIN..=CAP_MAX` range (5..=20) is only exercised at 3, below the floor; no case at 5 (min), 20 (max) or 21 (max+1) (RS-4) |
| `crates/rivercrossing-ui-egui/src/ui/presenters/settings_form.rs:154` | missing-boundary-test | `apply` never applies `MAX_AVG_SPEED` (declared at :44, used only as the view spinner's range) and no test covers 200.0 or above, so an out-of-range speed is accepted untested (RS-4) |
| `crates/rivercrossing-ui-egui/src/ui/views/menu.rs:62` | nonexhaustive-match | `_ => (None, None)` is a wildcard over the crate-owned `Target` enum, so a new markable target variant silently loses its check/radio; list the remaining variants explicitly to keep the `E0004` cascade (Code Layout and Formatting / Naming,… |
| `crates/rivercrossing-ui-egui/src/ui/native.rs:158` | nonexhaustive-match | `_ =>` catch-all over the crate-owned `NativeTask` enum; a new task variant that needs its own buttons silently inherits the dialog-kind rule, removing the compile-time state check (same standard section, SOURCES [4],[6]) |
| `crates/rivercrossing-ui-egui/src/ui/views/system.rs:30` | hard-coded-config | `GORBA_URL` ships the reserved placeholder `https://gorba.example`; the contract fixes the About link to `https://gorba.ca` (`design/docs-md/xrc-windows.md:505`, R-82), so the shipped link is dead and the test only asserts the same wrong co… |
| `crates/rivercrossing-ui-egui/src/ui/views/setup.rs:132` | magic-number | team-size spinner range `2.0..=9.0` is an unnamed literal that contradicts the domain bound `MIN_TEAM_SIZE..=MAX_TEAM_SIZE` = 2..=10 in `RideConfig::new`, so the design's legal hard limit of 10 cannot be entered (const discipline, Phase 1 §… |
| `crates/rivercrossing-ui-egui/src/ui/views/setup.rs:151` | magic-number | jokers spinner range `0.0..=9.0` is an unnamed literal narrower than the domain's `0..=MAX_JOKERS_PER_DECK` (0..=10), silently blocking a value `RideConfig::new` accepts (const discipline, Phase 1 §3) |
| `crates/rivercrossing-ui-egui/src/ui/views/simulation.rs:52` | magic-number | interval spinner range `1.0..=240.0` duplicates `presenters::simulator::INTERVAL_MIN_MINUTES`/`INTERVAL_MAX_MINUTES`, which `state/exports.rs` already uses as the field's real bounds, so changing the named bound leaves the spinner drifting… |
| `crates/rivercrossing-ui-egui/src/ui/logo.rs:88` | bounds-check-after-allocation | `vec![0; reader.output_buffer_size()]` allocates from the PNG header's declared width×height before `read_info()`'s dimensions are validated; the `MAX_SIDE` rejection is at line 90, after `next_frame` has already sized (and the caller here… |
| `crates/rivercrossing-ui-egui/src/ui/app.rs:1095` | lost-state-on-error | `start_pending_sim` takes the open ride out of state at line 1073, then on `spawned.is_err()` only notes and cancels; the `LoadedRide` moved into the failed closure is dropped, so a thread-spawn failure silently loses the operator's open ri… |
| `crates/rivercrossing-ui-egui/src/ui/app.rs:1081` | unhandled-worker-panic | the simulation (and publish, line 1007) `spawn` result is only tested with `is_err()`; the `JoinHandle` is discarded, so a panic inside `run_simulation`/`run_publish` is never observed — no `JoinError` handling — and `sim_job`/`publish_job`… |
| `crates/rivercrossing-ui-egui/src/ui/app.rs:354` | string-bag-error | public `export_csv` returns `Result<(), String>` (same at 298, 366, 511 and `help.rs:28`): a bare `String` error erases the typed failure and source chain so a caller cannot branch — the standard requires a typed error at a library boundary… |
| `crates/rivercrossing-ui-egui/src/ui/views/console.rs:424` | per-frame-deep-clone | The status bar's six count chips call `data_source::counters` every repaint, and that function deep-clones the whole roster via `RosterView::entries` (`roster/src/view.rs:29` clones every `EntrySnapshot` and each rider's plate/name/sex), so… |
| `crates/rivercrossing-ui-egui/src/ui/views/console.rs:831` | per-frame-rebuild | The last-crossing line rebuilds the entire feed (`data_source::feed_rows` — one `FeedRow` per crossing, each cloning plate/name/team/card Strings and formatting the time) and then reads `.first()`, every frame, to render one row of text; `c… |
| `crates/rivercrossing-ui-egui/src/ui/views/console.rs:980` | per-frame-rebuild | The feed panel rebuilds every `FeedRow` from scratch on each repaint and then `filter_rows` (`data_source.rs:302`) deep-clones the whole vector (`to_vec()` when the search is empty, the common case), while the table draws at most `FEED_ROWS… |
| `crates/rivercrossing-ui-egui/src/ui/views/console.rs:1198` | per-frame-rebuild | `rider_rows` walks every crossing to fill a lap-count `HashMap` and then clones every rider's plate and full name, on each repaint, to show at most `REVIEW_ROWS` = 8 rows; the lap counts and row strings only change when a crossing is record… |
| `crates/rivercrossing-ui-egui/src/ui/views/results.rs:190` | per-frame-rebuild | `team_standings` (and the Solo builder at line 226) materialises a `TableRow` with seven cloned/formatted cells for every standings entry on every repaint, although the table shows at most `VISIBLE_ROWS` = 8; for a large field this is thous… |
| `crates/rivercrossing-ui-egui/src/ui/views/audit.rs:49` | per-frame-deep-clone | `state.filtered_audit()` runs `audit::filter` each repaint, which clones every matching audit row (`presenters/audit.rs:114`), and the view then clones all four cells again into `TableRow` plus a `format!` label — a double deep copy of a lo… |
| `crates/rivercrossing-ui-egui/src/ui/views/riders.rs:83` | per-frame-rebuild | The rider editor's `roster_rows` copies plate/team/sex Strings for every filtered roster row on each repaint (the simulator allows 2 000 riders; 6 rows are visible), and `state.rider_editor.visible()` allocates an index vector beside it — w… |
| `crates/rivercrossing-ui-egui/src/ui/app.rs:1036` | missing-branch-test | `drain_publish`'s three outcomes (`Published` → `OpenPublished` box, `Cancelled` → "Publish cancelled" note, `Err` → note + `RetryPublish` box) and the already-running/spawn-failure paths in `start_pending_publish` have no test; the job is… |
| `crates/rivercrossing-ui-egui/src/ui/native/tests.rs:118` | multi-act-test | `test_accepts_reads_every_button` performs eight independent Acts (seven `Answer` variants plus `Cancel`) with seven assertions in one body; each variant should be its own `#[rstest]` case so a failure names the case (RS-8, Test Requirement… |
| `crates/rivercrossing-ui-egui/src/ui/native/tests.rs:161` | multi-act-test | `test_accepted_task_reads_the_stock_and_publish_buttons` runs seven `accepted_task` calls and nine assertions in one body (it already carries `#[expect(clippy::too_many_lines)]`); encode the pairs as a case table or separate tests (RS-8/RS-… |
| `crates/rivercrossing-ui-egui/src/ui/app/tests.rs:1339` | self-referential-assertion | `test_tick_keeps_the_hourly_deadline_without_a_live_ride` asserts `tick(now) == Some(super::next_hour_instant(now))`, computing the expected value with the same function under test; the assertion cannot detect a wrong next-hour calculation… |
| `crates/rivercrossing-ui-egui/src/ui/views/menu.rs:129` | missing-branch-test | `check_value` maps eight `CheckKind` variants, but only `PublishLapsBoard` (app/tests.rs:760) and `PublishShowTimes` (native_menu/tests.rs:143) are asserted; six arms (`TimeBoard`, `FullField`, `AllCards`, `ShowDnsRiders`, `ShowTotalTimes`,… |
| `crates/rivercrossing-ui-egui/src/ui/views/dialogs.rs:595` | missing-branch-test | The `csv_preview_dlg` Import gate takes one test (`app/tests.rs:2220`) that proves only the enabled case; no test asserts Import is disabled when `model.can_import` is false or when no model exists — the CSV tests assert the warning text, n… |
| `crates/rivercrossing-ui-egui/src/ui/logo/tests.rs:81` | weak-negative-test | `test_decode_refuses_an_oversized_sparse_file` pads a sparse file of zeros to `MAX_BYTES + 1`, so `decode` would still return `None` from the PNG decode failure if the early length guard were deleted; the assertion cannot distinguish the le… |
| `crates/rivercrossing-ui-egui/src/ui/logo.rs:90` | missing-boundary-test | The `MAX_SIDE` limit is never exercised (`1024` accepted / `1025` refused), and every test `write_png` emits RGBA, leaving the RGB expansion arm (line 96) and the `_ => None` colour-type arm (line 103) untested (RS-4). |
| `crates/rivercrossing-ui-egui/src/ui/logo.rs:55` | missing-branch-test | `LogoTextures::texture` is reached only through a nonexistent path (`setup/tests.rs:425` sets `"logo.png"`), so its cache-hit branch (lines 57–61) and its decode-and-cache branch (62–68), plus `Tile::show`'s image branch (149–157), have no… |
| `crates/rivercrossing-ui-egui/Cargo.toml:28` | workspace-layout | Third-party versions bypass `[workspace.dependencies]`: `png = "0.17"` here, `mockall = "=0.15.0"` at :46 and the three `objc2*` pins at :39-:41 declare bare versions in the member, so the workspace has no single place to audit or bump them… |
| `Cargo.toml:106` | tooling-policy | The release profile sets only `strip = true`; `opt-level`, `lto`, `codegen-units`, `panic` and `overflow-checks` are left at Cargo defaults even though the standard requires all six in the root release profile with a recorded measurement (B… |
| `scripts/validate-rust.sh:34` | tooling-policy | The doc gate runs `cargo doc --workspace --no-deps --locked` with no `RUSTDOCFLAGS="-D warnings"` (or `CARGO_BUILD_WARNINGS=deny`), so a broken intra-doc link or missing-doc warning exits 0 and the gate passes; the standard requires the doc… |
| `scripts/validate-rust.sh:76` | tooling-policy | The coverage exclusion adds `crates/rivercrossing-ui-egui/src/ui/automation/channel\.rs`, but `CODINGSTANDARDS-RUST.md` line 83 states the automation module "stays measured — it is not on that list"; the gate and the documented exclusion li… |
| `scripts/validate-rust.sh:21` | tooling-policy | `CODINGSTANDARDS-SHELL.md` line 8 declares a ShellCheck violation build-blocking, yet no gate step (here or anywhere in the script) invokes shellcheck, so a shell regression cannot fail the build (Build System and Tooling; CODINGSTANDARDS-S… |
| `deny.toml:45` | tooling-policy | `unknown-git = "allow"` admits any git source; the standard requires `unknown-git = "deny"` plus an explicit `allow-git` list, which is the whole point of record-once vetting of the `storytold/*` forks (Security and Supply Chain; the standa… |
| `Cargo.lock:5148` | yanked-crate | `pin-project-lite 0.2.18` was yanked on 2026-12-02 (crates.io API; no advisory message); with `deny.toml`'s `yanked = "deny"` the committed lock fails `cargo deny check advisories` today (verified: `error[yanked]` → `advisories FAILED`), so… |
| `.github/workflows/gate.yml:27` | unverified-download | the gitleaks 8.30.1 tarball is fetched over the network and piped straight into `sudo tar -xz -C /usr/local/bin` with no checksum or signature check, so a compromised/moved release asset becomes a root-installed binary on the gate host (Sec… |
| `.github/workflows/installers.yml:114` | unpinned-tool-install | `go install .../nfpm/v2/cmd/nfpm@latest` resolves and compiles whatever HEAD is that day, unverified, in the job that produces the published .deb/.rpm — the release artifacts are built by an unaudited tool (Security and Supply Chain, SOURCE… |
| `.github/workflows/installers.yml:5` | signing-secrets-on-pull-request | the workflow runs on `pull_request` while the `macos` job injects the Developer-ID and notary secrets, so any same-repo PR branch (a stray push, a compromised collaborator clone) can read and exfiltrate the release signing material; fork PR… |
| `.github/workflows/installers.yml:17` | secret-scope-at-job-env | all six `APPLE_*` secrets are declared at job-level `env`, so they are present in the environment of every step — including `actions/checkout` and `actions/upload-artifact` — instead of only the two steps that consume them (Security and Sup… |
| `packaging/package-macos.sh:58` | secret-file-written-before-chmod | the App Store Connect `.p8` is written with the ambient umask (typically 0644) and only then `chmod 600`d on line 59, leaving a world-readable window for the notarization key; create it 0600 (`(umask 077; printf …)` or a pre-created file) b… |
| `Cargo.toml:106` | missing-overflow-checks | `[profile.release]` sets only `strip = true`; the standard requires `overflow-checks` in the root release profile, and the CSV ingest crate (`rivercrossing-csvio`) parses file-supplied lengths/counts, which wrap silently in the shipped buil… |
| `xtask/src/layers.rs:36` | lost-error-source | `.map_err(\|error\| LayersError::InvalidJson(error.to_string()))` collapses the `serde_json::Error` into a `String` and drops the source chain — the exact `map_err(\|e\| format!("{e}"))` collapse the standard prohibits; keep the error as `#… |
| `xtask/src/main.rs:69` | string-bag-error | `format!("cargo metadata failed with {}", output.status)` is used as the error value (`.into()` → `Box<dyn Error>`), i.e. a `String` used as an error type with no matchable variant, and line 37 then re-flattens it with `error.to_string()` (… |
| `scripts/validate-rust.sh:37` | vacuous-layout-check | `cargo nextest list --workspace` runs under `[profile.default]`, whose `default-filter = "none()"` (`.config/nextest.toml:27`) `list` also honours, so the gate's mandated category/layout listing is empty and always passes (RS-15/RS-16, phas… |
| `scripts/validate-rust.sh:76` | coverage-gap | `crates/rivercrossing-ui-egui/src/ui/automation/channel.rs` is added to `COVERAGE_IGNORE_PATTERNS`, but CODINGSTANDARDS-RUST.md:84-86 states the automation production module "stays **measured** — it is not on that list"; the control-channel… |
| `xtask/src/main.rs:25` | missing-branch-test | the argument gate (`if !supported` → `USAGE_ERROR`) and all three `run_layers` failure returns are untested, and `xtask/src/main.rs` sits on the coverage-ignore list (scripts/validate-rust.sh:72), so RS-3 branch coverage never reaches the l… |

### Low

| File:line | Category | Description |
|---|---|---|
| `crates/rivercrossing-standings/src/types.rs:77` | redundant-state | `Placed` carries both `tie_note: Option<String>` and `draw_required: bool`, which encode one fact (`place_runs` sets both from `is_draw`) and are public, so a caller can construct a contradictory row; deriving one from the other removes the… |
| `crates/rivercrossing-hands/src/eval.rs:81` | doc-mismatch | `best5()` is documented as "the five cards that the hand plays", but a partial hand (`best_hand` with fewer than five cards) stores only the cards it was given, so the slice is shorter than five (Build System and Tooling — rustdoc must desc… |
| `crates/rivercrossing-cards/src/card.rs:196` | missing-common-trait | `Card` has a natural textual form (`code()`/`parse()`, plus `From<Card> for String` and `TryFrom<String>`) but implements neither `Display` nor `FromStr`, so callers must reach for the bespoke methods (Naming, SOURCES [10] C-COMMON-TRAITS) |
| `crates/rivercrossing-hands/src/best.rs:218` | redundant-recomputation | `grouped_candidate` rebuilds `count_by_rank` and `group_naturals` (the latter allocating a `Vec` per rank group) for each of the seven `SHAPES` and for each joker count, re-scanning the same pool up to ~35 times per `best_hand` call; both a… |
| `crates/rivercrossing-hands/src/eval.rs:33` | middle-man | `SUITS` (and `RANKS` at line 35) only alias `Suit::ALL`/`Rank::ALL`, adding a pass-through name callers must resolve; import the cards-crate constants directly |
| `crates/rivercrossing-hands/src/eval.rs:116` | middle-man | `rank_from_value` re-implements `Rank::from_u8` as an `Option` adapter over a linear scan of `RANKS`; call `Rank::from_u8(value).ok()` and drop the helper |
| `crates/rivercrossing-standings/src/hand_name.rs:178` | premature-abstraction | `kicker_label` takes both `cls` and a `suffix` that `cls` already determines (`" high"` only for `Flush`), encoding the same choice twice; move the suffix into the Flush arm of `name_by_class` and take only the rank list |
| `crates/rivercrossing-standings/src/hand_name.rs:247` | defensive-overwrap | `word` falls back to `unwrap_or_default()` (an empty word) when a rank value is out of range, silently rendering a malformed name where the sibling label functions return `StandingsError::MalformedHand` |
| `crates/rivercrossing-hands/src/best.rs:228` | defensive-overwrap | `available.get(..entry.naturals_used).unwrap_or(available)` silently takes the whole group when the take is out of range, hiding an assignment/count invariant mismatch instead of indexing directly |
| `crates/rivercrossing-hands/src/best/tests.rs:125` | test-naming | `test_best_hand_uncapped_pool_is_linear_not_exponential` names a complexity property the test never asserts — the body only re-checks correctness on a 30-card pool and re-evaluates `best5`, so the "linear not exponential" claim is untested… |
| `crates/rivercrossing-ride/src/config.rs:302` | magic-number | the deck-count floor is an inline `1` while every sibling bound in the same function is a named `SCREAMING_SNAKE_CASE` const (`MIN_TEAM_SIZE`, `MAX_TEAM_SIZE`, `MAX_JOKERS_PER_DECK`); the standard requires every compile-time value to be a t… |
| `crates/rivercrossing-ride/src/config.rs:356` | missing-input-validation | `if config.lap_km <= 0.0` (and the absence of any finiteness check in `RideConfig::new` at `:296`) lets `NaN` and `±inf` through the validated config — `"NaN".parse::<f64>()` succeeds at `presenters/setup.rs:457`, so a NaN lap length reache… |
| `crates/rivercrossing-ride/src/engine/results.rs:92` | unnecessary-allocation | `snapshot_entry` materialises a complete lap-time `Vec<f64>` via `lap_times()` only to reduce it to the minimum at line 99 and discard it; compute `best_lap` directly from the `laps` slice (Allocation-free hot paths, SOURCES [73]). |
| `crates/rivercrossing-ride/src/engine/corrections.rs:114` | unnecessary-clone | `pending_misses()` clones the whole `Vec<PendingMiss>` on every call although callers only iterate it (the feed rows do so per render); `crossings()`/`events()` already return slices, so this should return `&[PendingMiss]` (Allocation-free… |
| `crates/rivercrossing-ride/src/engine/mod.rs:135` | wrong-data-structure | `dealt` is a `BTreeMap<u64, Card>` but is only ever used for point `get`/`insert`/`remove` (no ordered iteration, unlike `held`/`voided`), so each hand-card lookup and every deal pays an O(log n) tree walk; §12 reserves `BTreeMap` for order… |
| `crates/rivercrossing-ride/src/engine/crossings.rs:406` | unpresized-collection | `credited_cards` collects a `filter_map` into a `Vec` with no `with_capacity(entries.len())`, growing through several reallocations for a size that is already known; the corrections panel calls it per review row (Pre-size collections, SOURC… |
| `crates/rivercrossing-ride/src/engine/corrections.rs:108` | needless-datamodel | `discard_credited` returns `Some((deal_seq, card.clone()))` where the second element is always the caller's own `&Card` argument, so the tuple carries no new information (its doc even claims a "removed card" that is never read from the ledg… |
| `crates/rivercrossing-ride/src/engine/crossings.rs:356` | dead-code | `RideEngine::entry_count` has no caller anywhere in the workspace outside the ride crate's own unit tests and is absent from the design's accessor list, and it only forwards `self.roster.entries().len()`; delete it (the test fixture can rea… |
| `crates/rivercrossing-roster/src/moves.rs:419` | needless-clone | `let Some(plate) = rider.plate.clone()` clones the `Option<String>` only to borrow it twice; `rider.plate.as_deref()` yields the same `Option<&str>` with no allocation (Ownership, Borrowing and Lifetimes, "Borrow before you clone") |
| `crates/rivercrossing-roster/src/roster.rs:987` | magic-number | `seeded_card_codes(seed, 1)` passes a bare `1` for the deck count; the value is a domain quantity and should be a named `SCREAMING_SNAKE_CASE` const so a reader does not have to open the cards crate to learn what the literal means (Language… |
| `crates/rivercrossing-roster/src/names.rs:35` | needless-intermediate-collect | `collapse_fold` builds a `Vec<&str>` via `collect()` and `join(" ")` and then a second `String` via `to_lowercase()`, three allocations per call, on a key function reused for every team in the rider-issue report and every CSV row; a single… |
| `crates/rivercrossing-roster/src/roster.rs:646` | allocation-before-validation | `plates_in_use_owned` clones the whole plate namespace (a `BTreeSet<String>` of every entry and rider plate) before the entry lookup and the `can_edit_structure` lock check, so a refused or locked plate change still pays the full snapshot;… |
| `crates/rivercrossing-roster/src/moves.rs:419` | unnecessary-clone | `require_addable_plate` clones the whole `Option<String>` (`rider.plate.clone()`) although it only needs `&str`; `rider.plate.as_deref()` borrows the caller-owned `Rider` and leaves the later `plates::require_plates_free(self.entries(), …)`… |
| `crates/rivercrossing-rider-issues/src/checks.rs:103` | hot-loop-allocation | `duplicate_name_issues` builds `rider.full_name()` (a heap `String`) for every rider just to test emptiness, then re-derives `rider_name_key` (another 4 allocations) for the same rider, and `missing_name_issues` at `checks.rs:58` repeats th… |
| `crates/rivercrossing-roster/src/moves.rs:431` | duplicated-code | `take_rider` re-opens the mutable entry list and indexes it under its own `#[expect(clippy::indexing_slicing)]` block, and `remove_rider` (moves.rs:335) and `extract_rider_to_solo` (moves.rs:213) repeat the same scaffolding, although `entry… |
| `crates/rivercrossing-roster/src/roster.rs:206` | defensive-overwrap | `usize::try_from(self.max_team_size).unwrap_or(usize::MAX)` turns a conversion failure into a silent ceiling of `usize::MAX`, which would quietly disable every team-size comparison; the constructor already bounds the field to 2..=10, so sto… |
| `crates/rivercrossing-roster/src/moves.rs:168` | defensive-overwrap | `map_or_else(String::new, \|entry\| entry.plate.clone())` substitutes an empty plate for the audit payload when the source entry is looked up a second time; the source is guaranteed live at that point, so capture the recomputed plate in the… |
| `crates/rivercrossing-csvio/src/lib.rs:13` | duplicate-public-path | `pub mod commit` plus the root `pub use commit::commit` (and the same for `error`, `export`, `model`, `preview`) give every item two public paths, while consumers use only the root re-exports; make the five modules private so each item has… |
| `crates/rivercrossing-csvio/src/writer.rs:60` | predictable-temp-file | The atomic-export temp sibling is a deterministic `"<name>.tmp"` written with `std::fs::write` (writer.rs:40), which follows a pre-planted symlink and truncates its target; a unique/`create_new` name would close the symlink-attack window. (… |
| `crates/rivercrossing-csvio/src/wire.rs:113` | unnecessary-clone | `write_records` builds a `Vec<String>` of guarded cells for every record, and `neutralise_formula` returns an owned `String` for every cell even when no formula leader is present; write the record directly when no cell needs guarding (or re… |
| `crates/rivercrossing-csvio/src/preview.rs:1132` | collect-then-loop | `full_name` collects the one or two name parts into a `Vec` only to `.join(" ")`, allocating a `Vec` plus a `String` on every per-rider call; build the result directly into one `String` (Phase 4a §11, SOURCES [73]) |
| `crates/rivercrossing-csvio/src/normalize.rs:31` | middle-man | `display_team_name` is a one-line forwarder to `collapse_whitespace` with the same signature and no added behaviour (as is `canonical_person_name` at line 40 forwarding to the roster crate); call `collapse_whitespace`/`names::canonical_pers… |
| `crates/rivercrossing-csvio/src/format.rs:52` | needless-reimplementation | `count_chars` folds a counter over `chars()` to recompute `text.chars().count()`; use the standard method (and `count_leading_zeros` then reads as the two counts it already is) |
| `crates/rivercrossing-csvio/src/header.rs:17` | needless-datamodel | `NoNameColumn` is a zero-sized error type whose `Display` only replays the `NO_NAME_COLUMN` const that the other caller uses directly and whose value is immediately `to_string()`d; return `Option<HeaderMap>` (or `Result<_, &'static str>`) a… |
| `crates/rivercrossing-store/src/engine_load.rs:485` | needless-clone | `stored.kind.clone()` (and `stored.status.clone()` at line 490) exist only to feed the `map_err` closure; moving the field into the closure compiles (the shared borrow ends at the `from_str` call) and keeps a single owner (Ownership: borrow… |
| `crates/rivercrossing-store/src/backup.rs:249` | magic-number | `prune` compares `extension() == OsStr::new("db")` instead of deriving the extension from `BACKUP_SUFFIX` (`.db`, line 27); a suffix change makes backup rotation silently stop deleting old files (Language Standard: fixed format values are n… |
| `crates/rivercrossing-store/src/store/mod.rs:931` | sentinel-value | `team_size_param` reports `value: i64::MAX` in `StoreError::OutOfRange` because `count` was consumed by `u32::try_from`; if the branch is ever reached, the diagnostic names a fabricated count instead of the real one (sentinel standing in fo… |
| `crates/rivercrossing-store/src/store/mod.rs:34` | misleading-doc | `OPEN_RETRY_ATTEMPTS` is documented as "the number of times an open attempt is retried" and `Store::open` says "retried up to five times", but `should_retry` allows only `attempt + 1 < 5`, i.e. four retries after the initial open — the cons… |
| `crates/rivercrossing-store/src/store/mod.rs:243` | undocumented-aliasing | `config.venue` is bound to two different `NOT NULL` columns (`venue` and `course_name`, line 244) because `RideConfig` carries no course field; nothing in the code explains the alias, so it reads as a copy/paste bug (SIMPLECODE Rule 12: com… |
| `crates/rivercrossing-store/src/store/mod.rs:833` | misleading-doc | `random_63_bit` masks a v4 UUID's low 64 bits to "63 bits", but the UUID variant leaves bit 62 of the low word always zero (variant is `10`), so the draw is 62 random bits and the seed can never reach the top half of the claimed 63-bit rang… |
| `crates/rivercrossing-store/src/settings.rs:131` | missing-zeroize | `wp_password` is a plain `String` inside a `Clone` struct that the UI holds and clones, with no zeroizing wrapper or drop wipe, so the Application Password lingers in heap copies; fixing it needs a new dependency (`zeroize`), hence LOW only… |
| `crates/rivercrossing-store/src/engine_load.rs:233` | collect-then-loop | `replay` materialises the entire audit log — id, action and full payload JSON strings — into a `Vec` before applying it; iterating the `query_map` rows straight into `engine.apply` drops the intermediate allocation and fails fast on a bad r… |
| `crates/rivercrossing-store/src/store/mod.rs:561` | collect-then-loop | `audit_rows` collects every stored row into `Vec<StoredAudit>` and then projects into a second `Vec<AuditRow>`, holding the whole log twice; projecting each row inside the read loop removes the transient duplicate (SOURCES [73]) |
| `crates/rivercrossing-store/src/session.rs:26` | dead-code | `SessionState::as_str` is called by nothing but its own test — no production path persists or logs the session-state spelling; delete it until a caller needs it. |
| `crates/rivercrossing-pdfexport/src/writer.rs:109` | silent-fallback | `u16::try_from(dt.year()).unwrap_or(0)` turns an unrepresentable year into year 0 in the document metadata instead of returning `PdfError`; a lossy conversion of caller-supplied data should fail loudly (SIMPLECODE Rule 15; Types, Integers a… |
| `crates/rivercrossing-htmlexport/src/record.rs:319` | vec-return | `array` returns `Result<&'a Vec<Value>, _>` although every caller only iterates it; return `&'a [Value]` (as `json::as_array` does) so callers are not tied to `Vec` (Getters/iterators, C-CALLER-CONTROL). |
| `crates/rivercrossing-pdfexport/src/layout.rs:642` | wrapper-remeasure-quadratic | `wrap` re-measures the whole accumulated line on each word (`text_width(face, &current, …)` plus two more measurements per iteration), making paragraph wrapping O(words × line length); carry the running width incrementally instead, Allocati… |
| `crates/rivercrossing-wordpress/src/pages.rs:85` | client-constructed-per-call | each public entry point builds a fresh `UreqTransport::new()` (also :106 and discover.rs:36), so one publish's find→parent→publish sequence opens 2–3 separate agents and TLS sessions to the same host instead of reusing one connection pool,… |
| `crates/rivercrossing-htmlexport/src/env.rs:37` | per-render-environment-construction | `environment()` builds a new `Environment` on every call (render.rs:138), so each render recompiles the vendored template from source because minijinja's compile cache dies with the environment; construct it once and reuse, Clients and pool… |
| `crates/rivercrossing-htmlexport/src/record.rs:338` | eager-error-formatting | `text()` eagerly builds the `format!("{context} field '{key}'")` diagnostic and passes it to `text_value` on every successful field read, allocating a throwaway `String` per string field per row; build it only in the error arm, Allocation-f… |
| `crates/rivercrossing-htmlexport/templates/base.html.j2:170` | redundant-second-pass | `payload` is the output of `record::to_json`, which already escapes `<`, `>` and `&` (record.rs:298-300), yet the template pipes it through the `racejson` filter again, allocating and scanning a second full copy of the record on every page… |
| `crates/rivercrossing-pdfexport/src/fonts.rs:57` | dead-code | `units_per_em` (and `glyphs_available` at :81) are public but called only from `fonts/tests.rs`; move both under `#[cfg(test)]` or delete them so the crate ships no unused metric API. |
| `crates/rivercrossing-pdfexport/src/geometry.rs:34` | dead-code | `INLINE_LOGO_IN` and `INLINE_LOGO_GAP_IN` (:37) are unused by the layout — the team-logo image was retired — and only `geometry/tests.rs` asserts their values; delete both constants and their assertions. |
| `crates/rivercrossing-htmlexport/src/format.rs:20` | dead-code | `format_generated` has no production caller; the UI builds its own stamp at `crates/rivercrossing-ui-egui/src/ui/state/exports.rs:730` instead, so either that caller uses this function or the function goes. |
| `crates/rivercrossing-pdfexport/src/layout.rs:872` | discarded-construction | `new_page` builds an empty `Page` inside `mem::replace` only to move the old page out, then builds a second `Page` at :878; construct the new page first (index = `finished.len() + 1`) and `mem::replace` once — `into_pages` repeats the same… |
| `crates/rivercrossing-pdfexport/src/layout.rs:531` | middle-man | `format_km` is a one-line `format!("{lap_km}")` wrapper with a single caller at :1531; inline the argument into the caption `format!` and drop the function. |
| `crates/rivercrossing-htmlexport/src/env.rs:84` | defensive-overwrap | `value.as_str().unwrap_or_default()` (again at :85) turns a `String`-kind value that is somehow not a string into empty rendered text, unlike every other kind which errors; match on `as_str()` and return the same `InvalidOperation` error in… |
| `crates/rivercrossing-htmlexport/src/types.rs:60` | duplicated-lookup | `rank_letter` copies `rivercrossing_cards::Rank::token`'s full thirteen-arm table (and `suit_letter` at :79 re-cases `Suit::letter`), so a token change must be made twice; expose the cards token/suit code and call it instead of maintaining… |
| `crates/rivercrossing-wordpress/src/pages/tests.rs:389` | test-naming | `test_every_request_refuses_a_non_https_base_url` omits the unit segment of `test_<unit>_<scenario>_<expected>`, breaking the per-full-path selection convention (RS-9) |
| `crates/rivercrossing-ui-egui/src/ui/presenters/rider_issues.rs:110` | stringly-typed-enum | `IssueActions.open_editor: Option<&'static str>` holds `"team"`/`"rider"` and the only consumer compares `== Some("team")` (state.rs:1976); the two-variant choice belongs in an enum, and both arms of the constructor return `Some`, so the `O… |
| `crates/rivercrossing-ui-egui/src/ui/presenters/ride_defaults.rs:12` | doc-mismatch | The module doc says the shoe and lap-length defaults "are not duplicated here", but lines 48–60 define `DEFAULT_LAP_KM`, `DEFAULT_DECK_COUNT` and `DEFAULT_JOKERS_PER_DECK` with the same values as `setup.rs`'s `DEFAULT_LAP_KM`/`DEFAULT_DECKS… |
| `crates/rivercrossing-ui-egui/src/ui/logging.rs:142` | world-readable-log | `File::create` opens the launch log with the process umask, while the module log at single_instance.rs:457 sets mode `0o600`; the log records ride names and absolute operator paths, so another local user can read them (Observability, Config… |
| `crates/rivercrossing-ui-egui/src/ui/automation/selector.rs:115` | middle-man | `action_target` only forwards to `super::actions::action_target` and no other module calls it — call `actions::action_target` at selector.rs:96 and delete the wrapper. |
| `crates/rivercrossing-ui-egui/src/ui/presenters/riders.rs:304` | dead-code | `filter_rows` has no production caller (the editor filters through `row_matches`), so it exists only under an `expect(dead_code)` for its own tests — delete it and its unit tests (SIMPLECODE rule 9). |
| `crates/rivercrossing-ui-egui/src/ui/presenters/setup.rs:413` | dead-code | `submit_errors` has no production caller; `validated_config` already supplies the refusal the dialog stores — delete the function and its tests instead of keeping the `expect(dead_code)` API. |
| `crates/rivercrossing-ui-egui/src/ui/presenters/rider_issues.rs:82` | dead-code | `IssueKind::as_str` is read only by its own tests, and no view uses the spelling — delete it with those tests, or have the view render it, rather than leaving an `expect(dead_code)` lookup. |
| `crates/rivercrossing-ui-egui/src/ui/app.rs:1455` | tooling-policy | diagnostics are written straight to the process stderr with `writeln!(std::io::stderr(), …).ok()` (also `native_menu.rs:55`), circumventing the workspace's denied `print_stderr` lint rather than routing through the launch log or an injected… |
| `crates/rivercrossing-ui-egui/src/ui/views/console.rs:917` | duplication | `dock` repaints the panel fill and hairline inline (917-924) although `surface` (935-947) exists for exactly that and `card` already calls it; call `surface(ui, rect)` instead of the copy. |
| `crates/rivercrossing-ui-egui/src/ui/views/console.rs:558` | duplication | `ride_identity` re-derives the state word with the same `map_or_else(NO_RIDE, status_text)` expression that `status_word` (447-456) already computes; call `status_word(state)`. |
| `crates/rivercrossing-ui-egui/src/ui/views/dialogs.rs:1108` | duplication | `stack_decimal_field` is a near-verbatim copy of `stack_whole_field` (1071-1101), differing only in `.step`, `.snap_typed(true)` and the write-back precision; one helper taking the step and decimal count removes the 30-line duplicate body. |
| `crates/rivercrossing-ui-egui/src/ui/views/dialogs.rs:1347` | noise-comment | the identical 160-character suppression reason is pasted onto 34 `too_many_arguments` expectations, yet it claims "the state" on helpers that take no state (`notice` 1349, `value` 1360, `small_button` 710, `check` settings.rs:152, `stat` co… |
| `crates/rivercrossing-ui-egui/src/ui/window/tests.rs:20` | test-naming | Seven tests (`spec_title_is_the_product_name`, `spec_app_id_is_the_binary_name`, `spec_default_size…`, `spec_min_size…`, `spec_carries_the_placement_store`, `spec_without_a_store_argument…`, `native_options_carry…`) omit the `test_<unit>_<s… |
| `rust-toolchain.toml:3` | tooling-policy | `channel = "stable"` leaves the pinned-toolchain rule unmet: contributor builds track whatever stable is current while `rust-version = "1.95"` and CI pin separately, so a new release can change the compiler under the committed lock (Build S… |
| `Cargo.toml:71` | tooling-policy | `[workspace.lints.rust]` omits `unstable_features = "forbid"` from the standard's mandated lint block, so a stray `#![feature(...)]` in a stable crate is not rejected workspace-wide (Build System and Tooling, SOURCES [22]-[23]) |
| `.github/workflows/installers.yml:114` | tooling-policy | The release packagers install `github.com/goreleaser/nfpm/v2/cmd/nfpm@latest`, an unpinned tool in the pipeline that produces the shipped `.deb`/`.rpm`, so an upstream change silently alters release artifacts (Build System and Tooling; repr… |
| `scripts/validate-rust.sh:47` | missing-cargo-audit-step | the gate runs `cargo deny check` only; the standard's required `cargo audit --locked` pass (live-registry yanked check plus `cargo audit bin`) is absent, which is why the yanked lock entry above is only caught by deny's advisory DB (missing… |
| `apps/rivercrossing/src/control_args.rs:25` | secret-in-argv | the usage text offers `--control-token <HEX>` as a first-class form, putting the control-channel bearer token on the command line where `ps` and shell history expose it, even though `--control-token-file` exists for exactly that reason (Sec… |
| `.config/nextest.toml:19` | dead-config | The `integration` and `scaling` profiles (and `ci` at :29, which only restates nextest's `retries`/`fail-fast` defaults) name test categories with no `tests/integration`/`tests/scaling` target and no filter of their own, so they select noth… |
| `apps/rivercrossing/src/control_args.rs:129` | middle-man | `notice_text` exists only to forward to `ControlOptions::token_notice`, and `notice` then calls the wrapper; have `notice` call `options.token_notice(token)` directly and let the unit test assert on that, removing one hop |
| `Cargo.toml:30` | speculative-generality | `craft-mcp-server` is declared in `[workspace.dependencies]` with no crate using it, and the `[workspace.metadata.cargo-machete] ignored` entry at :111 suppresses the tool that would catch it; drop both until the EPIC that adds the MCP serv… |
| `.config/nextest.toml:29` | vacuous-test-profile | `[profile.ci]` sets only `retries`/`fail-fast` (both already the defaults) and inherits `default-filter = "none()"` from `[profile.default]` (line 27), so `cargo nextest run -P ci` / `NEXTEST_PROFILE=ci` selects zero tests and exits green (… |
| `scripts/validate-rust.sh:34` | missing-doctest-audit | the gate runs `cargo doc` but never `cargo test --doc --workspace`, so the RS-21 doctest audit is not enforced; the `doctest = false` entries across the manifests are verified only by review (RS-21). |
| `apps/rivercrossing/tests/functional/main.rs:319` | non-deterministic-test | the control smoke gates its first request on a fixed 2 s `thread::sleep(SETTLE_DELAY)` (and the 250 ms `SURVIVAL_WINDOW` at line 84) instead of polling a readiness condition, so a slow first frame on the golden host makes the authorised Tie… |


## Refuted by the skeptic wave

| Finding | Why it does not hold |
|---|---|
| `crates/rivercrossing-ride/src/status/tests.rs:51` vacuous assertion | The only `Err` site is pinned with its exact variant and message by the test directly above; the cited rule bans lone `is_ok`/`is_some`, not `is_err`. |
| `crates/rivercrossing-csvio/src/wire.rs:139` lost error source | The cause is rendered through `Display`, which the standard explicitly permits instead of `source()`; adding a source would print it twice. |
| `crates/rivercrossing-csvio/src/preview/tests.rs:1649` vacuous assertion | `check_size` returns `Result<(), CsvIoError>`, so `Ok(())` is the only success value; the test discriminates success from refusal, which is its contract. |
| `crates/rivercrossing-store/src/engine_load.rs:316` non-exhaustive match | Every `EventAction` that writes a `RideStatus` is matched explicitly and covered at both layers; the wildcard covers audit-only actions. |
| `crates/rivercrossing-store/src/engine_load.rs:242` lost error source | One typed source cannot hold two different origin types; the collapse is documented, and no caller can branch. |
| `crates/rivercrossing-wordpress/src/http.rs:226` lost error source | The transport type is `pub(crate)` and its `Display` carries the cause; a source would break the enum's `Clone`/`PartialEq` derives. |
| `crates/rivercrossing-htmlexport/src/render.rs:141` lost error source | `minijinja::Error`'s `Display` already carries kind, detail and template line; every caller stringifies immediately. |
| `crates/rivercrossing-pdfexport/src/writer.rs:81` lost error source | The craft-pdf error renders its source through `Display`; the repo's own convention restricts typed wrapping to its domain errors. |

Four more were refuted by the writers who implemented the batch, each with evidence:

| Finding | Why it does not hold |
|---|---|
| `crates/rivercrossing-hands/src/eval.rs:514` search blow-up | Both cited inputs are unreachable: a four-joker hand short-circuits to five-of-a-kind, and three jokers plus one natural is four cards. The reachable worst case is ~25k leaves, and every fill multiset is generated once, so there is no key to memoise. |
| `crates/rivercrossing-store/src/session.rs:26` dead `as_str` | It has a production caller: the `previous-session` automation event reads it (`ui/app.rs`). |
| `crates/rivercrossing-ui-egui/src/ui/presenters/data_source.rs` per-frame roster clone | The premise is not reproducible: `counters` already iterates the borrowed `Roster::entries()` slice. |
| `crates/rivercrossing-ui-egui/src/ui/presenters/audit.rs` row clone | The premise is not reproducible: `filter` already returns borrowed rows; the one copy is into the cells the table widget requires. |

## Patterns Observed

- **Error-type flattening** drew the most false positives: five of eight refuted findings claimed a
  lost source where the standard's own `Display`-or-`source`, never both rule applies.
- **Public error enums** were the largest genuine cluster: ten lacked `#[non_exhaustive]`.
- **Test structure** dominated the volume: 12 multi-act tests, 8 missing-branch cases, 6 missing
  boundary cases, plus vacuous assertions and unconstrained mocks.
- **Per-frame work** in the UI: 5 findings on rebuilding tables/rows every frame and 7 needless
  clones, several on the render path.
- **Tooling drift** between the standard and the gate: 9 `tooling-policy` findings, including a doc
  gate without warnings-as-errors, a coverage exclusion the standard does not allow, and no
  ShellCheck or `cargo audit` step. Fixing them exposed two latent gate failures (24 `doc_markdown`
  and 26 test lints under the pinned 1.95.0, and 12 broken rustdoc links), all fixed here.

## Statistics

| Metric | Value |
|---|---|
| Review units | 45 (9 batches × 5 dimensions) |
| Raw findings | 219 |
| Refuted by skeptics | 8 |
| In scope | 211 |
| Critical / High / Medium / Low | 1 / 3 / 124 / 83 |
| Files in scope | 323 Rust source files + manifests, workflows, scripts and packaging |
| Commits | 17 on `topic/ui-conformance-review3` |
| Diff | 242 files, +6280 / −2629 |

## (Stage 2) Fixes Applied

### User Selection

**All severities.** The owner instructed "Fix 100% of the issues found"; that is the recorded
selection, so the interactive severity gate was not re-asked.

### Fix Results

| Status | Count | Notes |
|---|---|---|
| FIXED | 203 | all 1 critical, all 3 high, 118 of 124 medium, 82 of 83 low |
| NEEDS_REVIEW | 4 | the four cached-view-model performance findings (medium), listed below |
| OUT_OF_SCOPE | 4 | refuted by the implementing writer with evidence (3 medium, 1 low) |

The four `NEEDS_REVIEW` findings are all the same shape: the view rebuilds a `TableData` or a row
set every frame and the reviewer wants a cached model in `AppState`.

| Finding | Why it is not fixed here |
|---|---|
| `ui/presenters/results.rs` standings table | Truncating or caching the rows changes what the table scrolls; it needs a revision-keyed `TableData` owned by `AppState`, which is an architectural change, not a tidy. |
| `ui/presenters/riders.rs` rider rows | Reading `Roster::entries()` instead of the `Ride`'s `RosterView` snapshot risks a different displayed name or order. |
| `ui/presenters/riders.rs` `visible()` row clones | Feeds a scrollable table; the same cache is the fix. |
| `ui/views/console.rs` `feed_rows().first()` vs `crossings().last()` | Not equivalent: the feed merges pending miss rows by timestamp, so the switch would change the "Last: …" text. |

They are per-frame allocation reductions on a working render path. Each is a cache keyed by a state
revision, which is a design change with golden risk; none is a correctness defect.

### Notable fixes beyond the line-item list

- **Critical credential exposure** — `PublishForm` (and `ControlConfig`) now redact the WordPress
  password in `Debug`, `PartialEq` is gone, and the stored password is `Zeroizing`.
- **CSV ingest complexity** — the per-record prefix rescan became a cursor over the reader's byte
  position: a 16 MiB cap case drops from ~2.2e12 to ~1.7e7 byte visits, and a 1 MiB file from
  3.2 s to 0.47 ms in a micro-measure.
- **File permissions** — the settings file and launch log are created owner-only; the notarization
  key is written 0600 rather than chmodded after.
- **TLS redirects** — the WordPress agent sets `https_only(true)`, so a redirect cannot downgrade.
- **The gate itself** — doc warnings, doctests, ShellCheck, `cargo audit` and a real nextest listing
  are now enforced; the automation module is measured again.

## Re-Validation Results

| Step | Status | Details |
|---|---|---|
| `cargo fmt --all -- --check` | pass | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass | zero, after fixing 24 `doc_markdown` and 26 test lints the pinned toolchain surfaced |
| `RUSTDOCFLAGS="-D warnings" cargo doc` | pass | 12 broken intra-doc links fixed |
| `cargo nextest run -P unit` | pass | **5302 tests, 0 skipped** |
| `-P ui` goldens | pass | **31 tests**, re-baselined on the golden host; diff confined to the 903×35 header band plus the About body |
| line coverage | pass | 93.50 % (floor 90) |
| branch coverage | pass | 2192/2356 = 93.04 % (floor 90) |
| `cargo deny check` | pass | advisories, bans, licenses, sources all ok |
| `cargo audit` | pass | no vulnerable or yanked entries; unmaintained zbus-stack warnings only |
| `./scripts/validate-rust.sh` | pass | **GATE PASSED** on the Linux golden host |

## Final Status

**NEEDS ATTENTION** — 203 of 211 findings fixed; 4 refuted with evidence and 4 performance findings
deferred with the reasons recorded above. The gate is green and the goldens are re-baselined, so the
deferred four are a documented follow-up rather than a blocker.
