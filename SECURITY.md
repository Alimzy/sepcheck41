# Security policy

## Supported versions

Security fixes are accepted for the `main` branch and the `0.1.x` release line.
This repository is currently version `0.1.0`.

## Reporting

Please report suspected security or false-pass vulnerabilities privately through
GitHub Security Advisories for this repository. Do not open a public issue first.
If private advisories are unavailable, contact the maintainers privately using
the repository maintainer contact.

Include, when available:

- The affected commit SHA and Rust/Stellar CLI versions.
- A minimal WASM file or fixture reproducer.
- Expected and actual verdicts or behavior.
- Relevant logs and steps to reproduce.

## Scope

In scope are harness bugs that can cause false `BEHAVIOR_PASS` or
`INTERFACE_VALID` results, WASM parser crashes, unsafe report generation, and
dependency vulnerabilities affecting this repository.

Bugs confined to third-party token contract implementations or private keys
and credentials used outside this repository are outside the harness scope.
