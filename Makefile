PROJECT_NAME := $(shell sed -n 's/^project_name:[[:space:]]*//p' IDEA.md | head -n1 | tr -d '[:space:]')
PROJECT_ORG := $(shell sed -n 's/^project_org:[[:space:]]*//p' IDEA.md | head -n1 | tr -d '[:space:]')
INTERNAL_NAME := $(shell sed -n 's/^internal_name:[[:space:]]*//p' IDEA.md | head -n1 | tr -d '[:space:]')

TMP_ROOT ?= $(if $(TMPDIR),$(TMPDIR),$(HOME)/.local/tmp)
PROJECT_TMP_DIR ?= $(TMP_ROOT)/$(PROJECT_ORG)/$(INTERNAL_NAME)
CARGO_CACHE ?= $(PROJECT_TMP_DIR)/rust/cargo
CARGO_TARGET ?= $(PROJECT_TMP_DIR)/rust/target
SCCACHE_CACHE ?= $(PROJECT_TMP_DIR)/rust/sccache
BINDIR := $(PROJECT_TMP_DIR)/rust/bin
RELDIR := $(PROJECT_TMP_DIR)/rust/release
CARGO_TARGET_MAX_MB ?= 40960

VERSION ?= $(shell v=; [ -r release.txt ] && v=$$(tr -d '[:space:]' < release.txt); if [ -n "$$v" ]; then echo "$$v"; else git rev-parse --short=7 HEAD 2>/dev/null || echo devel; fi)
COMMIT_ID := $(shell git rev-parse --short=7 HEAD 2>/dev/null || echo N/A)
BUILD_EPOCH := $(shell date -u +%s)
BUILD_DATE := $(shell date -u -d '@$(BUILD_EPOCH)' +%Y-%m-%dT%H:%M:%SZ)
COVERAGE_MINIMUM := $(shell sed -n 's/^coverage_minimum:[[:space:]]*//p' IDEA.md | head -n1 | tr -d '[:space:]')
COVERAGE_MINIMUM := $(if $(COVERAGE_MINIMUM),$(COVERAGE_MINIMUM),60)

DOCKER_MEM ?= 8g
DOCKER_CPUS ?= 2
DOCKER_CPU_SHARES ?= 256
DOCKER_TIMEOUT ?= 3600
PROJECT_IMAGE := casjaysdev/rust:latest
REGISTRY ?= ghcr.io/$(shell printf '%s' '$(PROJECT_ORG)/$(INTERNAL_NAME)' | tr '[:upper:]' '[:lower:]')
TARGETS ?= x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm x86_64-apple-darwin aarch64-apple-darwin x86_64-unknown-freebsd

RUST_DOCKER = timeout -k 30 $(DOCKER_TIMEOUT) docker run --rm --no-healthcheck \
	--name $(PROJECT_NAME)-$$(head -c6 /dev/urandom | od -An -tx1 | tr -d ' \n' | cut -c1-8) \
	--cap-add SYS_NICE \
	--memory=$(DOCKER_MEM) --cpus=$(DOCKER_CPUS) --cpu-shares=$(DOCKER_CPU_SHARES) \
	-v "$(PWD)":/work -v "$(PROJECT_TMP_DIR)":/project-tmp \
	-v "$(CARGO_CACHE)/registry":/usr/local/share/cargo/registry \
	-v "$(CARGO_CACHE)/git":/usr/local/share/cargo/git \
	-v "$(SCCACHE_CACHE)":/root/.cache/sccache \
	-w /work -e CARGO_HOME=/usr/local/share/cargo \
	-e CARGO_TARGET_DIR=/project-tmp/rust/target -e RUSTC_WRAPPER=sccache \
	-e GUI_SMOKE_OUTPUT_DIR=$(GUI_SMOKE_OUTPUT_DIR) \
	-e PROJECT_ORG=$(PROJECT_ORG) -e PROJECT_NAME=$(PROJECT_NAME) \
	-e CARGO_TARGET_MAX_MB=$(CARGO_TARGET_MAX_MB) \
	-e VERSION=$(VERSION) -e COMMIT_ID=$(COMMIT_ID) -e BUILD_EPOCH=$(BUILD_EPOCH) \
	$(PROJECT_IMAGE)

.DEFAULT_GOAL := help
.PHONY: build release docker test lint clean help

help:
	@printf '%s\n' 'Targets:' \
		'  build    Debug binary to $(BINDIR)/$(PROJECT_NAME)' \
		'  release  Release binaries, SBOM, and aggregate checksums to $(RELDIR)' \
		'  docker   Build the local runtime image without publishing' \
		'  test     Run formatting, lint, tests, docs, coverage, audit, and license gates' \
		'  lint     Run formatting, Clippy, ShellCheck, and shfmt checks' \
		'  clean    Remove this project’s binary and release outputs' \
		'  help     Show this help'

build:
	@mkdir -p "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)" "$(BINDIR)"
	$(RUST_DOCKER) sh -c 'set -eu; if [ "$$(du -sm "$$CARGO_TARGET_DIR" | cut -f1)" -ge $(CARGO_TARGET_MAX_MB) ]; then cargo clean; fi; cargo build; cp "$$CARGO_TARGET_DIR/debug/$(PROJECT_NAME)" "/project-tmp/rust/bin/$(PROJECT_NAME)"'

lint:
	@mkdir -p "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)"
	$(RUST_DOCKER) sh -c 'set -eu; if [ "$$(du -sm "$$CARGO_TARGET_DIR" | cut -f1)" -ge $(CARGO_TARGET_MAX_MB) ]; then cargo clean; fi; cargo fmt --all --check; cargo clippy --workspace --all-targets --no-default-features -- -D warnings; cargo clippy --workspace --all-targets --all-features -- -D warnings; shellcheck scripts/*.sh; shfmt -d -i 2 -ci scripts/*.sh'

test: lint
	@mkdir -p "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)" "$(PROJECT_TMP_DIR)/runs"
	$(RUST_DOCKER) sh -c 'set -eu; COVDIR=$$(mktemp -d "/project-tmp/runs/$(INTERNAL_NAME)-XXXXXX"); trap '\''rm -r -- "$$COVDIR"'\'' EXIT; chown 1000:1000 "$$COVDIR"; export TMPDIR="$$COVDIR" APP_UID=1000 APP_GID=1000 PYTHONDONTWRITEBYTECODE=1; if [ "$$(du -sm "$$CARGO_TARGET_DIR" | cut -f1)" -ge $(CARGO_TARGET_MAX_MB) ]; then cargo clean; fi; python3 scripts/check-workflow-policy.py; python3 -m unittest discover -s tests -p '*_tests.py'; cargo test --workspace --no-default-features --no-fail-fast; cargo test --workspace --all-features --no-fail-fast; bash scripts/gui-smoke-inner.sh; cargo doc --workspace --no-deps; cargo audit; cargo deny check licenses advisories bans sources; cargo tarpaulin --engine Llvm --workspace --all-features --exclude-files "src/gui/**" "src/vendor/**" --out Xml --output-dir "$$COVDIR" --fail-under $(COVERAGE_MINIMUM); python3 scripts/check-license-drift.py'

release:
	@mkdir -p "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)" "$(PROJECT_TMP_DIR)/runs"
	@if [ -d "$(RELDIR)" ]; then rm -r -- "$(RELDIR)"; fi
	$(RUST_DOCKER) bash scripts/release.sh

docker:
	@mkdir -p "$(CARGO_CACHE)/registry" "$(CARGO_CACHE)/git" "$(SCCACHE_CACHE)" "$(CARGO_TARGET)"
	timeout -k 30 $(DOCKER_TIMEOUT) docker buildx build --load --provenance=false --resource memory=$(DOCKER_MEM) --resource cpu-quota=200000 --file docker/Dockerfile --build-arg PROJECT_ORG=$(PROJECT_ORG) --build-arg PROJECT_NAME=$(PROJECT_NAME) --build-arg VERSION=$(VERSION) --build-arg COMMIT_ID=$(COMMIT_ID) --build-arg BUILD_EPOCH=$(BUILD_EPOCH) --build-arg BUILD_DATE=$(BUILD_DATE) --annotation manifest:org.opencontainers.image.title=$(PROJECT_NAME) --annotation manifest:org.opencontainers.image.description='Cross-platform color picker and converter' --annotation manifest:org.opencontainers.image.source=https://github.com/$(PROJECT_ORG)/$(PROJECT_NAME) --annotation manifest:org.opencontainers.image.vendor=$(PROJECT_ORG) --annotation manifest:org.opencontainers.image.version=$(VERSION) --annotation manifest:org.opencontainers.image.revision=$(COMMIT_ID) --annotation manifest:org.opencontainers.image.created=$(BUILD_DATE) --annotation manifest:org.opencontainers.image.licenses=MIT -t $(REGISTRY):$(VERSION) -t $(REGISTRY):latest .

clean:
	@if [ -d "$(BINDIR)" ]; then rm -r -- "$(BINDIR)"; fi
	@if [ -d "$(RELDIR)" ]; then rm -r -- "$(RELDIR)"; fi
