#!/usr/bin/env bash
set -euo pipefail

# Opt-in read-only SEP-41 metadata check against live Stellar Testnet SAC contracts.
# Uses `--send=no` (simulation only; submits no transactions and requires no secret keys).

DEFAULT_SOURCE_ACCOUNT="GBEX7KZDHTCM5MMQNNNYHULQWHL6PR3JY7NDQB5EQHA566FBUKFJLBJZ"
USDC_SAC="CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA"
XLM_SAC="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"

usage() {
  cat <<EOF
Usage: $(basename "$0") [source_account]

Run a read-only SEP-41 metadata check (decimals, symbol, name) against live
Stellar Testnet USDC and native XLM Stellar Asset Contracts (SAC).

Arguments:
  source_account  Optional Stellar public key used for simulation
                  (default: ${DEFAULT_SOURCE_ACCOUNT})

Options:
  -h, --help      Show this help message and exit

Notes:
  Invokes 'stellar contract invoke' with '--send=no' (simulation only;
  submits no transactions and requires no secret keys).
EOF
}

if [[ "$#" -gt 1 ]]; then
  echo "Error: expected at most 1 positional argument, got $#." >&2
  usage >&2
  exit 2
fi

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi

if ! command -v stellar >/dev/null 2>&1; then
  echo "Error: 'stellar' CLI is required but not found in PATH. Install Stellar CLI (see docs/REPRODUCIBILITY.md) and retry." >&2
  exit 2
fi

SOURCE_ACCOUNT="${1:-$DEFAULT_SOURCE_ACCOUNT}"

check_sac() {
  local label="$1"
  local id="$2"
  local expected_decimals="$3"
  local expected_symbol="$4"
  local expected_name="$5"

  local dec sym name
  dec="$(stellar contract invoke --id "$id" --source-account "$SOURCE_ACCOUNT" --network testnet --send=no -- decimals)"
  sym="$(stellar contract invoke --id "$id" --source-account "$SOURCE_ACCOUNT" --network testnet --send=no -- symbol)"
  name="$(stellar contract invoke --id "$id" --source-account "$SOURCE_ACCOUNT" --network testnet --send=no -- name)"

  if [[ "$dec" != "$expected_decimals" || "$sym" != "$expected_symbol" || "$name" != "$expected_name" ]]; then
    printf 'FAIL %s (%s): decimals=%s symbol=%s name=%s\n' "$label" "$id" "$dec" "$sym" "$name" >&2
    exit 1
  fi
  printf 'PASS %s (%s): decimals=%s symbol=%s name=%s\n' "$label" "$id" "$dec" "$sym" "$name"
}

check_sac "Testnet USDC SAC" "$USDC_SAC" "7" '"USDC"' '"USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5"'
check_sac "Testnet Native XLM SAC" "$XLM_SAC" "7" '"native"' '"native"'
