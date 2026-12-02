# Known Limitations

`sepcheck41` is intentionally narrow and reports explicit verdicts rather than overclaiming coverage. The following limitations are known and documented:

1. **External `.wasm` Stateful Execution Requires Constructor/Mint Provisioning (Not Yet Implemented):**
   - `sepcheck41 wasm <file.wasm>` verifies WASM magic/version, `contractspecv0` XDR function signatures and arities, all 10 required SEP-41 exports, Soroban host registration, and 5 live read-only probes (`decimals`, `name`, `symbol`, `balance`, `allowance`).
   - Arbitrary external `.wasm` contracts that declare a non-empty `__constructor` (such as OpenZeppelin Stellar Contracts fungible tokens) cannot be deployed without contract-specific constructor arguments and are honestly classified as `INCONCLUSIVE` rather than passed or silently skipped.
   - Full 16-check stateful behavioral conformance (`transfer`, `transfer_from`, `burn`, `burn_from`, allowance expiry, events) currently runs against in-process Soroban contracts (`StellarAssetContract-v2` and Rust contracts registered in `soroban_sdk::Env`).

2. **SAC v2 Non-Issuer Classic `G...` Muxed Transfers in In-Memory Host:**
   - In `soroban-sdk 29.0.1`'s in-memory `Env`, `register_stellar_asset_contract_v2` initializes a classic ledger account for the asset issuer (`G...`) and Soroban contract balances for `C...` addresses, but arbitrary generated `G...` accounts do not have pre-existing classic trustline ledger entries.
   - `SEP41-MUXED-TRANSFER-16` tests full non-issuer `MuxedAddress` transfers (debit + credit + map event with `to_muxed_id`) against custom SEP-41 tokens, and tests `MuxedAddress` ABI acceptance + debit + CAP-46-6 `burn` event against `StellarAssetContract-v2` using the initialized issuer account.

3. **Authorization Scope:**
   - `sepcheck41 auth` verifies Soroban host authorization enforcement (`require_auth`) using `env.set_auths(&[])` and targeted `MockAuth` invocations (never `mock_all_auths`).
   - Custom smart-account `__check_auth` contracts, Ed25519 signature verification over live network transactions, and multi-hop cross-contract sub-invocations are not yet tested.

4. **Protocol & SDK Scope:**
   - Tested and pinned against `soroban-sdk 29.0.1` (`stellar-xdr 28.0.0`) on Rust `1.95.0` and `stellar-cli 28.1.0`.
   - Live RPC / testnet / mainnet contract querying is not implemented; all execution is local, deterministic, and offline-reproducible in `soroban_sdk::Env`.

5. **Legacy Mock Simulator Modules:**
   - `src/token_runner.rs`, `src/types.rs`, `src/events.rs`, and `src/reporter.rs` are retained for backward compatibility with early unit tests (`tests/sep41_test.rs`). They are **not** used by the flagship Soroban host conformance suite (`verify`, `sac`, `auth`, `compare`, `parity`, `wasm`).
