#!/usr/bin/env python3

from __future__ import annotations

import pathlib
import re
import sys


ROOT = pathlib.Path(__file__).resolve().parent.parent
ACTION = re.compile(r"^\s*uses:\s*([^\s#]+)")
IMAGE = re.compile(r"^\s*image:\s*([^\s,#]+)", re.IGNORECASE)
SERVICE_IMAGE = re.compile(r"^\s*-\s*name:\s*([^\s,#]+)", re.IGNORECASE)
FROM = re.compile(r"^\s*FROM\s+(.+)$", re.IGNORECASE)
JENKINS_IMAGE = re.compile(r"docker\.image\(\s*(['\"])(.*?)\1\s*\)")
JENKINS_VARIABLE = re.compile(r"docker\.image\(\s*env\.([A-Z0-9_]+)\s*\)")
DIGEST = re.compile(r"@sha256:[0-9a-fA-F]{64}$")
TOOLCHAIN_IMAGE = "casjaysdev/rust:latest"


def workflow_files() -> list[pathlib.Path]:
    roots = [ROOT / ".github", ROOT / ".gitea", ROOT / ".forgejo"]
    files = [path for root in roots if root.exists() for path in root.rglob("*") if path.is_file()]
    files.extend(path for path in [ROOT / ".gitlab-ci.yml", ROOT / "Jenkinsfile"] if path.exists())
    return sorted(set(files))


def dockerfiles() -> list[pathlib.Path]:
    return sorted(path for path in (ROOT / "docker").rglob("Dockerfile*") if path.is_file())


def image_is_pinned(reference: str) -> bool:
    return reference == TOOLCHAIN_IMAGE or bool(DIGEST.search(reference))


def main() -> int:
    errors: list[str] = []
    files = workflow_files()
    jenkins_values: dict[str, str] = {}
    jenkins = ROOT / "Jenkinsfile"
    if jenkins.exists():
        for number, line in enumerate(jenkins.read_text(encoding="utf-8").splitlines(), 1):
            assignment = re.search(r"\b([A-Z][A-Z0-9_]*)\s*=\s*['\"]([^'\"]+)['\"]", line)
            if assignment:
                jenkins_values[assignment.group(1)] = assignment.group(2)

    for path in files:
        relative = path.relative_to(ROOT)
        service_indent: int | None = None
        for number, line in enumerate(path.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
            if line.lstrip().startswith("#"):
                continue
            indentation = len(line) - len(line.lstrip())
            if line.strip() == "services:":
                service_indent = indentation
            elif service_indent is not None and line.strip() and indentation <= service_indent:
                service_indent = None
            action = ACTION.match(line)
            if action:
                reference = action.group(1)
                if reference.startswith("docker://"):
                    image = reference.removeprefix("docker://").strip("'\"")
                    if not image_is_pinned(image):
                        errors.append(f"{relative}:{number}: docker action image is not digest-pinned: {image}")
                elif not re.search(r"@[0-9a-fA-F]{40}$", reference):
                    errors.append(f"{relative}:{number}: action is not pinned to a full commit SHA: {reference}")
            image = IMAGE.match(line)
            if image:
                reference = image.group(1).strip("'\"")
                if not image_is_pinned(reference):
                    errors.append(f"{relative}:{number}: pulled image is not digest-pinned: {reference}")
            service_image = SERVICE_IMAGE.match(line) if service_indent is not None else None
            if service_image:
                reference = service_image.group(1).strip("'\"")
                if not image_is_pinned(reference):
                    errors.append(f"{relative}:{number}: service image is not digest-pinned: {reference}")
            match = JENKINS_IMAGE.search(line)
            if match:
                reference = match.group(2)
                if not image_is_pinned(reference):
                    errors.append(f"{relative}:{number}: Jenkins image is not digest-pinned: {reference}")
            variable = JENKINS_VARIABLE.search(line)
            if variable:
                reference = jenkins_values.get(variable.group(1), "")
                if not reference or not image_is_pinned(reference):
                    errors.append(f"{relative}:{number}: unresolved or unpinned Jenkins image variable {variable.group(1)}")

    for path in dockerfiles():
        relative = path.relative_to(ROOT)
        stages: set[str] = set()
        for number, line in enumerate(path.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
            match = FROM.match(line)
            if not match:
                continue
            parts = [part.strip("'\"") for part in match.group(1).split() if not part.startswith("--")]
            if not parts:
                continue
            reference = parts[0]
            if reference.lower() == "scratch" or reference.lower() in stages:
                continue
            if not image_is_pinned(reference):
                errors.append(f"{relative}:{number}: Dockerfile base image is not digest-pinned: {reference}")
            lowered = [part.lower() for part in parts]
            if "as" in lowered:
                index = lowered.index("as")
                if index + 1 < len(parts):
                    stages.add(parts[index + 1].lower())

    if errors:
        print("::error::Workflow actions and pulled images must be immutable and pinned:")
        print("\n".join(errors))
        return 1
    print("Workflow action and pulled-image policy passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
