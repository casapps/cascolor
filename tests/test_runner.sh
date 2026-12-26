#!/bin/sh
# shellcheck shell=sh
# - - - - - - - - - - - - - - - - - - - - - - - - -
##@Version           :  YYYYMMDDHHMM-git
# @@Author           :  casapps
# @@Contact          :  GitHub repository issues
# @@License          :  WTFPL
# @@ReadME           :  README.md
# @@Copyright        :  Copyright: (c) 2026 casapps
# @@Created          :  Thursday, December 24, 2026 19:09 EST
# @@File             :  test_runner.sh
# @@Description      :  Run the project's Docker-based test and quality gate
# @@Changelog        :  Delegate checks to the supported Makefile target
# @@TODO             :  None
# @@Other            :  None
# @@Resource         :  None
# @@Terminal App     :  no
# @@sudo/root        :  no
# @@Template         :  shell/sh
# - - - - - - - - - - - - - - - - - - - - - - - - -
# shellcheck disable=SC1001,SC1003,SC2001,SC2003,SC2016,SC2031,SC2090,SC2115,SC2120,SC2155,SC2199,SC2229,SC2317,SC2329
# - - - - - - - - - - - - - - - - - - - - - - - - -
set -eu

APPNAME="${0##*/}"
VERSION="YYYYMMDDHHMM-git"
RUN_USER="${USER:-$(id -un)}"
SET_UID="$(id -u)"
SCRIPT_SRC_DIR="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)"

if [ "${1:-}" = "--version" ]; then
  printf '%s %s\n' "$APPNAME" "$VERSION"
  exit 0
fi

if ! command -v make >/dev/null 2>&1; then
  printf '%s: make is required\n' "$APPNAME" >&2
  exit 69
fi

printf '%s: running the test gate as %s (uid %s)\n' "$APPNAME" "$RUN_USER" "$SET_UID" >&2
PROJECT_DIR="$(CDPATH='' cd -- "$SCRIPT_SRC_DIR/.." && pwd -P)"
exec make -C "$PROJECT_DIR" test
