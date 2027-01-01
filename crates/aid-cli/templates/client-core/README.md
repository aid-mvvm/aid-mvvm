# {{PACKAGE}}

Generated client-core for prefix `{{PREFIX}}`. It builds one Rust library
and generates this app's UniFFI and WASM bindings. No separate framework
platform binary is shipped.

## Verify

```sh
scripts/verify.sh
```

## Generate bindings

```sh
scripts/generate-bindings.sh --out-dir generated
scripts/build-wasm-bindings.sh --target nodejs
```
