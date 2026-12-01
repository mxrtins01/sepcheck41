use sepcheck41::SacParityRunner;

#[test]
fn test_real_sac_parity_matrix_exposes_trustline_auth_and_clawback_divergences() {
    let matrix = SacParityRunner::run_real_sac_parity_matrix();
    assert_eq!(matrix.entries.len(), 4);
    assert_eq!(matrix.divergence_count(), 2);

    let std_tx = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "standard_transfer")
        .unwrap();
    assert!(std_tx.sac_succeeded);
    assert!(std_tx.custom_token_succeeded);
    assert!(!std_tx.diverged);

    let deauth = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "deauthorized_trustline_transfer")
        .unwrap();
    assert!(!deauth.sac_succeeded);
    assert!(deauth.custom_token_succeeded);
    assert!(deauth.diverged);

    let clawback = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "issuer_clawback")
        .unwrap();
    assert!(clawback.sac_succeeded);
    assert!(!clawback.custom_token_succeeded);
    assert!(clawback.diverged);

    let expiry = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "allowance_expiry_enforcement")
        .unwrap();
    assert!(expiry.sac_succeeded);
    assert!(expiry.custom_token_succeeded);
    assert!(!expiry.diverged);

    let md = matrix.to_markdown();
    assert!(md.contains("SAC vs Custom SEP-41 Dual-Execution Parity Matrix"));
    assert!(md.contains("issuer_clawback"));
}
