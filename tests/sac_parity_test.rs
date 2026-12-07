use sepcheck41::{
    classify_parity_entry, ParityExecutionOutcome, ParityExpectation, ParityStatus, SacParityEntry,
    SacParityMatrix, SacParityRunner,
};

#[test]
fn test_real_sac_parity_matrix_exposes_expected_divergences_and_passes() {
    let matrix = SacParityRunner::run_real_sac_parity_matrix();
    assert!(
        matrix.all_assertions_passed(),
        "reference token parity matrix should pass all assertions: {:?}",
        matrix.unexpected_failures()
    );
    assert_eq!(matrix.entries.len(), 4);
    assert_eq!(matrix.divergence_count(), 2);

    let std_tx = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "standard_transfer")
        .unwrap();
    assert_eq!(std_tx.status, ParityStatus::Match);
    assert!(!std_tx.diverged);

    let deauth = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "deauthorized_trustline_transfer")
        .unwrap();
    assert_eq!(deauth.status, ParityStatus::ExpectedDivergence);
    assert!(!deauth.sac_succeeded);
    assert!(deauth.custom_token_succeeded);

    let clawback = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "issuer_clawback")
        .unwrap();
    assert_eq!(clawback.status, ParityStatus::ExpectedDivergence);
    assert!(clawback.sac_succeeded);
    assert!(!clawback.custom_token_succeeded);

    let expiry = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "allowance_expiry_enforcement")
        .unwrap();
    assert_eq!(expiry.status, ParityStatus::Match);

    let md = matrix.to_markdown();
    assert!(md.contains("SAC vs Custom SEP-41 Dual-Execution Parity Matrix"));
    assert!(md.contains("**Verdict:** PASS"));
    assert!(md.contains("issuer_clawback"));
}

#[test]
fn test_sac_parity_fails_on_unexpected_divergence_with_defective_token() {
    let matrix = SacParityRunner::run_sac_parity_against_defective();
    assert!(
        !matrix.all_assertions_passed(),
        "defective token parity matrix MUST fail assertions"
    );
    let expiry = matrix
        .entries
        .iter()
        .find(|e| e.scenario == "allowance_expiry_enforcement")
        .unwrap();
    assert_eq!(expiry.status, ParityStatus::UnexpectedDivergence);
    assert!(expiry.sac_succeeded);
    assert!(!expiry.custom_token_succeeded);
    assert!(matrix.to_markdown().contains("**Verdict:** FAIL"));
}

#[test]
fn test_sac_parity_rejects_missing_results_execution_errors_and_empty_matrix() {
    let missing_entry = SacParityEntry::evaluate(
        "missing_custom",
        ParityExecutionOutcome::Succeeded,
        ParityExecutionOutcome::Missing,
        ParityExpectation::MustMatchBothSucceed,
        "missing custom result",
    );
    assert_eq!(missing_entry.status, ParityStatus::Incomplete);

    let err_entry = SacParityEntry::evaluate(
        "host_error",
        ParityExecutionOutcome::ExecutionError("trap".into()),
        ParityExecutionOutcome::Succeeded,
        ParityExpectation::MustMatchBothSucceed,
        "execution error",
    );
    assert_eq!(err_entry.status, ParityStatus::ExecutionError);

    let matrix_missing = SacParityMatrix {
        custom_target: "Test".into(),
        entries: vec![missing_entry],
    };
    assert!(!matrix_missing.all_assertions_passed());

    let matrix_err = SacParityMatrix {
        custom_target: "Test".into(),
        entries: vec![err_entry],
    };
    assert!(!matrix_err.all_assertions_passed());

    let empty = SacParityMatrix {
        custom_target: "Empty".into(),
        entries: vec![],
    };
    assert!(!empty.all_assertions_passed());

    // Missing vs Missing must STILL be Incomplete, never Match!
    assert_eq!(
        classify_parity_entry(
            &ParityExecutionOutcome::Missing,
            &ParityExecutionOutcome::Missing,
            ParityExpectation::MustMatchBothReject
        ),
        ParityStatus::Incomplete
    );
}

#[test]
fn caller_provisioned_custom_token_parity_supports_nondefault_balance_and_setup_errors() {
    use sepcheck41::{ReferenceSep41Token, ReferenceSep41TokenClient};
    use soroban_sdk::{
        testutils::{Address as _, Ledger as _},
        Address, Env,
    };

    // Caller provisions owner with 1_000 (not hardcoded 500) at ledger 1000
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 1000);
    let owner = Address::generate(&env);
    let id = env.register(ReferenceSep41Token, ());
    ReferenceSep41TokenClient::new(&env, &id).mint(&owner, &1_000);

    let matrix = SacParityRunner::run_against_custom_contract(&env, "CallerToken", &id, &owner);
    assert!(
        matrix.all_assertions_passed(),
        "caller-provisioned token with 1_000 balance should pass SAC parity: {:?}",
        matrix.unexpected_failures()
    );
    assert_eq!(matrix.entries.len(), 4);

    // Invalid setup (missing contract and underfunded owner) returns ExecutionError without panicking
    let missing = Address::generate(&env);
    let missing_matrix =
        SacParityRunner::run_against_custom_contract(&env, "MissingToken", &missing, &owner);
    assert!(!missing_matrix.all_assertions_passed());
    assert_eq!(
        missing_matrix.entries[0].status,
        ParityStatus::ExecutionError
    );

    let underfunded_owner = Address::generate(&env);
    let underfunded_matrix = SacParityRunner::run_against_custom_contract(
        &env,
        "UnderfundedToken",
        &id,
        &underfunded_owner,
    );
    assert!(!underfunded_matrix.all_assertions_passed());
    assert_eq!(
        underfunded_matrix.entries[0].status,
        ParityStatus::ExecutionError
    );
}
