# Docker development and display forwarding

The root Makefile runs Cargo only inside `casjaysdev/rust:latest`. It places Cargo registry and compiler caches, binaries, and release artifacts in the project-scoped temporary directory `${TMPDIR:-$HOME/.local/tmp}/casapps/cascolor/`. Build and test containers are named `cascolor-XXXXXXXX`, have resource and time limits, and remove themselves at exit.

The production image is built locally with `make docker`. Its Linux binary enables the separate GUI feature and includes the runtime display libraries needed by the GUI's dynamically loaded X11 and Wayland backends. Compose files in this directory are for human use. The test compose file is provided for the project test scripts.

## CLI container

Build the local image and run its CLI service:

```sh
make docker
PROJECT_IMAGE=casapps/cascolor:latest docker compose -f docker/docker-compose.yml run --rm app
```

The `app` service runs `--help` by default. Compose services use non-interactive commands without allocating a TTY.

## X11 forwarding

Set the local image, target user and group IDs, display, and Xauthority file for the current session. Grant X access only to the current local user, start the GUI service, and revoke the grant when it exits:

```sh
PROJECT_IMAGE=casapps/cascolor:latest
APP_UID="$(id -u)"
APP_GID="$(id -g)"
export PROJECT_IMAGE APP_UID APP_GID DISPLAY XAUTHORITY
xhost +SI:localuser:"$(id -un)"
trap 'xhost -SI:localuser:"$(id -un)"' EXIT INT TERM
docker compose -f docker/docker-compose.yml --profile x11 run --rm gui-x11
```

The service mounts `/tmp/.X11-unix` read/write and the selected Xauthority file read-only. Never use unrestricted `xhost +`.

## Wayland forwarding

Set the local image, target user and group IDs, runtime directory, and Wayland socket, then run:

```sh
PROJECT_IMAGE=casapps/cascolor:latest
APP_UID="$(id -u)"
APP_GID="$(id -g)"
export PROJECT_IMAGE APP_UID APP_GID XDG_RUNTIME_DIR WAYLAND_DISPLAY
docker compose -f docker/docker-compose.yml --profile wayland run --rm gui-wayland
```

The service mounts only the selected compositor socket at `/tmp/xdg/$WAYLAND_DISPLAY` and sets `XDG_RUNTIME_DIR=/tmp/xdg`.

## Container identity

The image starts the application as the container entrypoint. `APP_UID` and `APP_GID` are numeric target IDs passed to the binary, which creates and secures its runtime directories before dropping privileges. The Compose services pass these values to the binary; direct `docker run` users may set them explicitly. They do not affect normal local application launches.

## Development image

The development Compose file builds `docker/Dockerfile.dev` with the GUI feature using `PROJECT_ORG`, `PROJECT_NAME`, `VERSION`, `COMMIT_ID`, and `BUILD_EPOCH`. Its default `app` service runs `--help`; the `x11` and `wayland` profiles forward the same sockets described above.

## Test workflow

Use the root Makefile for the routine gate:

```sh
make test
```

It runs formatting, Clippy with warnings denied, all workspace tests, and the documentation build in one bounded toolchain container. Test and coverage output belongs under the project-scoped temporary directory, never in the checkout. GUI checks need a working X11 or Wayland desktop session; see the respective forwarding sections above.
