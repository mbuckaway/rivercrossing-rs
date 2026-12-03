# Changelog

All notable changes to RiverCrossing are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versioning follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The version is single-sourced from `[workspace.package] version` in the root
`Cargo.toml`; a release bumps it on a `release/v<X.Y.Z>` branch together with a
new `## [<version>]` section here.

## [Unreleased]

### Added

- **Full-codebase review closure** — the updated `rust-review` run over all 14 members; every
  finding is fixed or recorded with its reason in `rust-review-findings.md`.

### Changed

- **Console clock read-out** — drawn as the mockup's `.readout`: the mono face at 22 pt instead of
  the 14 pt title role. All 31 UI goldens re-baselined on the golden host.
- **Domain types** — `Entry.key` is the `EntryId` type, the crossing result is a typed
  Accepted/Refused enum, and the public error enums are `#[non_exhaustive]`.
- **Release build** — the release profile sets optimisation, thin LTO, one codegen unit, overflow
  checks and unwinding alongside `strip`; the toolchain is pinned to the workspace MSRV; unknown
  git sources are denied with the five storytold entries allowed.
- **Gate** — the doc stage fails on warnings, and the gate now runs the doctest audit, shellcheck,
  `cargo audit`, and a nextest listing that actually enumerates the suite. The gitleaks download is
  checksum-verified. The automation module is measured again (line 95.96 %, branch 92.65 %).
- **CI** — the macOS signing secrets exist only on a version tag and only in the steps that use
  them; the Linux packager is pinned; the release workflows install the tools the gate now needs.

### Fixed

- **Credential handling** — the publish form no longer prints the WordPress password through
  derived `Debug`; the settings file and the launch log are created owner-only; the stored password
  is zeroized; the notarization key is written 0600.
- **CSV ingest** — the reader no longer rescans the payload per record (a 16 MiB cap case dropped
  from ~2.2e12 to ~1.7e7 byte visits), and records own their row instead of copying every cell.
- **WordPress transport** — redirects cannot downgrade to plaintext, and a page may omit its parent.
- **Windows packaging** — the MSI and portable zip carry `RiverCrossing.exe`, with a Start-menu
  shortcut and the ARP icon (merged in #31).
- **About box** — the link label names the site it opens.

## [2.0.1] - 2026-11-28

### Added

- **ArtCraft UI redesign** — the console, dialogs, settings and standings now match the
  ArtCraft mockups (widget rail, header stat row, combined appearance picker, Best 5
  column, publish-form grid, seven-row shortcut table) with light/dark support.
- **Custom controls** — a hand-painted small button (`.btn.small`) and an ISO
  `YYYY-MM-DD` date field replace the two craft-libs gaps.
- **Visual review harness** — recipes and screenshots for every screen, plus a
  delete-ride end-to-end check.

### Fixed

- **Deleting a stopped ride** — a ride that was started then stopped now deletes from
  the library; only a live running ride is protected.
- **Export and publish outcomes** — every export shows an Open notice, and the publish
  Open/Retry actions work when the native host is absent.
- **Packaged card assets** — team-logo bitmaps resolve beside the binary in each install
  layout.

## [2.0.0] - 2026-11-26

### Added

- **The Rust/egui port of RiverCrossing** — the full desktop app: ride setup and
  the keyboard-first console, the roster and teams editors, CSV import/export,
  standings and results, the audit trail, and the rider simulator.
- **Exports** — self-contained HTML results and podium pages, deterministic PDF
  reports and posters, the standings CSV, and WordPress publishing.
- **Persistence** — an SQLite store (WAL, migrations, hourly backups) so a crash
  costs at most the keystroke in flight.
- **Platform installers** — macOS arm64 DMG, Windows x64 + arm64 WiX v5 MSI and
  portable zip, and Linux amd64 `.deb` + `.rpm`, with a `SHA256SUMS.txt`.
- **CI** — a GitHub Actions gate (fmt, clippy, docs, tests, coverage, snapshots)
  and a tag-driven installer/release workflow that publishes the versioned
  installers with this changelog as the release notes.

### Notes

- Dev builds are unsigned: macOS signing/notarization and the Windows installer
  signature are deferred to a later release epic.
