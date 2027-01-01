# Releasing

## Distribution

The framework is distributed through tagged GitHub Releases with stable
tags of the form `vX.Y.Z`. This is the default distribution channel
before publishing to external registries.

## Contents

Each release contains one combined archive,
`aid-mvvm-vX.Y.Z-source.tar.gz`, the sample client-core
WASM npm tarball `sample-client-core-vX.Y.Z-wasm.tgz`, the
sample client-core Android AAR `sample-client-core-vX.Y.Z.aar`,
the sample client-core XCFramework zip
`sample-client-core-vX.Y.Z.xcframework.zip`, the sample
client-core Swift package zip
`sample-client-core-vX.Y.Z-swift.zip`, and a `SHA256SUMS`
file. `SHA256SUMS` lists every release asset. The framework
crates themselves ship only as source, and apps generate their
own bindings. The `v0.1.0` release was published before the AAR,
the WASM tarball, and the Apple artifacts were added, so it
does not contain any of them.

The archive contains the workspace members under `crates/` — currently
`aid-mvvm-core` and `aid-mvvm-router` — together with the root
`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, and `LICENSE`. Both
crates inherit workspace settings, and the router depends on the core by
relative path, which is why they share a single archive. The archived
copy of the root manifest lists only the framework crates, so the
extracted workspace builds on its own.

The following are excluded:

- `spikes/bindings` — a workspace member used only as a bindings spike.
- `samples/sample-client-core` — a separate sample workspace.
- `packages/react` and `packages/next` — TypeScript platform packages,
  not framework Rust crates.

When a release tag is pushed, the Source Release workflow attaches
the sample client-core WASM npm tarball, Android AAR, XCFramework
zip, and Swift package zip (which includes the generated Swift
bindings), along with the source archive and `SHA256SUMS`. The
framework crates themselves ship only as source; releases do not
attach separate platform artifacts or generated bindings for the
framework alone. Each application still generates its own bindings
and native binary, and client-core repositories publish their own
artifacts.

## How to cut a release

1. Open a pull request that sets the new version in the workspace
   package table of the root `Cargo.toml` and updates `Cargo.lock` (for
   example by running `cargo check --workspace`, or
   `cargo update --workspace --offline`, then committing the lockfile).
   Both framework crates currently inherit the workspace version; if
   either has an explicit version, update it too. Bump the sample
   client-core crate version in
   `samples/sample-client-core/Cargo.toml` to the same version as the
   framework before tagging, and update the sample lockfile
   `samples/sample-client-core/Cargo.lock` too.
2. Run `scripts/verify.sh` and merge the pull request after CI passes.
3. Check out the merged commit on `main`.
4. Run a local dry run into an empty output directory, for example:

   ```bash
   python3 scripts/build-source-release.py --tag vX.Y.Z --out-dir source-release-out --dry-run
   ```

   The `Source Release` workflow can also be run manually via
   `workflow_dispatch` as a dry run, with an optional tag input.
5. Create an annotated tag on that commit — signed or ordinary — for
   example:

   ```bash
   git tag -a v0.1.0 -m "v0.1.0"
   ```

   Push only that tag to `origin`. Moving or deleting and reusing an
   existing release tag is not supported; cut a new version instead.
6. The push starts `.github/workflows/source-release.yml`. It fails if
   the tag does not match the versions. The build job runs
   `scripts/check-sample-release-version.py` before publishing. On a
   tag push it compares the sample version with the tag. On pull
   requests and manual dry runs it uses the manual tag input if
   provided, otherwise the workspace version. A mismatch fails the
   workflow and names both versions. This covers the WASM tarball, the
   Android AAR, the XCFramework, and the Swift package. Only the
   publishing job for a tag push has `contents: write` permission.
   Prerelease tags are not supported.
7. Confirm the GitHub Release and its assets.
8. If a tag fails validation, fix the version through a pull request
   and use the correct tag.

## Verifying and using a download

Download every asset listed in `SHA256SUMS` into the same directory,
run `sha256sum -c SHA256SUMS`, and extract the archive. Apps can also pin
both crates to the same Git tag. Client-core repositories publish
their own native artifacts separately; see
[client-core release packaging](client-core.md#client-core-release-packaging).
