# Review memory — rivercrossing-rs

Rules carried forward from the full-workspace `rust-review` run of 2026-12-03. Each is a defect the
review actually found more than once, so a reviewer should treat a breach as a finding.

- ALWAYS mark a public error enum `#[non_exhaustive]`. Ten enums lacked it; adding a variant was a
  breaking change for every caller that matched exhaustively.
- ALWAYS write one act per test; split a multi-act body into `#[rstest]` cases. Twelve tests asserted
  several unrelated things, so a failure named the wrong cause.
- ALWAYS give each `expect_*` an exact `.with(..)` matcher and `.times(n)`. Four mock expectations
  accepted any argument, so an argument regression passed the suite.
- ALWAYS give a documented refusal path a negative test that drives it through the real caller. The
  CSV export's `CsvIoError::Standings` refusal had only a `Display` test, so dropping its `?` would
  not have failed anything.
- ALWAYS build per-frame derived rows when their data changes, never on every repaint. Seven views
  rebuilt tables and row vectors each frame; the caches are keyed on the event count, the roster
  epoch, the model lifecycle and the search text.
