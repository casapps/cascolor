# Project Audit

Updated: 2026-12-29

## Open findings

- [ ] GUI forwarding: the host-forwarded X11 attempt fails to connect, and the host has no Wayland socket. Virtual Xvfb and headless Weston smokes passed for the GUI executable; current `Dockerfile.dev` builds for both Linux architectures.
- [ ] Completion: pushed commit `b0c2152` passed local gates, Security, and Docker publish, but CI build failed because the container's Git rejected checkout ownership. `.github/workflows/ci.yml` now scopes `safe.directory` to the version lookup; this follow-up still needs a commit, push, and green provider CI.

## Verified checks

- [x] `make test DOCKER_TIMEOUT=7200 CARGO_CACHE=/root/.local/tmp/casapps/cascolor/rust/cargo/fresh-repro` passed through the project test/lint gate with freshly downloaded Cargo registry sources; coverage was 64.38% and attribution comparison passed with canonicalized license-group ordering.
- [x] `make build DOCKER_TIMEOUT=7200` passed.
- [x] `make release DOCKER_TIMEOUT=7200` produced 14 default and GUI artifacts, an SBOM, release notes, and aggregate checksum manifests; release validation passed.
- [x] `make docker DOCKER_TIMEOUT=7200` passed; the production image starts through its entrypoint and prints CLI help.
- [x] Production and development images built for amd64 and arm64; the GUI development image CLI smoke passed.
- [x] Trivy reported zero CRITICAL/HIGH findings for the production Alpine 3.25 image.
- [x] Hadolint, ShellCheck, shfmt, `bash -n`, Compose config, `act --list`, actionlint, workflow policy, and `git diff --check` passed. Actionlint ignored only its stale unknown-label diagnostic for the active `ubuntu-26.04` runner.
- [x] GitHub Docker run `52472564037` passed production and development multi-platform publishes. Earlier CI and Security runs `52472564021` and `52472564240` reproduced cargo-about 0.9.3 grouping nondeterminism; the checker now canonicalizes grouping while retaining exact crate/version and license-text comparisons.
