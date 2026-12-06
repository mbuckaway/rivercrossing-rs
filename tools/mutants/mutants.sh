#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# cargo-mutants local harness — mutation testing of the `unit` sweep.
# Run from the workspace root. No `set -e`; check every exit code explicitly
# (CODINGSTANDARDS-SHELL.md). Config lives in .cargo/mutants.toml.

set -uo pipefail

fail() { printf 'MUTANTS FAILED: %s\n' "$1" >&2; exit 1; }

[ -f Cargo.toml ] || fail "run from the workspace root (Cargo.toml not found)"
[ -f .cargo/mutants.toml ] || fail ".cargo/mutants.toml not found — run from the workspace root"

MODE="next"
IN_PLACE=0
FULL=0
ITERATE=0
FORCE=0
DRY_RUN=0
PACKAGES=()
PASSTHROUGH=()

while [ "$#" -gt 0 ]; do
  case "$1" in
    check) MODE=check; shift ;;
    list|--list) MODE=list; shift ;;
    run) MODE=run; shift ;;
    next) MODE="next"; shift ;;
    batch) MODE="batch"; shift ;;
    -p|--package)
      [ "$#" -ge 2 ] || fail "-p requires a package name"
      PACKAGES+=("$2")
      shift 2
      ;;
    --in-place) IN_PLACE=1; shift ;;
    --full) FULL=1; shift ;;
    --iterate) ITERATE=1; shift ;;
    --force) FORCE=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    *)
      PASSTHROUGH+=("$@")
      break
      ;;
  esac
done

if [ "$MODE" = "check" ]; then
  command -v cargo-mutants >/dev/null 2>&1 \
    || fail "cargo-mutants not installed (run: cargo install --locked cargo-mutants)"
  command -v cargo-nextest >/dev/null 2>&1 \
    || fail "cargo-nextest not installed (run: cargo install --locked cargo-nextest)"
  cargo mutants --version || fail "cargo mutants --version"
fi

if [ "$IN_PLACE" -eq 1 ]; then
  [ -z "$(git status --porcelain 2>/dev/null)" ] \
    || fail "--in-place requires a clean working tree (git status --porcelain is non-empty)"
fi

EXTRA=()
[ "$FULL" -eq 1 ] && EXTRA+=("--test-workspace=true")
[ "$ITERATE" -eq 1 ] && EXTRA+=("--iterate")
[ "$IN_PLACE" -eq 1 ] && EXTRA+=("--in-place")

# Ordered sets (one crate's mutants). Default order is fast-first, heavy last.
BATCH_DEFAULT=(xtask rivercrossing-rider-issues rivercrossing-wordpress rivercrossing-standings \
  rivercrossing-htmlexport rivercrossing-cards rivercrossing-store rivercrossing-roster \
  rivercrossing-hands rivercrossing-ride rivercrossing-csvio rivercrossing-pdfexport \
  rivercrossing rivercrossing-ui-egui)

# Print the result counts for a finished set.
summarize() {
  local d="$1/mutants.out"
  local m=0 ca=0 u=0 t=0
  [ -f "$d/missed.txt" ] && m=$(wc -l < "$d/missed.txt" | tr -d ' ')
  [ -f "$d/caught.txt" ] && ca=$(wc -l < "$d/caught.txt" | tr -d ' ')
  [ -f "$d/unviable.txt" ] && u=$(wc -l < "$d/unviable.txt" | tr -d ' ')
  [ -f "$d/timeout.txt" ] && t=$(wc -l < "$d/timeout.txt" | tr -d ' ')
  printf '    missed=%s caught=%s unviable=%s timeout=%s  (%s)\n' "$m" "$ca" "$u" "$t" "$d"
}

# `next` runs exactly one pending set and exits; `batch` runs every pending set.
# A set is "done" only when the harness itself wrote $out/.done after a completed
# run (cargo-mutants exit 0=caught, 2=missed, 3=timeout). An interrupted run
# leaves no marker, so it is retried next time.
if [ "$MODE" = "next" ] || [ "$MODE" = "batch" ]; then
  if [ "${#PACKAGES[@]}" -gt 0 ]; then
    BATCH_CRATES=("${PACKAGES[@]}")
  else
    BATCH_CRATES=("${BATCH_DEFAULT[@]}")
  fi
  ran=0
  failed=0
  for crate in "${BATCH_CRATES[@]}"; do
    out="${MUTANTS_OUTPUT_DIR:-target/mutants}/$crate"
    if [ "$FORCE" -eq 0 ] && [ -f "$out/.done" ]; then
      printf '=== %s: skip (done; --force to rerun) ===\n' "$crate"
      continue
    fi
    if [ "$DRY_RUN" -eq 1 ]; then
      printf 'would run: cargo mutants -p %s -o %s\n' "$crate" "$out"
      ran=1
      if [ "$MODE" = "next" ]; then
        break
      fi
      continue
    fi
    printf '=== %s: start %s ===\n' "$crate" "$(date '+%Y-%m-%d %H:%M:%S')"
    BARGS=(-p "$crate" -o "$out")
    if [ "${#EXTRA[@]}" -gt 0 ]; then
      BARGS+=("${EXTRA[@]}")
    fi
    cargo mutants "${BARGS[@]}" ${PASSTHROUGH[@]+"${PASSTHROUGH[@]}"}
    rc=$?
    ran=1
    case "$rc" in
      0|2|3)
        # A completed run: all caught (0), missed mutants (2), or timeouts (3).
        : > "$out/.done"
        printf '=== %s: done (exit %s) %s ===\n' "$crate" "$rc" "$(date '+%Y-%m-%d %H:%M:%S')"
        summarize "$out"
        ;;
      *)
        printf '=== %s: ERROR (exit %s) %s ===\n' "$crate" "$rc" "$(date '+%Y-%m-%d %H:%M:%S')" >&2
        failed=1
        ;;
    esac
    if [ "$MODE" = "next" ]; then
      break
    fi
  done
  if [ "$MODE" = "next" ] && [ "$ran" -eq 0 ]; then
    printf 'all sets complete (nothing left to run)\n'
  fi
  [ "$failed" -eq 0 ] || fail "the run errored"
  exit 0
fi

ARGS=()
case "$MODE" in
  list|check) ARGS+=("--list") ;;
esac
if [ "${#PACKAGES[@]}" -gt 0 ]; then
  for p in "${PACKAGES[@]}"; do
    ARGS+=("-p" "$p")
  done
else
  ARGS+=("--workspace")
fi
if [ "${#EXTRA[@]}" -gt 0 ]; then
  ARGS+=("${EXTRA[@]}")
fi

cargo mutants "${ARGS[@]}" ${PASSTHROUGH[@]+"${PASSTHROUGH[@]}"}
rc=$?
case "$rc" in
  0|2|3) : ;;  # completed: all caught / missed mutants / timeouts
  *) fail "cargo mutants exited $rc" ;;
esac

if [ "$IN_PLACE" -eq 1 ] && [ -n "$(git status --porcelain 2>/dev/null)" ]; then
  printf 'WARNING: working tree is dirty after --in-place (mutations may not have reverted).\n' >&2
  git diff --stat >&2 || true
  printf 'Recovery: git status; git checkout -- .\n' >&2
fi

exit "$rc"
