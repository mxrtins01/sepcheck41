# SEP-0041 Token Interface Conformance Guide

`sepcheck41` validates Stellar Soroban smart contract tokens against the official [SEP-0041 Token Interface Specification](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0041.md).

---

## 1. Conformance Rule Matrix

| Method / Invariant | Check Description | Compliance Severity |
|---|---|---|
| `transfer` | Requires authorization, verifies balances, conserves total supply | Critical |
| `transfer_from` | Requires spender authorization, checks valid unexpired allowance, decrements allowance | Critical |
| `approve` | Sets allowance expiration up to maximum ledger horizon, supports zero-reset | High |
| `burn` / `burn_from` | Decreases supply and holder balance monotonically, emits burn event | Critical |
| `clawback` | Restricted to authorized admin account, verifies supply invariants | High |
| `decimals` / `name` | Validates standard decimal ranges (0..=18) and ASCII symbol encodings | Medium |

---

## 2. CLI Invocation

```bash
# Execute conformance test suite against live or local Soroban token
sepcheck41 verify --contract <CONTRACT_ID> --rpc-url <RPC_URL>

# Export test scorecard to CSV
sepcheck41 verify --contract <CONTRACT_ID> --format csv > scorecard.csv
```
