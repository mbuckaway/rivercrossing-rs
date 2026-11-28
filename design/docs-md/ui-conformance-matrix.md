# UI conformance matrix — ArtCraft redesign

Status of every screen against `design/mockups/index.html`. **Captured** means a screenshot exists in
`design/screenshots/review/`; **reviewed** means it was compared with the mockup and any delta is
recorded here. A screen with no capture is not yet verified — this file must not claim otherwise.

Regenerate with `python3 tools/ui-review/capture.py --all` (see `tools/ui-review/README.md`). The tool
runs the debug build against a fresh temporary config dir, so captures are deterministic.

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

`csv_preview` (the OS picker is proven by a real-window run — see below; the import itself needs a
picked file), `resume` (launch-time prior session), `start_blocked` (start gate), `publish_running`
(publish job). These are golden-covered by `-P ui`; the capture needs a launch state the control
channel cannot reach.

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
- Light/dark capture sweep (the capture tool does not set the theme; `ui.dialog.set` cannot set the
  appearance field).
