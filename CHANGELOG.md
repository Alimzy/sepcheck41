# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Root `.gitattributes` enforcing LF line endings for shell scripts and source files.
- `--help` flag and `argparse` argument validation in `scripts/check-flagship-reports.py`.
- `--help` flag, positional argument validation, and `stellar` CLI prerequisite check in `scripts/verify-testnet-sac.sh`.

## [0.1.0]

### Added
- **Protocol 30 behavioral conformance suite (`soroban-sdk 30.0.0`)**: 16 local Soroban host SEP-41 checks covering direct, zero, self, delegated, and muxed transfers, approvals and allowance expiry boundaries, burns, metadata, rejection invariants, and emitted XDR event validation (vector and map formats) across built-in SAC v2 and in-process reference tokens.
- **Authorization conformance suite**: 5 targeted `MockAuth` checks covering `transfer`, `approve`, `transfer_from`, `burn`, and `burn_from` on both SAC v2 and the reference token, verifying missing-signer and wrong-signer rejection as well as authorized execution.
- **Dual-execution SAC parity runner**: 4-scenario comparison matrix (`standard_transfer`, `allowance_expiry_enforcement`, `deauthorized_trustline_transfer`, `issuer_clawback`) comparing custom reference and defective tokens against SAC v2.
- **Negative-control mutation fixtures**: 7 isolated behavioral defect mutants and 1 missing-authorization mutant verifying exact requirement failure matching.
- **External WASM inspection**: static `contractspecv0` XDR and exported WASM ABI validation for all ten SEP-41 functions, plus host registration and typed read probes (`decimals`, `name`, `symbol`, `balance`, `allowance`) for constructor-free binaries.
- **CLI and SARIF v2.1.0 reporting**: `sepcheck41` CLI supporting JSON and SARIF v2.1.0 output (`verify`, `compare`, `parity`, and `wasm` subcommands).
- **Reproducible verification scripts**: end-to-end verification and independent report checking via `scripts/verify-all.sh`, `scripts/run-host-conformance.sh`, `scripts/check-flagship-reports.py`, and read-only testnet metadata checks via `scripts/verify-testnet-sac.sh`, documented in `docs/EVIDENCE.md`.
