# Project Audit

Started: 2026-12-28

## Open findings

- [ ] Release: macOS GUI builds fail because the maintained Rust toolchain image is missing CoreGraphics stub symbols. The project must not add those stubs locally; update the toolchain image, then rerun the complete release matrix.
- [ ] Docker/runtime: the Linux GUI release is dynamically linked to glibc, while AI.md's Docker rule specifies a minimal Alpine runtime. The current Debian runtime passes local image checks but does not match that rule; resolve the AI.md conflict and rebuild accordingly.
- [ ] GUI forwarding: the host-forwarded X11 attempt fails to connect. Xvfb and headless Weston GUI smokes pass in the final image; the host has no Wayland socket, so host Wayland forwarding remains unverified.
- [ ] Completion: no provider CI run exists because the changes have not been committed and pushed. Review the complete diff, pass required gates, push from `main`, and resolve any CI failures.

## Verified checks

- [x] `make test DOCKER_TIMEOUT=7200` passed through the project test/lint gate.
- [x] `make build DOCKER_TIMEOUT=3600` passed.
- [x] Final `make docker DOCKER_TIMEOUT=7200` passed; the image version and dynamic library inspection passed.
- [x] Final-image Xvfb and headless Weston GUI smoke runs remained active until their expected 30-second timeout.
- [x] Provider workflow syntax/actionlint, Dockerfile lint, shell lint, and `git diff --check` passed at the last recorded run.
