# aid-mvvm

A Rust workspace providing library crates for the aid-mvvm framework.

## Workspace

This is a virtual workspace with two library crates:

- `crates/aid-mvvm-core` — `aid-mvvm-core`, the core library crate.
- `crates/aid-mvvm-router` — `aid-mvvm-router`, the router library crate.

The framework provides only library crates. Each app ships one Rust binary
from its own client-core crate.

## Verification

Run the full verification suite:

```bash
scripts/verify.sh
```

Check one crate locally:

```bash
scripts/verify.sh --fast -p aid-mvvm-core
```

The checks are:

- `cargo fmt --all --check`
- `cargo clippy --all-targets --locked --message-format=json -- -D warnings`
- `cargo test --locked --message-format=json`
- `cargo check --workspace --locked --target wasm32-unknown-unknown --message-format=json`

In fast mode, only the selected package is checked. The script never
rewrites files, updates lockfiles, or updates golden files.

Generated-file drift checks and platform conformance checks are
extension points under `scripts/verify.d/`. Executable scripts placed
there run in sorted order. Until later work adds them, those checks are
reported as skipped.

CI runs the same script on GitHub-hosted `ubuntu-latest` for pull
requests and pushes to `main`.

## Contributing

We welcome contributions! Please see our [Contributing Guide](docs/CONTRIBUTING.md) for details on how to get started.

## License

[MIT License](LICENSE)
