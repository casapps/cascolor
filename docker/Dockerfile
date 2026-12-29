# hadolint ignore=DL3007
FROM --platform=$BUILDPLATFORM casjaysdev/rust:latest AS builder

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
    amd64) RUST_TARGET=x86_64-unknown-linux-musl ;; \
    arm64) RUST_TARGET=aarch64-unknown-linux-musl ;; \
    *) echo "unsupported Docker architecture: $TARGETARCH" >&2; exit 2 ;; \
  esac; \
  VERSION="$VERSION" COMMIT_ID="$COMMIT_ID" BUILD_EPOCH="$BUILD_EPOCH" \
    cargo --config .cargo/release-paths.toml zigbuild --release --target "$RUST_TARGET"; \
  mkdir -p /out; \
  cp "target/$RUST_TARGET/release/$PROJECT_NAME" "/out/$PROJECT_NAME"

FROM alpine:3.25@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e

ARG PROJECT_NAME

RUN apk upgrade --no-cache \
  && apk add --no-cache tini=0.19.0-r3 \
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
