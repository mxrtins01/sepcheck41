# sepcheck41 CLI Guide

`sepcheck41` runs deterministic checks for SEP-0041 v0.5.2 using the local Soroban host. [Pinned specification](https://github.com/stellar/stellar-protocol/blob/4db3e802b2929c865a27bd43f2544c979150137d/ecosystem/sep-0041.md) · [Toolchain and setup](REPRODUCIBILITY.md)

---

## Commands

### 1. `sepcheck41 verify` — Flagship Verification Experiment

Runs the host assertions below. Use `bash scripts/verify-all.sh` to also run formatting, Clippy, the Rust tests, the reference WASM build, SARIF export and the defective parity exit check. [Artifact reproduction](EVIDENCE.md#reproduce-the-evidence)

- **Controls:** `StellarAssetContract-v2` (16/16 checks), `ReferenceSep41Token` (single-value/vec events, 16/16), and `MapEventsReferenceToken` (map events, 16/16).
- **Exact failure sets (7 behavioral negative controls):** `DefectiveSep41Token`, `MissingEventsToken`, `WrongEventPayloadToken`, `NegativeAmountToken`, `WrongBalanceMutationToken`, `WrongAllowanceMutationToken`, and `AcceptsPastApproveToken`.
- **Authorization enforcement:** `StellarAssetContract-v2` and `ReferenceSep41Token` pass five checks each with targeted `MockAuth` and no `mock_all_auths`. The separate `MissingAuthToken` mutant must fail exactly those five checks.
- **SAC Parity:** `ReferenceSep41Token` vs SAC v2 (PASS: 2 matches + 2 expected SAC divergences) and `DefectiveSep41Token` vs SAC v2 (FAIL: `UNEXPECTED_DIVERGENCE`).
- **Optional WASM inspection (`--wasm <file.wasm>`):** Validates the module, declared SEP-41 XDR signatures and exports. The verify gate also requires successful host registration and five read probes on the supplied binary. A constructor requiring arguments yields `INCONCLUSIVE` when the static checks pass.

```bash
cargo run --locked -- verify --format markdown
cargo run --locked -- verify --format json --out verify-host-only.json
# Build the reference WASM with scripts/verify-all.sh before supplying it.
cargo run --locked -- verify --wasm fixtures/reference_token_wasm/target/wasm32v1-none/release/reference_token_wasm.wasm --format json
```

Without `--wasm`, the JSON has `external_wasm: null`. Exit `0` means the selected assertions passed. Exit `1` means an assertion failed. Exit `2` covers invalid arguments, unreadable input or failure to write the report.

### 2. `sepcheck41 sac` — Live SAC v2 Behavioral Conformance

```bash
cargo run --locked -- sac --format json
cargo run --locked -- sac --format markdown
cargo run --locked -- sac --format sarif --out sac-report.sarif.json
```

### 3. `sepcheck41 auth` — Genuine Authorization Enforcement (No `mock_all_auths`)

Tests missing authorization, wrong signers, and targeted authorization for the exact required owner or spender on `transfer`, `approve`, `transfer_from`, `burn`, and `burn_from`. The suite checks sampled state after rejections.

```bash
cargo run --locked -- auth --format markdown
cargo run --locked -- auth --format json
cargo run --locked -- auth --format sarif --out auth-mutant.sarif.json
```

The authorization SARIF export describes the `MissingAuthToken` mutant.

### 4. `sepcheck41 compare` — Reference vs. Defective Comparative Proof

```bash
cargo run --locked -- compare --format json
cargo run --locked -- compare --format sarif --out compare.sarif.json
```

Exit `0` requires the reference to pass and the mutant to fail exactly `SEP41-ALLOWANCE-BOUNDARY-09`. The SARIF export describes the deliberately defective fixture only. `verify` JSON includes the full set of mutants.

### 5. `sepcheck41 parity` — Dual-Execution SAC v2 vs. Custom Token Parity

```bash
# Positive control (exits 0)
cargo run --locked -- parity --format markdown

# Negative control demonstrating non-zero exit (1) on unexpected divergence
cargo run --locked -- parity --defective --format json
```

### 6. `sepcheck41 wasm` — External `.wasm` Interface & Live Read Probe

```bash
cargo run --locked -- wasm path/to/token.wasm --format json
cargo run --locked -- wasm path/to/token.wasm --format markdown
```

Verdicts emitted: `INTERFACE_VALID`, `INTERFACE_INVALID`, `PARTIAL_VERIFICATION`, `INCONCLUSIVE`, `EXECUTION_ERROR`. Passing `INTERFACE_VALID` proves valid WASM, valid `contractspecv0` SEP-41 signatures, all 10 exports, host registration, and 5/5 read probes — it does **not** claim full stateful behavioral conformance for arbitrary uninitialized WASMs.
