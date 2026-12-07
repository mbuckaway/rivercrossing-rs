# cargo-mutants — local mutation testing

Local-only harness that runs `cargo-mutants` over the repo's unit-test structure — the
`cargo nextest run -P unit --locked` sweep (`kind(lib) | kind(bin)`). It audits whether the unit
tests would actually catch a seeded bug. **Not wired into CI.**

## Install

```bash
cargo install --locked cargo-mutants --version 27.1.0   # or: cargo binstall cargo-mutants@27.1.0
```

`cargo-nextest` is also required (it is the test tool) and is already part of the dev toolchain.

## Usage

Run from the workspace root, through the wrapper in this directory:

```bash
tools/mutants/mutants.sh check               # verify tools + config; list the mutant universe
tools/mutants/mutants.sh list                # same as check minus the tool checks
tools/mutants/mutants.sh run                 # whole-workspace audit (copy mode; safe)
tools/mutants/mutants.sh run -p rivercrossing-cards    # one crate
tools/mutants/mutants.sh run --full          # cross-crate oracle (--test-workspace=true; slow)
tools/mutants/mutants.sh run --iterate       # resume: skip already caught/unviable mutants
tools/mutants/mutants.sh run --in-place      # fast, but mutates+reverts the working tree
tools/mutants/mutants.sh batch               # every crate, sequentially (fast-first, heavy last)
tools/mutants/mutants.sh batch -p rivercrossing-cards -p rivercrossing-hands
tools/mutants/mutants.sh batch --dry-run     # print the per-crate commands
tools/mutants/mutants.sh batch --force       # rerun crates whose results already exist
```

Any other arguments pass straight through to `cargo-mutants`, e.g. `--jobs=4`,
`--shard 0/2`, `--timeout 60`, `-f <file>`, `--re <regex>`.

## Batch

`batch` runs each crate as its own `cargo mutants -p <crate>` invocation, one crate at a time
(serial), so the machine only does one crate's work at a time. Each crate writes to its own
`target/mutants/<crate>/mutants.out/`, and a crate whose run already produced `outcomes.json` is
skipped — so a long batch is resumable (`--force` reruns it). The default order runs the small
domain crates first and `rivercrossing` / `rivercrossing-ui-egui` last; pass `-p` to run a chosen
subset.

## Scope

The config (`.cargo/mutants.toml`) mutates every non-test `src/**/*.rs` across the workspace
(`crates/*`, `apps/rivercrossing`, `xtask`) **except** the six paths the coverage gate omits
(`scripts/validate-rust.sh` `COVERAGE_IGNORE_PATTERNS`): the binaries' `main`, the eframe shell
`ui/app.rs`, the egui view/widget-id layer (`ui/views/**`, `ui/ids.rs`), and the WordPress network
adapter (`wordpress/src/transport.rs`). Test modules (`src/**/tests.rs`) and `tests/` targets are
skipped by cargo-mutants itself.

## Results

Under `target/mutants/mutants.out/` for a host run, or `target/mutants-lima/mutants.out/`
for a Lima run (both git-ignored):

- `missed.txt` — mutants the unit tests did **not** catch (test gaps to investigate)
- `caught.txt` — mutants the tests caught (good)
- `unviable.txt` — mutants that did not compile (not meaningful; ignore)
- `timeout.txt` — mutants whose test run hit the timeout (slow/hanging)
- `previously_caught.txt` — written only with `--iterate`
- `outcomes.json` + per-mutant logs/diffs

Exit status follows cargo-mutants: `0` = all mutants caught, `2` = missed mutants
(see `missed.txt`), `3` = timeouts. A non-zero exit after a completed run means
findings, not a script failure; `batch`/`next` treat all three as a finished set.

## Runtime

Domain crates (small dependency graphs) are fast in copy mode; `rivercrossing-ui-egui` and
`apps/rivercrossing` pull egui/wgpu/craft and are the heavy ones (a one-time baseline build per
invocation). A whole-workspace run is long — slice it with `-p`, `--shard`, `-f`/`--re`, and resume
with `--iterate`.

## Resource-limited run (Lima)

Run the whole harness inside a Lima VM with **hard** CPU and RAM ceilings, so the host
stays responsive. The VM is **kept after the run by default** (its provisioned toolchain
and warm target are reused next time); pass `--remove` to delete it and its ~40 GiB disk:

```bash
tools/mutants/mutants-lima.sh run -p rivercrossing-cards        # create → run (VM kept)
tools/mutants/mutants-lima.sh run --cpus 6 --memory 12          # hold to 6 cores / 12 GiB
tools/mutants/mutants-lima.sh run --remove -p rivercrossing-cards   # delete the VM afterward
tools/mutants/mutants-lima.sh cache                             # download/verify the image once (no VM)
tools/mutants/mutants-lima.sh cleanup                           # delete a VM kept from a prior run
```

- `--cpus N` (default 4) and `--memory GiB` (default 8) set the guest's hard caps.
- The VM is kept by default, so repeat runs reuse the provisioned toolchain and warm target.
- `--remove` deletes the instance (and its disk) after the run.
- `cleanup` deletes a VM kept from a prior run; use it if a run was hard-killed
  (`kill -9`) and left the disk behind.
- Results land in `target/mutants-lima/` on the host (not inside the VM), so they
  survive VM removal and `--iterate` resume still works.
- The Ubuntu cloud image is downloaded once into the harness's own cache
  (`~/Library/Caches/rivercrossing-mutants/` on macOS,
  `${XDG_CACHE_HOME:-$HOME/.cache}/rivercrossing-mutants` elsewhere, overridable with
  `RIVERCROSSING_MUTANTS_CACHE`), verified against a pinned digest, and reused on later
  runs — it is not re-downloaded. `cache` pre-downloads/verifies it without starting a
  VM. The image is pinned to an immutable dated Ubuntu release so the digest stays
  stable; a corrupt cache is discarded and re-fetched.
- Stop `traillens-ci` first — the two VMs share the host's RAM.
- `--keep` is accepted for compatibility but is now the default.

## `--in-place` recovery

`--in-place` mutates the working tree one file at a time and reverts it; the wrapper refuses a dirty
tree and re-checks after the run. If a run is interrupted hard, check and restore:

```bash
git status && git diff
git checkout -- .
```
