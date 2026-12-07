# SEP-0041 Specification Coverage Matrix

The coverage below uses the SEP-0041 v0.5.2 draft updated 2026-08-24. [Pinned specification](https://github.com/stellar/stellar-protocol/blob/4db3e802b2929c865a27bd43f2544c979150137d/ecosystem/sep-0041.md)

## Mandatory vs. Optional Distinction

- **Mandatory interface methods (10):** `allowance`, `approve`, `balance`, `transfer`, `transfer_from`, `burn`, `burn_from`, `decimals`, `name`, `symbol`.
- **Optional / implementation-defined administrative methods:** `mint`, `clawback`, `init_asset` (SEP-41 intentionally does not standardize their function signatures; however, when a contract performs mint or clawback, it MUST emit conforming `mint` / `clawback` events and update total supply accordingly).
- **Dual event data formats (SEP-41 v0.5.0+):** Tokens may emit events in either single-value/vec format OR map format (`Map<Symbol, Val>`), and may include additional topics or map keys. `sepcheck41` accepts both formats.

## Requirement-to-Test Mapping

The behavioral report contains 16 check IDs per target and the authorization report contains five. The mint, clawback, event-format and WASM rows below describe additional coverage and do not add to those counts. [Exact mutant failure sets](EVIDENCE.md#negative-controls)

| Requirement ID | SEP-41 Clause | Mandatory / Optional | Verified By (Host Check / Test) | Isolated Negative Control |
| :--- | :--- | :---: | :--- | :--- |
| `SEP41-TRANSFER-01` | `transfer` balance mutation & `transfer` event | Mandatory | `host_runner::run_behavioral_suite`, `tests/host_conformance_test.rs` | `MissingEventsToken`, `WrongEventPayloadToken`, `WrongBalanceMutationToken` |
| `SEP41-TRANSFER-ZERO-02` | `transfer` with `amount == 0` & `transfer` event | Mandatory | `host_runner::run_behavioral_suite` | `MissingEventsToken`, `WrongEventPayloadToken` |
| `SEP41-TRANSFER-SELF-03` | `transfer` with `from == to` preserves balance & emits event | Mandatory | `host_runner::run_behavioral_suite` | `MissingEventsToken`, `WrongEventPayloadToken`, `WrongBalanceMutationToken` |
| `SEP41-APPROVE-04` | `approve` sets allowance & emits `approve` event (`amount`, `live_until_ledger`) | Mandatory | `host_runner::run_behavioral_suite` | `MissingEventsToken` |
| `SEP41-APPROVE-OVERWRITE-05` | `approve` overwrites (not adds); `amount == 0` allowed with past `live_until_ledger` | Mandatory | `host_runner::run_behavioral_suite` | — |
| `SEP41-APPROVE-PAST-LEDGER-06` | `approve` with `amount > 0` and `live_until_ledger < current_ledger` fails | Mandatory | `host_runner::run_behavioral_suite` | `AcceptsPastApproveToken` |
| `SEP41-APPROVE-NEGATIVE-07` | `approve` with `amount < 0` fails & preserves allowance | Mandatory | `host_runner::run_behavioral_suite` | — |
| `SEP41-TRANSFER-FROM-08` | `transfer_from` updates both balances, decrements allowance and emits `transfer`. Check 09 exercises the original expiry boundary. | Mandatory | `host_runner::run_behavioral_suite` | `MissingEventsToken`, `WrongEventPayloadToken`, `WrongAllowanceMutationToken` |
| `SEP41-ALLOWANCE-BOUNDARY-09` | Exact boundary: valid at `ledger == live_until_ledger`; returns `0` & fails spend at `ledger == live_until_ledger + 1` | Mandatory | `host_runner::run_behavioral_suite`, `tests/state_machine_invariants_test.rs` | `DefectiveSep41Token`, `WrongAllowanceMutationToken` |
| `SEP41-INSUFFICIENT-ALLOWANCE-10` | `transfer_from` exceeding allowance fails & preserves balances/allowance | Mandatory | `host_runner::run_behavioral_suite` | — |
| `SEP41-BURN-11` | `burn` decrements balance & emits `burn` event | Mandatory | `host_runner::run_behavioral_suite` | `MissingEventsToken` |
| `SEP41-BURN-FROM-12` | `burn_from` decrements balance & allowance, emits `burn` event | Mandatory | `host_runner::run_behavioral_suite` | `MissingEventsToken` |
| `SEP41-NEGATIVE-AMOUNT-13` | Negative amounts rejected across `transfer`, `transfer_from`, `burn`, `burn_from` | Mandatory | `host_runner::run_behavioral_suite` | `NegativeAmountToken` |
| `SEP41-INSUFFICIENT-BALANCE-14` | Over-balance `transfer`, `transfer_from`, `burn`, `burn_from` fail & preserve state | Mandatory | `host_runner::run_behavioral_suite` | — |
| `SEP41-METADATA-15` | `decimals` returns a `u32`; `name` and `symbol` each return a string | Mandatory | `host_runner::run_behavioral_suite` | — |
| `SEP41-MUXED-TRANSFER-16` | `transfer` to `MuxedAddress` emits map event with `to_muxed_id` (or CAP-46-6 burn on SAC issuer) | Mandatory (v0.4.0+) | `host_runner::run_behavioral_suite_with_muxed` | `MissingEventsToken`, `WrongEventPayloadToken`, `WrongBalanceMutationToken` |
| `SEP41-AUTH-TRANSFER-01` | `transfer` enforces `from.require_auth()` (rejects missing auth & wrong signer) | Mandatory | `host_runner::run_auth_enforcement_suite` (no `mock_all_auths`) | `MissingAuthToken` |
| `SEP41-AUTH-APPROVE-02` | `approve` enforces `from.require_auth()` | Mandatory | `host_runner::run_auth_enforcement_suite` (no `mock_all_auths`) | `MissingAuthToken` |
| `SEP41-AUTH-TRANSFER-FROM-03` | `transfer_from` enforces `spender.require_auth()` (rejects owner signer) | Mandatory | `host_runner::run_auth_enforcement_suite` (no `mock_all_auths`) | `MissingAuthToken` |
| `SEP41-AUTH-BURN-04` | `burn` enforces `from.require_auth()` | Mandatory | `host_runner::run_auth_enforcement_suite` (no `mock_all_auths`) | `MissingAuthToken` |
| `SEP41-AUTH-BURN-FROM-05` | `burn_from` enforces `spender.require_auth()` | Mandatory | `host_runner::run_auth_enforcement_suite` (no `mock_all_auths`) | `MissingAuthToken` |
| `SEP41-MINT-EVENT` | `mint` emits valid `mint` event | Conditional (when `mint` exists) | `sep41_events::tests::validates_real_sac_mint_and_clawback_events` | — |
| `SEP41-CLAWBACK-EVENT` | `clawback` emits `clawback` event with NO concurrent `burn`/`transfer` | Conditional (when `clawback` exists) | `sep41_events::tests`, `sac_parity::run_against_custom_contract` | — |
| `SEP41-EVENTS-DUAL-FORMAT` | Both single-value/vec and map event formats accepted | Verifier interoperability | `tests/falsifiable_tokens_test.rs::test_reference_tokens_pass_both_event_formats` | `WrongEventPayloadToken` |
| `SEP41-WASM-SPEC` | `contractspecv0` XDR signatures + 10 exports with core WASM ABI + 5 live read probes | External WASM Scope | `wasm_loader::inspect_external_wasm_bytes`, `tests/cli_e2e_test.rs` | Malformed / missing-export WASMs |

## Regression checks

- The WASM tests cover missing and duplicate declarations, input and output types and counts, corrupt modules and XDR, missing metadata, a core-WASM ABI mismatch despite valid XDR, and a complete interface that needs constructor arguments.
- Event tests cover the approve vector and map, extra symbol keys and topics, address order, malformed payloads, muxed ID types and lengths, and real SAC mint and clawback. The host report distinguishes unsupported encodings and ambiguous evidence from invalid required values.
- The parity regression forces approvals to fail and checks that two later rejections cannot produce an expiry pass. The real SAC and reference tests cover spending at expiration and rejection on the next ledger.

## Scenario inputs and observations

The behavior checks use mock authorization to isolate state and events. The five corresponding auth cases use the expected owner for direct transfer, approval and burn, and the spender for delegated transfer and burn. For each, an empty auth set and an incorrect signer must be rejected with sampled state preserved. A matching root authorization and the expected state change must be observed on the authorized call.

| Check | Input and boundary | State and event observed | Error evidence or limit |
| --- | --- | --- | --- |
| 01 | Owner transfers 100 | Debit, credit, transfer topics and amount | Requires decoded unit success |
| 02 | Transfer zero | Both balances unchanged, transfer amount zero | Harness case for the selected tokens |
| 03 | Transfer 25 to self | Owner balance stable and same from/to in event | Positive case |
| 04 | Approve 250 with future expiry | Allowance 250, approve topics, amount and ledger | Positive case |
| 05 | Overwrite with 300, revoke with 0 at past ledger | Allowance 300 then 0, then restored to 250 | Event inspected for the initial approval in 04 |
| 06 | Approve positive amount at current minus one | Allowance unchanged | Contract error or panic trap rejection |
| 07 | Approve negative amount at valid future ledger | Allowance unchanged | Contract error or panic trap rejection |
| 08 | Spend 150 of 250 | Debit and credit, allowance 100, transfer event | The next check tests the original expiry |
| 09 | Spend 20 exactly at expiry, try another 10 next ledger | Both balances move at expiry and stay fixed after it, allowance 100 to 80 then zero | Contract error or panic trap after expiry; parity exposes the defective spend separately |
| 10 | Spend 31 after approving 30 | Both balances and allowance preserved | Verified approval plus contract/trap rejection |
| 11 | Burn 50 from holder | Holder debit and burn event | Positive case |
| 12 | Burn 25 after approving 40 | Owner debit, allowance 15 and burn event | Verified approval and decoded success |
| 13 | Negative transfer, delegated transfer, burn and delegated burn | Both sampled balances and allowance unchanged | Contract error or panic trap for all four |
| 14 | Request owner balance plus one | Both balances preserved, delegated cases have a sufficient recorded allowance | Contract error or panic trap for all four |
| 15 | Read decimals, name and symbol | Decoded `u32` and strings | Metadata semantics remain outside the assertion |
| 16 | Transfer 15 with numeric muxed ID | Custom token debit, underlying credit, address topics and exact ID. SAC sender debit and issuer-route burn. | Other classic trustline and legacy memo paths remain outside this case |
