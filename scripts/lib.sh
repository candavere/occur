# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# shellcheck shell=sh
# Sourced by the scripts in scripts/ (ADR-0020). When vendor/ exists, cargo
# runs offline against it through the opt-in config; otherwise it uses
# crates.io as a fresh clone does.
if [ -d vendor ]; then
  OFFLINE="--config .cargo/config.vendored.toml --offline"
else
  OFFLINE=""
fi
export OFFLINE
