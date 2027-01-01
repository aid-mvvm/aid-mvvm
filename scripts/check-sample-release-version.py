#!/usr/bin/env python3
"""Check that the sample client-core version matches the release version.

The sample client-core is packaged as a WASM tarball, an Android AAR, and
an XCFramework with a Swift package. Those artifacts use the version from
the package table of samples/sample-client-core/Cargo.toml, so the release
workflow must fail when that version differs from the release version.
"""

import argparse
import sys
import tomllib
from pathlib import Path


def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        description="Check the sample client-core version against the release version."
    )
    parser.add_argument(
        "--tag",
        default=None,
        help="Release tag such as v0.1.0 (default: use the workspace package version).",
    )
    parser.add_argument(
        "--root",
        default=None,
        help="Repository root (default: parent of the scripts directory).",
    )
    return parser.parse_args(argv)


def fail(message):
    print(f"error: {message}", file=sys.stderr)
    return 1


def load_toml(path):
    try:
        with path.open("rb") as handle:
            return tomllib.load(handle)
    except FileNotFoundError:
        raise ValueError(f"missing file: {path}") from None
    except tomllib.TOMLDecodeError as exc:
        raise ValueError(f"invalid TOML in {path}: {exc}") from None
    except OSError as exc:
        raise ValueError(f"cannot read {path}: {exc}") from None


def get_version(data, *keys, description):
    current = data
    for key in keys:
        if not isinstance(current, dict) or key not in current:
            raise ValueError(f"missing {description} version field: {'.'.join(keys)}")
        current = current[key]
    if not isinstance(current, str) or not current:
        raise ValueError(f"missing {description} version field: {'.'.join(keys)}")
    return current


def main(argv=None):
    args = parse_args(argv)
    root = Path(args.root).resolve() if args.root else Path(__file__).resolve().parent.parent

    try:
        if args.tag is not None:
            if not args.tag or not args.tag.startswith("v"):
                return fail(
                    f"invalid tag {args.tag!r}: tag must start with a lowercase 'v' "
                    "(for example, v0.1.0)"
                )
            expected_version = args.tag[1:]
            if not expected_version:
                return fail(
                    f"invalid tag {args.tag!r}: tag must include a version after the leading 'v'"
                )
        else:
            root_manifest = load_toml(root / "Cargo.toml")
            expected_version = get_version(
                root_manifest,
                "workspace",
                "package",
                "version",
                description="workspace package",
            )

        sample_manifest = load_toml(root / "samples" / "sample-client-core" / "Cargo.toml")
        sample_version = get_version(
            sample_manifest, "package", "version", description="sample client-core package"
        )
    except ValueError as exc:
        return fail(str(exc))

    if sample_version != expected_version:
        return fail(
            f"sample client-core version {sample_version} does not match release "
            f"version {expected_version}: all sample artifacts would carry the wrong "
            f"version. Bump the sample crate version together with the framework "
            f"version before tagging."
        )

    print(f"sample client-core version {sample_version} matches release version {expected_version}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
