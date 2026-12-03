use sepcheck41::{
    classify_wasm_verdict, MockTokenState, SorobanHostRunner, TokenEventType, TokenRunner,
    WasmInspectionReport, WasmVerificationVerdict,
};

#[test]
fn test_real_soroban_host_runner_passes_sac_conformance() {
    let report = SorobanHostRunner::run_against_real_sac();
    assert!(
        report.all_passed(),
        "all 16 SEP-41 host checks should pass on real SAC: {:?}",
        report.failed_checks()
    );
    assert_eq!(report.checks.len(), 16);
    assert!(report.emitted_host_events >= 8);
    let md = report.to_markdown();
    assert!(md.contains("StellarAssetContract-v2"));
    assert!(md.contains("SEP41-ALLOWANCE-BOUNDARY-09"));
    assert!(md.contains("SEP41-BURN-FROM-12"));
    assert!(md.contains("SEP41-MUXED-TRANSFER-16"));
    assert!(report.to_json().unwrap().contains("\"target_name\""));
}

#[test]
fn test_wasm_interface_gate_requires_contractspec_and_all_five_read_probes() {
    let base = WasmInspectionReport {
        path: "token.wasm".to_string(),
        byte_size: 1024,
        wasm_sha256: "00".repeat(32),
        verdict: WasmVerificationVerdict::InterfaceValid,
        scope_note: "interface + read probes only".to_string(),
        valid_wasm_header: true,
        wasm_validation_error: None,
        constructor_input_types: vec![],
        has_contract_spec: true,
        contract_spec_parsed: true,
        spec_functions: vec![],
        spec_signature_errors: vec![],
        exported_functions: vec!["transfer".to_string()],
        missing_sep41_exports: vec![],
        host_registered: true,
        host_registration_error: None,
        live_decimals_probe: Some(7),
        live_read_probes: vec![],
        live_read_probes_passed: 5,
        live_read_probes_total: 5,
    };
    assert!(base.passed_interface_check());

    assert_eq!(
        classify_wasm_verdict(true, false, false, &[], &[], true, false, 5, 5),
        WasmVerificationVerdict::InterfaceInvalid
    );
    assert_eq!(
        classify_wasm_verdict(true, true, true, &[], &[], true, false, 4, 5),
        WasmVerificationVerdict::PartialVerification
    );

    let mut partial = base.clone();
    partial.verdict = WasmVerificationVerdict::PartialVerification;
    assert!(!partial.passed_interface_check());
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
