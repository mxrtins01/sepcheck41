use sepcheck41::SacParityRunner;

#[test]
fn test_real_sac_parity_matrix_exposes_trustline_auth_and_clawback_divergences() {
    let matrix = SacParityRunner::run_real_sac_parity_matrix();
    assert_eq!(matrix.entries.len(), 3);
    assert_eq!(matrix.divergence_count(), 2);

    let deauth = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "deauthorized_trustline_transfer")
        .unwrap();
    assert!(!deauth.sac_succeeded);
    assert!(deauth.diverged);

    let clawback = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "issuer_clawback")
        .unwrap();
    assert!(clawback.sac_succeeded);
    assert!(clawback.diverged);

    let md = matrix.to_markdown();
    assert!(md.contains("SAC vs Custom SEP-41 Parity Matrix"));
    assert!(md.contains("issuer_clawback"));
}
