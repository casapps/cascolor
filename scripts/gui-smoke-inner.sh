#!/usr/bin/env bash
# shellcheck shell=bash
# - - - - - - - - - - - - - - - - - - - - - - - - -
##@Version           :  202701010205-git
# @@Author           :  casapps maintainers
# @@Contact          :  git-admin@casjaysdev.pro
# @@License          :  WTFPL
# @@ReadME           :  README.md (Testing)
# @@Copyright        :  Copyright (c) 2027 casapps
# @@Created          :  Friday, January 01, 2027 02:05 UTC
# @@File             :  gui-smoke-test.sh
# @@Description      :  Verify the Linux GUI on virtual X11 and Wayland displays
# @@Changelog        :  Add automated X11 and Wayland GUI verification
# @@TODO             :  none
# @@Other            :  Runs inside casjaysdev/rust:latest
# @@Resource         :  Xvfb, Sway, xdotool, ImageMagick, grim
# @@Terminal App     :  no
# @@sudo/root        :  yes
# @@Template         :  shell/bash
# - - - - - - - - - - - - - - - - - - - - - - - - -
# shellcheck disable=SC1001,SC1003,SC2001,SC2003,SC2016,SC2031,SC2090,SC2115,SC2120,SC2155,SC2199,SC2229,SC2317,SC2329
# - - - - - - - - - - - - - - - - - - - - - - - - -
VERSION="202701010205-git"
export VERSION

set -euo pipefail

for command in cargo Xvfb xdotool import compare sway swaymsg grim identify setpriv python3; do
  if ! command -v "$command" >/dev/null 2>&1; then
    printf 'GUI smoke test requires %s\n' "$command" >&2
    exit 1
  fi
done

PROJECT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_DIR"

if [[ -z "${CARGO_TARGET_DIR:-}" ]]; then
  printf 'CARGO_TARGET_DIR must be set\n' >&2
  exit 1
fi

cargo build --bin cascolor
GUI_BINARY="$CARGO_TARGET_DIR/debug/cascolor"

APP_UID="${APP_UID:-1000}"
APP_GID="${APP_GID:-1000}"
GUI_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/cascolor-gui-XXXXXX")"
mkdir -p "$GUI_ROOT/home" "$GUI_ROOT/runtime" "$GUI_ROOT/config" \
  "$GUI_ROOT/data" "$GUI_ROOT/state"
chown -R "$APP_UID:$APP_GID" "$GUI_ROOT"
chmod 0700 "$GUI_ROOT/runtime"
export HOME="$GUI_ROOT/home"
export XDG_CONFIG_HOME="$GUI_ROOT/config"
export XDG_DATA_HOME="$GUI_ROOT/data"
export XDG_STATE_HOME="$GUI_ROOT/state"

XVFB_PID=""
SWAY_PID=""
APP_PID=""
__cleanup() {
  local process
  for process in "$APP_PID" "$SWAY_PID" "$XVFB_PID"; do
    if [[ -n "$process" ]] && kill -0 "$process" 2>/dev/null; then
      kill "$process"
      wait "$process" 2>/dev/null || true
    fi
  done
  if [[ -n "${GUI_SMOKE_OUTPUT_DIR:-}" ]]; then
    mkdir -p "$GUI_SMOKE_OUTPUT_DIR"
    for artifact in "$GUI_ROOT"/*.png "$GUI_ROOT"/*.log; do
      if [[ -f "$artifact" ]]; then
        cp -- "$artifact" "$GUI_SMOKE_OUTPUT_DIR/"
      fi
    done
    printf 'GUI screenshots saved under %s\n' "$GUI_SMOKE_OUTPUT_DIR"
  fi
  rm -r -- "$GUI_ROOT"
}
trap __cleanup EXIT

__gui_env() {
  exec env HOME="$GUI_ROOT/home" \
    DISPLAY="${DISPLAY:-}" WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-}" \
    XDG_CONFIG_HOME="${GUI_CONFIG_HOME:-$GUI_ROOT/config}" \
    XDG_DATA_HOME="$GUI_ROOT/data" \
    XDG_STATE_HOME="$GUI_ROOT/state" \
    APP_UID="$APP_UID" APP_GID="$APP_GID" "$@"
}

__wait_for_x11_window() {
  local window=""
  for _ in $(seq 1 600); do
    window="$(xdotool search --name '^cascolor$' 2>/dev/null | head -n1 || true)"
    if [[ -n "$window" ]]; then
      printf '%s' "$window"
      return 0
    fi
    if ! kill -0 "$APP_PID" 2>/dev/null; then
      cat "$GUI_ROOT/x11-app.log" >&2
      return 1
    fi
    sleep 0.1
  done
  cat "$GUI_ROOT/x11-app.log" >&2
  printf 'X11 window did not appear\n' >&2
  return 1
}

__wait_for_wayland_window() {
  for _ in $(seq 1 600); do
    if swaymsg -t get_tree 2>/dev/null | python3 -c '
import json, sys
tree = json.load(sys.stdin)
pending = [tree]
while pending:
    node = pending.pop()
    if node.get("app_id") == "cascolor":
        raise SystemExit(0)
    pending.extend(node.get("nodes", []))
    pending.extend(node.get("floating_nodes", []))
raise SystemExit(1)
'; then
      return 0
    fi
    if ! kill -0 "$APP_PID" 2>/dev/null; then
      cat "$GUI_ROOT/wayland-app.log" >&2
      return 1
    fi
    sleep 0.1
  done
  cat "$GUI_ROOT/wayland-app.log" >&2
  printf 'Wayland window did not appear\n' >&2
  return 1
}

__assert_screenshot() {
  local screenshot="$1" dimensions deviation
  dimensions="$(identify -format '%wx%h' "$screenshot")"
  deviation="$(identify -format '%[fx:standard_deviation]' "$screenshot")"
  [[ "$dimensions" == '1280x900' ]]
  python3 -c 'import sys; raise SystemExit(float(sys.argv[1]) <= 0.01)' "$deviation"
}

__assert_images_differ() {
  local first="$1" second="$2" difference
  difference="$(compare -metric AE "$first" "$second" null: 2>&1 || true)"
  difference="${difference%% *}"
  if [[ ! "$difference" =~ ^[1-9][0-9]*$ ]]; then
    printf 'Expected GUI images to differ: %s and %s\n' "$first" "$second" >&2
    return 1
  fi
}

__write_theme() {
  local config_home="$1" theme="$2" config_dir
  config_dir="$config_home/casapps/cascolor"
  mkdir -p "$config_dir"
  cat >"$config_dir/config.toml" <<EOF
[general]
theme = "$theme"
EOF
  chown -R "$APP_UID:$APP_GID" "$config_home"
}

__wait_for_x11_resized_render() {
  local background="$1"
  for _ in $(seq 1 100); do
    import -window root "$GUI_ROOT/x11-ready.png"
    if [[ "$(identify -format '%[pixel:p{600,10}]' "$GUI_ROOT/x11-ready.png")" == "$background" ]]; then
      return 0
    fi
    sleep 0.1
  done
  printf 'X11 window did not render across its resized width\n' >&2
  return 1
}

Xvfb :91 -screen 0 1280x900x24 -nolisten tcp >"$GUI_ROOT/xvfb.log" 2>&1 &
XVFB_PID="$!"
export DISPLAY=:91
for _ in $(seq 1 100); do
  if xdotool getdisplaygeometry >/dev/null 2>&1; then
    break
  fi
  sleep 0.1
done
xdotool getdisplaygeometry >/dev/null
GUI_CONFIG_HOME="$GUI_ROOT/config-dark"
__write_theme "$GUI_CONFIG_HOME" dark
printf 'X11 GUI launch: DISPLAY=%s WAYLAND_DISPLAY=%s\n' "$DISPLAY" "${WAYLAND_DISPLAY:-}"
__gui_env "$GUI_BINARY" --ui gui >"$GUI_ROOT/x11-app.log" 2>&1 &
APP_PID="$!"
x11_window="$(__wait_for_x11_window)"
sleep 0.5
xdotool windowsize "$x11_window" 980 660
__wait_for_x11_resized_render 'srgb(40,42,54)'
x11_geometry="$(xdotool getwindowgeometry --shell "$x11_window")"
if ! grep -qx -- 'WIDTH=980' <<<"$x11_geometry" ||
  ! grep -qx -- 'HEIGHT=660' <<<"$x11_geometry"; then
  printf 'Unexpected X11 geometry after resize:\n%s\n' "$x11_geometry" >&2
  exit 1
fi
import -window root "$GUI_ROOT/x11-dark.png"
xdotool mousemove --window "$x11_window" 900 42
sleep 0.3
import -window root "$GUI_ROOT/x11-hover.png"
__assert_screenshot "$GUI_ROOT/x11-hover.png"
kill -0 "$APP_PID"
kill "$APP_PID"
wait "$APP_PID" 2>/dev/null || true
APP_PID=""
GUI_CONFIG_HOME="$GUI_ROOT/config-x11-light"
__write_theme "$GUI_CONFIG_HOME" light
__gui_env "$GUI_BINARY" --ui gui >"$GUI_ROOT/x11-light-app.log" 2>&1 &
APP_PID="$!"
x11_window="$(__wait_for_x11_window)"
sleep 0.3
xdotool windowsize "$x11_window" 980 660
__wait_for_x11_resized_render 'srgb(255,255,255)'
x11_geometry="$(xdotool getwindowgeometry --shell "$x11_window")"
if ! grep -qx -- 'WIDTH=980' <<<"$x11_geometry" ||
  ! grep -qx -- 'HEIGHT=660' <<<"$x11_geometry"; then
  printf 'Unexpected X11 geometry after light-theme resize:\n%s\n' "$x11_geometry" >&2
  exit 1
fi
import -window root "$GUI_ROOT/x11-light.png"
__assert_screenshot "$GUI_ROOT/x11-light.png"
__assert_images_differ "$GUI_ROOT/x11-dark.png" "$GUI_ROOT/x11-light.png"
kill "$APP_PID"
wait "$APP_PID" 2>/dev/null || true
APP_PID=""
kill "$XVFB_PID"
wait "$XVFB_PID" 2>/dev/null || true
XVFB_PID=""

cat >"$GUI_ROOT/sway.conf" <<'EOF'
default_border none
default_floating_border none
xwayland disable
output HEADLESS-1 resolution 1280x900
EOF
XDG_RUNTIME_DIR="$GUI_ROOT/runtime" \
  WLR_BACKENDS=headless \
  WLR_RENDERER=pixman \
  WLR_LIBINPUT_NO_DEVICES=1 \
  setpriv --reuid="$APP_UID" --regid="$APP_GID" --clear-groups \
  sway --config "$GUI_ROOT/sway.conf" --unsupported-gpu \
  >"$GUI_ROOT/sway.log" 2>&1 &
SWAY_PID="$!"
export XDG_RUNTIME_DIR="$GUI_ROOT/runtime"
SWAYSOCK=""
WAYLAND_DISPLAY=""
for _ in $(seq 1 100); do
  WAYLAND_SOCKET="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' -print -quit)"
  SWAYSOCK="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'sway-ipc.*.sock' -print -quit)"
  if [[ -n "$WAYLAND_SOCKET" && -n "$SWAYSOCK" ]]; then
    WAYLAND_DISPLAY="${WAYLAND_SOCKET##*/}"
    if swaymsg -s "$SWAYSOCK" -t get_outputs >/dev/null 2>&1; then
      export SWAYSOCK WAYLAND_DISPLAY
      break
    fi
  fi
  if ! kill -0 "$SWAY_PID" 2>/dev/null; then
    cat "$GUI_ROOT/sway.log" >&2
    exit 1
  fi
  sleep 0.1
done
if [[ -z "$SWAYSOCK" ]]; then
  printf 'Sway IPC socket did not become ready in %s\n' "$XDG_RUNTIME_DIR" >&2
  find "$GUI_ROOT" -maxdepth 3 -type s -print >&2
  cat "$GUI_ROOT/sway.log" >&2
  exit 1
fi
swaymsg -s "$SWAYSOCK" -t get_outputs >/dev/null
GUI_CONFIG_HOME="$GUI_ROOT/config-wayland"
__write_theme "$GUI_CONFIG_HOME" dark
__gui_env "$GUI_BINARY" --ui gui >"$GUI_ROOT/wayland-app.log" 2>&1 &
APP_PID="$!"
__wait_for_wayland_window
swaymsg '[app_id="cascolor"] floating enable'
swaymsg '[app_id="cascolor"] resize set width 980 px height 660 px'
sleep 0.5
wayland_geometry="$(swaymsg -t get_tree | python3 -c '
import json, sys
tree = json.load(sys.stdin)
pending = [tree]
while pending:
    node = pending.pop()
    if node.get("app_id") == "cascolor":
        rect = node["rect"]
        if rect["width"] != 980 or rect["height"] != 660:
            raise SystemExit(f"unexpected Wayland geometry: {rect}")
        print(rect["x"], rect["y"], rect["width"], rect["height"])
        raise SystemExit(0)
    pending.extend(node.get("nodes", []))
    pending.extend(node.get("floating_nodes", []))
raise SystemExit("Wayland window disappeared")
')"
read -r wayland_x wayland_y _ _ <<<"$wayland_geometry"
grim "$GUI_ROOT/wayland-dark.png"
swaymsg "seat seat0 cursor set $((wayland_x + 900)) $((wayland_y + 42))"
sleep 0.3
grim "$GUI_ROOT/wayland-hover.png"
__assert_screenshot "$GUI_ROOT/wayland-hover.png"
kill -0 "$APP_PID"
kill "$APP_PID"
wait "$APP_PID" 2>/dev/null || true
APP_PID=""
GUI_CONFIG_HOME="$GUI_ROOT/config-wayland-light"
__write_theme "$GUI_CONFIG_HOME" light
__gui_env "$GUI_BINARY" --ui gui >"$GUI_ROOT/wayland-light-app.log" 2>&1 &
APP_PID="$!"
__wait_for_wayland_window
swaymsg '[app_id="cascolor"] floating enable'
swaymsg '[app_id="cascolor"] resize set width 980 px height 660 px'
wayland_geometry="$(swaymsg -t get_tree | python3 -c '
import json, sys
tree = json.load(sys.stdin)
pending = [tree]
while pending:
    node = pending.pop()
    if node.get("app_id") == "cascolor":
        rect = node["rect"]
        if rect["width"] != 980 or rect["height"] != 660:
            raise SystemExit(f"unexpected light-theme Wayland geometry: {rect}")
        print(rect["x"], rect["y"], rect["width"], rect["height"])
        raise SystemExit(0)
    pending.extend(node.get("nodes", []))
    pending.extend(node.get("floating_nodes", []))
raise SystemExit("Wayland window disappeared")
')"
read -r wayland_x wayland_y _ _ <<<"$wayland_geometry"
sleep 0.3
grim "$GUI_ROOT/wayland-light.png"
__assert_screenshot "$GUI_ROOT/wayland-light.png"
__assert_images_differ "$GUI_ROOT/wayland-dark.png" "$GUI_ROOT/wayland-light.png"
printf 'GUI smoke passed: X11 and Wayland start, resize, receive pointer input, render, and apply themes.\n'
