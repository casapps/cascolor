#!/usr/bin/env python3
"""Check that the committed third-party license block matches cargo-about."""

import difflib
import pathlib
import subprocess
import sys


MARKER = b"<!-- GENERATED: third-party crate attributions -->"


def normalize(data):
    text = data.decode("utf-8").replace("\r\n", "\n").replace("\r", "\n")
    return "\n".join(line.rstrip(" \t") for line in text.split("\n")).rstrip("\n") + "\n"


def generated_region(data):
    lines = data.splitlines(keepends=True)
    matches = [index for index, line in enumerate(lines) if line.strip() == MARKER]
    if len(matches) != 1:
        raise ValueError("LICENSE.md must contain exactly one generated attribution marker")
    return b"".join(lines[matches[0] :])


def canonicalize_attributions(data):
    lines = normalize(data).splitlines()
    starts = [index for index, line in enumerate(lines) if line.startswith("## ")]
    if not starts:
        raise ValueError("generated attribution region has no license sections")

    prefix = "\n".join(lines[: starts[0]]).rstrip()
    groups = {}
    for position, start in enumerate(starts):
        end = starts[position + 1] if position + 1 < len(starts) else len(lines)
        heading = lines[start]
        section = lines[start + 1 : end]
        index = 0
        while index < len(section) and not section[index]:
            index += 1

        used_by = []
        while index < len(section) and section[index].startswith("- "):
            used_by.append(section[index])
            index += 1
        if not used_by:
            raise ValueError(f"license section has no crate attributions: {heading}")

        while index < len(section) and not section[index]:
            index += 1
        text = "\n".join(section[index:]).strip()
        key = (heading, text)
        groups.setdefault(key, set()).update(used_by)

    output = [prefix, ""] if prefix else []
    for (heading, text), used_by in sorted(groups.items()):
        output.extend((heading, "", *sorted(used_by), "", text))
    return "\n".join(output).rstrip() + "\n"


def check(root):
    root = pathlib.Path(root)
    result = subprocess.run(
        ["cargo", "about", "generate", "--all-features", "about.hbs"],
        cwd=root,
        check=True,
        stdout=subprocess.PIPE,
    )
    committed = canonicalize_attributions(generated_region((root / "LICENSE.md").read_bytes()))
    generated = canonicalize_attributions(result.stdout)
    if committed == generated:
        print("Generated license attributions match LICENSE.md")
        return 0
    diff = difflib.unified_diff(
        committed.splitlines(), generated.splitlines(),
        fromfile="LICENSE.md generated region", tofile="cargo-about output", lineterm="",
    )
    print("\n".join(diff), file=sys.stderr)
    return 1


if __name__ == "__main__":
    try:
        raise SystemExit(check(pathlib.Path(__file__).resolve().parents[1]))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"license drift check failed: {error}", file=sys.stderr)
        raise SystemExit(1)
