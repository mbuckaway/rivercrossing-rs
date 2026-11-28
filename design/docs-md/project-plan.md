# RiverCrossing-rs — Project Plan

The Rust project plan. It supersedes the Python nine-EPIC plan; it is derived from the Rust
architecture (`architecture.md`) and the actual Python code's module structure (`CODE_STRUCTURE.md`),
with acceptance criteria traced to the R-ids in `requirements.md` (the Python R-01…R-86 plus the
Rust-added R-87…R-92). The Python plan is a reference for *scope*, not a template.

## Method

- **TDD, always.** Each EPIC is executed by the `tdd-rust-writer` agent, test-first (RS-14), one crate
  at a time, **sequentially** (concurrent whole-crate test compiles collide). EPIC-10 is the documented
  owner-split exception (docs/main, `tdd-rust-writer` for `.rs`, `shell-code-writer` for scripts); its
  `.rs` work is still TDD.
- **Order** is the crate dependency order (leaf-first): `cards` → `hands` → `ride` → `roster` →
  `standings` → `rider-issues` → `store` → `csvio` → `htmlexport` → `pdfexport` → `wordpress` → `ui-egui`.
- **Gates** per EPIC: `scripts/validate-rust.sh` green; ≥90% line and ≥90% branch on the delivered
  crate(s); the crate's public API matches `CODE_STRUCTURE.md`.
- **EPIC-1 (empty egui shell) is the de-risk gate** — it proves the egui/craft-libs toolchain before
  any domain code lands.
- **EPIC-10 (UI automation harness) is a prerequisite for the UI EPIC** — it lands the test contract
  (semantic harness, snapshots, live control channel, scenario schema) before any screen is built.
- **EPIC-14 (CLI + MCP) is new** — beyond the Python app's feature set, added only after 100% parity.
- **EPIC-15 (ArtCraft UI redesign)** executes the approved design in `ui-contract.md`,
  `visual-style.md`, `control-mapping.md`, `screen-specs.md` and `design/mockups/`; it preserves the
  Action registry, the frozen ids and the automation/test contract.

## EPICs

### EPIC-0 — Repository & documentation (this phase)
- **Scope:** GitHub repo, Cargo workspace scaffold, coding standards, `AGENTS.md`, `CODE_STRUCTURE.md`,
  `architecture.md`, this plan, and the EPIC prompts.
- **Acceptance:** every file in `CODE_STRUCTURE.md`/this plan exists; `cargo metadata` parses the
  workspace; the traillens-agents header-policy prerequisite is pushed.
- **R-ids:** none (infrastructure). Sets up the enforcement of R-70/R-75.

### EPIC-1 — Empty egui shell (de-risk)
- **Crates:** `rivercrossing-ui-egui` + `apps/rivercrossing`.
- **Scope:** an `impl eframe::App` opening an empty, titled, resizable window via the `craft` facade;
  lock the craft-libs rev + egui/winit `[patch.crates-io]` forks; an open/quit smoke test.
- **Acceptance:** `cargo run --release -p rivercrossing` opens a window on macOS; smoke + `cargo
  fmt --check` + `cargo check` pass; the pin rev is recorded in `AGENTS.md`.
- **R-ids:** R-01 (runs), R-05 (the UI framework that replaces XRC).

### EPIC-2 — Cards (`rivercrossing-cards`)
- **Scope:** `Suit`/`Rank`/`Card`, seeded CPython-compatible Fisher-Yates `Shoe`,
  deal/restitute/reshuffle/close/reopen/replay, `JokersMode`, `CardsError`, `draw_key`,
  `high_card_draw`, `seeded_card_codes`.
- **Acceptance:** deterministic deal reproducible from the seed; the reshuffle advances to
  `seed + (cycle - 1)` with the stored seed unchanged; the oracle-generated golden fixture
  (`crates/rivercrossing-cards/tests/fixtures/shoe-golden.json`) and the raw RNG vectors pass.
  No card-deal CSV vector set exists — `design/fixtures/vectors/` holds the hands fixtures only.
- **R-ids:** R-40 (seeded shoe), R-13 (shoe config data shape), R-14 (high-card draw).

### EPIC-3 — Hands (`rivercrossing-hands`)
- **Scope:** `HandClass`, `EvaluatedHand`, `eval5`, wild/joker layer, five-of-a-kind,
  `best_hand` (best-5-of-N, cap), `compare` total order, `self_test`.
- **Acceptance:** six self-test checks pass (7,462-rank sweep + joker vectors + five-of-a-kind +
  total-order sweep + joker-count bound); whole-field 180×12 timing advisory.
- **R-ids:** R-41, R-42, R-43, R-44, R-45.

### EPIC-4 — Ride engine (`rivercrossing-ride`)
- **Scope:** `RideStatus`/`RideConfig`/`RideEngine`, `Event`/`Crossing`/`CrossingResult`/
  `HeldCrossing`/`PendingMiss`, `CardCheck`, `estimate_cards_needed`; **declares `trait RosterView`**;
  corrections (add/edit/void/reassign/deal_manual/void_card/DNF/move/reopen).
- **Acceptance:** the four-state machine (DRAFT/RUNNING/FINISHED/REOPENED) and corrections match the
  Python oracle; `RosterView` breaks the ride↔roster cycle.
- **R-ids:** R-10..R-18 (config/editing), R-30, R-33, R-34, R-35, R-36 (console state), R-14 (tie-breaks).

### EPIC-5 — Roster (`rivercrossing-roster`)
- **Scope:** `EntryType`/`EntryStatus`, `Rider`/`Entry`/`Roster`/`AuditEvent`, re-exported ride enums,
  `can_*` lock matrix, name keys, plate dispatch, moves, retirement, team logos, restore seams;
  **implements `RosterView`**.
- **Acceptance:** plate dispatch + lock matrix + retired-entry semantics match the Python oracle; the
  whole-number plate domain, `next_team_logo_card` (strictly after), `random_team_card`, the start gate and
  `load_entries`/`load_retired_entries` match the oracle tests; roster ≥90/90 line and branch.
- **R-ids:** R-11, R-12, R-15, R-16, R-17, R-20, R-22, R-23, R-25.

### EPIC-6 — Standings + rider issues
- **Crates:** `rivercrossing-standings`, `rivercrossing-rider-issues`.
- **Scope:** ride's `TieBreak` (re-exported), `ZeroLapMode`, `EntryResult`/`Placed`, `rank`/`rank_by_kind`,
  the two leaderboards, `hand_name`, the spelling conversion and constants; `IssueKind`, `RiderIssue`
  and `rider_issues(roster)`. Ranking consumes ride's `SnapshotEntry` through `EntryResult::from` and
  produces its own rows — ride must not depend on standings.
- **Acceptance:** ranking, the `ZeroLapMode` DNS/HIDE/RANK partition, the mixed-ride split, the
  laps-then-time leaderboards and every golden hand name match the oracle; the seven rider-issue kinds
  match the oracle's messages and order. Both crates ≥90/90 line and branch.
- **R-ids:** R-60, R-65 (ranking/split clause), R-78.

### EPIC-7 — Store / persistence (`rivercrossing-store`)
- **Scope:** schema + migrations (v1→v2→v3), `Store` facade + session state, backup (hourly, rotate 20).
- **Acceptance:** WAL commit-per-crossing, full-table-rebuild migrations, partial unique index,
  `wal_checkpoint(TRUNCATE)` before backup; resume/backup/restore match the oracle.
- **R-ids:** R-50, R-51, R-52, R-54, R-55, R-10, R-18.

### EPIC-8 — CSV (`rivercrossing-csvio`)
- **Scope:** header-mapped roster CSV preview/commit/export + the §15 standings export; the two
  explicit import options (map unknown sex, convert teams of one) and the atomic writers. Shipped
  after EPIC-9; it has no dependency on the exporters.
- **Acceptance:** the R-24 header resolution, conflicts/warnings and plate assignment match the
  oracle; team-of-one is a DRAFT warning and a later conflict; both opt-ins behave on both plate
  models; `export` appends the finished columns and the standings CSV is
  `place,plate,entry,type,sex,laps,hand,draw[,total_time]`; both writers are atomic.
- **R-ids:** R-21, R-24, R-65 (standings-CSV clause), R-78.

### EPIC-9 — Exports (`rivercrossing-htmlexport` + `rivercrossing-pdfexport`)
- **Scope:** results payload model; HTML (minijinja + vendored Tailwind CSS + woff2 fonts);
  PDF (craft-pdf/krilla + embedded TTFs); podium poster + WordPress fragments.
- **Acceptance:** HTML byte-identical to the committed production goldens; `race-data` JSON
  round-trips; PDF deterministic (same input ⇒ same bytes) with section-keyed content parity; times
  opt-in.
- **R-ids:** R-61, R-62, R-63, R-65 (HTML/PDF clause), R-86.

### EPIC-10 — UI automation & Python-parity harness
- **Crates:** none new — no new crate, binary or cargo feature; the harness lives in
  `rivercrossing-ui-egui` (`src/ui/automation/` + `tests/ui/`) and runs against the existing app binary.
- **Scope:** the test contract the UI EPIC builds against, landed before any screen exists: an
  in-process semantic harness over craft's `ui-testing` `Fixture` (Action id first, AccessKit role +
  accessible name second); offscreen `egui_kittest` PNG snapshots under a `ui` nextest profile; an
  opt-in, token-authenticated, loopback-only JSON control channel through craft's `automation`
  feature; the one shared scenario/observation schema the Python oracle will speak. Python parity
  runs at EPIC-12 exit, when screens exist.
- **Acceptance:** `scripts/validate-rust.sh` green (`unit` + `ui` profiles); the live app answers
  `ui.accessTree`, `ui.command probe_echo`, `ui.screenshot` and `ui.resize`, and
  `ui.command probe_quit` exits 0; one shell golden exists; the parity schema round-trips in Rust and
  matches the Python-side schema. R-87/R-90/R-91 are partial here and complete at EPIC-12. See
  `automation.md` and `test-plan.md`.
- **R-ids:** R-87, R-88, R-89, R-90, R-91, R-92 (Rust-added).

EPIC-10 is a prerequisite for EPIC-12 (egui UI + Action registry): every screen is built against the
harness it lands.

### EPIC-11 — WordPress (`rivercrossing-wordpress`)
- **Scope:** single-site REST client (`BasicAuth`/`discover`/`publish_page`).
- **Acceptance:** discover/publish match the oracle; credential handling decided — **parity
  (plaintext settings JSON)**, persisted by the settings layer in EPIC-12; the crate itself holds
  credentials in memory only.
- **R-ids:** R-86.

### EPIC-12 — egui UI + Action registry (`rivercrossing-ui-egui`)
- **Scope:** reproduce the Python *screens and behaviour* (30 windows) from `ui-contract.md`; the
  `Action`/command registry (§15 menu map + §15b frozen ids, 52 unique actions); presenters' decision
  logic; console, riders/teams editors, results, audit, settings, dialogs; sound (rodio). The wx visual
  layer (`design/screenshots/`, the XRC canvas prose) is retired; the ArtCraft look is defined by
  `visual-style.md` and the approved mockups in `design/mockups/`. **EPIC-15 executes the redesign.**
- **Delivery — five PRs:** **12a** foundation (`gui-windows.md`, settings in `rivercrossing-store`,
  registry + ids-drift, `DialogStack`, app state + `StoreWorker`, ride setup + `main_frame` console,
  sound, NDJSON logging, theme/appearance, automation completion); **12b** riders/teams editors, add
  dialogs, rider issues, CSV; **12c** ride library, launch/resume/exit/quit, set start, corrections,
  audit, self-test, settings/about/shortcuts, native-dialog mapping, session/backups; **12d**
  results/standings, exports + previews, WordPress publish (R-86), simulator; **12e** close-out.
- **Delivered:** PRs #20 (12a), #21 (12b), #22 (12c), #23 (12d) and the close-out branch (12e). All
  30 windows render with one golden each, the 52-action registry drives menus and buttons, and the
  gate holds at Tier A unit + Tier A-snapshot + the two Tier B smokes. 12e adds the R-73 route×state
  sweep (52 actions × six ride states), the R-76 per-dialog Esc/Enter/focus/opener assertions, the
  window→`DialogSpec` drift check and 13 more goldens. The sweep exposed a command-id collision: the
  riders CSV row shared the standings export command; it now has `ExportRosterCsv`, and the reviewed
  machine block in `gui-windows.md` was corrected.
- **Tier C parity is not yet run:** `tools/parity/` holds the schema, scenarios and the Python
  driver stub, but the run needs the Mac operator and the Python 3.14 / wxPython 4.3.1 oracle
  checkout, so `docs/parity/SKIP.md` stays until it is green. The Mac visual pass, the real native
  pickers/boxes and audio remain operator steps.
- **Acceptance per PR:** unit + snapshot goldens + `xtask layers` + coverage green; **Tier B smokes
  under Xvfb on the Linux host**; operator visual pass on the Mac; at 12e the R-73 route×state
  matrix, the per-dialog R-76 assertions, the Tier C parity report and every screen golden.
- **Environment:** the headless Linux box runs every gate, golden and Tier B smoke (Xvfb + lavapipe);
  audio, native dialogs, visual acceptance and Tier C are Mac-only steps.
- **R-ids:** R-02, R-03, R-04, R-05, R-21, R-24, R-30..R-38, R-51, R-65, R-73, R-76, R-79, R-81,
  R-82, R-83, R-84, R-85; also completes the EPIC-10 partials R-87/R-90/R-91 (full screen/golden
  coverage and the parity report).

### EPIC-13 — Installers & release
- **Scope:** macOS **ARM64-only** DMG (`hdiutil`, `aarch64-apple-darwin`; no Intel) → Windows x64+arm64 MSI (WiX v5) + portable zip → Linux x86_64
  `.deb` + `.rpm` (`nfpm`); `SHA256SUMS.txt`; signing/notarization in a release EPIC.
- **Acceptance:** each installer builds and smoke-installs; release assets + checksums produced.
- **R-ids:** R-01, R-75.
- **Delivered:** `topic/epic-13-installers` — `packaging/` scripts, the card-asset resolver fix, and
  the GitHub Actions `gate.yml` + `installers.yml` workflows.

### EPIC-14 — CLI + MCP (parity complete)
- **Scope:** expose the `Action` registry via `apps/rivercrossing-cli` (hand-rolled subcommands, no
  `clap`), a JSON control channel, and an MCP server built on the shared **`craft-mcp-server`** crate
  (craft-libs; JSON-RPC 2.0 over stdio).
- **Acceptance:** CLI + MCP execute the same commands as the GUI.
- **R-ids:** none (new Rust feature, beyond the Python app).

### EPIC-15 — ArtCraft UI redesign

- **Crates:** `rivercrossing-ui-egui` only; the backend/domain crates and the store contract are
  unchanged.
- **Scope:** execute the approved design (`ui-contract.md`, `visual-style.md`, `control-mapping.md`,
  `screen-specs.md`, `design/mockups/`):
  - Fix the activation/repaint contract — `state.act`/`apply` must request a repaint when it queues
    deferred work, and `DispatchError` must surface (the "nothing works" defect).
  - Native macOS menu bar (`craft::menu::mac`); in-window bar on Windows/Linux; quit via File→Quit / ⌘Q.
  - macOS close hides/minimizes (app keeps running, Dock restores); quit only via the menu.
  - The `RootEnv` ArtCraft theming hook (mode System/Light/Dark + contrast/density/text size/theme).
  - The docked-shell view layer per the mapping/specs; flattened gauges.
  - Parity gaps: implement `new_ride_btn`, render `go_btn` as a real button, single-source the console
    labels.
- **Method:** TDD via `tdd-rust-writer`, sequential; functional fixes first (red→green), then the shell
  and screens. Frozen ids/labels/roles preserved; goldens re-baselined on the Linux golden host.
- **Acceptance:** `./scripts/validate-rust.sh` green; both Tier B smokes; all 30 goldens re-baselined;
  the activation fix proven by a red→green test; macOS menu/close verified by a real-window run;
  drift/spec tests green; coverage ≥90/90 on the enforced crates.
- **R-ids:** R-02..R-05, R-30..R-38, R-73, R-76, R-81..R-85, R-87..R-92 (unchanged behaviour); no new
  R-id.

## R-id coverage

Every Python R-id (R-01…R-86, minus the retired R-53/R-80) is traced to at least one EPIC above;
R-86 is the last Python id and R-87…R-92 are the Rust-added requirements (EPIC-10, UI automation &
parity). R-64 (REOPENED corrections) lands in EPIC-12/15, R-71 (coverage) is enforced by the gate, and
R-74 is amended by R-92. R-70 (TDD) and R-72 (card vectors) are cross-cutting method requirements enforced across all
code EPICs.
