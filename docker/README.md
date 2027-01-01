# Docker development and display forwarding

The root Makefile runs Cargo only inside `casjaysdev/rust:latest`. It places Cargo registry and compiler caches, binaries, and release artifacts in the project-scoped temporary directory `${TMPDIR:-$HOME/.local/tmp}/casapps/cascolor/`. Build and test containers are named `cascolor-XXXXXXXX`, have resource and time limits, and remove themselves at exit.

`make test` runs `scripts/gui-smoke-inner.sh` in the toolchain container. It verifies the native Linux GUI with Xvfb and headless Sway, including resize, pointer input, and screenshots. The container receives `SYS_NICE` for Sway; all virtual displays and screenshots are removed when the test exits. Run `bash scripts/gui-smoke-test.sh` to run the same check in its own bounded test container.

The production image is built locally with `make docker`. It contains the default statically linked artifact in a minimal Alpine runtime. The artifact provides the GUI, TUI, and CLI modes supported by its platform. Compose files in this directory are for human use. The test compose file is provided for the project test scripts.

## CLI container

Build the local image and run its CLI service:

```sh
make docker
PROJECT_IMAGE=casapps/cascolor:latest docker compose -f docker/docker-compose.yml run --rm app
```

The `app` service runs `--help` by default. Compose services use non-interactive commands without allocating a TTY.

## X11 forwarding

The debug development image contains the same unified binary as the release image. Set its build metadata and target user and group IDs, then grant X access only to the current local user, start the GUI service, and revoke the grant when it exits:

```sh
PROJECT_ORG=casapps
PROJECT_NAME=cascolor
BUILD_EPOCH="$(date -u +%s)"
APP_UID="$(id -u)"
APP_GID="$(id -g)"
export PROJECT_ORG PROJECT_NAME BUILD_EPOCH APP_UID APP_GID DISPLAY XAUTHORITY
xhost +SI:localuser:"$(id -un)"
trap 'xhost -SI:localuser:"$(id -un)"' EXIT INT TERM
docker compose -f docker/docker-compose.dev.yml --profile x11 run --build --rm gui-x11
```

The service mounts `/tmp/.X11-unix` read/write and the selected Xauthority file read-only. Never use unrestricted `xhost +`.

## Wayland forwarding

Set the target user and group IDs, runtime directory, and Wayland socket, then run:

```sh
PROJECT_ORG=casapps
PROJECT_NAME=cascolor
BUILD_EPOCH="$(date -u +%s)"
APP_UID="$(id -u)"
APP_GID="$(id -g)"
export PROJECT_ORG PROJECT_NAME BUILD_EPOCH APP_UID APP_GID XDG_RUNTIME_DIR WAYLAND_DISPLAY
docker compose -f docker/docker-compose.dev.yml --profile wayland run --build --rm gui-wayland
```

The service mounts only the selected compositor socket at `/tmp/xdg/$WAYLAND_DISPLAY` and sets `XDG_RUNTIME_DIR=/tmp/xdg`.

## Container identity

The image starts the application as the container entrypoint. `APP_UID` and `APP_GID` are numeric target IDs passed to the binary, which creates and secures its runtime directories before dropping privileges. The Compose services pass these values to the binary; direct `docker run` users may set them explicitly. They do not affect normal local application launches.

## Development image

The development Compose file builds `docker/Dockerfile.dev` using `PROJECT_ORG`, `PROJECT_NAME`, `VERSION`, `COMMIT_ID`, and `BUILD_EPOCH`. Its default `app` service runs `--help`; the `x11` and `wayland` profiles forward the same sockets described above. Linux builds include the supported GUI backend in the same statically linked binary as TUI and CLI modes.

## Test workflow

Use the root Makefile for the routine gate:

```sh
make test
```

It runs formatting, Clippy with warnings denied, all workspace tests, and the documentation build in one bounded toolchain container. Test and coverage output belongs under the project-scoped temporary directory, never in the checkout. GUI forwarding sections above describe interactive desktop use. For headless GUI verification, AI.md specifies Xvfb for X11 and Sway with the headless pixman backend for Wayland; both can run in disposable containers without a host desktop.
