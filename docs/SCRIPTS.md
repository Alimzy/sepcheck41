# Scripts Reference

The project scripts cover local Rust verification, the full WASM flagship, report checking, and an opt-in read-only Testnet query. They do not submit Testnet transactions.

| Script | Purpose and execution scope | Prerequisites |
| :--- | :--- | :--- |
| [`scripts/run-host-conformance.sh`](../scripts/run-host-conformance.sh) | Runs the locked Rust test suite in a temporary source copy. Local host tests only; no WASM build or Testnet calls. | Bash, Rust/Cargo 1.95.0. |
| [`scripts/verify-all.sh`](../scripts/verify-all.sh) | Runs formatting and Clippy checks, locked Rust tests, builds the reference WASM, exercises the CLI controls, and independently checks the generated reports. Full local WASM flagship; no Testnet calls. | Bash, Rust/Cargo 1.95.0 with `wasm32v1-none`, Stellar CLI 28.1.0, Python 3.9+. |
| [`scripts/check-flagship-reports.py`](../scripts/check-flagship-reports.py) | Independently validates the flagship JSON reports and the reference WASM hash. Local file checks only. | Python 3.9+. |
| [`scripts/verify-testnet-sac.sh`](../scripts/verify-testnet-sac.sh) | Reads the decimals, symbol, and name of the configured Testnet SACs using `--send=no`; it simulates read-only invocations and submits no transactions. | Bash, Stellar CLI 28.1.0, and Testnet network access. No secret key is required. |

## Commands, arguments, and exit behavior

### Local host conformance

```bash
bash scripts/run-host-conformance.sh
```

Takes no arguments. Exit status `0` means `cargo test --locked` succeeded; a failed Cargo command returns a non-zero status.

### Full WASM flagship

```bash
bash scripts/verify-all.sh ./target/evidence
```

The optional first argument is a directory to receive copies of the generated JSON and WASM reports. Without it, reports remain in the script's temporary directory, which is removed on exit. Exit status `0` means the complete verification succeeded; status `2` means Stellar CLI 28.1.0 or Python 3.9+ is unavailable. Failed checks and other failed commands return non-zero.

### Flagship report checker

```bash
python3 scripts/check-flagship-reports.py target/evidence target/evidence/reference_token_wasm.wasm
```

Requires exactly two positional arguments: the reports directory and the reference WASM file. Exit status `0` means all expected report contents and the WASM hash matched; invalid or incomplete evidence exits with status `1`.

### Read-only Testnet SAC check

```bash
bash scripts/verify-testnet-sac.sh
```

The optional first argument overrides the script's default source account. The script reads the configured USDC and native XLM SAC metadata with `stellar contract invoke --send=no`. Exit status `0` means both contracts matched the expected metadata; a mismatch exits with status `1`. A failed Stellar CLI invocation also returns a non-zero status.
