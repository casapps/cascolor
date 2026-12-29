#!/usr/bin/env python3

from __future__ import annotations

import json
import os
import pathlib
import sys
import urllib.error
import urllib.parse
import urllib.request


def request(
    method: str,
    url: str,
    token: str,
    auth_name: str,
    auth_prefix: str,
    payload: bytes | None = None,
    content_type: str = "application/json",
) -> bytes:
    headers = {
        auth_name: f"{auth_prefix}{token}",
        "Accept": "application/json",
        "Content-Type": content_type,
        "User-Agent": "cascolor-release-publisher",
    }
    req = urllib.request.Request(url, data=payload, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as response:
            return response.read()
    except urllib.error.HTTPError as error:
        detail = error.read(2048).decode("utf-8", errors="replace")
        raise RuntimeError(f"release API returned HTTP {error.code}: {detail}") from None
    except urllib.error.URLError as error:
        raise RuntimeError(f"release API request failed: {error.reason}") from None


def json_request(
    method: str,
    url: str,
    token: str,
    auth_name: str,
    auth_prefix: str,
    body: dict[str, object] | None = None,
) -> dict[str, object]:
    payload = json.dumps(body).encode() if body is not None else None
    result = request(method, url, token, auth_name, auth_prefix, payload)
    return json.loads(result) if result else {}


def multipart(name: str, path: pathlib.Path) -> tuple[bytes, str]:
    boundary = "cascolor-release-boundary-7d7c98d9"
    filename = path.name.replace('"', "")
    body = (
        f"--{boundary}\r\n"
        f'Content-Disposition: form-data; name="{name}"; filename="{filename}"\r\n'
        "Content-Type: application/octet-stream\r\n\r\n"
    ).encode() + path.read_bytes() + f"\r\n--{boundary}--\r\n".encode()
    return body, f"multipart/form-data; boundary={boundary}"


def publish_github(
    api: str, owner: str, repo: str, tag: str, notes: str, assets: list[pathlib.Path], token: str
) -> None:
    root = f"{api}/repos/{urllib.parse.quote(owner)}/{urllib.parse.quote(repo)}"
    auth_name, auth_prefix = "Authorization", "Bearer "
    try:
        old = json_request("GET", f"{root}/releases/tags/{urllib.parse.quote(tag)}", token, auth_name, auth_prefix)
        json_request("DELETE", f"{root}/releases/{old['id']}", token, auth_name, auth_prefix)
    except RuntimeError as error:
        if "HTTP 404" not in str(error):
            raise
    release = json_request(
        "POST",
        f"{root}/releases",
        token,
        auth_name,
        auth_prefix,
        {"tag_name": tag, "name": tag, "body": notes, "draft": False, "prerelease": False},
    )
    upload_root = str(release["upload_url"]).split("{", 1)[0]
    for asset in assets:
        url = f"{upload_root}?{urllib.parse.urlencode({'name': asset.name})}"
        request("POST", url, token, auth_name, auth_prefix, asset.read_bytes(), "application/octet-stream")


def publish_gitea(
    api: str, owner: str, repo: str, tag: str, notes: str, assets: list[pathlib.Path], token: str
) -> None:
    root = f"{api}/repos/{urllib.parse.quote(owner)}/{urllib.parse.quote(repo)}"
    auth_name, auth_prefix = "Authorization", "token "
    try:
        old = json_request("GET", f"{root}/releases/tags/{urllib.parse.quote(tag)}", token, auth_name, auth_prefix)
        json_request("DELETE", f"{root}/releases/{old['id']}", token, auth_name, auth_prefix)
    except RuntimeError as error:
        if "HTTP 404" not in str(error):
            raise
    release = json_request(
        "POST",
        f"{root}/releases",
        token,
        auth_name,
        auth_prefix,
        {"tag_name": tag, "name": tag, "body": notes, "draft": False, "prerelease": False},
    )
    for asset in assets:
        url = f"{root}/releases/{release['id']}/assets?{urllib.parse.urlencode({'name': asset.name})}"
        request("POST", url, token, auth_name, auth_prefix, asset.read_bytes(), "application/octet-stream")


def publish_gitlab(
    api: str, project: str, tag: str, notes: str, assets: list[pathlib.Path], token: str
) -> None:
    encoded_project = urllib.parse.quote(project, safe="")
    root = f"{api}/projects/{encoded_project}"
    auth_name, auth_prefix = "PRIVATE-TOKEN", ""
    try:
        json_request(
            "GET", f"{root}/releases/{urllib.parse.quote(tag)}", token, auth_name, auth_prefix
        )
        json_request("DELETE", f"{root}/releases/{urllib.parse.quote(tag)}", token, auth_name, auth_prefix)
    except RuntimeError as error:
        if "HTTP 404" not in str(error):
            raise
    links = []
    base_url = api.split("/api/v4", 1)[0]
    for asset in assets:
        payload, content_type = multipart("file", asset)
        response = request("POST", f"{root}/uploads", token, auth_name, auth_prefix, payload, content_type)
        uploaded = json.loads(response)
        links.append({
            "name": asset.name,
            "url": urllib.parse.urljoin(base_url, str(uploaded["url"])),
            "link_type": "other",
        })
    json_request(
        "POST",
        f"{root}/releases",
        token,
        auth_name,
        auth_prefix,
        {"tag_name": tag, "name": tag, "description": notes, "assets": {"links": links}},
    )


def main() -> int:
    token = os.environ.get("RELEASE_TOKEN", "")
    project_url = os.environ.get("PROJECT_URL", "").rstrip("/")
    tag = os.environ.get("TAG_NAME", "")
    asset_dir = pathlib.Path(os.environ.get("RELEASE_ASSET_DIR", "release-assets"))
    if not token or not project_url or not tag or not asset_dir.is_dir():
        raise RuntimeError("release token, project URL, tag, and release asset directory are required")
    parsed = urllib.parse.urlsplit(project_url)
    project = parsed.path.strip("/")
    parts = project.split("/")
    if len(parts) < 2:
        raise RuntimeError("project URL must include its organization and repository path")
    owner, repo = parts[-2], parts[-1]
    host = (parsed.hostname or "").lower()
    assets = sorted(path for path in asset_dir.iterdir() if path.is_file())
    notes_path = asset_dir / "RELEASE_NOTES.md"
    if not assets or not notes_path.is_file():
        raise RuntimeError("release assets and RELEASE_NOTES.md must exist before publication")
    notes = notes_path.read_text(encoding="utf-8")
    if host == "github.com":
        publish_github("https://api.github.com", owner, repo, tag, notes, assets, token)
    elif host == "gitlab.com" or "gitlab" in host:
        publish_gitlab(f"{parsed.scheme}://{parsed.netloc}/api/v4", project, tag, notes, assets, token)
    else:
        publish_gitea(f"{parsed.scheme}://{parsed.netloc}/api/v1", owner, repo, tag, notes, assets, token)
    print(f"Published {len(assets)} release assets for {tag}.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, KeyError, ValueError) as error:
        print(f"release publication failed: {error}", file=sys.stderr)
        sys.exit(1)
