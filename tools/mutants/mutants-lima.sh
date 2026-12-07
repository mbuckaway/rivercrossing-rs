#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Run tools/mutants/mutants.sh inside a Lima VM with hard CPU/RAM caps.
# The VM is kept after the run by default; pass --remove to delete it (and its
# ~40 GiB disk) on exit. Use `cleanup` to delete a VM kept from a prior run.
#
# The Ubuntu cloud image is downloaded once into a cache owned by this script
# (not Lima's own cache) and reused on later runs; the digest is verified.
#
# Usage: mutants-lima.sh [--cpus N] [--memory G] [--remove] [cache] [cleanup] [args...]
#
#   --cpus N     guest CPUs (default 4)
#   --memory G   guest RAM in GiB (default 8)
#   --remove     delete the instance (and its disk) after the run
#   cache        download/verify the cached image and exit (no VM)
#   cleanup      delete the instance and exit
#
# Every other argument is forwarded to tools/mutants/mutants.sh.
# No `set -e`; every exit code is checked explicitly (CODINGSTANDARDS-SHELL.md).

set -uo pipefail

# Keep the host from idle-sleeping while a run is in progress (macOS only).
# Re-exec under `caffeinate -i`; the guard prevents the re-exec from recursing.
if [ "$(uname -s)" = "Darwin" ] && [ -z "${MUTANTS_LIMA_CAFFEINATED:-}" ] && command -v caffeinate >/dev/null 2>&1; then
  export MUTANTS_LIMA_CAFFEINATED=1
  exec caffeinate -i "$0" "$@"
fi

INSTANCE="rivercrossing-mutants"
SCRIPT_DIR="$(dirname "${BASH_SOURCE[0]}")"
LIMA_YAML="${SCRIPT_DIR}/lima.yaml"
# The repo root (works from `main` or a linked worktree): the VM mounts it at
# the same path so the guest runs this checkout's own harness files.
REPO="$(cd "${SCRIPT_DIR}/../.." && pwd -P)"

# Pinned base image — keep in sync with tools/mutants/lima.yaml.
IMAGE_NAME="ubuntu-26.04-server-cloudimg-arm64.img"
IMAGE_URL="https://cloud-images.ubuntu.com/releases/26.04/release-20261129/ubuntu-26.04-server-cloudimg-arm64.img"
IMAGE_SHA256="acb311a9343b123eab094ffd2bc21ba29dea96a39d40f24f0aff3feef1492a89"
if [ -n "${RIVERCROSSING_MUTANTS_CACHE:-}" ]; then
  CACHE_DIR="$RIVERCROSSING_MUTANTS_CACHE"
elif [ "$(uname -s)" = "Darwin" ]; then
  CACHE_DIR="$HOME/Library/Caches/rivercrossing-mutants"
else
  CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/rivercrossing-mutants"
fi
IMAGE_PATH="${CACHE_DIR}/${IMAGE_NAME}"

CPUS=4
MEMORY=8
REMOVE=0
CPUS_GIVEN=0
MEMORY_GIVEN=0
FORWARD=()

fail() { printf 'MUTANTS-LIMA FAILED: %s\n' "$1" >&2; exit 1; }

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

# Download the pinned image into our cache once, or reuse it if the digest
# matches. Digests are always verified, so a corrupt/partial cache is discarded.
ensure_image() {
  mkdir -p "$CACHE_DIR" || fail "cannot create cache dir: ${CACHE_DIR}"
  if [ -f "$IMAGE_PATH" ]; then
    if [ "$(sha256_of "$IMAGE_PATH")" = "$IMAGE_SHA256" ]; then
      printf 'image cache hit: %s\n' "$IMAGE_PATH"
      return 0
    fi
    printf 'cached image digest mismatch; discarding %s\n' "$IMAGE_PATH" >&2
    rm -f "$IMAGE_PATH" || fail "cannot remove stale image: ${IMAGE_PATH}"
  fi
  printf 'downloading image once into %s\n' "$IMAGE_PATH"
  curl -fL --progress-bar -o "${IMAGE_PATH}.part" "$IMAGE_URL" \
    || { rm -f "${IMAGE_PATH}.part"; fail "image download failed"; }
  if [ "$(sha256_of "${IMAGE_PATH}.part")" != "$IMAGE_SHA256" ]; then
    rm -f "${IMAGE_PATH}.part"
    fail "downloaded image digest does not match ${IMAGE_SHA256}"
  fi
  mv "${IMAGE_PATH}.part" "$IMAGE_PATH" || fail "cannot finalize cached image"
  printf 'image cached: %s\n' "$IMAGE_PATH"
}

# Non-empty output means the instance exists. `limactl list --quiet` exits
# non-zero when the instance is absent, so its exit code is deliberately ignored.
instance_exists() {
  local out
  out="$(limactl list --quiet "$INSTANCE" 2>/dev/null)"
  [ -n "$out" ]
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --cpus)
      [ "$#" -ge 2 ] || fail "--cpus requires a value"
      CPUS="$2"
      CPUS_GIVEN=1
      shift 2
      ;;
    --memory)
      [ "$#" -ge 2 ] || fail "--memory requires a value"
      MEMORY="$2"
      MEMORY_GIVEN=1
      shift 2
      ;;
    --keep)
      # Keeping the VM is now the default; accepted for compatibility.
      shift
      ;;
    --remove)
      REMOVE=1
      shift
      ;;
    *)
      FORWARD+=("$1")
      shift
      ;;
  esac
done

command -v limactl >/dev/null 2>&1 || fail "limactl not found on PATH"

# Pre-download/verify the image into our cache without creating a VM.
if [ "${#FORWARD[@]}" -gt 0 ] && [ "${FORWARD[0]}" = "cache" ]; then
  ensure_image
  du -h "$IMAGE_PATH"
  exit 0
fi

# Manual reclamation after a hard kill: `mutants-lima.sh cleanup`.
if [ "${#FORWARD[@]}" -gt 0 ] && [ "${FORWARD[0]}" = "cleanup" ]; then
  if instance_exists; then
    limactl delete --force "$INSTANCE" || fail "could not delete ${INSTANCE}"
    printf 'deleted %s\n' "$INSTANCE"
  else
    printf 'nothing to clean\n'
  fi
  exit 0
fi

# Refuse --in-place before starting anything: mutating the working tree cannot
# work when the build happens in the guest.
if [ "${#FORWARD[@]}" -gt 0 ]; then
  for arg in "${FORWARD[@]}"; do
    if [ "$arg" = "--in-place" ]; then
      fail "--in-place is not supported inside the Lima VM"
    fi
  done
fi

# Fetch (or reuse) the cached image before touching the VM.
ensure_image

# Keep the VM by default; --remove deletes the instance (and its disk) on exit.
if [ "$REMOVE" -eq 1 ]; then
  trap 'limactl delete --force rivercrossing-mutants' EXIT
fi

if ! instance_exists; then
  [ -f "$LIMA_YAML" ] || fail "lima.yaml not found: ${LIMA_YAML}"
  limactl start --name "$INSTANCE" --cpus "$CPUS" --memory "$MEMORY" \
    --timeout 45m \
    --mount-only "${REPO}:w" \
    --set ".images[0].location = \"${IMAGE_PATH}\"" \
    --tty=false "$LIMA_YAML" \
    || fail "limactl start failed"
else
  STATUS="$(limactl list --format '{{.Status}}' "$INSTANCE" 2>/dev/null)"
  case "$STATUS" in
    Running)
      if [ "$CPUS_GIVEN" -eq 1 ] || [ "$MEMORY_GIVEN" -eq 1 ]; then
        printf 'note: --cpus/--memory cannot be changed on a running instance; they apply at next start\n'
      fi
      ;;
    Stopped)
      limactl start "$INSTANCE" --cpus "$CPUS" --memory "$MEMORY" \
        --timeout 45m \
        --mount-only "${REPO}:w" \
        --set ".images[0].location = \"${IMAGE_PATH}\"" \
        || fail "limactl start failed"
      ;;
    *)
      fail "unexpected instance status: ${STATUS:-unknown}"
      ;;
  esac
fi

# SC2016 is intentional: this single-quoted script is expanded by the guest
# shell, not the host shell.
# shellcheck disable=SC2016
limactl shell "$INSTANCE" -- /bin/bash -lc 'set -euo pipefail
repo=$1; shift
cd "$repo"
. "${HOME}/.cargo/env"
export CARGO_TARGET_DIR=/home/mark.guest/rivercrossing-target MUTANTS_OUTPUT_DIR=target/mutants-lima CARGO_MUTANTS_OUTPUT=target/mutants-lima WGPU_BACKEND=vulkan
mkdir -p "$MUTANTS_OUTPUT_DIR"
exec tools/mutants/mutants.sh "$@"' _ "$REPO" ${FORWARD[@]+"${FORWARD[@]}"}
rc=$?
exit "$rc"
