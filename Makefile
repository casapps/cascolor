.PHONY: help build release docker test clean

PROJECT_NAME := $(shell sed -n 's/^project_name:[[:space:]]*//p' IDEA.md | head -n1 | tr -d '[:space:]')
PROJECT_ORG := $(shell sed -n 's/^project_org:[[:space:]]*//p' IDEA.md | head -n1 | tr -d '[:space:]')
INTERNAL_NAME := $(shell sed -n 's/^internal_name:[[:space:]]*//p' IDEA.md | head -n1 | tr -d '[:space:]')
VERSION ?= $(shell v=; [ -r release.txt ] && v=$$(tr -d '[:space:]' < release.txt); if [ -n "$$v" ]; then echo "$$v"; else git rev-parse --short=7 HEAD 2>/dev/null || echo devel; fi)
COMMIT_ID := $(shell git rev-parse --short=7 HEAD 2>/dev/null || echo N/A)
BUILD_EPOCH := $(shell date -u +%s)
BUILD_DATE := $(shell date -u -d '@$(BUILD_EPOCH)' +%Y-%m-%dT%H:%M:%SZ)
TMP_ROOT ?= $(if $(TMPDIR),$(TMPDIR),$(HOME)/.local/tmp)
PROJECT_TMP_DIR ?= $(TMP_ROOT)/$(PROJECT_ORG)/$(INTERNAL_NAME)
BINDIR := $(PROJECT_TMP_DIR)/rust/bin
RELDIR := $(PROJECT_TMP_DIR)/rust/release
CARGO_CACHE ?= $(PROJECT_TMP_DIR)/rust/cargo
SCCACHE_CACHE ?= $(PROJECT_TMP_DIR)/rust/sccache
CARGO_TARGET ?= $(PROJECT_TMP_DIR)/rust/target
CARGO_TARGET_MAX_MB := 40960
DOCKER_MEM ?= 8g
DOCKER_CPUS ?= 2
DOCKER_TIMEOUT ?= 3600
PROJECT_IMAGE := casjaysdev/rust:latest
RUST_DOCKER = timeout -k 30 $(DOCKER_TIMEOUT) docker run --rm --no-healthcheck \
	--name $(PROJECT_NAME)-$$(head -c6 /dev/urandom | od -An -tx1 | tr -d ' \n' | cut -c1-8) \
	--memory=$(DOCKER_MEM) --cpus=$(DOCKER_CPUS) --cpu-shares=256 \
	-e RUSTC_WRAPPER=sccache -e PROJECT_TMP_DIR=/project-tmp -e CARGO_TARGET_DIR=/project-tmp/rust/target \
	-e VERSION=$(VERSION) -e COMMIT_ID=$(COMMIT_ID) -e BUILD_EPOCH=$(BUILD_EPOCH) \
	-v "$(PWD)":/app -v "$(PROJECT_TMP_DIR)":/project-tmp \
	-v "$(CARGO_CACHE)/registry":/usr/local/share/cargo/registry \
	-v "$(CARGO_CACHE)/git":/usr/local/share/cargo/git \
	-v "$(SCCACHE_CACHE)":/root/.cache/sccache -w /app $(PROJECT_IMAGE)

help:
	@printf '%s\n' 'Targets: build release docker test clean help' \
		'build   Build a debug binary in the project temp directory' \
		'release Build supported static release artifacts' \
		'docker  Build the local runtime image' \
		'test    Run format, lint, test, and docs checks in Docker' \
		'clean   Remove project binaries and release outputs'

build:
	@mkdir -p "$(BINDIR)" "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)"
	$(RUST_DOCKER) sh -c 'if [ -d "$$CARGO_TARGET_DIR" ] && [ "$$(du -sm "$$CARGO_TARGET_DIR" | cut -f1)" -ge $(CARGO_TARGET_MAX_MB) ]; then cargo clean; fi; cargo build && cp "$$CARGO_TARGET_DIR/debug/$(PROJECT_NAME)" "/project-tmp/rust/bin/$(PROJECT_NAME)"'

release:
	@if [ -d "$(RELDIR)" ]; then rm -r -- "$(RELDIR)"; fi; mkdir -p "$(RELDIR)" "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)"
	$(RUST_DOCKER) sh -c 'set -eu; if [ -d "$$CARGO_TARGET_DIR" ] && [ "$$(du -sm "$$CARGO_TARGET_DIR" | cut -f1)" -ge $(CARGO_TARGET_MAX_MB) ]; then cargo clean; fi; for target in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm x86_64-unknown-freebsd x86_64-apple-darwin aarch64-apple-darwin; do if [ "$$target" = x86_64-apple-darwin ] || [ "$$target" = aarch64-apple-darwin ]; then for framework in AppKit CoreGraphics CoreVideo Carbon ApplicationServices OpenGL; do if [ ! -f "$$SDKROOT/System/Library/Frameworks/$$framework.framework/$$framework.tbd" ]; then echo "Missing macOS SDK framework stub: $$framework.framework under SDKROOT=$$SDKROOT" >&2; exit 1; fi; done; fi; if [ "$$target" = x86_64-unknown-linux-musl ]; then cargo --config .cargo/release-paths.toml build --release --target "$$target"; else cargo --config .cargo/release-paths.toml zigbuild --release --target "$$target"; fi; case "$$target" in x86_64-unknown-linux-musl) out=$(PROJECT_NAME)-linux-amd64 ;; aarch64-unknown-linux-musl) out=$(PROJECT_NAME)-linux-arm64 ;; x86_64-pc-windows-gnu) out=$(PROJECT_NAME)-windows-amd64.exe ;; aarch64-pc-windows-gnullvm) out=$(PROJECT_NAME)-windows-arm64.exe ;; x86_64-apple-darwin) out=$(PROJECT_NAME)-darwin-amd64 ;; aarch64-apple-darwin) out=$(PROJECT_NAME)-darwin-arm64 ;; x86_64-unknown-freebsd) out=$(PROJECT_NAME)-freebsd-amd64 ;; esac; suffix=; if [ "$$target" = x86_64-pc-windows-gnu ] || [ "$$target" = aarch64-pc-windows-gnullvm ]; then suffix=.exe; fi; cp "$$CARGO_TARGET_DIR/$$target/release/$(PROJECT_NAME)$$suffix" "/project-tmp/rust/release/$$out"; done'
	$(RUST_DOCKER) sh -c 'set -eu; mkdir -p /project-tmp/runs; sbom_dir=$$(mktemp -d /project-tmp/runs/$(PROJECT_NAME)-sbom.XXXXXXXX); case "$$(realpath "$$sbom_dir")" in /project-tmp/runs/*) ;; *) exit 1 ;; esac; trap '\''rm -r -- "$$sbom_dir"'\'' EXIT; cp Cargo.toml Cargo.lock build.rs "$$sbom_dir/"; mkdir -p "$$sbom_dir/src"; cp src/main.rs "$$sbom_dir/src/main.rs"; if grep -q '\''path = "src/vendor/screenshots"'\'' Cargo.toml; then mkdir -p "$$sbom_dir/src/vendor"; cp -R src/vendor/screenshots "$$sbom_dir/src/vendor/screenshots"; fi; cargo cyclonedx --manifest-path "$$sbom_dir/Cargo.toml" --format json --override-filename $(PROJECT_NAME)-bom; cp "$$sbom_dir/$(PROJECT_NAME)-bom.json" /project-tmp/rust/release/$(PROJECT_NAME)-bom.json; cd /project-tmp/rust/release; find . -maxdepth 1 -type f ! -name sha256.txt ! -name sha512.txt -print | sed "s|^./||" | sort > "$$sbom_dir/release-assets.list"; xargs sha256sum < "$$sbom_dir/release-assets.list" > sha256.txt; xargs sha512sum < "$$sbom_dir/release-assets.list" > sha512.txt'

docker:
	@mkdir -p "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)"
	timeout -k 30 $(DOCKER_TIMEOUT) docker buildx build --load --provenance=false --resource memory=$(DOCKER_MEM) --resource cpu-quota=200000 --file docker/Dockerfile --build-arg PROJECT_ORG=$(PROJECT_ORG) --build-arg PROJECT_NAME=$(PROJECT_NAME) --build-arg VERSION=$(VERSION) --build-arg COMMIT_ID=$(COMMIT_ID) --build-arg BUILD_EPOCH=$(BUILD_EPOCH) --build-arg BUILD_DATE=$(BUILD_DATE) --annotation manifest:org.opencontainers.image.title=$(PROJECT_NAME) --annotation manifest:org.opencontainers.image.description=Cross-platform-color-picker-and-converter --annotation manifest:org.opencontainers.image.url=https://github.com/$(PROJECT_ORG)/$(PROJECT_NAME) --annotation manifest:org.opencontainers.image.source=https://github.com/$(PROJECT_ORG)/$(PROJECT_NAME) --annotation manifest:org.opencontainers.image.vendor=$(PROJECT_ORG) --annotation manifest:org.opencontainers.image.version=$(VERSION) --annotation manifest:org.opencontainers.image.revision=$(COMMIT_ID) --annotation manifest:org.opencontainers.image.created=$(BUILD_DATE) --annotation manifest:org.opencontainers.image.licenses=MIT --tag $(PROJECT_ORG)/$(PROJECT_NAME):latest .

test:
	@mkdir -p "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)"
	$(RUST_DOCKER) sh -c 'if [ -d "$$CARGO_TARGET_DIR" ] && [ "$$(du -sm "$$CARGO_TARGET_DIR" | cut -f1)" -ge $(CARGO_TARGET_MAX_MB) ]; then cargo clean; fi; cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace --all-features --no-fail-fast && cargo doc --workspace --no-deps'

clean:
	@rm -r -- "$(BINDIR)" "$(RELDIR)" 2>/dev/null || true
