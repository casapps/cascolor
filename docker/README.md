# Docker

The root Makefile builds with `casjaysdev/rust:latest`, keeps Cargo output in the project-scoped temp directory, and produces a static Linux runtime image with `make docker`. Build metadata is attached as OCI manifest annotations.

For a plain CLI invocation, set `PROJECT_IMAGE` to the image built by `make docker` and run `docker compose -f docker/docker-compose.yml run --rm app`. That service defaults to `--help`.

## X11

Set `PROJECT_IMAGE`, `UID`, `GID`, `DISPLAY`, and `XAUTHORITY`. Grant access to the current local user, run the profile, then revoke that grant:

```sh
xhost +SI:localuser:"$(id -un)"
docker compose -f docker/docker-compose.yml --profile x11 run --rm gui-x11
xhost -SI:localuser:"$(id -un)"
```

The container mounts the X11 socket read/write and Xauthority read-only. Never use unrestricted `xhost +`.

## Wayland

Set `PROJECT_IMAGE`, `UID`, `GID`, `XDG_RUNTIME_DIR`, and `WAYLAND_DISPLAY`, then run:

```sh
docker compose -f docker/docker-compose.yml --profile wayland run --rm gui-wayland
```

The compositor socket is mounted at `/tmp/xdg/$WAYLAND_DISPLAY` and the container uses `XDG_RUNTIME_DIR=/tmp/xdg`.

## Development

Set `PROJECT_ORG`, `PROJECT_NAME`, and `BUILD_EPOCH`, then run `docker compose -f docker/docker-compose.dev.yml run --rm app --help`. Its `x11` and `wayland` profiles forward their matching display sockets using the same environment variables described above.

The Compose files are examples for human use. The Makefile is the supported local build and test interface.
