use sepcheck41::{MockTokenState, TokenError, TokenRunner, TokenScorecard};

#[test]
fn test_direct_transfer_and_balance_conservation() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    state.mint("ALICE", 1_000_000);
    state.mint("BOB", 500_000);

    let initial_total: i128 = state.balances.values().sum();

    // Alice transfers 200,000 to Bob
    TokenRunner::transfer(&mut state, "ALICE", "BOB", 200_000, true)
        .expect("Authorized transfer must succeed");

    assert_eq!(*state.balances.get("ALICE").unwrap(), 800_000);
    assert_eq!(*state.balances.get("BOB").unwrap(), 700_000);

    let final_total: i128 = state.balances.values().sum();
    assert_eq!(
        initial_total, final_total,
        "Total balance must be conserved"
    );
}

#[test]
fn test_unauthorized_transfer_rejection() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    state.mint("ALICE", 1_000_000);

    let err = TokenRunner::transfer(&mut state, "ALICE", "BOB", 200_000, false)
        .expect_err("Unauthorized transfer must fail");

    assert!(matches!(err, TokenError::Unauthorized(ref acc) if acc == "ALICE"));
}

#[test]
fn test_allowance_lifecycle_and_spend_down() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    state.mint("ALICE", 1_000_000);

    // Alice approves Spender for 300,000 up to ledger 1500
    TokenRunner::approve(&mut state, "ALICE", "SPENDER", 300_000, 1500, true)
        .expect("Approve must succeed");

    // Spender transfers 100,000 from Alice to Bob
    TokenRunner::transfer_from(&mut state, "SPENDER", "ALICE", "BOB", 100_000, true)
        .expect("Transfer_from must succeed");

    assert_eq!(*state.balances.get("ALICE").unwrap(), 900_000);
    assert_eq!(*state.balances.get("BOB").unwrap(), 100_000);

    let allowance = state
        .allowances
        .get(&("ALICE".to_string(), "SPENDER".to_string()))
        .unwrap();
    assert_eq!(
        allowance.amount, 200_000,
        "Allowance must decay by exact transfer amount"
    );
}

#[test]
fn test_expired_allowance_rejection() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    state.mint("ALICE", 1_000_000);
    state.current_ledger = 2000; // Past expiration!

    TokenRunner::approve(&mut state, "ALICE", "SPENDER", 300_000, 1500, true)
        .expect("Approve must succeed");

    let err = TokenRunner::transfer_from(&mut state, "SPENDER", "ALICE", "BOB", 50_000, true)
        .expect_err("Expired allowance transfer must fail");

    assert!(matches!(err, TokenError::AllowanceExpired { .. }));
}

#[test]
fn test_burn_and_supply_invariant() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    state.mint("ALICE", 1_000_000);
    assert_eq!(state.total_supply, 1_000_000);
    TokenRunner::verify_supply_invariant(&state).expect("Initial supply invariant valid");

    // Authorized burn
    TokenRunner::burn(&mut state, "ALICE", 400_000, true).expect("Burn must succeed");
    assert_eq!(*state.balances.get("ALICE").unwrap(), 600_000);
    assert_eq!(state.total_supply, 600_000);
    TokenRunner::verify_supply_invariant(&state).expect("Post-burn supply invariant valid");

    // Over-burn
    let err =
        TokenRunner::burn(&mut state, "ALICE", 700_000, true).expect_err("Over-burn must fail");
    assert!(matches!(err, TokenError::InsufficientBalance { .. }));

    // Unauthorized burn
    let unauth_err =
        TokenRunner::burn(&mut state, "ALICE", 100_000, false).expect_err("Unauth burn fails");
    assert!(matches!(unauth_err, TokenError::Unauthorized(..)));
}

#[test]
fn test_burn_from_with_allowance() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    state.mint("ALICE", 1_000_000);

    TokenRunner::approve(&mut state, "ALICE", "SPENDER", 500_000, 1500, true)
        .expect("Approve must succeed");

    // Spender burns 200,000 of Alice's tokens
    TokenRunner::burn_from(&mut state, "SPENDER", "ALICE", 200_000, true)
        .expect("Burn_from must succeed");

    assert_eq!(*state.balances.get("ALICE").unwrap(), 800_000);
    assert_eq!(state.total_supply, 800_000);
    let allowance = state
        .allowances
        .get(&("ALICE".to_string(), "SPENDER".to_string()))
        .unwrap();
    assert_eq!(allowance.amount, 300_000);
    TokenRunner::verify_supply_invariant(&state).expect("Post burn_from invariant valid");

    // Over allowance burn_from
    let err = TokenRunner::burn_from(&mut state, "SPENDER", "ALICE", 400_000, true)
        .expect_err("Over allowance must fail");
    assert!(matches!(err, TokenError::InsufficientAllowance { .. }));
}

#[test]
fn test_allowance_invariants() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    TokenRunner::approve(&mut state, "ALICE", "SPENDER", 500_000, 1500, true).unwrap();
    TokenRunner::verify_allowance_invariants(&state).expect("Valid allowance invariant");

    // Manually corrupt allowance to negative
    state
        .allowances
        .get_mut(&("ALICE".to_string(), "SPENDER".to_string()))
        .unwrap()
        .amount = -50;
    let err =
        TokenRunner::verify_allowance_invariants(&state).expect_err("Negative allowance must fail");
    assert!(matches!(err, TokenError::NegativeAllowance { .. }));
}

#[test]
fn test_clawback_operation_and_events() {
    let mut state = MockTokenState::new("Clawback Token", "CLAW", 7);
    state.mint("USER_A", 10_000_000_000);

    TokenRunner::clawback(&mut state, "ADMIN_A", "USER_A", 4_000_000_000, true)
        .expect("Clawback should succeed");

    assert_eq!(state.balances.get("USER_A"), Some(&6_000_000_000));
    assert_eq!(state.total_supply, 6_000_000_000);

    assert!(state.emitted_events.iter().any(|e| matches!(
        &e.event,
        sepcheck41::TokenEventType::Clawback { admin, from, amount }
            if admin == "ADMIN_A" && from == "USER_A" && *amount == 4_000_000_000
    )));
}

#[test]
fn test_zero_allowance_reset() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    TokenRunner::approve(&mut state, "ALICE", "SPENDER", 500_000, 1500, true).unwrap();

    let entry = state
        .allowances
        .get(&("ALICE".to_string(), "SPENDER".to_string()))
        .unwrap();
    assert_eq!(entry.amount, 500_000);

    TokenRunner::reset_allowance(&mut state, "ALICE", "SPENDER", true).unwrap();
    let reset_entry = state
        .allowances
        .get(&("ALICE".to_string(), "SPENDER".to_string()))
        .unwrap();
    assert_eq!(reset_entry.amount, 0);

    let err = TokenRunner::reset_allowance(&mut state, "ALICE", "SPENDER", false).unwrap_err();
    assert!(matches!(err, TokenError::Unauthorized(..)));
}

#[test]
fn test_metadata_scaling_helpers() {
    let meta = sepcheck41::TokenMetadata {
        decimal: 7,
        name: "USD Coin".into(),
        symbol: "USDC".into(),
    };

    assert_eq!(meta.format_scaled(100_000_000), "10.0000000");
    assert_eq!(meta.format_scaled(15_000_000), "1.5000000");
    assert_eq!(meta.format_scaled(42), "0.0000042");
}

#[test]
fn test_clawback_unauthorized_rejection_and_supply_invariant() {
    let mut state = MockTokenState::new("Native Token", "NTK", 7);
    state.mint("USER_X", 500);

    let err = TokenRunner::clawback(&mut state, "FAKE_ADMIN", "USER_X", 100, false).unwrap_err();
    assert!(matches!(err, TokenError::Unauthorized(..)));

    TokenRunner::verify_supply_invariants(&state).expect("Supply invariant should hold");
}

#[test]
fn test_mutant_token_supply_corruption_is_detected() {
    let mut state = MockTokenState::new("Mutant Token", "MUT", 7);
    state.mint("ALICE", 1_000);
    state.total_supply += 100; // Deliberate mutant: supply changes without a balance update.

    let error = TokenRunner::verify_supply_invariants(&state)
        .expect_err("A supply mutation without matching balances must be rejected");
    assert!(matches!(
        error,
        TokenError::SupplyInvariantViolation {
            expected: 1_100,
            actual: 1_000
        }
    ));
}

#[test]
fn test_sample_metadata_and_events_fixture_deserialization() {
    let meta_path = std::path::Path::new("examples/fixtures/sample_token_metadata.json");
    assert!(meta_path.exists());
    let meta_raw = std::fs::read_to_string(meta_path).expect("read metadata json");
    let meta: serde_json::Value = serde_json::from_str(&meta_raw).expect("parse metadata");
    assert_eq!(meta["symbol"], "SLTK");
    assert_eq!(meta["decimals"], 7);

    let event_path = std::path::Path::new("examples/fixtures/sample_event_logs.json");
    assert!(event_path.exists());
    let events_raw = std::fs::read_to_string(event_path).expect("read event json");
    let events: serde_json::Value = serde_json::from_str(&events_raw).expect("parse events");
    assert_eq!(events.as_array().expect("array").len(), 2);
}

#[test]
fn test_allowance_ttl_boundary_validation() {
    let current_ledger = 100_000;
    let max_duration = 50_000;

    // Within threshold -> Ok
    let ok = TokenRunner::validate_allowance_ttl(140_000, current_ledger, max_duration);
    assert!(ok.is_ok());

    // Exceeds threshold -> Err(AllowanceExpirationExceeded)
    let err = TokenRunner::validate_allowance_ttl(160_000, current_ledger, max_duration);
    assert!(matches!(
        err,
        Err(TokenError::AllowanceExpirationExceeded {
            expiration: 160_000,
            max_allowed: 150_000
        })
    ));
}

#[test]
fn test_token_scorecard_csv_export() {
    let scorecard = TokenScorecard::new("USDC", 10, 10, 0);
    let csv = scorecard.to_csv();
    assert!(csv.starts_with("symbol,total,passed,failed,conformance_rate_pct\n"));
    assert!(csv.contains("USDC,10,10,0,100.00"));

    let guide = std::path::Path::new("docs/CLI_GUIDE.md");
    assert!(guide.exists());
    let guide_content = std::fs::read_to_string(guide).expect("read guide");
    assert!(guide_content.contains("sepcheck41 CLI Guide"));
}

#[test]
fn test_zero_amount_transfer_invariants() {
    let mut state = MockTokenState::new("Native", "NTK", 7);
    state.mint("ALICE", 500);

    // Transfer 0 tokens
    TokenRunner::transfer(&mut state, "ALICE", "BOB", 0, true)
        .expect("Zero amount transfer must succeed");

    assert_eq!(*state.balances.get("ALICE").unwrap(), 500);
    assert_eq!(state.balances.get("BOB").copied().unwrap_or(0), 0);
    assert!(TokenRunner::verify_zero_transfer_conservation(500, 500));
}

#[test]
fn test_scorecard_badge_markdown() {
    let pass_scorecard = TokenScorecard::new("USDC", 10, 10, 0);
    let pass_badge = pass_scorecard.to_badge_markdown();
    assert!(pass_badge.contains("passing-brightgreen"));

    let fail_scorecard = TokenScorecard::new("USDC", 10, 8, 2);
    let fail_badge = fail_scorecard.to_badge_markdown();
    assert!(fail_badge.contains("failing-red"));
}

#[test]
fn test_symbol_format_validation() {
    use sepcheck41::TokenMetadata;

    assert!(TokenMetadata::validate_symbol_format("USDC").is_ok());
    assert!(TokenMetadata::validate_symbol_format("XLM").is_ok());
    assert!(TokenMetadata::validate_symbol_format("POOL_SHARE").is_ok());

    assert!(TokenMetadata::validate_symbol_format("").is_err());
    assert!(TokenMetadata::validate_symbol_format("TOOLONGSYMBOL123").is_err());
    assert!(TokenMetadata::validate_symbol_format("BAD-SYM$").is_err());
}
