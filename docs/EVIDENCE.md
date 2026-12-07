# Verification evidence

## Published revision and hosted results

GitHub Actions run `47001895188` succeeded for commit `1834e5ceb0f16c6a3a4abb51dfbbf42a63661802` (`1834e5c`) on `main`. The run's `head_sha` matches the commit exactly. All six verification stages passed, including 54 Rust tests with zero failures or ignored tests. [Source commit](https://github.com/mxrtins01/sepcheck41/commit/1834e5ceb0f16c6a3a4abb51dfbbf42a63661802) · [Hosted run](https://github.com/mxrtins01/sepcheck41/actions/runs/47001895188)

The workflow uploads `sepcheck41-verification-reports` with 30-day retention. The reports can be regenerated locally after the download expires. [Workflow](../.github/workflows/ci.yml)

| Artifact member | Observed result |
| --- | --- |
| `verify-report.json` | `overall_passed: true`, with host controls, exact mutant results, authorization, SAC parity and inspection of the repository-built reference WASM. The `external_wasm_verified` summary field reflects the interface and read-probe gate on that binary. |
| `compare.sarif.json` | SARIF 2.1.0 with one deliberate error result, `SEP41-ALLOWANCE-BOUNDARY-09`, from the defective allowance fixture. `compare` writes the report before returning its verdict. Exit `0` confirms the exact expected failure set. |
| `verification-versions.txt` | Exact checkout SHA, Rust and Cargo 1.95.0, Stellar CLI 28.1.0, Soroban SDK 29.0.1, and Stellar XDR 28.0.0. |

The locked host is `soroban-env-host` 29.0.1 and the SDK's local test environment defaults to protocol 29. The reference fixture uses `wasm32v1-none`. SDK 30 builds of the fixture and Protocol 30 runtime behavior remain unverified. [Toolchain setup](REPRODUCIBILITY.md) · [Dependency lock](../Cargo.lock)

## Reproduce the evidence

From a fresh clone, install the pinned toolchain and check out the evidenced revision. The flagship script checks formatting, runs Clippy with warnings denied and the full locked test suite, builds the reference WASM, exercises both report exporters, and requires exit `1` from the defective parity command. The script runs tests in a temporary source copy. [Verification script](../scripts/verify-all.sh)

```bash
git clone https://github.com/mxrtins01/sepcheck41.git
cd sepcheck41
git checkout --detach 1834e5ceb0f16c6a3a4abb51dfbbf42a63661802
bash scripts/verify-all.sh
```

The flagship script uses temporary report files. To save the same outputs as CI, run the following from the checkout after the build. The two report commands exit `0` on the evidenced revision.

```bash
REF_WASM=fixtures/reference_token_wasm/target/wasm32v1-none/release/reference_token_wasm.wasm
cargo run -q --locked -- verify --wasm "$REF_WASM" --format json --out verify-report.json
cargo run -q --locked -- compare --format sarif --out compare.sarif.json
{
  git rev-parse HEAD
  rustc --version
  cargo --version
  stellar --version
  cargo tree --locked -i soroban-sdk --depth 0
  cargo tree --locked -i stellar-xdr --depth 0
} > verification-versions.txt
```

## Behavioral host verification

The built-in Stellar Asset Contract (SAC v2) and two in-process Rust reference tokens each pass 16 checks in the local Soroban host. The scenarios cover direct, zero, self, delegated and muxed transfers, approval and allowance accounting, burns, metadata, and rejection cases with state checks. The allowance can be spent at `live_until_ledger`. At `live_until_ledger + 1` it reads zero and spending fails. The token's emitted XDR events are checked for required topics and values in single-value/vector and map formats. The custom-token muxed case checks recipient credit and `to_muxed_id`. The SAC case sends to the issuer and checks the resulting burn event. [Requirement mapping](SEP41_COVERAGE.md) · [Host runner](../src/host_runner.rs) · [Event validator](../src/sep41_events.rs)

The behavioral scenarios and parity comparisons use blanket mock authorization to exercise token behavior. A separate suite runs five authorization checks on SAC v2 and the vector-event reference. It clears authorization for the missing-signer attempt and uses targeted `MockAuth` entries for the wrong and correct signers. It checks that rejected calls preserve the sampled balances and allowance, and that the correct owner or spender can complete the operation. The calls cover `transfer`, `approve`, `transfer_from`, `burn`, and `burn_from`. Signature verification, custom-account authorization and live network execution are outside this evidence. [Authorization regression](../tests/falsifiable_tokens_test.rs) · [Known limitations](KNOWN_LIMITATIONS.md)

## SAC parity

The reference matrix contains two matches and two expected differences. The runtime verdict requires a nonempty matrix and accepts only reported entries marked `MATCH` or `EXPECTED_DIVERGENCE`. The integration test separately requires the four named scenarios below. [Parity runner](../src/sac_parity.rs) · [Parity tests](../tests/sac_parity_test.rs)

| Scenario | Assertions |
| --- | --- |
| Standard transfer | Both transfers succeed and leave the expected sender and recipient balances. |
| Allowance expiry | Both approve successfully, start with allowance 100 and spend 10 at expiry, leaving 90 with the expected balance changes. The next ledger reads zero, rejects spending and preserves balances. |
| Deauthorization | SAC rejects after issuer deauthorization and preserves balances. The reference has no trustline freeze and transfers successfully with the expected balances. |
| Issuer clawback | SAC debits the recipient and emits a valid clawback event without a concurrent `burn` or `transfer`. The reference lacks the clawback entry point and leaves the balance unchanged. |

`cargo run -q --locked -- parity --defective --format json` exits `1` because the defective reference can spend after expiry. Its only unexpected divergence is `allowance_expiry_enforcement`.

## Negative controls

The seven behavioral mutants and the separate authorization mutant each alter one fixture behavior. The verifier requires a passing reference control, the same suite kind, identical sets of unique requirement IDs in the two reports, consistent status and pass flags, and an exact match between expected and observed `FAIL` IDs. A check present in the control but missing from the mutant fails the comparison. A passing check omitted from both reports can escape it because the comparison uses the reference report as its baseline. Duplicates, unexpected passes, unrelated failures and non-`PASS`/`FAIL` statuses also fail the comparison. The JSON includes the expected and observed behavioral failure IDs, diagnostics, and the full authorization reports. [Comparison logic and regression](../src/main.rs)

The table omits the common `SEP41-` prefix. Every row matched its exact failure set, and all other checks in that suite passed.

| Mutant | Single fixture change | Expected and observed failures |
| --- | --- | --- |
| `DefectiveSep41Token` | Reads and spends expired allowance | `ALLOWANCE-BOUNDARY-09` |
| `MissingEventsToken` | Suppresses event emission | `TRANSFER-01`, `TRANSFER-ZERO-02`, `TRANSFER-SELF-03`, `APPROVE-04`, `TRANSFER-FROM-08`, `BURN-11`, `BURN-FROM-12`, `MUXED-TRANSFER-16` |
| `WrongEventPayloadToken` | Emits transfer amount plus one, including delegated transfers | `TRANSFER-01`, `TRANSFER-ZERO-02`, `TRANSFER-SELF-03`, `TRANSFER-FROM-08`, `MUXED-TRANSFER-16` |
| `NegativeAmountToken` | Allows a negative direct transfer | `NEGATIVE-AMOUNT-13` |
| `WrongBalanceMutationToken` | Credits one less on positive direct transfers, including self and muxed transfers | `TRANSFER-01`, `TRANSFER-SELF-03`, `MUXED-TRANSFER-16` |
| `WrongAllowanceMutationToken` | Leaves allowance unchanged on delegated transfers | `TRANSFER-FROM-08`, `ALLOWANCE-BOUNDARY-09` |
| `AcceptsPastApproveToken` | Allows positive approval with a past expiration ledger | `APPROVE-PAST-LEDGER-06` |
| `MissingAuthToken` | Omits signer checks in the five token mutations | `AUTH-TRANSFER-01`, `AUTH-APPROVE-02`, `AUTH-TRANSFER-FROM-03`, `AUTH-BURN-04`, `AUTH-BURN-FROM-05` |

## WASM inspection and external contracts

The inspector validates the WASM module, decodes `contractspecv0` XDR, checks the input and output types and arity of all ten SEP-41 declarations, and checks for the required function exports. `transfer` declares a `MuxedAddress` recipient and `transfer_from` an `Address` recipient. When the interface passes and no constructor arguments are declared, the inspector attempts host registration and calls `decimals`, `name`, `symbol`, `balance`, and `allowance`. [WASM inspector](../src/wasm_loader.rs)

The hosted run inspected the 4,959-byte repository fixture with SHA-256 `8ed2758c44dcb98879b0264ee7af1e162484f44d27bb70f70c3fbf3aa9db0955`. It reported `INTERFACE_VALID` after successful registration and all five reads. The reads returned decimals 7, strings for name and symbol, and zero for balance and allowance. This verdict covers the interface and sampled reads. Stateful transfers, allowances, authorization and events on that WASM are outside the inspection.

Three pinned OpenZeppelin examples had the required static interface but needed constructor arguments and returned `INCONCLUSIVE`. The capped example returned `INTERFACE_INVALID` because it lacked `burn` and `burn_from`. The inspection skipped registration and reads for all four. That capped artifact supplies only negative interface evidence. Third-party behavioral results require separate stateful execution with explicit provisioning. [Upstream artifacts and reproduction](EXTERNAL_VALIDATION.md)

A separate local experiment provisioned the unmodified OpenZeppelin pausable WASM and ran the existing host suites. It passed 16 behavioral and five authorization checks in its initial unpaused state. This is evidence for that binary and those cases. The stock CLI's inspection verdict stays `INCONCLUSIVE`, and the hosted run did not include this experiment. [Reproduce the stateful experiment](EXTERNAL_VALIDATION.md#local-stateful-experiment-on-the-pausable-example)

The suite provides deterministic evidence for the listed cases. Full SEP-41 compliance, arbitrary account or supply invariants, fuzz coverage, and live network behavior remain outside its scope. [Known limitations](KNOWN_LIMITATIONS.md)
