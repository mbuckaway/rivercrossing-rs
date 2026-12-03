#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# rivercrossing-rs per-PR validation gate (CODINGSTANDARDS-RUST.md).
# Run from the workspace root. No `set -e` — check every exit code explicitly
# (CODINGSTANDARDS-SHELL.md).

set -uo pipefail

readonly NIGHTLY="nightly-2026-11-05"
readonly OUT="target/gate"

step() { printf '\n== %s ==\n' "$1"; }
fail() { printf 'GATE FAILED: %s (exit %s)\n' "$1" "$2" >&2; exit 1; }

mkdir -p "$OUT" || fail "mkdir target/gate" "$?"

step "fmt"
cargo fmt --all -- --check || fail "fmt" "$?"

step "shellcheck (CODINGSTANDARDS-SHELL.md: any finding fails)"
if ! command -v shellcheck >/dev/null 2>&1; then
  fail "shellcheck not installed (brew install shellcheck / apt-get install shellcheck)" 1
fi
SHELL_FILES=()
for f in scripts/*.sh packaging/*.sh; do
  [[ -e "$f" ]] || continue
  SHELL_FILES+=("$f")
done
while IFS= read -r f; do
  SHELL_FILES+=("$f")
done < <(find tools -type f -name '*.sh' 2>/dev/null)
if [[ ${#SHELL_FILES[@]} -eq 0 ]]; then
  fail "shellcheck: no shell scripts found to check" 1
fi
readonly SHELL_FILES
shellcheck -x "${SHELL_FILES[@]}" || fail "shellcheck" "$?"

step "gitleaks (no committed or working-tree secrets)"
if ! command -v gitleaks >/dev/null 2>&1; then
  fail "gitleaks not installed (brew install gitleaks)" 1
fi
gitleaks git . --no-banner --redact --config .gitleaks.toml || fail "gitleaks git" "$?"
gitleaks dir . --no-banner --redact --config .gitleaks.toml || fail "gitleaks dir" "$?"

step "clippy"
# `-D warnings`, not CARGO_BUILD_WARNINGS: that variable only exists on Cargo >= 1.97,
# so it silently no-ops on the 1.95 MSRV leg below.
cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings || fail "clippy" "$?"

step "doc (rustdoc warnings are errors)"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked || fail "doc" "$?"

step "doctest audit (RS-21)"
cargo test --doc --workspace --locked || fail "doctest" "$?"

step "nextest list (category/layout)"
# `[profile.default]` filters to `none()`, which `list` honours, so a bare list is
# always empty. List under `-P unit` and fail if the enumeration is empty.
cargo nextest list --workspace --locked -P unit > "$OUT/nextest-list.txt" \
  || fail "nextest list" "$?"
LISTED="$(grep -c '[^[:space:]]' "$OUT/nextest-list.txt")"
if [[ "${LISTED:-0}" -eq 0 ]]; then
  fail "nextest list: the unit profile enumerated no tests" 1
fi
printf 'nextest list: %s tests\n' "${LISTED}"

step "msrv + feature-powerset"
cargo hack check --rust-version --workspace --all-targets --locked || fail "msrv" "$?"
# No `--no-dev-deps`: it rewrites each member manifest to drop dev-dependencies, which makes
# the committed lock stale, and `--locked` then refuses the update. The test deps resolve fine
# in this check without that flag.
cargo hack check --feature-powerset --depth 2 --workspace --locked || fail "feature-powerset" "$?"

step "deny + audit + machete"
cargo deny --locked --config deny.toml check || fail "deny" "$?"
# `cargo audit` reads the committed Cargo.lock and never rewrites it; its CLI has no
# `--locked` flag (0.23 rejects it), so name the lockfile explicitly.
if ! command -v cargo-audit >/dev/null 2>&1; then
  fail "cargo-audit not installed (cargo install cargo-audit --locked)" 1
fi
cargo audit --file Cargo.lock || fail "audit" "$?"
cargo machete || fail "machete" "$?"

step "layers"
# Nothing below rivercrossing-ui-egui may depend on egui/eframe/winit/rfd/egui_kittest
# (AGENTS.md, CODINGSTANDARDS-RUST.md). The check reads direct deps only.
cargo xtask layers || fail "layers" "$?"

step "ui (egui_kittest snapshots)"
WGPU_BACKEND=vulkan cargo nextest run -P ui -p rivercrossing-ui-egui --locked || fail "ui" "$?"

step "release check (debug-gated control path inert)"
cargo check -p rivercrossing --release --locked || fail "release check" "$?"

step "unit + coverage (line AND branch, 90/90)"
cargo +"$NIGHTLY" llvm-cov clean --workspace || fail "llvm-cov clean" "$?"
cargo +"$NIGHTLY" llvm-cov nextest --workspace --branch --no-report -P unit --locked || fail "llvm-cov nextest" "$?"
# The egui view layer and thin entry points are excluded, per CODINGSTANDARDS-RUST.md:
# the binaries' main, the shell app (which owns the untestable eframe entry point), the
# xtask entry point, the view/widget-id modules, and the WordPress network adapter
# (its agent policy is unit-tested; only the socket call is unreachable offline).
# The automation module stays measured. Everything else holds 90% line AND 90% branch.
COVERAGE_IGNORE_PATTERNS=(
  'src/main\.rs'
  'xtask/src/main\.rs'
  'crates/rivercrossing-ui-egui/src/ui/app\.rs'
  'crates/rivercrossing-ui-egui/src/ui/views/'
  'crates/rivercrossing-ui-egui/src/ui/ids\.rs'
  'crates/rivercrossing-wordpress/src/transport\.rs'
)
readonly COVERAGE_IGNORE_PATTERNS
COVERAGE_IGNORE="$(IFS='|'; printf '%s' "${COVERAGE_IGNORE_PATTERNS[*]}")"
readonly COVERAGE_IGNORE
cargo +"$NIGHTLY" llvm-cov report --fail-under-lines 90 \
  --ignore-filename-regex "$COVERAGE_IGNORE" \
  || fail "line coverage" "$?"
# cargo-llvm-cov has no --fail-under-branches, so the branch floor is read from the JSON
# totals. Summing every data entry mirrors upstream's own percentage calculation.
cargo +"$NIGHTLY" llvm-cov report --json --summary-only \
  --ignore-filename-regex "$COVERAGE_IGNORE" > "$OUT/coverage.json" \
  || fail "coverage json" "$?"
python3 scripts/branch-coverage.py "$OUT/coverage.json" 90 || fail "branch coverage" "$?"

printf '\nGATE PASSED\n'
