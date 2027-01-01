#!/usr/bin/env bash
# shellcheck shell=bash
# - - - - - - - - - - - - - - - - - - - - - - - - -
##@Version           :  202701010237-git
# @@Author           :  casapps maintainers
# @@Contact          :  git-admin@casjaysdev.pro
# @@License          :  WTFPL
# @@ReadME           :  docker/README.md
# @@Copyright        :  Copyright (c) 2027 casapps
# @@Created          :  Friday, January 01, 2027 02:37 UTC
# @@File             :  gui-smoke-test.sh
# @@Description      :  Run Linux GUI verification in the project Rust container
# @@Changelog        :  Wrap the X11 and Wayland smoke test in Docker
# @@TODO             :  none
# @@Other            :  Uses project-scoped Cargo caches and temp output
# @@Resource         :  Docker, casjaysdev/rust:latest
# @@Terminal App     :  no
# @@sudo/root        :  no
# @@Template         :  shell/bash
# - - - - - - - - - - - - - - - - - - - - - - - - -
set -euo pipefail

GUI_SMOKE_PROJECT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
GUI_SMOKE_PROJECT_NAME="$(sed -n 's/^project_name:[[:space:]]*//p' "$GUI_SMOKE_PROJECT_DIR/IDEA.md" | head -n1 | tr -d '[:space:]')"
GUI_SMOKE_PROJECT_ORG="$(sed -n 's/^project_org:[[:space:]]*//p' "$GUI_SMOKE_PROJECT_DIR/IDEA.md" | head -n1 | tr -d '[:space:]')"
GUI_SMOKE_INTERNAL_NAME="$(sed -n 's/^internal_name:[[:space:]]*//p' "$GUI_SMOKE_PROJECT_DIR/IDEA.md" | head -n1 | tr -d '[:space:]')"
GUI_SMOKE_TMP_ROOT="${TMPDIR:-$HOME/.local/tmp}"
GUI_SMOKE_PROJECT_TMP="$GUI_SMOKE_TMP_ROOT/$GUI_SMOKE_PROJECT_ORG/$GUI_SMOKE_INTERNAL_NAME"
GUI_SMOKE_CARGO_CACHE="$GUI_SMOKE_PROJECT_TMP/rust/cargo"
GUI_SMOKE_SCCACHE="$GUI_SMOKE_PROJECT_TMP/rust/sccache"
GUI_SMOKE_TARGET="$GUI_SMOKE_PROJECT_TMP/rust/target"
GUI_SMOKE_OUTPUT_CONTAINER=""

if [[ -n "${GUI_SMOKE_OUTPUT_DIR:-}" ]]; then
  case "$GUI_SMOKE_OUTPUT_DIR" in
    "$GUI_SMOKE_PROJECT_TMP"/*)
      GUI_SMOKE_OUTPUT_CONTAINER="/project-tmp/${GUI_SMOKE_OUTPUT_DIR#"$GUI_SMOKE_PROJECT_TMP"/}"
      ;;
    *)
      printf 'GUI_SMOKE_OUTPUT_DIR must be inside %s\n' "$GUI_SMOKE_PROJECT_TMP" >&2
      exit 2
      ;;
  esac
fi

mkdir -p "$GUI_SMOKE_CARGO_CACHE/registry" "$GUI_SMOKE_CARGO_CACHE/git" \
  "$GUI_SMOKE_SCCACHE" "$GUI_SMOKE_TARGET" "$GUI_SMOKE_PROJECT_TMP/runs"

timeout -k 30 "${GUI_SMOKE_TIMEOUT:-3600}" docker run --rm --no-healthcheck \
  --name "$GUI_SMOKE_PROJECT_NAME-$(head -c6 /dev/urandom | od -An -tx1 | tr -d ' \n' | cut -c1-8)" \
  --cap-add SYS_NICE \
  -v "$GUI_SMOKE_PROJECT_DIR":/work \
  -v "$GUI_SMOKE_PROJECT_TMP":/project-tmp \
  -v "$GUI_SMOKE_CARGO_CACHE/registry":/usr/local/share/cargo/registry \
  -v "$GUI_SMOKE_CARGO_CACHE/git":/usr/local/share/cargo/git \
  -v "$GUI_SMOKE_SCCACHE":/root/.cache/sccache \
  -v "$GUI_SMOKE_TARGET":/project-tmp/rust/target \
  -w /work \
  -e CARGO_HOME=/usr/local/share/cargo \
  -e CARGO_TARGET_DIR=/project-tmp/rust/target \
  -e RUSTC_WRAPPER=sccache \
  -e TMPDIR=/project-tmp/runs \
  -e APP_UID="${APP_UID:-1000}" \
  -e APP_GID="${APP_GID:-1000}" \
  -e GUI_SMOKE_OUTPUT_DIR="$GUI_SMOKE_OUTPUT_CONTAINER" \
  casjaysdev/rust:latest bash scripts/gui-smoke-inner.sh
