# Tests for the demo media manifest validator.
import copy
import hashlib
import importlib.util
import json
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

_CRATE_DIR = Path(__file__).resolve().parents[1]
_VALIDATOR = _CRATE_DIR / "scripts" / "validate_demo_media.py"
_TOUR = _CRATE_DIR / "fixtures" / "demo" / "demo_tour.json"


def _load_validator():
    spec = importlib.util.spec_from_file_location("validate_demo_media", _VALIDATOR)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


validator = _load_validator()


def _load_tour():
    with open(_TOUR, encoding="utf-8") as handle:
        return json.load(handle)


def _build_valid_manifest(tour):
    manifest = {
        "manifest_version": 1,
        "tour_version": tour["tour_version"],
        "framework_commit": "a" * 40,
        "capturing_repository_commit": "b" * 40,
        "screenshots": [],
        "videos": [],
    }
    for scene in tour["scenes"]:
        for platform in scene["platforms"]:
            for checkpoint in scene["checkpoints"]:
                entry = {"platform": platform, "scene_id": scene["id"], "checkpoint_id": checkpoint["id"]}
                for theme in ("light", "dark"):
                    entry[theme] = {
                        "theme": theme,
                        "filename": f"{platform}-{scene['id']}-{checkpoint['id']}-{theme}.png",
                        "alt_text": f"{scene['title']} {checkpoint['id']} {theme}",
                        "width": 1179,
                        "height": 2556,
                        "sha256": "c" * 64,
                    }
                manifest["screenshots"].append(entry)
    for platform in ("ios", "android", "macos", "web"):
        manifest["videos"].append(
            {
                "platform": platform,
                "theme": "light",
                "filename": f"{platform}-demo-tour.mp4",
                "caption": f"{platform} demo tour",
                "width": 1179,
                "height": 2556,
                "duration_seconds": 30,
                "sha256": "d" * 64,
            }
        )
    return manifest


class DemoMediaManifestTest(unittest.TestCase):
    def setUp(self):
        self.tour = _load_tour()
        self.manifest = _build_valid_manifest(self.tour)

    def assert_invalid(self, manifest, tour=None):
        with self.assertRaises(validator.ManifestError):
            validator.validate(manifest, self.tour if tour is None else tour)

    def test_valid_manifest(self):
        self.assertIsNone(validator.validate(self.manifest, self.tour))

    def test_bad_commit(self):
        self.manifest["framework_commit"] = "A" * 40
        self.assert_invalid(self.manifest)
        self.manifest = _build_valid_manifest(self.tour)
        self.manifest["capturing_repository_commit"] = "abc"
        self.assert_invalid(self.manifest)

    def test_bad_checksum(self):
        self.manifest["screenshots"][0]["light"]["sha256"] = "C" * 64
        self.assert_invalid(self.manifest)

    def test_unsafe_filename(self):
        self.manifest["screenshots"][0]["light"]["filename"] = "../ios-loading-loading-light.png"
        self.assert_invalid(self.manifest)

    def test_unknown_scene(self):
        self.manifest["screenshots"][0]["scene_id"] = "no-such-scene"
        self.assert_invalid(self.manifest)

    def test_platform_not_applicable(self):
        entry = copy.deepcopy(self.manifest["screenshots"][0])
        desktop = next(s for s in self.tour["scenes"] if s["id"] == "desktop-tabs")
        checkpoint = desktop["checkpoints"][0]["id"]
        entry.update({"platform": "ios", "scene_id": "desktop-tabs", "checkpoint_id": checkpoint})
        for theme in ("light", "dark"):
            entry[theme]["filename"] = f"ios-desktop-tabs-{checkpoint}-{theme}.png"
        self.manifest["screenshots"].append(entry)
        self.assert_invalid(self.manifest)

    def test_missing_checkpoint(self):
        self.manifest["screenshots"].pop(0)
        self.assert_invalid(self.manifest)

    def test_duplicate_screenshot(self):
        self.manifest["screenshots"].append(copy.deepcopy(self.manifest["screenshots"][0]))
        self.assert_invalid(self.manifest)

    def test_bad_theme(self):
        self.manifest["screenshots"][0]["light"]["theme"] = "dark"
        self.assert_invalid(self.manifest)

    def test_missing_alt_text(self):
        self.manifest["screenshots"][0]["dark"]["alt_text"] = ""
        self.assert_invalid(self.manifest)

    def test_invalid_dimensions(self):
        self.manifest["screenshots"][0]["light"]["width"] = 0
        self.assert_invalid(self.manifest)
        self.manifest = _build_valid_manifest(self.tour)
        self.manifest["videos"][0]["height"] = True
        self.assert_invalid(self.manifest)

    def test_video_duration_below_20(self):
        self.manifest["videos"][0]["duration_seconds"] = 19
        self.assert_invalid(self.manifest)

    def test_video_duration_above_40(self):
        self.manifest["videos"][0]["duration_seconds"] = 41
        self.assert_invalid(self.manifest)

    def test_missing_video(self):
        self.manifest["videos"].pop()
        self.assert_invalid(self.manifest)

    def test_optional_https_url(self):
        self.manifest["screenshots"][0]["light"]["url"] = "https://example.com/ios-loading-loading-light.png"
        self.assertIsNone(validator.validate(self.manifest, self.tour))
        self.manifest["screenshots"][0]["light"]["url"] = "http://example.com/ios-loading-loading-light.png"
        self.assert_invalid(self.manifest)
        self.manifest = _build_valid_manifest(self.tour)
        self.manifest["videos"][0]["url"] = "not-a-url"
        self.assert_invalid(self.manifest)

    def test_unknown_field_and_wrong_version(self):
        self.manifest["extra"] = 1
        self.assert_invalid(self.manifest)
        self.manifest = _build_valid_manifest(self.tour)
        self.manifest["manifest_version"] = 2
        self.assert_invalid(self.manifest)

    def _write_media(self, directory, manifest):
        hashes = {}
        for entry in manifest["screenshots"]:
            for theme in ("light", "dark"):
                data = f"{entry['platform']}-{entry['scene_id']}-{entry['checkpoint_id']}-{theme}".encode()
                hashes[entry[theme]["filename"]] = hashlib.sha256(data).hexdigest()
                Path(directory, entry[theme]["filename"]).write_bytes(data)
        for video in manifest["videos"]:
            data = f"{video['platform']}-video".encode()
            hashes[video["filename"]] = hashlib.sha256(data).hexdigest()
            Path(directory, video["filename"]).write_bytes(data)
        return hashes

    def _apply_hashes(self, manifest, hashes):
        for entry in manifest["screenshots"]:
            for theme in ("light", "dark"):
                entry[theme]["sha256"] = hashes[entry[theme]["filename"]]
        for video in manifest["videos"]:
            video["sha256"] = hashes[video["filename"]]

    def test_media_dir_success(self):
        with TemporaryDirectory() as directory:
            hashes = self._write_media(directory, self.manifest)
            self._apply_hashes(self.manifest, hashes)
            self.assertIsNone(validator.validate(self.manifest, self.tour, media_dir=directory))

    def test_media_dir_hash_mismatch(self):
        with TemporaryDirectory() as directory:
            hashes = self._write_media(directory, self.manifest)
            self._apply_hashes(self.manifest, hashes)
            self.manifest["screenshots"][0]["light"]["sha256"] = "e" * 64
            self.assert_invalid(self.manifest) if False else None
            with self.assertRaises(validator.ManifestError):
                validator.validate(self.manifest, self.tour, media_dir=directory)

    def test_media_dir_missing_file(self):
        with TemporaryDirectory() as directory:
            hashes = self._write_media(directory, self.manifest)
            self._apply_hashes(self.manifest, hashes)
            Path(directory, self.manifest["screenshots"][0]["light"]["filename"]).unlink()
            with self.assertRaises(validator.ManifestError):
                validator.validate(self.manifest, self.tour, media_dir=directory)

    def test_cli_valid_and_invalid(self):
        with TemporaryDirectory() as directory:
            manifest_path = Path(directory) / "manifest.json"
            manifest_path.write_text(json.dumps(self.manifest), encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(_VALIDATOR), str(manifest_path), "--tour", str(_TOUR)],
                capture_output=True, text=True,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("ok: demo media manifest is valid", result.stdout)
            bad = copy.deepcopy(self.manifest)
            bad["framework_commit"] = "bad"
            manifest_path.write_text(json.dumps(bad), encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(_VALIDATOR), str(manifest_path), "--tour", str(_TOUR)],
                capture_output=True, text=True,
            )
            self.assertEqual(result.returncode, 1)
            self.assertIn("error:", result.stderr)
            self.assertNotIn("Traceback", result.stderr)


if __name__ == "__main__":
    unittest.main()
