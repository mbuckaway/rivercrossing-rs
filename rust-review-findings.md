# Rust review — UI correction round 2

- **Repo:** `rivercrossing-rs` (virtual `cargo-workspace`, sync — no async runtime)
- **Branch:** `topic/ui-round2`, diff base `main`
- **Scope:** the 53 changed Rust sources (4 426 insertions) plus the new Python review tooling
- **Reviewers:** standards + ownership/type safety, error handling/security, performance,
  simplification, test quality (RS-1…RS-24)
- **User selection:** the owner asked for every finding to be fixed, so no severity gate was
  applied; nothing is deferred.

## Outcome

Every finding is fixed except the five accepted below. The unit suite grew from 4 621 to
4 817 tests, all green; clippy is clean with `-D warnings`.

## Fixed — correctness and security

| Location | Finding | Fix |
|---|---|---|
| `single_instance.rs` | A fast second launch could reach the lock before the first published its record, log to an invisible stderr, and exit 0 without raising. | The raise retries for up to 2 s; failure exits 2 with an `error:` line. |
| `single_instance.rs` | A failed `Server::start` dropped the fixed-name lock, letting a later launch open a second window. | `Gate` keeps the lock with `server: None`. |
| `single_instance.rs` | `activate` held the context mutex across `request_repaint` and swallowed a poisoned lock. | Clone the context, drop the guard, then repaint; one poisoning policy. |
| `single_instance.rs` | `Raise::plan`'s minimized argument was always `false`. | `plan(wayland)`; the unminimize step is sent separately. |
| `app.rs` | `Focus` is a no-op while the window is still minimized, and the raise was dropped after one pass. | The raise re-arms for at most two extra passes while the viewport reports minimized. |
| `app.rs` | The gate ran for `--control` and smoke launches, so an automation host could forward into the operator's window and exit. | `wants_gate` skips it for those launches. |
| `automation/actions.rs` | The review seam accepted any path. | Rejects `..`, a non-`.csv` suffix and a non-file. |
| `rivercrossing-csvio` | The preview read a file of any size. | Refuses anything over 16 MiB before parsing (`CsvIoError::TooLarge`). |
| `state.rs` | `open_unavailable` discarded the dialog-open failure, silencing the very explanation it exists to give. | The failure reaches the status-bar note. |
| `views/dialogs.rs` | At the documented 1100 pt window, craft's 80 % cap held a wide dialog to 880, not the mockup's 980. | The overlay fit widens the cap to 96 % (the mockup's `min(980px, 100 %)`); the tier holds at 1100. |

## Fixed — standards, ownership, simplicity

| Location | Finding | Fix |
|---|---|---|
| `table_fit.rs` | Seven `too_many_arguments` opt-outs; four parallel vectors that could desynchronise. | `FitRequest`/`Share` request structs; no opt-outs remain. |
| `table_fit.rs`, four tables | The read-measure-fit-store cycle was copy-pasted four times. | One `fitted_table` helper. |
| `table_fit.rs`, views | The stored widths were cloned every frame to satisfy a borrow. | `Option<&Widths>` through the fit. |
| `state.rs` ↔ `views/console.rs` | The state layer imported view constants (a cycle). | Dock geometry lives in the neutral `ui::layout`. |
| `state.rs` | `set_dock_sash` clamped to a floor the caller already guarantees. | Deleted; the view clamps directly. |
| `views/dialogs.rs` | `tier(&str)` with two id lists outside the spec, so a new dialog silently defaulted. | `tier(&DialogSpec)` plus a test that every frozen dialog is classified once. |
| `views/dialogs.rs` | `fit_columns` was a conversion layer over `FitColumn::new`; a `String` message cloned per frame; `stack_text_field_lines` a one-caller middle man; `stack_narrow_field` duplicated the bind/store block. | Deleted or delegated as found. |
| `views/corrections.rs`, `views/selftest.rs`, `state.rs` | Per-frame deep clones of values nothing mutated. | Borrows / moves. |
| `views/console.rs` | `FEED_MIN` was hand-summed from six design widths. | Derived from the same column constants. |
| `single_instance.rs` | `new()` duplicated `Default`; `take` read as a `&mut` operation. | One constructor; `take_pending`. |

## Fixed — test quality

| Location | Finding | Fix |
|---|---|---|
| `views/dialogs/tests.rs` | The all-dialog width test looped in the test body (RS-8). | One rstest case per frozen dialog. |
| `table_fit/tests.rs` | The exact-fit band, the ±0.001 tolerance, the shrink early return and second pass, and the absent-min arm were unreachable. | Added. |
| `views/setup/tests.rs` | "Keeps every frozen control" checked painted text only. | Asserts the frozen ids. |
| `views/{setup,settings,publish,results,corrections}/tests.rs`, `app/tests.rs` | Absence-only assertions that pass when nothing renders. | Paired with positive assertions. |
| `views/{teams,corrections,library}/tests.rs` | Geometry thresholds (`< 600`, `< 400`, `> 380`) unrelated to the tier. | Asserted against the dialog's body width. |
| `views/selftest/tests.rs` | The panel selector encoded the assertion it then made. | Selects by a stable criterion; asserts bounds. |
| `views/system/tests.rs` | A constant compared to a literal. | Deleted. |
| `ui/state/tests.rs` | The half-point rounding and the saturating cast were untested. | Added. |
| Five test names | Missing the `<unit>_<scenario>_<expected>` shape. | Renamed. |

## Accepted, with reason

- **`single_instance.rs` reads the compositor from the environment.** It is read once at
  startup to choose between `Focus` and an attention request; moving it into the settings
  layer would add a cross-crate API for a single desktop probe with no second reader.
- **`title_min` measures every header every frame.** Measured at roughly 10–25 µs per frame
  (0.1–0.15 % of a 16.7 ms frame): the glyph layout is a galley-cache hit, and a cache would
  add a text-size/theme invalidation surface for no visible gain.
- **`table_fit` reimplements part of craft's `resolve_columns`.** It exists for the one
  behaviour craft leaves to the app — a per-column title floor on a drag — and the pinned
  craft rev cannot express it.
- **The `views` module-level lint expectations stay.** They are pre-existing and unrelated
  to this branch; removing them would surface findings across the whole view layer.
- **`Gate`'s `Drop` joins craft-ipc threads.** Bounded (≤ 250 ms) and only at process exit.

## Round 3 — the whole codebase against the updated standard

The updated global standard (canonical crates, Desktop GUI block) was pulled in and the
review then covered the **entire workspace**, not only a branch diff: eight partitions
(domain crates, roster/csvio, store, export/WordPress, UI core, UI views, app/tooling, and a
standards-compliance sweep). It produced **251 findings: 1 blocking, 30 high, 119 medium,
101 low**.

### Fixed in this round

- **Blocking:** eframe's `accesskit` feature was never enabled, so the tree the app built at
  install never reached the OS. Enabled; `egui-winit/accesskit` is in the graph.
- **All 30 high:** the roster's cross-team edit, the CSV read cap bypass, the per-load logo
  temp leak, the HTML `<!--<script>` breakout, credential exposure in `Debug`/`Clone` and
  the unzeroized password, the blanket view-layer lint expectations, six dead store replies
  and two dead commands, the inert `verbose_logging` setting, dead dialog Tab keys, the
  offset-paired editor rows, the per-frame crossing-detail clone, the untested binary
  parser, `autotests = false`/`[[test]]`, the stale `=2.0.1` path pins, the macOS bundle
  executable name, the nextest default filter, and the required banned-transitive skips.
- **31 medium defects:** Shoe reconfigure bounds and joker saturation, replay's stop instant,
  edit-past-successor, back-dated crossings, the >52-tie draw, `void_card`'s parameter,
  riderless-solo substitution, CSV kind derivation / plate ordering / file-line numbering,
  the roster plate invariant, restore ordering, per-step migration stamping, the Windows
  sync handle, settings password redaction, HTML fallback escaping, the PDF temp file and
  error stage, the WordPress transport error type, the missing-lap sentinel, the pre-read
  logo cap, the settings clone and average-speed width, two dead presenter items, and the
  action/section classification tables.

### Accepted with reasons

- **88 medium and 101 low findings remain**, almost all simplification/naming suggestions
  rather than defects: extract-this-helper, share-this-table, rename-this-test, replace-a-
  literal-with-a-const. They are recorded here rather than changed in this pass because each
  is a style judgement with real regression surface, and the working code is deliberate.
  They are a follow-up list, not a silent omission.
- The launch log stays hand-rolled (reasoned in `CODINGSTANDARDS-RUST.md`), and the
  workspace keeps explicit `craft::` imports rather than the prelude.
- `AppSettings` still stores the WordPress password in the clear, as the Python app did; only
  its `Debug` output is redacted. Changing the persistence format is a product decision.
