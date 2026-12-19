# CI integration for downstream token repositories

Use the Rust runners to verify your own provisioned token in the local Soroban host, and inspect the compiled WASM interface after building it. Pin the `sepcheck41` Git revision so the reports, checks, and exit codes are reproducible. See [CLI guide](CLI_GUIDE.md) and [toolchain requirements](REPRODUCIBILITY.md).

## Run the Rust suites in `cargo test`

Add the following to your token crate's `Cargo.toml`, substituting a reviewed commit SHA for `SEPCHECK41_COMMIT_SHA`. Commit the updated lockfile.

```toml
[dev-dependencies]
sepcheck41 = { git = "https://github.com/mxrtins01/sepcheck41", rev = "SEPCHECK41_COMMIT_SHA" }
soroban-sdk = { version = "30.0.0", features = ["testutils"] }
```

Create an integration test such as `tests/sep41_ci.rs`. Adapt the `provision_token` helper below to your own token's constructor, initialization, and minting API. It must deploy the token and fund the owner with at least 1,000 base units. The recipient starts with zero balance, and the spender starts with zero allowance.

```rust
use sepcheck41::{SacParityRunner, SorobanHostRunner};
use soroban_sdk::{testutils::{Address as _, Ledger}, Address, Env};

// Provide this helper using your token's existing deployment and funding code.
// fn provision_token(env: &Env, owner: &Address) -> Address { ... }

#[test]
fn sep41_behavior() {
    let env = Env::default();
    env.ledger().with_mut(|l| l.sequence_number = 1000);
    env.mock_all_auths();
    let owner = Address::generate(&env);
    let recipient = Address::generate(&env);
    let spender = Address::generate(&env);
    let token_id = provision_token(&env, &owner);

    let report = SorobanHostRunner::run_behavioral_suite(
        &env, "my token", &token_id, &owner, &recipient, &spender,
    );
    assert!(report.all_passed(), "{}", report.to_json().unwrap());
}

#[test]
fn sep41_parity() {
    let env = Env::default();
    env.ledger().with_mut(|l| l.sequence_number = 1000);
    env.mock_all_auths();
    let owner = Address::generate(&env);
    let token_id = provision_token(&env, &owner);

    let matrix = SacParityRunner::run_against_custom_contract(
        &env, "my token", &token_id, &owner,
    );
    assert!(matrix.all_assertions_passed(), "{}", matrix.to_json().unwrap());
}
```

Use a fresh environment for each test because the runners mutate state. To test authorization, provision another fresh environment and call `SorobanHostRunner::run_auth_enforcement_suite` with the same arguments as the behavioral runner. It supplies targeted authorization entries internally. The [CLI guide's Rust example](CLI_GUIDE.md#use-the-rust-runner-with-your-integration-tests) describes the exact prerequisites, including ledger and muxed-recipient setup. The [host report schema](../schemas/host-conformance-report.schema.json) describes the serialized report fields.

An example `.github/workflows/sep41.yml` job runs the integration tests on pushes and pull requests:

```yaml
name: SEP-41 conformance
on: [push, pull_request]
jobs:
  host:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@1.95.0
      - run: cargo test --locked --test sep41_ci
```

The assertions make a non-passing report fail the test job and print the JSON report in the failure output. You can use `to_sarif()` on either runner's report to save findings from your own token.

## Build and inspect the WASM artifact

Install Stellar CLI 28.1.0 (see [reproducibility instructions](REPRODUCIBILITY.md)) and install the checker from the same pinned revision. Substitute your token's actual manifest/build output and a reviewed checker commit SHA before running:

```bash
cargo install --locked --git https://github.com/mxrtins01/sepcheck41 \
  --rev SEPCHECK41_COMMIT_SHA sepcheck41
stellar contract build --locked --out-dir target/sep41-wasm
sepcheck41 wasm target/sep41-wasm/my_token.wasm --format json --out wasm-report.json
```

The resulting `verdict` distinguishes the following outcomes:

| Verdict | Meaning |
| --- | --- |
| `INTERFACE_VALID` | Valid module, SEP-41 exports, declared XDR signatures and WASM ABI, successful host registration, and five successful typed read probes. |
| `INTERFACE_INVALID` | Invalid module, missing exports or `contractspecv0`, incompatible signatures or ABI. |
| `INCONCLUSIVE` | Static interface checks pass, but required constructor arguments prevent registration and probing without provisioning. |
| `PARTIAL_VERIFICATION` | Registration succeeded, but at least one read probe failed. |
| `EXECUTION_ERROR` | Host registration or execution failed. |

WASM inspection covers interface metadata and unprovisioned read probes. Full stateful behavioral conformance for arbitrary uninitialized binaries remains outside its scope. Use the Rust runners on a provisioned contract to test the sampled stateful behavior and authorization. See [known limitations](KNOWN_LIMITATIONS.md).

## Exit codes and SARIF upload

The CLI uses deterministic exit codes:

| Exit | CI interpretation |
| --- | --- |
| `0` | Selected assertions passed, or the WASM verdict is `INTERFACE_VALID`. |
| `1` | Verification failed or did not establish a pass (including partial and inconclusive WASM results). A report is still available for diagnosis. |
| `2` | Invalid CLI arguments, input/output failure, or report serialization failure. Fix the command or environment before interpreting conformance. |

Use `--format sarif --out <file>` with `sac`, `auth`, `compare`, `parity`, or `wasm` to write SARIF v2.1.0. The `sac` command assesses the local built-in SAC. The `auth` and `compare` SARIF reports intentionally record negative-control fixture failures, and `parity --defective` exits `1` for the built-in defective token. These fixture commands demonstrate the harness. For your own token, export the Rust runner results or inspect the actual WASM artifact.

Add the following `wasm` job alongside `host` under `jobs` in the workflow above. Substitute the checker commit and token artifact path. The example preserves a finding report when inspection exits `1`, skips uploads when no report was produced, and keeps the CI step failed when inspection did not pass.

```yaml
  wasm:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      security-events: write
    env:
      CHECKER_REV: SEPCHECK41_COMMIT_SHA
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@1.95.0
        with:
          targets: wasm32v1-none
      - name: Install Stellar CLI
        run: |
          curl -fsSLo "$RUNNER_TEMP/stellar.deb" https://github.com/stellar/stellar-cli/releases/download/v28.1.0/stellar-cli_28.1.0_amd64.deb
          echo "1a7b64706747353d84ecdb6b3fa727aa955e8e9150104731805504c437ea9e41  $RUNNER_TEMP/stellar.deb" | sha256sum -c -
          sudo dpkg -i "$RUNNER_TEMP/stellar.deb"
      - name: Install checker and build the token
        run: |
          cargo install --locked --git https://github.com/mxrtins01/sepcheck41 --rev "$CHECKER_REV" sepcheck41
          stellar contract build --locked --out-dir target/sep41-wasm
      - name: Inspect WASM and export SARIF
        id: wasm
        shell: bash
        run: |
          status=0
          sepcheck41 wasm target/sep41-wasm/my_token.wasm \
            --format sarif --out wasm.sarif.json || status=$?
          case "$status" in
            0|1)
              echo "report_ready=true" >> "$GITHUB_OUTPUT"
              ;;
            2) echo "CLI or I/O failure" >&2 ;;
            *) echo "Unexpected checker exit $status" >&2 ;;
          esac
          exit "$status"
      - name: Upload original report
        if: ${{ !cancelled() && steps.wasm.outputs.report_ready == 'true' }}
        uses: actions/upload-artifact@v4
        with:
          name: sep41-wasm-sarif
          path: wasm.sarif.json
      - name: Anchor runtime findings for Code Scanning
        if: ${{ !cancelled() && steps.wasm.outputs.report_ready == 'true' }}
        run: |
          jq '.runs[].results[] |= (.locations //= [{"physicalLocation": {"artifactLocation": {"uri": "tests/sep41_ci.rs"}, "region": {"startLine": 1}}}])' \
            wasm.sarif.json > wasm-code-scanning.sarif
      - name: Upload to Code Scanning
        if: ${{ !cancelled() && steps.wasm.outputs.report_ready == 'true' }}
        uses: github/codeql-action/upload-sarif@v4
        with:
          sarif_file: wasm-code-scanning.sarif
          category: sep41-wasm
```

The runtime reports have requirement identifiers and messages but no source-line locations. GitHub requires a location to display an alert, so the `jq` step associates findings with the tracked integration-test file as a review entry point. Change that path to your repository's dedicated SEP-41 test file. The location identifies the test, while the finding message describes the actual inspection problem; retain the original SARIF for diagnostics. Use separate categories when uploading multiple reports from the same tool.

Code Scanning must be available and enabled in the repository, and the workflow must have permission to upload results. See GitHub's [SARIF upload instructions](https://docs.github.com/en/code-security/how-tos/find-and-fix-code-vulnerabilities/integrate-with-existing-tools/upload-sarif-file) and [supported SARIF properties](https://docs.github.com/en/code-security/reference/code-scanning/sarif-files/sarif-support).
