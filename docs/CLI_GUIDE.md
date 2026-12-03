# sepcheck41 CLI Guide

`sepcheck41` verifies Stellar Soroban token contracts against the official [SEP-0041 Token Interface Specification (v0.5.2)](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0041.md) using live `soroban-sdk` (`29.0.1`) host execution.

---

## Commands

### 1. `sepcheck41 verify` — Flagship Verification Experiment

Runs the complete end-to-end verification suite in a single command:

- **Controls:** `StellarAssetContract-v2` (16/16 checks), `ReferenceSep41Token` (single-value/vec events, 16/16), and `MapEventsReferenceToken` (map events, 16/16).
- **Exact failure sets (7 behavioral negative controls):** `DefectiveSep41Token`, `MissingEventsToken`, `WrongEventPayloadToken`, `NegativeAmountToken`, `WrongBalanceMutationToken`, `WrongAllowanceMutationToken`, and `AcceptsPastApproveToken`.
- **Genuine Authorization Enforcement (no `mock_all_auths`):** `StellarAssetContract-v2` (5/5 PASS), `ReferenceSep41Token` (5/5 PASS), and `MissingAuthToken` (5/5 FAIL).
- **SAC Parity:** `ReferenceSep41Token` vs SAC v2 (PASS: 2 matches + 2 expected SAC divergences) and `DefectiveSep41Token` vs SAC v2 (FAIL: `UNEXPECTED_DIVERGENCE`).
- **Optional External WASM (`--wasm <file.wasm>`):** Full `contractspecv0` XDR signature check, export check, host registration, and 5/5 live read probes.

```bash
cargo run -- verify --format markdown
cargo run -- verify --format json --out verify-report.json
cargo run -- verify --wasm fixtures/reference_token_wasm/target/wasm32v1-none/release/reference_token_wasm.wasm --format json
```

Exit codes: `0` = all flagship assertions passed, `1` = one or more assertions failed, `2` = invalid CLI arguments or unreadable file.

### 2. `sepcheck41 sac` — Live SAC v2 Behavioral Conformance

```bash
cargo run -- sac --format json
cargo run -- sac --format markdown
cargo run -- sac --format sarif --out sac-report.sarif.json
```

### 3. `sepcheck41 auth` — Genuine Authorization Enforcement (No `mock_all_auths`)

Tests missing authorization, wrong signers, and exact required signers on `transfer`, `approve`, `transfer_from`, `burn`, and `burn_from`.

```bash
cargo run -- auth --format markdown
cargo run -- auth --format json
```

### 4. `sepcheck41 compare` — Reference vs. Defective Comparative Proof

```bash
cargo run -- compare --format json
cargo run -- compare --format sarif --out compare.sarif.json
```

### 5. `sepcheck41 parity` — Dual-Execution SAC v2 vs. Custom Token Parity

```bash
# Positive control (exits 0)
cargo run -- parity --format markdown

# Negative control demonstrating non-zero exit (1) on unexpected divergence
cargo run -- parity --defective --format json
```

### 6. `sepcheck41 wasm` — External `.wasm` Interface & Live Read Probe

```bash
cargo run -- wasm path/to/token.wasm --format json
cargo run -- wasm path/to/token.wasm --format markdown
```

Verdicts emitted: `INTERFACE_VALID`, `INTERFACE_INVALID`, `PARTIAL_VERIFICATION`, `INCONCLUSIVE`, `EXECUTION_ERROR`. Passing `INTERFACE_VALID` proves valid WASM, valid `contractspecv0` SEP-41 signatures, all 10 exports, host registration, and 5/5 read probes — it does **not** claim full stateful behavioral conformance for arbitrary uninitialized WASMs.
