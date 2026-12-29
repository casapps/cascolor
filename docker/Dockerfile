# hadolint ignore=DL3007
FROM casjaysdev/rust:latest AS builder

ARG PROJECT_ORG
ARG PROJECT_NAME
ARG VERSION=devel
ARG COMMIT_ID=N/A
ARG BUILD_EPOCH
ARG TARGETARCH

WORKDIR /app
COPY . .
RUN set -eu; \
  case "$TARGETARCH" in \
    amd64) RUST_TARGET=x86_64-unknown-linux-gnu ;; \
    arm64) RUST_TARGET=aarch64-unknown-linux-gnu ;; \
    *) echo "unsupported Docker architecture: $TARGETARCH" >&2; exit 2 ;; \
  esac; \
  VERSION="$VERSION" COMMIT_ID="$COMMIT_ID" BUILD_EPOCH="$BUILD_EPOCH" \
    cargo zigbuild --release --features gui --target "$RUST_TARGET"; \
  mkdir -p /out; \
  cp "target/$RUST_TARGET/release/$PROJECT_NAME" "/out/$PROJECT_NAME"

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c

ARG PROJECT_NAME

# hadolint ignore=DL3008
RUN apt-get update \
  && apt-get install -y --no-install-recommends tini libgl1 libgl1-mesa-dri libwayland-client0 libx11-6 libx11-xcb1 libxcursor1 libxi6 libxkbcommon0 libxkbcommon-x11-0 \
  && rm -r /var/lib/apt/lists \
  && mkdir -p "/home/${PROJECT_NAME}/.config" "/home/${PROJECT_NAME}/.local/share" \
  && chown -R 1000:1000 "/home/${PROJECT_NAME}" \
  && chmod 0700 "/home/${PROJECT_NAME}" "/home/${PROJECT_NAME}/.config" "/home/${PROJECT_NAME}/.local" "/home/${PROJECT_NAME}/.local/share"
COPY --from=builder /out/${PROJECT_NAME} /usr/local/bin/${PROJECT_NAME}
COPY docker/rootfs/ /

ENV APP_BINARY=/usr/local/bin/${PROJECT_NAME}
ENV APP_HOME=/home/${PROJECT_NAME}
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s CMD ["/usr/local/bin/entrypoint.sh", "--version"]
ENTRYPOINT [ "tini", "-p", "SIGTERM", "--", "/usr/local/bin/entrypoint.sh" ]
CMD [ "--help" ]
