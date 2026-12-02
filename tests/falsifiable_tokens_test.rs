use sepcheck41::{
    AcceptsPastApproveToken, AcceptsPastApproveTokenClient, CheckStatus, DefectiveSep41Token,
    DefectiveSep41TokenClient, MapEventsReferenceToken, MapEventsReferenceTokenClient,
    MissingAuthToken, MissingEventsToken, MissingEventsTokenClient, NegativeAmountToken,
    NegativeAmountTokenClient, OverallVerdict, ReferenceSep41Token, ReferenceSep41TokenClient,
    SorobanHostRunner, WrongAllowanceMutationToken, WrongAllowanceMutationTokenClient,
    WrongBalanceMutationToken, WrongBalanceMutationTokenClient, WrongEventPayloadToken,
    WrongEventPayloadTokenClient,
};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, Env,
};

fn setup_env() -> (Env, Address, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 1000);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let spender = Address::generate(&env);
    (env, alice, bob, spender)
}

#[test]
fn test_reference_tokens_pass_both_event_formats() {
    let (env, alice, bob, spender) = setup_env();
    let ref_id = env.register(ReferenceSep41Token, ());
    ReferenceSep41TokenClient::new(&env, &ref_id).mint(&alice, &1_000);
    let ref_report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "ReferenceSep41Token",
        &ref_id,
        &alice,
        &bob,
        &spender,
    );
    assert_eq!(ref_report.verdict, OverallVerdict::BehaviorPass);
    assert!(
        ref_report.all_passed(),
        "reference token should pass all 16 checks: {:?}",
        ref_report.failed_checks()
    );

    let (env_map, m_alice, m_bob, m_spender) = setup_env();
    let map_id = env_map.register(MapEventsReferenceToken, ());
    MapEventsReferenceTokenClient::new(&env_map, &map_id).mint(&m_alice, &1_000);
    let map_report = SorobanHostRunner::run_behavioral_suite(
        &env_map,
        "MapEventsReferenceToken",
        &map_id,
        &m_alice,
        &m_bob,
        &m_spender,
    );
    assert_eq!(map_report.verdict, OverallVerdict::BehaviorPass);
    assert!(
        map_report.all_passed(),
        "map-event reference token should pass all 16 checks: {:?}",
        map_report.failed_checks()
    );
}

#[test]
fn test_isolated_defect_allowance_expiry_caught() {
    let (env, alice, bob, spender) = setup_env();
    let bug_id = env.register(DefectiveSep41Token, ());
    DefectiveSep41TokenClient::new(&env, &bug_id).mint(&alice, &1_000);
    let report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "DefectiveSep41Token",
        &bug_id,
        &alice,
        &bob,
        &spender,
    );
    assert_eq!(report.verdict, OverallVerdict::BehaviorFail);
    let failed_ids: Vec<&str> = report
        .failed_checks()
        .into_iter()
        .map(|c| c.requirement_id.as_str())
        .collect();
    assert_eq!(
        failed_ids,
        vec!["SEP41-ALLOWANCE-BOUNDARY-09"],
        "isolated expiry defect must fail ONLY SEP41-ALLOWANCE-BOUNDARY-09"
    );

    let (c_ref, c_bug) = SorobanHostRunner::run_comparative_reference_vs_defective();
    assert!(c_ref.all_passed());
    assert!(!c_bug.all_passed());
}

#[test]
fn test_isolated_defect_missing_events_caught() {
    let (env, alice, bob, spender) = setup_env();
    let bug_id = env.register(MissingEventsToken, ());
    MissingEventsTokenClient::new(&env, &bug_id).mint(&alice, &1_000);
    let report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "MissingEventsToken",
        &bug_id,
        &alice,
        &bob,
        &spender,
    );
    assert_eq!(report.verdict, OverallVerdict::BehaviorFail);
    let failed_ids: Vec<&str> = report
        .failed_checks()
        .into_iter()
        .map(|c| c.requirement_id.as_str())
        .collect();
    assert!(failed_ids.contains(&"SEP41-TRANSFER-01"));
    assert!(failed_ids.contains(&"SEP41-APPROVE-04"));
    assert!(failed_ids.contains(&"SEP41-TRANSFER-FROM-08"));
    assert!(failed_ids.contains(&"SEP41-BURN-11"));
    assert!(failed_ids.contains(&"SEP41-BURN-FROM-12"));
    assert!(failed_ids.contains(&"SEP41-MUXED-TRANSFER-16"));
    assert_eq!(report.emitted_host_events, 0);
}

#[test]
fn test_isolated_defect_wrong_event_payload_caught() {
    let (env, alice, bob, spender) = setup_env();
    let bug_id = env.register(WrongEventPayloadToken, ());
    WrongEventPayloadTokenClient::new(&env, &bug_id).mint(&alice, &1_000);
    let report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "WrongEventPayloadToken",
        &bug_id,
        &alice,
        &bob,
        &spender,
    );
    assert_eq!(report.verdict, OverallVerdict::BehaviorFail);
    let transfer_check = report
        .checks
        .iter()
        .find(|c| c.requirement_id == "SEP41-TRANSFER-01")
        .unwrap();
    assert_eq!(transfer_check.status, CheckStatus::Fail);
    assert!(
        transfer_check.detail.contains("amount mismatch"),
        "diagnostic should identify event amount mismatch: {}",
        transfer_check.detail
    );
}

#[test]
fn test_isolated_defect_negative_amount_caught() {
    let (env, alice, bob, spender) = setup_env();
    let bug_id = env.register(NegativeAmountToken, ());
    NegativeAmountTokenClient::new(&env, &bug_id).mint(&alice, &1_000);
    let report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "NegativeAmountToken",
        &bug_id,
        &alice,
        &bob,
        &spender,
    );
    assert_eq!(report.verdict, OverallVerdict::BehaviorFail);
    let failed_ids: Vec<&str> = report
        .failed_checks()
        .into_iter()
        .map(|c| c.requirement_id.as_str())
        .collect();
    assert_eq!(failed_ids, vec!["SEP41-NEGATIVE-AMOUNT-13"]);
}

#[test]
fn test_isolated_defect_wrong_balance_mutation_caught() {
    let (env, alice, bob, spender) = setup_env();
    let bug_id = env.register(WrongBalanceMutationToken, ());
    WrongBalanceMutationTokenClient::new(&env, &bug_id).mint(&alice, &1_000);
    let report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "WrongBalanceMutationToken",
        &bug_id,
        &alice,
        &bob,
        &spender,
    );
    assert_eq!(report.verdict, OverallVerdict::BehaviorFail);
    let transfer_check = report
        .checks
        .iter()
        .find(|c| c.requirement_id == "SEP41-TRANSFER-01")
        .unwrap();
    assert_eq!(transfer_check.status, CheckStatus::Fail);
    assert!(transfer_check.detail.contains("balance mismatch"));
}

#[test]
fn test_isolated_defect_wrong_allowance_mutation_caught() {
    let (env, alice, bob, spender) = setup_env();
    let bug_id = env.register(WrongAllowanceMutationToken, ());
    WrongAllowanceMutationTokenClient::new(&env, &bug_id).mint(&alice, &1_000);
    let report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "WrongAllowanceMutationToken",
        &bug_id,
        &alice,
        &bob,
        &spender,
    );
    assert_eq!(report.verdict, OverallVerdict::BehaviorFail);
    let tf_check = report
        .checks
        .iter()
        .find(|c| c.requirement_id == "SEP41-TRANSFER-FROM-08")
        .unwrap();
    assert_eq!(tf_check.status, CheckStatus::Fail);
    assert!(tf_check.detail.contains("remaining_allowance=250"));
}

#[test]
fn test_isolated_defect_past_approve_expiry_caught() {
    let (env, alice, bob, spender) = setup_env();
    let bug_id = env.register(AcceptsPastApproveToken, ());
    AcceptsPastApproveTokenClient::new(&env, &bug_id).mint(&alice, &1_000);
    let report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "AcceptsPastApproveToken",
        &bug_id,
        &alice,
        &bob,
        &spender,
    );
    assert_eq!(report.verdict, OverallVerdict::BehaviorFail);
    let failed_ids: Vec<&str> = report
        .failed_checks()
        .into_iter()
        .map(|c| c.requirement_id.as_str())
        .collect();
    assert_eq!(failed_ids, vec!["SEP41-APPROVE-PAST-LEDGER-06"]);
}

#[test]
fn test_genuine_authorization_enforcement_without_mock_all_auths() {
    let sac_auth = SorobanHostRunner::run_auth_enforcement_against_real_sac();
    assert!(
        sac_auth.all_passed(),
        "real SAC must pass all 5 genuine auth checks: {:?}",
        sac_auth.failed_checks()
    );
    assert_eq!(sac_auth.checks.len(), 5);

    let ref_auth = SorobanHostRunner::run_auth_enforcement_against_reference();
    assert!(
        ref_auth.all_passed(),
        "ReferenceSep41Token must pass all 5 genuine auth checks: {:?}",
        ref_auth.failed_checks()
    );

    let missing_auth = SorobanHostRunner::run_auth_enforcement_against_missing_auth_mutant();
    assert_eq!(missing_auth.verdict, OverallVerdict::BehaviorFail);
    assert_eq!(
        missing_auth.failed_checks().len(),
        5,
        "MissingAuthToken must fail all 5 auth-enforcement checks"
    );
    // Double-check MissingAuthToken is actually the type imported
    let _ = std::any::type_name::<MissingAuthToken>();
}
