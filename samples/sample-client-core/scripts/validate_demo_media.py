import argparse
import hashlib
import json
import math
import re
import sys
from pathlib import Path
from urllib.parse import urlparse

PLATFORMS = ("ios", "android", "macos", "web")
THEMES = ("light", "dark")
COMMIT_RE = re.compile(r"^[0-9a-f]{40}$")
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")


class ManifestError(ValueError):
    pass


def _fail(message):
    raise ManifestError(message)


def _is_int(value):
    return isinstance(value, int) and not isinstance(value, bool)


def _is_number(value):
    return (isinstance(value, (int, float)) and not isinstance(value, bool))


def _check_keys(obj, required, optional, where):
    if not isinstance(obj, dict):
        _fail(f"{where} must be an object")
    keys = set(obj)
    if keys - set(required) - set(optional):
        _fail(f"{where} has unknown fields: {sorted(keys - set(required) - set(optional))}")
    if set(required) - keys:
        _fail(f"{where} is missing fields: {sorted(set(required) - keys)}")


def _check_non_empty_string(value, where):
    if not isinstance(value, str) or not value.strip():
        _fail(f"{where} must be a non-empty string")


def _check_positive_int(value, where):
    if not _is_int(value) or value <= 0:
        _fail(f"{where} must be a positive integer")


def _check_sha256(value, where):
    if not isinstance(value, str) or not SHA256_RE.match(value):
        _fail(f"{where} must be 64 lowercase hex characters")


def _check_url(value, where):
    if not isinstance(value, str) or not value or any(ch.isspace() for ch in value):
        _fail(f"{where} must be a valid https URL")
    parsed = urlparse(value)
    if parsed.scheme != "https" or not parsed.netloc:
        _fail(f"{where} must be a valid https URL")


def _check_optional_url(obj, where):
    if "url" in obj:
        _check_url(obj["url"], f"{where}.url")


def _tour_contract(tour):
    if not isinstance(tour, dict):
        _fail("tour must be an object")
    contract = tour.get("media_manifest")
    if not isinstance(contract, dict):
        _fail("tour media_manifest must be an object")
    _check_keys(
        contract,
        [
            "manifest_version",
            "themes",
            "screenshot_extension",
            "screenshot_filename_pattern",
            "video_filename_pattern",
            "video_min_duration_seconds",
            "video_max_duration_seconds",
            "required_fields",
        ],
        [],
        "tour media_manifest",
    )
    if not _is_int(contract["manifest_version"]) or contract["manifest_version"] != 1:
        _fail("tour media_manifest manifest_version must be 1")
    if contract["themes"] != ["light", "dark"]:
        _fail("tour media_manifest themes must be [\"light\", \"dark\"]")
    if contract["screenshot_extension"] != ".png":
        _fail("tour media_manifest screenshot_extension must be .png")
    if not isinstance(contract["screenshot_filename_pattern"], str) or not contract["screenshot_filename_pattern"]:
        _fail("tour media_manifest screenshot_filename_pattern must be a non-empty string")
    if not isinstance(contract["video_filename_pattern"], str) or not contract["video_filename_pattern"]:
        _fail("tour media_manifest video_filename_pattern must be a non-empty string")
    if not _is_number(contract["video_min_duration_seconds"]) or not _is_number(contract["video_max_duration_seconds"]):
        _fail("tour media_manifest video duration bounds must be numbers")
    if not isinstance(contract["required_fields"], list) or not contract["required_fields"]:
        _fail("tour media_manifest required_fields must be a non-empty list")
    tour_version = tour.get("tour_version")
    if not _is_int(tour_version):
        _fail("tour tour_version must be an integer")
    scenes = tour.get("scenes")
    if not isinstance(scenes, list) or not scenes:
        _fail("tour scenes must be a non-empty list")
    scene_map = {}
    for scene in scenes:
        if not isinstance(scene, dict):
            _fail("tour scene must be an object")
        scene_id = scene.get("id")
        if not isinstance(scene_id, str) or not scene_id:
            _fail("tour scene id must be a non-empty string")
        if scene_id in scene_map:
            _fail(f"duplicate tour scene id: {scene_id}")
        platforms = scene.get("platforms")
        if not isinstance(platforms, list) or not platforms or any(p not in PLATFORMS for p in platforms):
            _fail(f"tour scene {scene_id} platforms must be a non-empty list of known platforms")
        checkpoints = scene.get("checkpoints")
        if not isinstance(checkpoints, list) or not checkpoints:
            _fail(f"tour scene {scene_id} checkpoints must be a non-empty list")
        checkpoint_ids = []
        for checkpoint in checkpoints:
            if not isinstance(checkpoint, dict) or not isinstance(checkpoint.get("id"), str) or not checkpoint.get("id"):
                _fail(f"tour scene {scene_id} checkpoint id must be a non-empty string")
            checkpoint_ids.append(checkpoint["id"])
        scene_map[scene_id] = {"platforms": list(platforms), "checkpoints": checkpoint_ids}
    return contract, tour_version, scene_map


def _validate_asset(asset, theme, where, contract, platform, scene_id, checkpoint_id, filename_pattern):
    _check_keys(asset, ["theme", "filename", "alt_text", "width", "height", "sha256"], ["url"], where)
    if asset["theme"] != theme:
        _fail(f"{where}.theme must be {theme!r}")
    expected = filename_pattern.format(platform=platform, scene_id=scene_id, checkpoint_id=checkpoint_id, theme=theme)
    if asset["filename"] != expected:
        _fail(f"{where}.filename must be {expected!r}")
    _check_non_empty_string(asset["alt_text"], f"{where}.alt_text")
    _check_positive_int(asset["width"], f"{where}.width")
    _check_positive_int(asset["height"], f"{where}.height")
    _check_sha256(asset["sha256"], f"{where}.sha256")
    _check_optional_url(asset, where)


def _validate_video(video, where, contract):
    _check_keys(
        video,
        ["platform", "theme", "filename", "caption", "width", "height", "duration_seconds", "sha256"],
        ["url"],
        where,
    )
    platform = video["platform"]
    if platform not in PLATFORMS:
        _fail(f"{where}.platform must be one of {list(PLATFORMS)}")
    if video["theme"] not in THEMES:
        _fail(f"{where}.theme must be light or dark")
    expected = contract["video_filename_pattern"].format(platform=platform)
    if video["filename"] != expected:
        _fail(f"{where}.filename must be {expected!r}")
    _check_non_empty_string(video["caption"], f"{where}.caption")
    _check_positive_int(video["width"], f"{where}.width")
    _check_positive_int(video["height"], f"{where}.height")
    duration = video["duration_seconds"]
    if not _is_number(duration) or not math.isfinite(duration):
        _fail(f"{where}.duration_seconds must be a finite number")
    if duration < contract["video_min_duration_seconds"] or duration > contract["video_max_duration_seconds"]:
        _fail(f"{where}.duration_seconds must be between {contract['video_min_duration_seconds']} and {contract['video_max_duration_seconds']}")
    _check_sha256(video["sha256"], f"{where}.sha256")
    _check_optional_url(video, where)


def _verify_media_dir(media_dir, assets):
    base = Path(media_dir).resolve()
    if not base.is_dir():
        _fail(f"media directory does not exist: {media_dir}")
    for filename, expected_hash in assets:
        candidate = (base / filename).resolve()
        if not candidate.is_relative_to(base):
            _fail(f"media file escapes media directory: {filename}")
        if not candidate.is_file():
            _fail(f"media file is missing: {filename}")
        digest = hashlib.sha256()
        try:
            with open(candidate, "rb") as handle:
                for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                    digest.update(chunk)
        except OSError as exc:
            _fail(f"cannot read media file {filename}: {exc}")
        if digest.hexdigest() != expected_hash:
            _fail(f"media file hash mismatch: {filename}")


def validate(manifest, tour, media_dir=None):
    contract, tour_version, scene_map = _tour_contract(tour)
    required = contract["required_fields"]
    _check_keys(manifest, required, [], "manifest")
    if not _is_int(manifest["manifest_version"]) or manifest["manifest_version"] != 1:
        _fail("manifest_version must be 1")
    if not _is_int(manifest["tour_version"]) or manifest["tour_version"] != tour_version:
        _fail("tour_version must match the tour")
    for field in ("framework_commit", "capturing_repository_commit"):
        if not isinstance(manifest[field], str) or not COMMIT_RE.match(manifest[field]):
            _fail(f"{field} must be 40 lowercase hex characters")
    screenshots = manifest["screenshots"]
    videos = manifest["videos"]
    if not isinstance(screenshots, list):
        _fail("screenshots must be an array")
    if not isinstance(videos, list):
        _fail("videos must be an array")

    seen_screenshots = set()
    seen_filenames = set()
    assets = []
    platforms_present = set()
    for index, entry in enumerate(screenshots):
        where = f"screenshots[{index}]"
        _check_keys(entry, ["platform", "scene_id", "checkpoint_id", "light", "dark"], [], where)
        platform = entry["platform"]
        if platform not in PLATFORMS:
            _fail(f"{where}.platform must be one of {list(PLATFORMS)}")
        scene_id = entry["scene_id"]
        if scene_id not in scene_map:
            _fail(f"{where}.scene_id is unknown: {scene_id}")
        if platform not in scene_map[scene_id]["platforms"]:
            _fail(f"{where} scene {scene_id} does not apply to platform {platform}")
        checkpoint_id = entry["checkpoint_id"]
        if checkpoint_id not in scene_map[scene_id]["checkpoints"]:
            _fail(f"{where}.checkpoint_id {checkpoint_id} does not belong to scene {scene_id}")
        key = (platform, scene_id, checkpoint_id)
        if key in seen_screenshots:
            _fail(f"duplicate screenshot entry: {key}")
        seen_screenshots.add(key)
        platforms_present.add(platform)
        for theme in THEMES:
            asset_where = f"{where}.{theme}"
            _validate_asset(
                entry[theme],
                theme,
                asset_where,
                contract,
                platform,
                scene_id,
                checkpoint_id,
                contract["screenshot_filename_pattern"],
            )
            if entry[theme]["filename"] in seen_filenames:
                _fail(f"duplicate filename: {entry[theme]['filename']}")
            seen_filenames.add(entry[theme]["filename"])
            assets.append((entry[theme]["filename"], entry[theme]["sha256"]))

    video_platforms = []
    for index, video in enumerate(videos):
        where = f"videos[{index}]"
        _validate_video(video, where, contract)
        if video["filename"] in seen_filenames:
            _fail(f"duplicate filename: {video['filename']}")
        seen_filenames.add(video["filename"])
        assets.append((video["filename"], video["sha256"]))
        platforms_present.add(video["platform"])
        video_platforms.append(video["platform"])

    if not platforms_present:
        _fail("manifest must contain at least one platform")

    for platform in sorted(platforms_present):
        expected = {
            (platform, scene_id, checkpoint_id)
            for scene_id, scene in scene_map.items()
            if platform in scene["platforms"]
            for checkpoint_id in scene["checkpoints"]
        }
        actual = {key for key in seen_screenshots if key[0] == platform}
        if actual != expected:
            _fail(f"platform {platform} must have exactly one screenshot for every checkpoint of every applicable scene")
        if video_platforms.count(platform) != 1:
            _fail(f"platform {platform} must have exactly one video")

    if media_dir is not None:
        _verify_media_dir(media_dir, assets)
    return None


def _default_tour_path():
    candidate = Path("samples/sample-client-core/fixtures/demo/demo_tour.json")
    if candidate.is_file():
        return candidate
    return Path(__file__).resolve().parents[2] / "fixtures" / "demo" / "demo_tour.json"


def _load_json(path, label):
    try:
        with open(path, encoding="utf-8") as handle:
            return json.load(handle)
    except OSError as exc:
        _fail(f"cannot read {label} {path}: {exc}")
    except json.JSONDecodeError as exc:
        _fail(f"invalid JSON in {label} {path}: {exc}")


def main(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("manifest")
    parser.add_argument("--tour", default=None)
    parser.add_argument("--media-dir", default=None)
    args = parser.parse_args(argv)
    try:
        manifest = _load_json(args.manifest, "manifest")
        tour = _load_json(args.tour or _default_tour_path(), "tour")
        validate(manifest, tour, media_dir=args.media_dir)
    except ManifestError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    except Exception as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    print("ok: demo media manifest is valid")
    return 0


if __name__ == "__main__":
    sys.exit(main())
