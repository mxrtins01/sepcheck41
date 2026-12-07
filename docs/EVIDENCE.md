# Verification evidence

## Published revision and hosted results

GitHub Actions run `47734013002` succeeded on `main` with source and execution SHA `e8825679ebb1a599934bccefb5ad982210d4ec74`. The job log records 56 Rust tests passed, zero failures and zero ignored tests. The hosted job ran the six stages defined at that revision on Ubuntu 26.04 x86_64, image `20261129.15.1`. That older script checked the negative parity exit status. The hosted report contains the parity result, but the job did not independently decode the standalone negative output. [Source](https://github.com/mxrtins01/sepcheck41/tree/e8825679ebb1a599934bccefb5ad982210d4ec74) · [Hosted job](https://github.com/mxrtins01/sepcheck41/actions/runs/47734013002/job/146349700578)

Artifact `16022514972` was downloadable on 2026-12-07 and expires on 2027-01-06 at 02:13:36 UTC. The downloaded ZIP SHA-256 matched the API digest `3cecb711a171c4babb6986c936adbfdfa9b51187b7aea1ed9ebf3200a2fb1624`. The repository has copies of the three members for retention after the Actions artifact expires. Their provenance applies to the SHA above. [Artifact](https://github.com/mxrtins01/sepcheck41/actions/runs/47734013002/artifacts/16022514972) · [Member checksums](evidence/e882567/SHA256SUMS)

| Artifact member | Observed result |
| --- | --- |
| [Flagship JSON](evidence/e882567/verify-report.json) | All three 16-check controls passed, both five-check authorization controls passed, all seven behavioral mutants and the authorization mutant matched their expected failures, and the WASM inspector returned `INTERFACE_VALID`. |
| [Comparison SARIF](evidence/e882567/compare.sarif.json) | SARIF 2.1.0 with one deliberate finding, `SEP41-ALLOWANCE-BOUNDARY-09`. |
| [Execution versions](evidence/e882567/verification-versions.txt) | Exact checkout SHA, Rust and Cargo 1.95.0, Stellar CLI 28.1.0, SDK 29.0.1 and Stellar XDR 28.0.0. The lockfile pins host 29.0.1. |

The retained flagship JSON captures a successful post-expiry spend on the defective fixture. It read an allowance of 90 and transferred 10, changing sampled balances from `(340, 160)` to `(330, 170)`. The reference and SAC passed the matched expiry scenario. The recorded binary was 4,959 bytes with SHA-256 `8ed2758c44dcb98879b0264ee7af1e162484f44d27bb70f70c3fbf3aa9db0955`. The historical archive contains the WASM hash through the inspector report. [Historical JSON](evidence/e882567/verify-report.json)

## Reproduce the evidence

To replay the hosted source, check out its pinned SHA and use the toolchain in the reproduction guide. To check the retained file identities, run `sha256sum -c SHA256SUMS` from `docs/evidence/e882567`. [Toolchain](REPRODUCIBILITY.md)

```bash
git clone https://github.com/mxrtins01/sepcheck41.git
cd sepcheck41
git checkout --detach e8825679ebb1a599934bccefb5ad982210d4ec74
bash scripts/verify-all.sh
```

The updated workflow is pending hosted verification. From the updated checkout, `bash scripts/verify-all.sh ./target/evidence` runs formatting, locked Clippy and tests, builds the reference WASM into a fresh output directory, and executes the actual CLI binary. It validates the independent positive and expected-negative parity reports, ties the inspector report to the binary hash, and checks the exact SARIF rule. The optional directory retains the verified reports and binary. [Verification script](../scripts/verify-all.sh) · [Independent report checks](../scripts/check-flagship-reports.py)

## Behavioral host verification

The built-in Stellar Asset Contract (SAC v2) and two in-process Rust reference tokens each pass 16 checks in the local Soroban host. The scenarios cover direct, zero, self, delegated and muxed transfers, approval and allowance accounting, burns, metadata, and rejection cases with state checks. The allowance can be spent at `live_until_ledger`. At `live_until_ledger + 1` it reads zero and spending fails. The token's emitted XDR events are checked for required topics and values in single-value/vector and map formats. The custom-token muxed case checks recipient credit and `to_muxed_id`. The SAC case sends to the issuer and checks the resulting burn event. [Requirement mapping](SEP41_COVERAGE.md) · [Host runner](../src/host_runner.rs) · [Event validator](../src/sep41_events.rs)

The behavioral scenarios and parity comparisons use blanket mock authorization to exercise token behavior. A separate suite runs five authorization checks on SAC v2 and the vector-event reference. It clears authorization for the missing-signer attempt and uses targeted `MockAuth` entries for the wrong and correct signers. It checks that rejected calls preserve the sampled balances and allowance, and that the correct owner or spender can complete the operation. The calls cover `transfer`, `approve`, `transfer_from`, `burn`, and `burn_from`. Signature verification, custom-account authorization and live network execution are outside this evidence. [Authorization regression](../tests/falsifiable_tokens_test.rs) · [Known limitations](KNOWN_LIMITATIONS.md)

## SAC parity

The reference matrix contains two matches and two expected differences. The independent report checker requires exactly the four scenarios below and verifies the expired-spend observation separately from the process exit code. [Parity runner](../src/sac_parity.rs) · [Parity tests](../tests/sac_parity_test.rs)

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

The inspector validates the WASM module, decodes `contractspecv0` XDR, checks the input and output types and arity of all ten SEP-41 declarations, and checks for the required function exports and their core WASM ABI in the updated inspector. `transfer` declares a `MuxedAddress` recipient and `transfer_from` an `Address` recipient. When the interface passes and no constructor arguments are declared, the inspector attempts host registration and calls `decimals`, `name`, `symbol`, `balance`, and `allowance`. [WASM inspector](../src/wasm_loader.rs)

The hosted run inspected the 4,959-byte repository fixture with SHA-256 `8ed2758c44dcb98879b0264ee7af1e162484f44d27bb70f70c3fbf3aa9db0955`. It reported `INTERFACE_VALID` after successful registration and all five reads. The reads returned decimals 7, strings for name and symbol, and zero for balance and allowance. This verdict covers the interface and sampled reads. Stateful transfers, allowances, authorization and events on that WASM are outside the inspection.

Three pinned OpenZeppelin examples had the required static interface but needed constructor arguments and returned `INCONCLUSIVE`. The capped example returned `INTERFACE_INVALID` because it lacked `burn` and `burn_from`. The inspection skipped registration and reads for all four. That capped artifact supplies only negative interface evidence. Third-party behavioral results require separate stateful execution with explicit provisioning. [Upstream artifacts and reproduction](EXTERNAL_VALIDATION.md)

A separate local experiment provisioned the unmodified OpenZeppelin pausable WASM and ran the existing host suites. It passed 16 behavioral and five authorization checks in its initial unpaused state. This is evidence for that binary and those cases. The stock CLI's inspection verdict stays `INCONCLUSIVE`, and the hosted run did not include this experiment. [Reproduce the stateful experiment](EXTERNAL_VALIDATION.md#local-stateful-experiment-on-the-pausable-example)

The suite provides deterministic evidence for the listed cases. Full SEP-41 compliance, arbitrary account or supply invariants, fuzz coverage, and live network behavior remain outside its scope. [Known limitations](KNOWN_LIMITATIONS.md)
