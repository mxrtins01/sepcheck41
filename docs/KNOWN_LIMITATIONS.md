# Known Limitations

`sepcheck41` is intentionally narrow and reports explicit verdicts rather than overclaiming coverage. The following limitations are known and documented:

1. **External `.wasm` provisioning is outside the CLI**
   - `sepcheck41 wasm <file.wasm>` validates the WASM module, `contractspecv0` XDR declarations and all 10 required function exports. Where the static checks pass and no constructor inputs are declared, it attempts Soroban host registration and five read-only probes (`decimals`, `name`, `symbol`, `balance`, `allowance`).
   - Arbitrary external `.wasm` contracts that declare a non-empty `__constructor` (such as OpenZeppelin Stellar Contracts fungible tokens) require contract-specific constructor arguments and, when the required signatures and exports are present, are classified as `INCONCLUSIVE` rather than passed or silently skipped.
   - The flagship CLI runs the 16 behavioral checks against in-process SAC v2 and Rust fixture contracts. A separate local experiment ran those checks and the authorization suite on one explicitly provisioned OpenZeppelin WASM. [External inspection and stateful experiment](EXTERNAL_VALIDATION.md)

2. **SAC v2 Non-Issuer Classic `G...` Muxed Transfers in In-Memory Host:**
   - In the in-memory environment, `register_stellar_asset_contract_v2` creates the asset issuer's classic account (`G...`). The harness funds its test holder by minting through the SAC. Arbitrary generated `G...` accounts lack pre-existing classic trustline entries.
   - `SEP41-MUXED-TRANSFER-16` tests full non-issuer `MuxedAddress` transfers (debit + credit + map event with `to_muxed_id`) against custom SEP-41 tokens, and tests `MuxedAddress` ABI acceptance + debit + CAP-46-6 `burn` event against `StellarAssetContract-v2` using the initialized issuer account.

3. **Authorization Scope:**
   - `sepcheck41 auth` verifies Soroban host authorization enforcement (`require_auth`) using `env.set_auths(&[])` and targeted `MockAuth` invocations (never `mock_all_auths`).
   - Custom smart-account `__check_auth` contracts, Ed25519 signature verification over live network transactions, and multi-hop cross-contract sub-invocations are not yet tested.

4. **Protocol & SDK Scope:**
   - Tested on local protocol 29 with Soroban SDK and host 29.0.1, Stellar XDR 28.0.0, Rust and Cargo 1.95.0, and Stellar CLI 28.1.0. SDK 30 fixture builds and Protocol 30 runtime behavior remain unverified. [Toolchain details](REPRODUCIBILITY.md)
   - Host scenarios run locally in `soroban_sdk::Env` without live RPC. Initial toolchain installation and dependency downloads can require network access.

5. **Legacy Mock Simulator Modules:**
   - `src/token_runner.rs`, `src/types.rs`, `src/events.rs`, and `src/reporter.rs` are retained for backward compatibility with early unit tests (`tests/sep41_test.rs`). They are **not** used by the flagship Soroban host conformance suite (`verify`, `sac`, `auth`, `compare`, `parity`, `wasm`).


## Evidence limits

- The WASM gate checks declared XDR signatures and exported names. Its runtime coverage is limited to five read calls. It does not check mutation, authorization or event behavior.
- A provisioning profile would need to tie typed constructor arguments and funding calls to a WASM hash, ledger/protocol and explicit signer policy. Independent validation of such a profile belongs before adding a stateful verdict.
- The behavioral invariants cover balances and allowances of fixture accounts. SEP-41 supplies no standard total-supply method. The suite cannot infer total supply across arbitrary accounts or run property-based sequences.
- The authorization suite uses matched calls and checks rollback. The pinned host can surface missing authorization as a generic `Context/InvalidAction` error. That error alone cannot identify the cause on arbitrary contracts.
- SAC parity compares four local scenarios. Trustline deauthorization and issuer clawback are intentional SAC differences. Tests do not reproduce network transaction or classic trustline lifecycle behavior.
