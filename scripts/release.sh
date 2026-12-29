#!/usr/bin/env bash

set -euo pipefail

readonly release_dir=/project-tmp/rust/release
readonly run_root=/project-tmp/runs
readonly project_name="${PROJECT_NAME:?PROJECT_NAME is required}"
run_dir="$(mktemp -d "$run_root/${PROJECT_NAME}-release-XXXXXX")"
readonly run_dir
trap 'rm -r -- "$run_dir"' EXIT

if [ "$(du -sm "$CARGO_TARGET_DIR" | cut -f1)" -ge "${CARGO_TARGET_MAX_MB:-40960}" ]; then
  cargo clean
fi

__build_default_target() {
  local target="$1"

  if [ "$target" = x86_64-unknown-linux-musl ]; then
    cargo --config .cargo/release-paths.toml build --release --target "$target"
  else
    cargo --config .cargo/release-paths.toml zigbuild --release --target "$target"
  fi
}

__check_windows_imports() {
  local binary="$1"
  local dependency
  local imports

  imports="$(llvm23-objdump -p "$binary" | awk '/DLL Name:/ {print tolower($3)}')"
  for dependency in $imports; do
    case "$dependency" in
    kernel32.dll | advapi32.dll | bcrypt.dll | bcryptprimitives.dll | ntdll.dll | user32.dll | gdi32.dll | shell32.dll | ole32.dll | oleaut32.dll | combase.dll | rpcrt4.dll | ws2_32.dll | ucrtbase.dll | msvcrt.dll | winmm.dll | version.dll | shcore.dll | dwmapi.dll | imm32.dll | opengl32.dll | uxtheme.dll)
      ;;
    api-ms-win-*.dll | ext-ms-win-*.dll)
      ;;
    *)
      printf 'Unexpected Windows dependency in %s: %s\n' "$binary" "$dependency" >&2
      return 1
      ;;
    esac
  done
}

__check_macos_dependencies() {
  local binary="$1"
  local dependency
  local dependencies

  dependencies="$(llvm23-otool -L "$binary" | sed -n '2,$s/ (compatibility.*//p')"
  for dependency in $dependencies; do
    case "$dependency" in
    /System/Library/* | /usr/lib/*) ;;
    *)
      printf 'Unexpected macOS dependency in %s: %s\n' "$binary" "$dependency" >&2
      return 1
      ;;
    esac
  done
}

mkdir -p "$release_dir"
for target in \
  x86_64-unknown-linux-musl aarch64-unknown-linux-musl \
  x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm \
  x86_64-apple-darwin aarch64-apple-darwin x86_64-unknown-freebsd; do
  printf 'Building default artifact for %s\n' "$target"
  __build_default_target "$target"
  case "$target" in
  x86_64-unknown-linux-musl) output="$project_name-linux-amd64" ;;
  aarch64-unknown-linux-musl) output="$project_name-linux-arm64" ;;
  x86_64-pc-windows-gnu) output="$project_name-windows-amd64.exe" ;;
  aarch64-pc-windows-gnullvm) output="$project_name-windows-arm64.exe" ;;
  x86_64-apple-darwin) output="$project_name-darwin-amd64" ;;
  aarch64-apple-darwin) output="$project_name-darwin-arm64" ;;
  x86_64-unknown-freebsd) output="$project_name-freebsd-amd64" ;;
  esac
  binary="$CARGO_TARGET_DIR/$target/release/$project_name"
  case "$target" in *windows*) binary="$binary.exe" ;; esac
  case "$target" in
  *-unknown-linux-musl)
    if readelf -d "$binary" | grep -q -- NEEDED || readelf -l "$binary" | grep -q -- INTERP; then
      printf 'Unexpected dynamic dependency in %s\n' "$target" >&2
      exit 1
    fi
    ;;
  *-apple-darwin)
    __check_macos_dependencies "$binary"
    ;;
  *-unknown-freebsd)
    dependencies="$(readelf -d "$binary" | sed -n 's/.*Shared library: \[\([^]]*\)\].*/\1/p')"
    for dependency in $dependencies; do
      case "$dependency" in
      libc.so.* | libthr.so.* | libm.so.* | libutil.so.* | libgcc_s.so.*) ;;
      *)
        printf 'Unexpected FreeBSD dependency in %s: %s\n' "$binary" "$dependency" >&2
        exit 1
        ;;
      esac
    done
    ;;
  *windows*)
    __check_windows_imports "$binary"
    ;;
  esac
  cp "$binary" "$release_dir/$output"
done

for target in \
  x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu \
  x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm \
  x86_64-apple-darwin aarch64-apple-darwin; do
  printf 'Building GUI artifact for %s\n' "$target"
  if [ "$target" = x86_64-pc-windows-gnu ]; then
    cargo build --release --features gui --target "$target"
  else
    cargo zigbuild --release --features gui --target "$target"
  fi
  case "$target" in
  x86_64-unknown-linux-gnu) output="$project_name-gui-linux-amd64" ;;
  aarch64-unknown-linux-gnu) output="$project_name-gui-linux-arm64" ;;
  x86_64-pc-windows-gnu) output="$project_name-gui-windows-amd64.exe" ;;
  aarch64-pc-windows-gnullvm) output="$project_name-gui-windows-arm64.exe" ;;
  x86_64-apple-darwin) output="$project_name-gui-darwin-amd64" ;;
  aarch64-apple-darwin) output="$project_name-gui-darwin-arm64" ;;
  esac
  binary="$CARGO_TARGET_DIR/$target/release/$project_name"
  case "$target" in *windows*) binary="$binary.exe" ;; esac
  case "$target" in
  *-unknown-linux-gnu)
    dependencies="$(readelf -d "$binary" | sed -n 's/.*Shared library: \[\([^]]*\)\].*/\1/p')"
    for dependency in $dependencies; do
      case "$dependency" in
      libc.so.6 | libm.so.6 | libdl.so.2 | libpthread.so.0 | librt.so.1 | libgcc_s.so.1 | ld-linux-x86-64.so.2 | ld-linux-aarch64.so.1) ;;
      *)
        printf 'Unexpected Linux GUI dependency in %s: %s\n' "$binary" "$dependency" >&2
        exit 1
        ;;
      esac
    done
    ;;
  *-apple-darwin)
    __check_macos_dependencies "$binary"
    ;;
  *windows*)
    __check_windows_imports "$binary"
    ;;
  esac
  cp "$binary" "$release_dir/$output"
done

cp Cargo.toml Cargo.lock build.rs about.toml "$run_dir/"
cp -R src "$run_dir/src"
cargo cyclonedx --manifest-path "$run_dir/Cargo.toml" --format json --override-filename bom
cp "$run_dir/bom.json" "$release_dir/$project_name-bom.json"
previous_tag="$(git describe --tags --abbrev=0 HEAD^ 2>/dev/null || true)"
if [ -n "$previous_tag" ]; then
  git log --no-merges --format='- %s (%h)' "$previous_tag..HEAD" >"$release_dir/RELEASE_NOTES.md"
else
  git log -n 100 --no-merges --format='- %s (%h)' HEAD >"$release_dir/RELEASE_NOTES.md"
fi
if grep -nE -- '\$\{|\{\{|\{(project_name|project_org|version)\}' "$release_dir/RELEASE_NOTES.md"; then
  printf 'Release notes contain an unexpanded variable or project placeholder.\n' >&2
  exit 1
fi
find "$release_dir" -maxdepth 1 -type f -print | sed 's|.*/||' | sort >"$run_dir/release-assets.list"
(cd "$release_dir" && xargs sha256sum <"$run_dir/release-assets.list" >sha256.txt)
(cd "$release_dir" && xargs sha512sum <"$run_dir/release-assets.list" >sha512.txt)
