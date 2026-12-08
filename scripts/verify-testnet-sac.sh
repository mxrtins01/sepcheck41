#!/usr/bin/env bash
set -euo pipefail

# Opt-in read-only SEP-41 metadata check against live Stellar Testnet SAC contracts.
# Uses `--send=no` (simulation only; submits no transactions and requires no secret keys).

SOURCE_ACCOUNT="${1:-GBEX7KZDHTCM5MMQNNNYHULQWHL6PR3JY7NDQB5EQHA566FBUKFJLBJZ}"
USDC_SAC="CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA"
XLM_SAC="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"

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
