import importlib.util
import json
import pathlib
import tempfile
import unittest
from unittest.mock import patch


ROOT = pathlib.Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "release_publisher", ROOT / "scripts" / "publish-release.py"
)
publisher = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(publisher)
LICENSE_SPEC = importlib.util.spec_from_file_location(
    "license_drift", ROOT / "scripts" / "check-license-drift.py"
)
license_drift = importlib.util.module_from_spec(LICENSE_SPEC)
LICENSE_SPEC.loader.exec_module(license_drift)


class ReleasePublisherTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="cascolor-publisher-")
        root = pathlib.Path(self.temp.name)
        self.assets = [root / "cascolor-linux-amd64", root / "sha256.txt"]
        for asset in self.assets:
            asset.write_text("release fixture\n", encoding="utf-8")

    def tearDown(self):
        self.temp.cleanup()

    def test_github_creates_release_and_uploads_each_asset(self):
        replies = [
            RuntimeError("release API returned HTTP 404: missing"),
            {"id": 7, "upload_url": "https://uploads.example/releases/7/assets{?name,label}"},
        ]

        def json_reply(method, url, token, auth_name, auth_prefix, body=None):
            value = replies.pop(0)
            if isinstance(value, Exception):
                raise value
            return value

        with patch.object(publisher, "json_request", side_effect=json_reply) as json_call, patch.object(
            publisher, "request", return_value=b"{}"
        ) as upload_call:
            publisher.publish_github(
                "https://api.github.com", "casapps", "cascolor", "1.2.3", "notes", self.assets, "secret"
            )
        self.assertEqual(json_call.call_args_list[1].args[0], "POST")
        self.assertEqual(json_call.call_args_list[1].args[5]["tag_name"], "1.2.3")
        self.assertEqual(upload_call.call_count, 2)
        self.assertTrue(all(call.args[2] == "secret" for call in upload_call.call_args_list))

    def test_gitea_uses_release_attachment_endpoint(self):
        replies = [
            RuntimeError("release API returned HTTP 404: missing"),
            {"id": 9},
        ]

        def json_reply(*args):
            value = replies.pop(0)
            if isinstance(value, Exception):
                raise value
            return value

        with patch.object(publisher, "json_request", side_effect=json_reply), patch.object(
            publisher, "request", return_value=b"{}"
        ) as upload_call:
            publisher.publish_gitea(
                "https://forge.example/api/v1", "group", "cascolor", "1.2.3", "notes", self.assets, "secret"
            )
        self.assertIn("/releases/9/assets?name=", upload_call.call_args_list[0].args[1])

    def test_gitlab_uploads_assets_and_attaches_links(self):
        def json_reply(method, url, token, auth_name, auth_prefix, body=None):
            if method == "GET":
                raise RuntimeError("release API returned HTTP 404: missing")
            return {}

        upload_replies = iter(
            [json.dumps({"url": "/uploads/one"}).encode(), json.dumps({"url": "/uploads/two"}).encode()]
        )

        with patch.object(publisher, "json_request", side_effect=json_reply) as json_call, patch.object(
            publisher, "request", side_effect=lambda *args: next(upload_replies)
        ) as upload_call:
            publisher.publish_gitlab(
                "https://gitlab.com/api/v4", "group/cascolor", "1.2.3", "notes", self.assets, "secret"
            )
        self.assertEqual(upload_call.call_count, 2)
        release_call = json_call.call_args_list[-1]
        self.assertEqual(release_call.args[0], "POST")
        links = release_call.args[5]["assets"]["links"]
        self.assertEqual(links[0]["url"], "https://gitlab.com/uploads/one")
        self.assertEqual(len(links), 2)


class LicenseDriftTests(unittest.TestCase):
    def test_normalize_converts_line_endings_and_trailing_whitespace(self):
        self.assertEqual(
            license_drift.normalize(b"first  \r\nsecond\t\r\n\r\n"),
            "first\nsecond\n",
        )

    def test_generated_region_includes_marker_and_requires_one_marker(self):
        document = b"License text\n<!-- GENERATED: third-party crate attributions -->\nbody\n"
        self.assertEqual(
            license_drift.generated_region(document),
            b"<!-- GENERATED: third-party crate attributions -->\nbody\n",
        )
        with self.assertRaises(ValueError):
            license_drift.generated_region(b"no marker\n")

    def test_check_matches_normalized_cargo_about_output(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "LICENSE.md").write_bytes(
                b"License text\n<!-- GENERATED: third-party crate attributions -->\r\n"
                b"\r\n# Third-Party Crate Attributions\r\n\r\n"
                b"## MIT License\r\n\r\n- crate 1.0\r\n\r\nMIT text  \r\n"
            )
            result = type(
                "Result",
                (),
                {
                    "stdout": (
                        b"<!-- GENERATED: third-party crate attributions -->\n\n"
                        b"# Third-Party Crate Attributions\n\n"
                        b"## MIT License\n\n- crate 1.0\n\nMIT text\n"
                    )
                },
            )()
            with patch.object(license_drift.subprocess, "run", return_value=result) as run:
                self.assertEqual(license_drift.check(root), 0)
            self.assertEqual(
                run.call_args.args[0],
                ["cargo", "about", "generate", "--all-features", "about.hbs"],
            )

    def test_check_accepts_reordered_and_regrouped_license_sections(self):
        marker = "<!-- GENERATED: third-party crate attributions -->"
        header = f"{marker}\n\n# Third-Party Crate Attributions\n"
        committed = (
            header
            + "\n## Apache License 2.0\n\n- alpha 1.0\n\nApache text\n"
            + "\n## Apache License 2.0\n\n- beta 2.0\n\nApache text\n"
            + "\n## MIT License\n\n- gamma 3.0\n\nMIT text\n"
        )
        generated = (
            header
            + "\n## MIT License\n\n- gamma 3.0\n\nMIT text\n"
            + "\n## Apache License 2.0\n\n- beta 2.0\n- alpha 1.0\n\nApache text\n"
        )
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "LICENSE.md").write_text(committed, encoding="utf-8")
            result = type("Result", (), {"stdout": generated.encode("utf-8")})()
            with patch.object(license_drift.subprocess, "run", return_value=result):
                self.assertEqual(license_drift.check(root), 0)

    def test_check_rejects_changed_license_text(self):
        marker = "<!-- GENERATED: third-party crate attributions -->"
        content = (
            f"{marker}\n\n# Third-Party Crate Attributions\n\n"
            "## MIT License\n\n- crate 1.0\n\nMIT text\n"
        )
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "LICENSE.md").write_text(content, encoding="utf-8")
            changed = content.replace("MIT text", "changed license text").encode("utf-8")
            result = type(
                "Result",
                (),
                {"stdout": changed},
            )()
            with patch.object(license_drift.subprocess, "run", return_value=result):
                self.assertEqual(license_drift.check(root), 1)


if __name__ == "__main__":
    unittest.main()
