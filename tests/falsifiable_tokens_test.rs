use sepcheck41::{
    DefectiveSep41Token, DefectiveSep41TokenClient, ReferenceSep41Token, ReferenceSep41TokenClient,
    SorobanHostRunner,
};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, Env,
};

#[test]
fn test_host_runner_passes_reference_token_and_catches_defective_allowance_expiry() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 1000);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let spender = Address::generate(&env);

    // 1. Conforming Reference Token passes all 6 behavioral checks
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
    assert!(ref_report.all_passed(), "reference token should pass all checks");

    // 2. Defective Token fails specifically on SEP41-ALLOWANCE-EXPIRY-05
    let bug_id = env.register(DefectiveSep41Token, ());
    DefectiveSep41TokenClient::new(&env, &bug_id).mint(&alice, &1_000);
    let bug_report = SorobanHostRunner::run_behavioral_suite(
        &env,
        "DefectiveSep41Token",
        &bug_id,
        &alice,
        &bob,
        &spender,
    );
    assert!(!bug_report.all_passed(), "defective token must fail conformance");
    let expiry_check = bug_report
        .checks
        .iter()
        .find(|c| c.requirement_id == "SEP41-ALLOWANCE-EXPIRY-05")
        .unwrap();
    assert!(!expiry_check.passed);

    let (c_ref, c_bug) = SorobanHostRunner::run_comparative_reference_vs_defective();
    assert!(c_ref.all_passed());
    assert!(!c_bug.all_passed());
}
