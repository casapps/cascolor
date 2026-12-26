FROM casjaysdev/rust:latest AS builder

ARG PROJECT_ORG
ARG PROJECT_NAME
ARG VERSION=devel
ARG COMMIT_ID=N/A
ARG BUILD_EPOCH

WORKDIR /app
COPY . .
RUN VERSION="$VERSION" COMMIT_ID="$COMMIT_ID" BUILD_EPOCH="$BUILD_EPOCH" cargo --config .cargo/release-paths.toml build --release --target x86_64-unknown-linux-musl

FROM alpine:3.22

ARG PROJECT_ORG
ARG PROJECT_NAME
ARG VERSION=devel
ARG BUILD_DATE

RUN apk add --no-cache tini libx11 wayland-libs-client mesa-gl
COPY --from=builder /app/target/x86_64-unknown-linux-musl/release/${PROJECT_NAME} /usr/local/bin/${PROJECT_NAME}
COPY docker/rootfs/ /

STOPSIGNAL SIGTERM
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s CMD /usr/local/bin/${PROJECT_NAME} --version
ENTRYPOINT ["tini", "-p", "SIGTERM", "--", "/usr/local/bin/entrypoint.sh", "/usr/local/bin/cascolor"]
CMD ["--help"]
