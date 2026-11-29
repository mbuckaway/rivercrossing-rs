# UI conformance matrix — ArtCraft redesign

Status of every screen against `design/mockups/index.html`. **Captured** means a screenshot exists in
`design/screenshots/review/`; **reviewed** means it was compared with the mockup and any delta is
recorded here. A screen with no capture is not yet verified — this file must not claim otherwise.

Regenerate with `python3 tools/ui-review/capture.py --all` (see `tools/ui-review/README.md`). The tool
runs each recipe's debug build in its own process against its own temporary config dir, so captures
are deterministic and no recipe's ride leaks into the next. Add `--theme light --theme dark` for the
appearance sweep; captures land in `<out>/<theme>/`.

## Console

| State | Capture | Verdict |
|---|---|---|
| No ride | `console-no-ride` | Reviewed. Bar removed; rail 7 entries; header badge, logo tile and six aligned stat columns with em-dash values. |
| DRAFT | `console-draft` | Reviewed. One badge, populated stats, empty feed copy. |
| STOPPED (simulated) | `console-finished` | Reviewed. Header grid and feed verified; feed Name/Team now take the slack instead of clipping to `FIRST…`. |
| RUNNING, populated | `console-running` | Captured. Live RUNNING badge, populated feed and status bar. |
| FINISHED | `console-finished-live` | Captured. FINISHED badge after `mi_finish_ride`. |
| REOPENED | `console-reopened` | Captured. REOPENED badge after `mi_reopen_ride`. |

## Dialogs captured

| Screen | Capture | Verdict |
|---|---|---|
| Settings | `settings` | Reviewed. Horizontal rows, Theme picker first, Contrast│Density, Text size, OK, half-row speed field. |
| Ride Setup | `ride-setup` | Reviewed. 3-column Format grid, Cards group, lock notice, ISO date, tie-break pills, logo row. |
| Ride Library | `ride-library` | Reviewed. Status badge column widened so `FINISHED` fits. |
| Standings (populated) | `standings-full` | Reviewed. Columns Place·Plate·Entry·Laps·Hand·Draw·Total; Solo pane data. |
| Standings (no ride) | `standings-no-ride` | Captured; empty-state copy present. |
| Audit Trail | `audit` | Captured; rows present after a simulated ride. |
| Edit / Add Crossing | `edit-crossing` | Captured. |
| Deal Bonus Card | `manual-deal` | Captured. |
| Mark DNF | `dnf` | Captured. |
| Set Start Time | `set-start` | Captured; now the ISO date field (custom control). |
| Simulating… | `sim-running` | Captured. |
| Rider Editor | `rider-editor` | Reviewed. Two-pane split, Sex column, search fills the heading row, DRAFT delete notice, Close. |
| Rider Simulator | `simulation` | Captured. |
| About | `about` | Captured. |
| Evaluator Self-Test | `self-test` | Captured. |
| Keyboard Shortcuts | `shortcuts` | Captured; registry-driven, 7 rows (see delta). |
| Rider Issues | `rider-issues` | Captured; populated after a simulated mixed ride. |
| Add / Edit Rider | `add-rider` | Captured; two-pane split, Sex column, DRAFT delete notice. |
| Add / Edit Team | `add-team` | Captured. |
| Teams Editor | `team-editor` | Captured. |
| Publish to WordPress | `publish-wordpress` | Captured; two-column grid, mockup captions. |
| Ride Is Running | `exit-running` | Captured; Quit — keep ride running. |
| Crossing Detail | `crossing-detail` | Captured; nine read-only values + Edit Plate / Edit Time… / Void Card… / Delete… / OK. |
| Plate | `crossing-number` | Captured; the plate prompt from Crossing Detail. |
| Void Card | `void-card` | Captured. |
| Crossing Deleted | `crossing-delete` | Captured; the native delete confirmation. |
| Delete Ride | `delete-ride` | Verified end to end: create → start → stop → delete; the library shows **No rides** and the ride row is gone. |

## Delete-ride verification

The recipe creates a uniquely named ride, runs the simulator, starts and stops it, opens the library,
selects the row, clicks Delete, types the ride name into `confirm_name_input`, confirms, and asserts
the `ListItem` is gone from the access tree. Two defects blocked this and were fixed:

1. `library_delete_ready` blocked every `RideStatus::Running` row, but a stopped ride persists as
   `running`; it now blocks only the actively-running open ride.
2. `Store::delete_ride` refused `running`; it now takes `allow_running`, which the UI sets from the
   ride phase, so a stopped ride can be deleted while a live one still cannot.

## Dialogs not yet captured

None. The four dialogs that had no reachable launch state — `csv_preview`, `resume`,
`start_blocked`, `publish_running` — now open through the debug-only `ui.review` seam
(see **Round 2 dialog review** below), so every dialog has a light-mode capture.

## Recipes

Each recipe begins by cancelling any leftover dialog and a reset prefix (`mi_stop_ride` →
`mi_finish_ride` → `mi_clear_ride`, each answered with `try_dialog_confirm`). The ride-dependent
recipes create a uniquely named ride, run the simulator (40 riders / 6 teams / 2 laps unless noted),
and select a feed row via `click_first` filtered to time labels.

## Known deltas carried forward

- **Shortcut modifier** — the goldens are generated on Linux, so the Shortcuts dialog golden renders
  `Ctrl+`; the macOS app renders `⌘`. The mockup is the macOS spelling. Accepted platform drift.

## Closed this pass

- **Custom controls** — a hand-painted `small_button` (22 pt caption pill, primary/secondary/danger,
  hover/pressed/disabled) replaces the stock `Button` for `.btn.small`; an `iso_date_field`
  (`YYYY-MM-DD` placeholder + the existing validator) replaces craft's locale `DatePicker` in Ride
  Setup and Set Start. Both craft-libs API gaps are closed without forking craft.
- **Delete-ride** — stopped rides are now deletable (UI gate + store `allow_running`).
- **Shortcuts / Standings Best 5 / Logo chip** — closed in the previous pass.

## Still pending

- `csv_preview` real-window picker proof — the picker code path is verified (`mi_import_csv` →
  `choose_csv` → native `FileDialog::open`), but a real-window capture is blocked on this host: the
  shell has no Screen Recording/Automation permission, and the bare debug binary cannot be activated
  (no `.app` bundle, so no foreground menu). Capture it from the `.app` built in Phase 3.
- ~~Capture tool does not set the theme~~ — closed for light mode: `capture.py --theme light` seeds
  the run's own settings file. Dark mode is out of scope for this review pass, by request.

## Round 2 dialog review

The second review pass takes a snapshot of every dialog **before** any layout change and
again **after** it, in light mode, and records the measured width and empty bands. Dark mode
is out of scope for this review: the app keeps its light/dark setting, but the visual
comparison is made against the light mockups only. A dialog is only marked PASS when its row
holds both captures and the numbers below meet the rule.

Method:

```bash
cargo build -p rivercrossing --locked
python3 tools/ui-review/capture.py --all --theme light \
    --out design/screenshots/review/round2/before
#   … after the fixes …
python3 tools/ui-review/capture.py --all --theme light \
    --out design/screenshots/review/round2/after
```

Each recipe runs in its own process and its own temporary home, so no ride leaks between
screens. `csv-preview`, `resume`, `start-blocked` and `publish-running` open through the
debug-only `ui.review` seam because the control channel has no other path to them.

Tiers come from each mockup section's class (`design/mockups/chrome.css:137-140`):

| Tier | Width | Dialogs |
|---|---|---|
| narrow | 440 pt | `start_blocked_dlg`, `exit_running_dlg`, `delete_ride_dlg`, `resume_dlg`, `set_start_dlg`, `about_dlg`, `manual_deal_dlg`, `dnf_confirm_dlg`, `void_card_confirm_dlg`, `crossing_number_dlg`, `publish_running_dlg`, `sim_running_dlg` |
| default | 760 pt | `add_rider_dlg`, `add_team_dlg`, `edit_crossing_dlg`, `shortcuts_dlg`, `settings_dlg`, `selftest_dlg`, `crossing_detail_dlg`, `publish_wordpress_dlg`, `simulation_dlg` |
| wide | 980 pt | `ride_setup_dlg`, `rider_editor_dlg`, `csv_preview_dlg`, `team_editor_dlg`, `rider_issues_dlg`, `results_dlg`, `ride_library_dlg`, `audit_dlg` |

PASS rule, measured from the AccessKit rects in the Tier A `Fixture` harness (theme-independent):

1. rendered width equals the tier within 4 pt at 100 % text size;
2. the tallest empty band inside the body is no more than `space.pad.regular + 2 pt`;
3. every row's trailing gap after its last control is within the same bound;
4. every frozen control id the mockup shows is present.

| Screen | Dialog id | Tier | Capture | Width | Verdict |
|---|---|---|---|---|---|
| Ride Setup | `ride_setup_dlg` | 980 | pending | pending | pending |
| Rider Editor | `rider_editor_dlg` | 980 | pending | pending | pending |
| Import Riders | `csv_preview_dlg` | 980 | pending | pending | pending |
| Teams Editor | `team_editor_dlg` | 980 | pending | pending | pending |
| Rider Issues | `rider_issues_dlg` | 980 | pending | pending | pending |
| Standings | `results_dlg` | 980 | pending | pending | pending |
| Ride Library | `ride_library_dlg` | 980 | pending | pending | pending |
| Audit Trail | `audit_dlg` | 980 | pending | pending | pending |
| Add/Edit Rider | `add_rider_dlg` | 760 | pending | pending | pending |
| Add/Edit Team | `add_team_dlg` | 760 | pending | pending | pending |
| Edit Crossing | `edit_crossing_dlg` | 760 | pending | pending | pending |
| Keyboard Shortcuts | `shortcuts_dlg` | 760 | pending | pending | pending |
| Settings | `settings_dlg` | 760 | pending | pending | pending |
| Evaluator Self-Test | `selftest_dlg` | 760 | pending | pending | pending |
| Crossing Detail | `crossing_detail_dlg` | 760 | pending | pending | pending |
| Publish to WordPress | `publish_wordpress_dlg` | 760 | pending | pending | pending |
| Rider Simulator | `simulation_dlg` | 760 | pending | pending | pending |
| Cannot Start Ride | `start_blocked_dlg` | 440 | pending | pending | pending |
| Ride Is Running | `exit_running_dlg` | 440 | pending | pending | pending |
| Delete Ride | `delete_ride_dlg` | 440 | pending | pending | pending |
| Resume Ride | `resume_dlg` | 440 | pending | pending | pending |
| Set Start Time | `set_start_dlg` | 440 | pending | pending | pending |
| About | `about_dlg` | 440 | pending | pending | pending |
| Deal Bonus Card | `manual_deal_dlg` | 440 | pending | pending | pending |
| Mark DNF | `dnf_confirm_dlg` | 440 | pending | pending | pending |
| Void Card | `void_card_confirm_dlg` | 440 | pending | pending | pending |
| Plate | `crossing_number_dlg` | 440 | pending | pending | pending |
| Publishing to WordPress | `publish_running_dlg` | 440 | pending | pending | pending |
| Simulating… | `sim_running_dlg` | 440 | pending | pending | pending |
