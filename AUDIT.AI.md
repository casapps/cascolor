# Project Audit

Updated: 2026-12-30

## Open findings

None.

## Verified checks

- [x] `make test DOCKER_TIMEOUT=7200` passed through the configured test/lint gate. Formatting, both Clippy configurations, no-default-feature and all-feature tests, docs, dependency audits, 65.51% coverage, and generated license drift checks passed.
- [x] `make build DOCKER_TIMEOUT=7200` passed.
- [x] `make release DOCKER_TIMEOUT=14400` passed, producing 13 platform binaries (seven non-GUI and six GUI), an SBOM, release notes, and SHA-256 and SHA-512 manifests. Both manifests verified every listed file.
- [x] `make docker DOCKER_TIMEOUT=7200` passed after including the embedded config template source in the build context. Running the resulting image with `--help` exited successfully.
- [x] GUI rendered and accepted pointer input under Xvfb/X11 and headless Sway/pixman Wayland. Resize geometry and screenshots were checked; keyboard input changed the theme in the Weston Wayland smoke.
- [x] Hadolint, ShellCheck, shfmt, `bash -n`, Compose configuration, actionlint, workflow policy, and `git diff --check` passed. Actionlint ignored only the stale unknown-label diagnostic for the active `ubuntu-26.04` runner.
- [x] GitHub CI `52879765066`, Docker `52879765075`, and Security `52879765128` passed for commit `c99b67aa772b` on `main`.
