#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Read the workspace version from Cargo.toml -- the single source of truth.
# Sourced by the packaging scripts and the installers workflow.
# shellcheck disable=SC2034  # consumed by the sourcing script
RC_VERSION="$(grep -m1 '^version = ' "${ROOT:-.}/Cargo.toml" | sed 's/^version = "\(.*\)"/\1/')"
