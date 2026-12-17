# SAC vs. Custom SEP-41 Parity Guide

`SacParityRunner` (`src/sac_parity.rs`) deploys a real `StellarAssetContract` v2 (`RevocableFlag` + `ClawbackEnabledFlag`) alongside a custom SEP-41 contract and evaluates four scenarios (`standard_transfer`, `deauthorized_trustline_transfer`, `issuer_clawback`, `allowance_expiry_enforcement`) via `classify_parity_entry` (`ParityExpectation` and `ParityStatus`: `Match`, `ExpectedDivergence`, `UnexpectedDivergence`, `Incomplete`, `ExecutionError`).

## Scenarios and Divergences

- `standard_transfer` (`MustMatchBothSucceed` -> `Match`): both SAC v2 and a conforming SEP-41 token succeed on standard transfers.
- `deauthorized_trustline_transfer` (`ExpectedSacRejectsCustomSucceeds` -> `ExpectedDivergence`): SAC v2 rejects transfers on deauthorized trustlines (`SAC_BALANCE_DEAUTHORIZED = 11`), while custom SEP-41 contracts typically lack trustline freeze.
- `issuer_clawback` (`ExpectedSacSucceedsCustomRejects` -> `ExpectedDivergence`): SAC v2 supports issuer clawback (`ClawbackEnabledFlag`), whereas custom SEP-41 contracts without clawback reject or omit it.
- `allowance_expiry_enforcement` (`Match`): both sides reject spending expired allowances; a defective token that allows spending past expiry triggers `UnexpectedDivergence` and fails `all_assertions_passed()`.

## SAC Error Codes, Diagnostics & Usage

- Pinned constants in `src/sac_parity.rs`: `SAC_ALLOWANCE_ERROR = 9` and `SAC_BALANCE_DEAUTHORIZED = 11`.
- `ParityExecutionOutcome::ExpiredAllowanceSpent` captures `expiration_ledger`, `spend_ledger`, `reported_allowance`, `amount`, `sender_before`, `sender_after`, `recipient_before`, and `recipient_after`.
- Preconditions for `SacParityRunner::run_against_custom_contract`: protocol `>= 29`, ledger in `1..=u32::MAX - 21`, `env.mock_all_auths()`, and owner balance `>= 500`.

```rust
use sepcheck41::SacParityRunner;
use soroban_sdk::{testutils::{Address as _, Ledger as _}, Address, Env};

let env = Env::default();
env.mock_all_auths();
env.ledger().with_mut(|l| { l.protocol_version = 30; l.sequence_number = 500; });
let user_a = Address::generate(&env);
let custom_id = env.register(MySep41Token, ());
MySep41TokenClient::new(&env, &custom_id).mint(&user_a, &500);
let matrix = SacParityRunner::run_against_custom_contract(&env, "MySep41Token", &custom_id, &user_a);
assert!(matrix.all_assertions_passed());
```
