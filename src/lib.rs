pub mod events;
pub mod fixture_tokens;
pub mod host_runner;
pub mod reporter;
pub mod sac_parity;
pub mod sep41_events;
pub mod token_runner;
pub mod types;
pub mod wasm_loader;

/// Legacy in-memory Rust token simulator (retained for existing callers; not Soroban host evidence).
pub use events::{EmittedTokenEvent, TokenEventType};
pub use fixture_tokens::{
    AcceptsPastApproveToken, AcceptsPastApproveTokenClient, DefectiveSep41Token,
    DefectiveSep41TokenClient, MapEventsReferenceToken, MapEventsReferenceTokenClient,
    MissingAuthToken, MissingAuthTokenClient, MissingEventsToken, MissingEventsTokenClient,
    NegativeAmountToken, NegativeAmountTokenClient, ReferenceSep41Token, ReferenceSep41TokenClient,
    WrongAllowanceMutationToken, WrongAllowanceMutationTokenClient, WrongBalanceMutationToken,
    WrongBalanceMutationTokenClient, WrongEventPayloadToken, WrongEventPayloadTokenClient,
};
pub use host_runner::{
    classify_verdict, CheckStatus, HostCheckOutcome, HostConformanceReport, OverallVerdict,
    SorobanHostRunner,
};
/// Legacy in-memory Rust scorecard helper (retained for existing callers; not Soroban host evidence).
pub use reporter::TokenScorecard;
pub use sac_parity::{
    classify_parity_entry, ParityExecutionOutcome, ParityExpectation, ParityStatus, SacParityEntry,
    SacParityMatrix, SacParityRunner,
};
pub use sep41_events::{
    contract_events_for, validate_approve_event, validate_burn_event, validate_clawback_event,
    validate_mint_event, validate_transfer_event, EventDataFormat, ParsedSep41Event,
    Sep41EventKind,
};
/// Legacy in-memory Rust token simulator (retained for existing callers; not Soroban host evidence).
pub use token_runner::{TokenError, TokenRunner};
/// Legacy in-memory Rust token state types (retained for existing callers; not Soroban host evidence).
pub use types::{AllowanceEntry, MockTokenState, TokenMetadata};
pub use wasm_loader::{
    classify_wasm_verdict, inspect_external_wasm_bytes, inspect_external_wasm_file,
    LiveReadProbeResult, ParsedSpecFunction, WasmInspectionReport, WasmVerificationVerdict,
};
