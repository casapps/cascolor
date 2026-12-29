#!/bin/sh
set -eu

APP_UID="${APP_UID:-1000}"
APP_GID="${APP_GID:-1000}"
APP_BINARY="${APP_BINARY:-}"
APP_HOME="${APP_HOME:-/home/app}"

case "$APP_UID" in
'' | *[!0-9]*)
  echo "APP_UID must be a non-negative numeric user ID" >&2
  exit 78
  ;;
esac

case "$APP_GID" in
'' | *[!0-9]*)
  echo "APP_GID must be a non-negative numeric group ID" >&2
  exit 78
  ;;
esac

if [ -z "$APP_BINARY" ]; then
  echo "APP_BINARY must name the application executable" >&2
  exit 78
fi

mkdir -p "$APP_HOME/.config" "$APP_HOME/.local/share"
for path in "$APP_HOME" "$APP_HOME/.config" "$APP_HOME/.local" "$APP_HOME/.local/share"; do
  if [ -L "$path" ]; then
    echo "container home paths must not be symbolic links" >&2
    exit 78
  fi
done
if [ "$(id -u)" -eq 0 ]; then
  chown -R "$APP_UID:$APP_GID" "$APP_HOME"
fi
chmod 0700 "$APP_HOME" "$APP_HOME/.config" "$APP_HOME/.local" "$APP_HOME/.local/share"

export APP_UID APP_GID APP_BINARY
export HOME="$APP_HOME"
export XDG_CONFIG_HOME="$APP_HOME/.config"
export XDG_DATA_HOME="$APP_HOME/.local/share"
set -- "$APP_BINARY" "$@"
exec "$@"
