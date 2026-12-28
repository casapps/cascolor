# AI Task Tracking

## Release blockers

- [ ] Update the maintained Rust toolchain image's CoreGraphics stubs for the missing Apple GUI linker symbols, then rerun and verify the complete release matrix and aggregate assets.
- [ ] Finish wiring every user-facing string through the six locale catalogs and verify catalog placeholder/category parity.
- [ ] Align GitHub, Gitea, Forgejo, GitLab, and Jenkins CI/release workflows with the current pinned-image, provider release, credential, and license-generation requirements.

## GUI integration

- [ ] Verify X11 and Wayland forwarding through the documented host Docker setup. Virtual Xvfb and headless Weston smokes pass; host-forwarded X11 still fails in this environment, and no host Wayland socket is available.
- [ ] Ensure logger events for startup, shutdown, configuration, security, and persistent-state changes use the declared stable event IDs.

## Completion gate

- [ ] Review the final diff, run all required gates, commit and push from `main`, then confirm provider CI is green.
