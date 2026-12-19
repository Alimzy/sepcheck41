# Reference token WASM

`reference_token.wasm` is a compiled copy of the existing `fixtures/reference_token_wasm` contract. The SARIF regression tests use it to register and probe a valid module without a nested Cargo build or Stellar CLI dependency at test time.

The binary comes from the upstream [verification run 50176166784](https://github.com/mxrtins01/sepcheck41/actions/runs/50176166784) at commit `f530dd4c1f6a867e855d0ead45ed0a755d61ad73`, built with Rust 1.95.0 and Stellar CLI 28.1.0. Its fixture source and lockfile match the current reference contract. The run's reported SHA-256 is `8ed2758c44dcb98879b0264ee7af1e162484f44d27bb70f70c3fbf3aa9db0955`.

Regenerate from the repository root with the pinned toolchain and Stellar CLI:

```bash
stellar contract build --locked --manifest-path fixtures/reference_token_wasm/Cargo.toml --out-dir target/sarif-fixture
cp target/sarif-fixture/reference_token_wasm.wasm tests/fixtures/reference_token.wasm
```
