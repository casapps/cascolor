# Project Audit

Updated: 2026-12-29

## Open findings

- [ ] GUI forwarding: the host-forwarded X11 attempt fails to connect, and the host has no Wayland socket. Virtual Xvfb and headless Weston smokes passed for the GUI executable; current `Dockerfile.dev` builds for both Linux architectures.
- [ ] Completion: the first alignment push failed CI. Corrective changes are locally verified but still need a commit, push, and green provider CI.

## Verified checks

- [x] `make test DOCKER_TIMEOUT=7200` passed through the project test/lint gate; coverage was 64.38% against the 60% minimum, and cargo-about attribution drift passed.
- [x] `make build DOCKER_TIMEOUT=7200` passed.
- [x] `make release DOCKER_TIMEOUT=7200` produced 14 default and GUI artifacts, an SBOM, release notes, and aggregate checksum manifests; release validation passed.
- [x] `make docker DOCKER_TIMEOUT=7200` passed; the production image starts through its entrypoint and prints CLI help.
- [x] Production and development images built for amd64 and arm64; the GUI development image CLI smoke passed.
- [x] Trivy reported zero CRITICAL/HIGH findings for the production Alpine 3.25 image.
- [x] Hadolint, ShellCheck, shfmt, `bash -n`, Compose config, `act --list`, actionlint, workflow policy, and `git diff --check` passed. Actionlint ignored only its stale unknown-label diagnostic for the active `ubuntu-26.04` runner.
