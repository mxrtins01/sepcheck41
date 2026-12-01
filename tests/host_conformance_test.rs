use sepcheck41::{
    MockTokenState, SorobanHostRunner, TokenEventType, TokenRunner, WasmInspectionReport,
};

#[test]
fn test_real_soroban_host_runner_passes_sac_conformance() {
    let report = SorobanHostRunner::run_against_real_sac();
    assert!(report.all_passed(), "all SEP-41 host checks should pass on real SAC");
    assert_eq!(report.checks.len(), 10);
    assert!(report.emitted_host_events > 0);
    let md = report.to_markdown();
    assert!(md.contains("StellarAssetContract-v2"));
    assert!(md.contains("SEP41-ALLOWANCE-EXPIRY-05"));
    assert!(md.contains("SEP41-BURN-FROM-09"));
    assert!(report.to_json().unwrap().contains("\"target_name\""));
}

#[test]
fn test_wasm_interface_gate_requires_contractspec_and_all_five_read_probes() {
    let base = WasmInspectionReport {
        path: "token.wasm".to_string(),
        byte_size: 1024,
        valid_wasm_header: true,
        has_contract_spec: true,
        exported_functions: vec!["transfer".to_string()],
        missing_sep41_exports: vec![],
        host_registered: true,
        host_registration_error: None,
        live_decimals_probe: Some(7),
        live_read_probes_passed: 5,
        live_read_probes_total: 5,
    };
    assert!(base.passed_interface_check());

    let mut no_spec = base.clone();
    no_spec.has_contract_spec = false;
    assert!(!no_spec.passed_interface_check());

    let mut partial_probes = base.clone();
    partial_probes.live_read_probes_passed = 4;
    assert!(!partial_probes.passed_interface_check());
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
