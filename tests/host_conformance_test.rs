use sepcheck41::{MockTokenState, SorobanHostRunner, TokenEventType, TokenRunner};

#[test]
fn test_real_soroban_host_runner_passes_sac_conformance() {
    let report = SorobanHostRunner::run_against_real_sac();
    assert!(report.all_passed(), "all SEP-41 host checks should pass on real SAC");
    assert_eq!(report.checks.len(), 6);
    assert!(report.emitted_host_events > 0);
    let md = report.to_markdown();
    assert!(md.contains("StellarAssetContract-v2"));
    assert!(md.contains("SEP41-ALLOWANCE-EXPIRY-05"));
    assert!(report.to_json().unwrap().contains("\"target_name\""));
}

#[test]
fn test_transfer_from_emits_transfer_event_in_mock_runner() {
    let mut state = MockTokenState::new("Test Token", "TST", 7);
    state.balances.insert("ALICE".to_string(), 500);
    TokenRunner::approve(&mut state, "ALICE", "SPENDER", 200, 2000, true).unwrap();
    TokenRunner::transfer_from(&mut state, "SPENDER", "ALICE", "BOB", 120, true).unwrap();

    assert!(state.emitted_events.iter().any(|e| matches!(
        &e.event,
        TokenEventType::Transfer { from, to, amount } if from == "ALICE" && to == "BOB" && *amount == 120
    )));
}
