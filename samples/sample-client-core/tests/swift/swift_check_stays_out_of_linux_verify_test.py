# Covers that the Swift conformance check stays out of Linux verify,
# parses with bash, skips cleanly without swiftc, and its harness/fixtures exist.
import os
import shutil
import subprocess
import unittest
from pathlib import Path


CRATE_DIR = Path(__file__).resolve().parents[2]
REPO_ROOT = Path(__file__).resolve().parents[4]
SWIFT_CHECK_SCRIPT = CRATE_DIR / "scripts" / "check-swift-conformance.sh"
VERIFY_SCRIPT = REPO_ROOT / "scripts" / "verify.sh"
VERIFY_D_DIR = REPO_ROOT / "scripts" / "verify.d"


def _path_without_swiftc():
    """Return a PATH with no directory containing swiftc, if possible."""
    original = os.environ.get("PATH", "")
    dirs = [d for d in original.split(os.pathsep) if d]
    filtered = [d for d in dirs if not (Path(d) / "swiftc").exists()]
    if filtered != dirs:
        # Ensure required tools are still reachable after filtering.
        for tool in ("python3", "cargo", "bash", "mktemp", "cp", "cat", "ls"):
            if not any((Path(d) / tool).exists() for d in filtered):
                found = shutil.which(tool)
                if found and not (Path(found).parent / "swiftc").exists():
                    filtered.append(str(Path(found).parent))
        if any((Path(d) / "python3").exists() for d in filtered) and any(
            (Path(d) / "cargo").exists() for d in filtered
        ):
            return os.pathsep.join(filtered)
    return original


class SwiftCheckStaysOutOfLinuxVerifyTest(unittest.TestCase):
    def test_linux_verify_does_not_run_swift_check(self):
        files = [VERIFY_SCRIPT]
        if VERIFY_D_DIR.is_dir():
            files.extend(sorted(p for p in VERIFY_D_DIR.iterdir() if p.is_file()))
        for path in files:
            self.assertTrue(path.is_file(), f"expected file to exist: {path}")
            content = path.read_text(encoding="utf-8", errors="replace")
            self.assertNotIn("check-swift-conformance", content, str(path))
            self.assertNotIn("replay_swift", content, str(path))

    def test_swift_check_script_parses_with_bash(self):
        result = subprocess.run(
            ["bash", "-n", str(SWIFT_CHECK_SCRIPT)],
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_swift_check_skips_when_swiftc_is_missing(self):
        env = dict(os.environ)
        env["PATH"] = _path_without_swiftc()
        result = subprocess.run(
            ["bash", str(SWIFT_CHECK_SCRIPT)],
            capture_output=True,
            text=True,
            env=env,
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        output = result.stdout + result.stderr
        self.assertTrue(
            any(line.startswith("skip: swiftc not found") for line in output.splitlines()),
            output,
        )

    def test_swift_harness_and_fixtures_exist(self):
        self.assertTrue((CRATE_DIR / "scripts" / "replay_swift.swift").is_file())
        fixtures_dir = CRATE_DIR / "fixtures" / "conformance"
        self.assertTrue(fixtures_dir.is_dir())
        self.assertTrue(list(fixtures_dir.glob("*.json")))


if __name__ == "__main__":
    unittest.main()
