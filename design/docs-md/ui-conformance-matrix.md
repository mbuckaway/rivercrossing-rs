# UI conformance matrix — ArtCraft redesign

Status of every screen against `design/mockups/index.html`. **Captured** means a screenshot exists in
`design/screenshots/review/`; **reviewed** means it was compared with the mockup and any delta is
recorded here. A screen with no capture is not yet verified — this file must not claim otherwise.

Regenerate with `python3 tools/ui-review/capture.py --all` (see `tools/ui-review/README.md`).

## Console

| State | Capture | Verdict |
|---|---|---|
| No ride | `console-no-ride` | Reviewed. Bar removed; rail 7 entries; header badge, logo tile and six aligned stat columns with em-dash values. |
| DRAFT | `console-draft` | Reviewed. One badge, populated stats, empty feed copy. |
| STOPPED (simulated) | `console-finished` | Reviewed. Header grid and feed verified; feed Name/Team now take the slack instead of clipping to `FIRST…`. |
| RUNNING, populated | — | Pending. Reachable by resuming a stopped simulated ride. |
| FINISHED / REOPENED | — | Pending. |

## Dialogs captured

| Screen | Capture | Verdict |
|---|---|---|
| Settings | `settings` | Reviewed. Horizontal rows, Theme picker first, Contrast│Density, Text size, OK, half-row speed field. |
| Ride Setup | `ride-setup` | Reviewed. 3-column Format grid, Cards group, lock notice, ISO date, tie-break pills, logo row. |
| Ride Library | `ride-library` | Reviewed. Status badge column widened so `FINISHED` fits. |
| Standings (populated) | `standings-full` | Reviewed. Columns Place·Plate·Entry·Laps·Hand·Draw·Total; Solo pane data. |
| Standings (no ride) | `standings-no-ride` | Captured; empty-state copy present, not yet compared. |
| Audit Trail | `audit` | Captured; rows present after a simulated ride, not yet compared. |
| Edit / Add Crossing | `edit-crossing` | Captured, not yet compared. |
| Deal Bonus Card | `manual-deal` | Captured, not yet compared. |
| Mark DNF | `dnf` | Captured, not yet compared. |
| Set Start Time | `set-start` | Captured, not yet compared. |
| Simulating… | `sim-running` | Captured, not yet compared. |
| Rider Editor | `rider-editor` | Reviewed. Two-pane split, Sex column, search fills the heading row, DRAFT delete notice, Close. |
| Rider Simulator | `simulation` | Captured, not yet compared. |
| About | `about` | Captured, not yet compared. |
| Evaluator Self-Test | `self-test` | Captured, not yet compared. |
| Keyboard Shortcuts | `shortcuts` | Captured; registry-driven, 7 rows (see delta). |
| Rider Issues | `rider-issues` | Captured; populated after a simulated mixed ride. |
| Add / Edit Rider | `add-rider` | Captured; two-pane split, Sex column, DRAFT delete notice. |
| Add / Edit Team | `add-team` | Captured. |
| Teams Editor | `team-editor` | Captured. |
| Publish to WordPress | `publish-wordpress` | Captured; two-column grid, mockup captions. |
| Ride Is Running | `exit-running` | Captured; Quit — keep ride running. |

## Dialogs not yet captured

`csv_preview` (needs an OS file picker), `crossing_detail` (needs a feed-row click), `crossing_number`
(plate prompt), `void_card_confirm` (from crossing detail), `delete_ride` (library row selection),
`resume` (launch-time prior session), `start_blocked` (start gate), `publish_running` (publish job).

These are all golden-covered by `-P ui`; the mockup comparison needs a selector or launch state the
control channel cannot reach (a file picker, a feed/library row, a prior running ride, a publish
job). They are recorded here as **golden-covered, not mockup-compared**.

## Recipes

Every recipe begins with a reset prefix (`mi_stop_ride` → `mi_finish_ride` → `mi_clear_ride`, each
answered with `try_dialog_confirm`) so a persisted active ride cannot leak between runs. The
ride-dependent recipes then create a ride, run the simulator with 40 riders / 6 teams / 2 laps
(`Generate Riders` then `GO`), and resume it where a correction dialog needs a live ride.

## Known deltas carried forward

- **Date picker** — craft's `DatePicker` can only render a locale short date, so Ride Setup uses an
  ISO text field and loses the calendar popover (accepted craft-libs API gap).
- **Button size** — `Button` has no `.small` step, so `Browse…` is a default-height secondary button
  (accepted craft-libs API gap).
- **Shortcut modifier** — the goldens are generated on Linux, so the Shortcuts dialog golden renders
  `Ctrl+`; the macOS app renders `⌘`. The mockup is the macOS spelling. Accepted platform drift.

## Closed this pass

- **Shortcuts** — the dialog now lists the mockup's seven rows (registry shortcuts + a small non-menu
  table) with a platform-aware modifier.
- **Standings Best 5** — both panes gained the `Best 5` card column; the dead `best_lap` model field
  was removed.
- **Logo chip** — the setup preview renders at 64×64 and the chip reads `name · 64×64`.

## Mockup gaps authored

- `s-console-finished` — a populated FINISHED console section (badge, Reopen Ride, final readout).
- Ride Setup `s-setup` — the organizer-logo row gained a 64×64 preview tile beside the chip.

## Still pending

- Console RUNNING-populated and FINISHED/REOPENED captures (need a resumed/truly-finished ride).
- Light/dark capture sweep (the capture tool does not yet set the theme; `ui.dialog.set` cannot set
  the appearance field).
