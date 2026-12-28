# AI Task Tracking

## Release blockers

- [ ] Update the maintained Rust toolchain image's CoreGraphics stubs for the missing Apple GUI linker symbols, then rerun and verify the complete release matrix and aggregate assets.
- [ ] Resolve the AI.md Linux GUI runtime conflict: GUI artifacts require glibc, while the Docker runtime rule specifies minimal Alpine; align the runtime image and release checks after the template issue is clarified.

## GUI integration

- [ ] Verify X11 and Wayland forwarding through the documented host Docker setup. Virtual Xvfb and headless Weston smokes pass; host-forwarded X11 still fails in this environment, and no host Wayland socket is available.

## Completion gate

- [ ] Review the final diff, run all required gates, commit and push from `main`, then confirm provider CI is green.
