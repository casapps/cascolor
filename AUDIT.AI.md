# Project Audit

Updated: 2027-01-01

## Open findings

None.

## Verified checks

- [x] `bash "$HOME/.codex/hooks/test-lint-run.sh" both -- make test DOCKER_TIMEOUT=7200` passed. Formatting, Clippy with and without default features, tests with no and all features, GUI smoke, documentation, dependency audits, workflow checks, license checks, and 69.08% coverage passed.
- [x] `make build DOCKER_TIMEOUT=7200` passed in Docker.
- [x] `make release DOCKER_TIMEOUT=14400 BUILD_EPOCH=1798785488` passed. It produced seven platform binaries, an SBOM, release notes, and SHA-256 and SHA-512 manifests. Both manifests verified all nine listed assets; the manifests exclude themselves.
- [x] `make docker DOCKER_TIMEOUT=7200` passed. Running `docker run --rm ghcr.io/casapps/cascolor:d3f28e5 --help` exited 0.
- [x] `git diff --check` passed.
