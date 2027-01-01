import subprocess
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
LINUX_TARGETS = (
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
)
FORBIDDEN_PACKAGES = {"winit", "x11-dl", "wgpu"}
FORBIDDEN_WAYLAND_FEATURES = {
    'wayland-backend feature "client_system"',
    'wayland-sys feature "client"',
    'wayland-sys feature "dlopen"',
}


class LinuxGuiDependencyTests(unittest.TestCase):
    def test_linux_dependency_trees_exclude_dynamic_or_gpu_backends(self):
        for target in LINUX_TARGETS:
            with self.subTest(target=target):
                result = subprocess.run(
                    [
                        "cargo",
                        "tree",
                        "--workspace",
                        "--all-features",
                        "--target",
                        target,
                        "-e",
                        "normal,features",
                    ],
                    cwd=ROOT,
                    check=True,
                    capture_output=True,
                    text=True,
                )
                package_names = {
                    line.strip().split(" v", maxsplit=1)[0].lstrip("├── └── │   ")
                    for line in result.stdout.splitlines()
                    if " v" in line
                }
                self.assertTrue(
                    FORBIDDEN_PACKAGES.isdisjoint(package_names),
                    f"{target} includes forbidden packages: "
                    f"{sorted(FORBIDDEN_PACKAGES.intersection(package_names))}",
                )
                for feature in FORBIDDEN_WAYLAND_FEATURES:
                    self.assertNotIn(feature, result.stdout, f"{target} enables {feature}")


if __name__ == "__main__":
    unittest.main()
