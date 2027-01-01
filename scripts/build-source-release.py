#!/usr/bin/env python3
import argparse
import gzip
import hashlib
import io
import re
import subprocess
import sys
import tarfile
import tomllib
from pathlib import Path, PurePosixPath


TAG_RE = re.compile(r"v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
BINARY_EXTENSIONS = {".wasm", ".so", ".a", ".dylib", ".dll", ".aar", ".jar"}


def fail(message):
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def run_git(root, args, check=True):
    result = subprocess.run(
        ["git", "-C", str(root), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if check and result.returncode != 0:
        detail = result.stderr.decode("utf-8", errors="replace").strip()
        fail(f"git {' '.join(args)} failed: {detail}" if detail else f"git {' '.join(args)} failed")
    return result


def git_show(root, rel_path):
    result = run_git(root, ["show", f"HEAD:{rel_path}"], check=False)
    if result.returncode != 0:
        fail(f"missing file in HEAD: {rel_path}")
    return result.stdout


def parse_toml(data, description):
    try:
        return tomllib.loads(data.decode("utf-8"))
    except Exception as exc:
        fail(f"failed to parse {description}: {exc}")


def normalize_posix(path):
    parts = []
    for part in PurePosixPath(path).parts:
        if part in ("", "."):
            continue
        if part == "..":
            if parts:
                parts.pop()
            else:
                return None
        else:
            parts.append(part)
    return "/".join(parts)


def resolve_relative(base_dir, dep_path):
    joined = f"{base_dir}/{dep_path}" if base_dir else dep_path
    return normalize_posix(joined)


def find_path_dependencies(value, found):
    if isinstance(value, dict):
        dep_path = value.get("path")
        if isinstance(dep_path, str):
            found.append(dep_path)
        for child in value.values():
            find_path_dependencies(child, found)
    elif isinstance(value, list):
        for child in value:
            find_path_dependencies(child, found)


def collect_path_dependencies(manifest):
    found = []
    for key in ("dependencies", "dev-dependencies", "build-dependencies"):
        if key in manifest:
            find_path_dependencies(manifest[key], found)
    target = manifest.get("target")
    if isinstance(target, dict):
        for target_value in target.values():
            if isinstance(target_value, dict):
                for key in ("dependencies", "dev-dependencies", "build-dependencies"):
                    if key in target_value:
                        find_path_dependencies(target_value[key], found)
    return found


def find_array_end(lines, start_index):
    depth = 0
    in_single = False
    in_double = False
    escape = False
    seen_open = False
    for index in range(start_index, len(lines)):
        line = lines[index]
        for char in line:
            if in_single:
                if char == "'":
                    in_single = False
                continue
            if in_double:
                if escape:
                    escape = False
                elif char == "\\":
                    escape = True
                elif char == '"':
                    in_double = False
                continue
            if char == "'":
                in_single = True
            elif char == '"':
                in_double = True
            elif char == "[":
                depth += 1
                seen_open = True
            elif char == "]":
                depth -= 1
                if seen_open and depth == 0:
                    return index
        if seen_open and depth == 0:
            return index
    fail("unterminated array in workspace table")


def rewrite_root_manifest(text, selected):
    lines = text.splitlines()
    workspace_start = None
    workspace_end = len(lines)
    for index, line in enumerate(lines):
        if re.match(r"\s*\[\s*workspace\s*\]\s*(#.*)?$", line):
            workspace_start = index
            continue
        if workspace_start is not None and index > workspace_start and re.match(r"\s*\[.*\]\s*(#.*)?$", line):
            workspace_end = index
            break

    if workspace_start is None:
        fail("root Cargo.toml has no [workspace] table")

    members_index = None
    exclude_index = None
    for index in range(workspace_start + 1, workspace_end):
        stripped = lines[index].strip()
        if re.match(r"members\s*=", stripped):
            members_index = index
        elif re.match(r"exclude\s*=", stripped):
            exclude_index = index

    if members_index is None:
        fail("root Cargo.toml workspace table has no members entry")

    members_end = find_array_end(lines, members_index)
    indent_match = re.match(r"(\s*)", lines[members_index])
    indent = indent_match.group(1) if indent_match else ""
    formatted = ", ".join(f'"{member}"' for member in selected)
    replacement = [f"{indent}members = [{formatted}]"]

    # Replace members first, tracking shift for exclude handling.
    lines[members_index:members_end + 1] = replacement
    shift = len(replacement) - (members_end - members_index + 1)
    if exclude_index is not None:
        adjusted = exclude_index + shift
        exclude_end = find_array_end(lines, adjusted)
        del lines[adjusted:exclude_end + 1]

    rewritten = "\n".join(lines) + "\n"
    parsed = parse_toml(rewritten.encode("utf-8"), "rewritten root Cargo.toml")
    workspace = parsed.get("workspace")
    if not isinstance(workspace, dict):
        fail("rewritten root Cargo.toml has no [workspace] table")
    if workspace.get("members") != selected:
        fail("rewritten root Cargo.toml workspace members do not match selected framework crates")
    if "exclude" in workspace:
        fail("rewritten root Cargo.toml still contains workspace exclude")
    return rewritten


def main(argv=None):
    parser = argparse.ArgumentParser(description="Build a local source release archive.")
    parser.add_argument("--tag", required=True)
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--root", default=None)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    if args.dry_run:
        print("Dry run: building local archives only; nothing will be published.")

    match = TAG_RE.fullmatch(args.tag)
    if not match:
        fail(f"invalid tag {args.tag!r}: expected vX.Y.Z without leading zeroes or prereleases")
    tag_version = ".".join(match.groups())

    root = Path(args.root).resolve() if args.root else Path(__file__).resolve().parent.parent
    if not root.is_dir():
        fail(f"repository root does not exist: {root}")

    out_dir = Path(args.out_dir)
    if out_dir.exists():
        if not out_dir.is_dir():
            fail(f"output path exists and is not a directory: {out_dir}")
        if any(out_dir.iterdir()):
            fail(f"output directory already contains files: {out_dir}")

    commit_result = run_git(root, ["log", "-1", "--format=%ct", "HEAD"], check=False)
    if commit_result.returncode != 0:
        fail("repository has no HEAD commit")
    try:
        commit_time = int(commit_result.stdout.decode("utf-8").strip())
    except ValueError:
        fail("could not determine HEAD commit timestamp")

    root_manifest_bytes = git_show(root, "Cargo.toml")
    root_manifest = parse_toml(root_manifest_bytes, "root Cargo.toml")
    workspace = root_manifest.get("workspace")
    if not isinstance(workspace, dict):
        fail("root Cargo.toml has no [workspace] table")
    members = workspace.get("members")
    if not isinstance(members, list) or not members:
        fail("root Cargo.toml workspace members must be a non-empty list")
    for member in members:
        if not isinstance(member, str) or not member or member.startswith("/") or "\\" in member:
            fail(f"workspace member is not a plain path: {member!r}")
        if normalize_posix(member) is None or normalize_posix(member) != member.rstrip("/"):
            # Allow only clean relative paths; reject .. and ./ segments.
            if ".." in PurePosixPath(member).parts or "." in PurePosixPath(member).parts:
                fail(f"workspace member is not a plain path: {member!r}")

    selected = []
    for member in members:
        normalized = normalize_posix(member)
        if normalized and normalized.startswith("crates/"):
            selected.append(normalized)
    if not selected:
        fail("no framework crates found under crates/ in workspace members")
    selected_set = set(selected)

    workspace_package = workspace.get("package")
    if isinstance(workspace_package, dict) and "version" in workspace_package:
        if workspace_package["version"] != tag_version:
            fail(
                f"workspace package version {workspace_package['version']!r} "
                f"does not match tag version {tag_version!r}"
            )

    lock_bytes = git_show(root, "Cargo.lock")
    lock_data = parse_toml(lock_bytes, "Cargo.lock")
    lock_packages = lock_data.get("package")
    if not isinstance(lock_packages, list):
        fail("Cargo.lock has no package entries")

    crate_names = []
    for crate_path in selected:
        manifest_bytes = git_show(root, f"{crate_path}/Cargo.toml")
        manifest = parse_toml(manifest_bytes, f"{crate_path}/Cargo.toml")
        package = manifest.get("package")
        if not isinstance(package, dict):
            fail(f"{crate_path}/Cargo.toml has no [package] table")
        name = package.get("name")
        if not isinstance(name, str) or not name:
            fail(f"{crate_path}/Cargo.toml package has no name")
        crate_names.append(name)

        version = package.get("version")
        # `version.workspace = true` parses as {"workspace": True}; also
        # accept the string form "workspace" for robustness.
        inherits_workspace = version == "workspace" or (
            isinstance(version, dict) and version.get("workspace") is True
        )
        if inherits_workspace:
            if not isinstance(workspace_package, dict) or "version" not in workspace_package:
                fail(f"{crate_path} inherits version from workspace but workspace package version is missing")
            version = workspace_package["version"]
        elif isinstance(version, dict):
            fail(f"{crate_path} has no resolvable version")
        if not isinstance(version, str) or not version:
            fail(f"{crate_path} has no resolvable version")
        if version != tag_version:
            fail(f"crate {name} version {version!r} does not match tag version {tag_version!r}")

        for dep_path in collect_path_dependencies(manifest):
            resolved = resolve_relative(crate_path, dep_path)
            if resolved is None or resolved not in selected_set:
                fail(f"crate {name} has path dependency {dep_path!r} outside selected framework crates")

    for name in crate_names:
        entries = [
            entry for entry in lock_packages
            if isinstance(entry, dict) and entry.get("name") == name
        ]
        if not entries:
            fail(f"Cargo.lock has no entry for crate {name}")
        for entry in entries:
            if entry.get("version") != tag_version:
                fail(
                    f"Cargo.lock version for {name} is {entry.get('version')!r}, "
                    f"expected {tag_version!r}"
                )

    pathspecs = [*selected, "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "LICENSE"]
    ls_result = run_git(root, ["ls-tree", "-r", "-z", "HEAD", "--", *pathspecs], check=False)
    if ls_result.returncode != 0:
        fail("failed to list committed files from HEAD")
    entries = []
    for record in ls_result.stdout.split(b"\0"):
        if not record:
            continue
        try:
            meta, rel_path = record.split(b"\t", 1)
            mode, obj_type, _oid = meta.decode("utf-8").split()
            rel = rel_path.decode("utf-8")
        except Exception:
            fail(f"could not parse git ls-tree output for record: {record!r}")
        if mode == "160000" or obj_type == "commit":
            fail(f"selected file is a submodule: {rel}")
        if mode == "120000":
            fail(f"selected file is a symlink: {rel}")
        if obj_type != "blob":
            fail(f"selected entry is not a regular file: {rel}")
        if any(part.endswith(".xcframework") for part in PurePosixPath(rel).parts):
            fail(f"selected file is inside an .xcframework directory: {rel}")
        if PurePosixPath(rel).suffix.lower() in BINARY_EXTENSIONS:
            fail(f"selected file has a binary artifact extension: {rel}")
        entries.append((rel, mode))

    present = {rel for rel, _mode in entries}
    for required in ("Cargo.toml", "Cargo.lock", "LICENSE"):
        if required not in present:
            fail(f"required file missing from HEAD: {required}")

    rewritten_root = rewrite_root_manifest(root_manifest_bytes.decode("utf-8"), selected)

    archive_name = f"aid-mvvm-{args.tag}-source.tar.gz"
    top_dir = f"aid-mvvm-{args.tag}"
    archive_entries = []
    for rel, mode in entries:
        if rel == "Cargo.toml":
            data = rewritten_root.encode("utf-8")
        else:
            data = git_show(root, rel)
        archive_entries.append((f"{top_dir}/{rel}", data, mode))
    archive_entries.sort(key=lambda item: item[0])

    buffer = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=buffer, mtime=0) as gz:
        with tarfile.open(fileobj=gz, mode="w", format=tarfile.USTAR_FORMAT) as tar:
            for archive_path, data, mode in archive_entries:
                info = tarfile.TarInfo(name=archive_path)
                info.size = len(data)
                info.mtime = commit_time
                info.uid = 0
                info.gid = 0
                info.uname = ""
                info.gname = ""
                info.mode = 0o755 if mode == "100755" else 0o644
                info.type = tarfile.REGTYPE
                tar.addfile(info, io.BytesIO(data))
    archive_bytes = buffer.getvalue()
    checksum = hashlib.sha256(archive_bytes).hexdigest()

    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / archive_name).write_bytes(archive_bytes)
    (out_dir / "SHA256SUMS").write_text(f"{checksum}  {archive_name}\n", encoding="utf-8")
    print(f"Wrote {out_dir / archive_name}")
    print(f"Wrote {out_dir / 'SHA256SUMS'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
