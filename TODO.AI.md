# AI Task Tracking

- Build the macOS x86_64 and ARM64 release binaries with a maintained Docker
  toolchain image that includes AppKit, CoreGraphics, CoreVideo, Carbon,
  ApplicationServices, and OpenGL framework stubs, then rerun `make release`
  to create the complete SBOM and aggregate checksum manifests.
- Verify FreeBSD static linkage with a native FreeBSD toolchain. The available
  Zig cross sysroot requires dynamic FreeBSD libc, and `+crt-static` still
  produced references to system `libc`, `libthr`, and `libm`.
