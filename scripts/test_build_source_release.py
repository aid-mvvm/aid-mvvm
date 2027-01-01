# Tests for scripts/build-source-release.py: tag and version validation,
# deterministic source archive contents, rewritten workspace members, and checksums.
import hashlib
import os
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
from pathlib import Path


SCRIPT = Path(__file__).resolve().parent / "build-source-release.py"
SAMPLE_CHECK_SCRIPT = Path(__file__).resolve().parent / "check-sample-release-version.py"


def git_env(home):
    env = os.environ.copy()
    env["HOME"] = str(home)
    env["GIT_CONFIG_NOSYSTEM"] = "1"
    env["GIT_CONFIG_GLOBAL"] = str(home / "gitconfig")
    env["GIT_AUTHOR_NAME"] = "Test User"
    env["GIT_AUTHOR_EMAIL"] = "test@example.com"
    env["GIT_COMMITTER_NAME"] = "Test User"
    env["GIT_COMMITTER_EMAIL"] = "test@example.com"
    env["GIT_TERMINAL_PROMPT"] = "0"
    return env


def run_git(root, home, *args):
    result = subprocess.run(
        ["git", "-C", str(root), "-c", "commit.gpgsign=false", *args],
        env=git_env(home),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise AssertionError(f"git {' '.join(args)} failed: {result.stderr}")
    return result


def write(root, rel, content):
    path = Path(root) / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def make_fixture(test_case, *, workspace_version="0.1.0", core_version="workspace",
                 lock_core_version="0.1.0", lock_router_version="0.1.0",
                 router_extra_dep="", extra_files=None):
    tmp = tempfile.TemporaryDirectory()
    test_case.addCleanup(tmp.cleanup)
    root = Path(tmp.name) / "repo"
    home = Path(tmp.name) / "home"
    root.mkdir()
    home.mkdir()
    (home / "gitconfig").write_text("", encoding="utf-8")

    write(root, "Cargo.toml", f'''[workspace]
members = [
    "crates/aid-mvvm-core",
    "crates/aid-mvvm-router",
    "spikes/bindings",
]
exclude = ["samples/sample-client-core"]

[workspace.package]
version = "{workspace_version}"
edition = "2024"
license = "MIT"
''')
    write(root, "Cargo.lock", f'''version = 3

[[package]]
name = "aid-mvvm-core"
version = "{lock_core_version}"

[[package]]
name = "aid-mvvm-router"
version = "{lock_router_version}"
''')
    write(root, "LICENSE", "MIT License\n")
    write(root, "rust-toolchain.toml", '[toolchain]\nchannel = "1.85"\n')
    write(root, "crates/aid-mvvm-core/Cargo.toml", f'''[package]
name = "aid-mvvm-core"
version = "{core_version}"
edition.workspace = true
license.workspace = true
''')
    write(root, "crates/aid-mvvm-core/src/lib.rs", "pub fn core() {}\n")
    write(root, "crates/aid-mvvm-router/Cargo.toml", f'''[package]
name = "aid-mvvm-router"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
aid-mvvm-core = {{ path = "../aid-mvvm-core" }}
{router_extra_dep}''')
    write(root, "crates/aid-mvvm-router/src/lib.rs", "pub fn router() {}\n")
    write(root, "spikes/bindings/src/lib.rs", "pub fn spike() {}\n")
    write(root, "samples/sample-client-core/src/main.rs", "fn main() {}\n")
    if extra_files:
        for rel, content in extra_files.items():
            write(root, rel, content)

    run_git(root, home, "init", "-q")
    run_git(root, home, "add", "-A")
    run_git(root, home, "commit", "-q", "-m", "Initial commit")
    return root, home, tmp


def make_sample_fixture(test_case, *, workspace_version="0.1.0", sample_version="0.1.0"):
    tmp = tempfile.TemporaryDirectory()
    test_case.addCleanup(tmp.cleanup)
    root = Path(tmp.name) / "repo"
    root.mkdir()
    write(root, "Cargo.toml", f'''[workspace.package]
version = "{workspace_version}"
''')
    write(root, "samples/sample-client-core/Cargo.toml", f'''[package]
name = "sample-client-core"
version = "{sample_version}"
''')
    return root, tmp


def run_sample_check(root, *extra):
    return subprocess.run(
        [sys.executable, str(SAMPLE_CHECK_SCRIPT), "--root", str(root), *extra],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=False,
    )


def run_script(root, tag, out_dir, *extra):
    return subprocess.run(
        [sys.executable, str(SCRIPT), "--tag", tag, "--out-dir", str(out_dir),
         "--root", str(root), *extra],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=False,
    )


class BuildSourceReleaseTests(unittest.TestCase):
    def test_matching_tag_builds_archive_with_expected_contents(self):
        root, _home, _tmp = make_fixture(self)
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir)
            self.assertEqual(result.returncode, 0, result.stderr)
            archive = out_dir / "aid-mvvm-v0.1.0-source.tar.gz"
            self.assertTrue(archive.is_file())
            with tarfile.open(archive, "r:gz") as tar:
                names = tar.getnames()
            self.assertIn("aid-mvvm-v0.1.0/Cargo.toml", names)
            self.assertIn("aid-mvvm-v0.1.0/Cargo.lock", names)
            self.assertIn("aid-mvvm-v0.1.0/LICENSE", names)
            self.assertIn("aid-mvvm-v0.1.0/rust-toolchain.toml", names)
            self.assertIn("aid-mvvm-v0.1.0/crates/aid-mvvm-core/src/lib.rs", names)
            self.assertIn("aid-mvvm-v0.1.0/crates/aid-mvvm-router/src/lib.rs", names)
            self.assertFalse(any("spikes/" in name for name in names))
            self.assertFalse(any("samples/" in name for name in names))
            self.assertEqual(names, sorted(names))

    def test_untracked_files_are_excluded_from_archive(self):
        root, _home, _tmp = make_fixture(self)
        write(root, "crates/aid-mvvm-core/src/untracked.rs", "pub fn untracked() {}\n")
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir)
            self.assertEqual(result.returncode, 0, result.stderr)
            with tarfile.open(out_dir / "aid-mvvm-v0.1.0-source.tar.gz", "r:gz") as tar:
                self.assertNotIn("aid-mvvm-v0.1.0/crates/aid-mvvm-core/src/untracked.rs", tar.getnames())

    def test_mismatched_tag_version_fails_without_writing_output(self):
        root, _home, _tmp = make_fixture(self)
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.2.0", out_dir)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("does not match", result.stderr)
            self.assertFalse(out_dir.exists())

    def test_explicit_crate_version_that_differs_fails(self):
        root, _home, _tmp = make_fixture(self, core_version="0.2.0")
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("aid-mvvm-core", result.stderr)
            self.assertFalse(out_dir.exists())

    def test_lockfile_mismatch_fails(self):
        root, _home, _tmp = make_fixture(self, lock_core_version="0.1.1")
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("Cargo.lock", result.stderr)
            self.assertFalse(out_dir.exists())

    def test_invalid_tags_are_rejected(self):
        root, _home, _tmp = make_fixture(self)
        for tag in ("1.0.0", "v01.0.0", "v1.0", "v1.0.0-alpha", "v1.0.0\n", "v1.0.0 ", "v1.0.0.0", "v1..0"):
            with self.subTest(tag=tag):
                with tempfile.TemporaryDirectory() as out_parent:
                    out_dir = Path(out_parent) / "out"
                    result = run_script(root, tag, out_dir)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(out_dir.exists())

    def test_archived_root_manifest_rewrites_members_and_removes_exclude(self):
        root, _home, _tmp = make_fixture(self)
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir)
            self.assertEqual(result.returncode, 0, result.stderr)
            with tarfile.open(out_dir / "aid-mvvm-v0.1.0-source.tar.gz", "r:gz") as tar:
                data = tar.extractfile("aid-mvvm-v0.1.0/Cargo.toml").read()
            parsed = tomllib.loads(data.decode("utf-8"))
            self.assertEqual(parsed["workspace"]["members"],
                             ["crates/aid-mvvm-core", "crates/aid-mvvm-router"])
            self.assertNotIn("exclude", parsed["workspace"])
            self.assertEqual(parsed["workspace"]["package"]["version"], "0.1.0")
            # Working tree is unchanged.
            self.assertIn("spikes/bindings", (root / "Cargo.toml").read_text(encoding="utf-8"))

    def test_checksum_file_matches_archive(self):
        root, _home, _tmp = make_fixture(self)
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir)
            self.assertEqual(result.returncode, 0, result.stderr)
            lines = (out_dir / "SHA256SUMS").read_text(encoding="utf-8").splitlines()
            self.assertEqual(len(lines), 1)
            checksum, separator, filename = lines[0].partition("  ")
            self.assertEqual(separator, "  ")
            self.assertEqual(filename, "aid-mvvm-v0.1.0-source.tar.gz")
            self.assertEqual(checksum, hashlib.sha256((out_dir / filename).read_bytes()).hexdigest())

    def test_repeated_builds_produce_identical_archives(self):
        root, _home, _tmp = make_fixture(self)
        with tempfile.TemporaryDirectory() as out_parent:
            first = Path(out_parent) / "first"
            second = Path(out_parent) / "second"
            self.assertEqual(run_script(root, "v0.1.0", first).returncode, 0)
            self.assertEqual(run_script(root, "v0.1.0", second).returncode, 0)
            self.assertEqual((first / "aid-mvvm-v0.1.0-source.tar.gz").read_bytes(),
                             (second / "aid-mvvm-v0.1.0-source.tar.gz").read_bytes())

    def test_nonempty_output_directory_fails(self):
        root, _home, _tmp = make_fixture(self)
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            out_dir.mkdir()
            (out_dir / "existing.txt").write_text("keep\n", encoding="utf-8")
            result = run_script(root, "v0.1.0", out_dir)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual((out_dir / "existing.txt").read_text(encoding="utf-8"), "keep\n")

    def test_binary_artifact_in_framework_crate_fails(self):
        root, _home, _tmp = make_fixture(
            self, extra_files={"crates/aid-mvvm-core/lib.wasm": "binary"})
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(".wasm", result.stderr)

    def test_path_dependency_outside_framework_crates_fails(self):
        root, _home, _tmp = make_fixture(
            self, router_extra_dep='spike = { path = "../../spikes/bindings" }\n')
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("outside selected framework crates", result.stderr)

    def test_dry_run_still_builds_local_archive(self):
        root, _home, _tmp = make_fixture(self)
        with tempfile.TemporaryDirectory() as out_parent:
            out_dir = Path(out_parent) / "out"
            result = run_script(root, "v0.1.0", out_dir, "--dry-run")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("Dry run", result.stdout)
            self.assertTrue((out_dir / "aid-mvvm-v0.1.0-source.tar.gz").is_file())


class CheckSampleReleaseVersionTests(unittest.TestCase):
    def test_matching_supplied_tag_succeeds(self):
        root, _tmp = make_sample_fixture(self)
        result = run_sample_check(root, "--tag", "v0.1.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("0.1.0", result.stdout)

    def test_mismatched_supplied_tag_fails_and_names_both_versions(self):
        root, _tmp = make_sample_fixture(self, sample_version="0.2.0")
        result = run_sample_check(root, "--tag", "v0.1.0")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("0.2.0", result.stderr)
        self.assertIn("0.1.0", result.stderr)

    def test_omitted_tag_matches_workspace_version(self):
        root, _tmp = make_sample_fixture(self)
        result = run_sample_check(root)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("0.1.0", result.stdout)

    def test_omitted_tag_detects_mismatch_against_workspace_version(self):
        root, _tmp = make_sample_fixture(self, workspace_version="0.2.0")
        result = run_sample_check(root)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("0.1.0", result.stderr)
        self.assertIn("0.2.0", result.stderr)

    def test_invalid_tag_fails(self):
        root, _tmp = make_sample_fixture(self)
        for tag in ("1.0.0", "", "v", "V0.1.0"):
            with self.subTest(tag=tag):
                result = run_sample_check(root, "--tag", tag)
                self.assertNotEqual(result.returncode, 0)


if __name__ == "__main__":
    unittest.main()
