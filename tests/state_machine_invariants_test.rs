use sepcheck41::{fixture_tokens::FixtureError, ReferenceSep41Token, ReferenceSep41TokenClient};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env, Error,
};

fn run_state_machine_invariants(
    env: &Env,
    token_id: &Address,
    accounts: &[Address; 3],
    initial_supply: i128,
    rejection_codes: [u32; 3],
) {
    let client = TokenClient::new(env, token_id);
    let mut expected_supply = initial_supply;
    let [negative, balance, allowance] =
        rejection_codes.map(|code| Err(Ok(Error::from_contract_error(code))));

    let assert_invariants = |expected_sup: i128| {
        let mut sum = 0i128;
        for acc in accounts {
            let b = client.balance(acc);
            assert!(b >= 0, "balance must never become negative: {b}");
            sum += b;
        }
        assert_eq!(
            sum, expected_sup,
            "sum of balances ({sum}) must equal expected supply ({expected_sup})"
        );
    };

    assert_invariants(expected_supply);

    // Step 1: Valid transfers preserve total supply
    client.transfer(&accounts[0], &accounts[1], &250);
    assert_invariants(expected_supply);

    client.transfer(&accounts[1], &accounts[2], &100);
    assert_invariants(expected_supply);

    // Step 2: Failed negative and over-balance transfers preserve exact balances
    let snap: [i128; 3] = [
        client.balance(&accounts[0]),
        client.balance(&accounts[1]),
        client.balance(&accounts[2]),
    ];
    assert_eq!(
        client.try_transfer(&accounts[0], &accounts[1], &-5),
        negative
    );
    assert_eq!(
        client.try_transfer(&accounts[2], &accounts[0], &(snap[2] + 1)),
        balance
    );
    for i in 0..3 {
        assert_eq!(
            client.balance(&accounts[i]),
            snap[i],
            "failed operation mutated balance[{i}]"
        );
    }
    assert_invariants(expected_supply);

    // Step 3: Allowance lifecycle across exact expiration ledger boundary
    let exp = env.ledger().sequence() + 10;
    client.approve(&accounts[0], &accounts[2], &300, &exp);
    assert_eq!(client.allowance(&accounts[0], &accounts[2]), 300);

    // Spend part of allowance
    client.transfer_from(&accounts[2], &accounts[0], &accounts[1], &120);
    assert_eq!(client.allowance(&accounts[0], &accounts[2]), 180);
    assert_invariants(expected_supply);

    // Failed over-allowance transfer_from must preserve both balances and allowance
    let pre_a0 = client.balance(&accounts[0]);
    assert_eq!(
        client.try_transfer_from(&accounts[2], &accounts[0], &accounts[1], &181),
        allowance
    );
    assert_eq!(client.balance(&accounts[0]), pre_a0);
    assert_eq!(client.allowance(&accounts[0], &accounts[2]), 180);

    // Advance to exact expiration ledger: still valid
    env.ledger().with_mut(|l| l.sequence_number = exp);
    assert_eq!(client.allowance(&accounts[0], &accounts[2]), 180);
    client.burn_from(&accounts[2], &accounts[0], &80);
    expected_supply -= 80;
    assert_eq!(client.allowance(&accounts[0], &accounts[2]), 100);
    assert_invariants(expected_supply);

    // Advance 1 ledger past expiration: allowance must be 0 and spend rejected
    env.ledger().with_mut(|l| l.sequence_number = exp + 1);
    assert_eq!(client.allowance(&accounts[0], &accounts[2]), 0);
    assert_eq!(
        client.try_transfer_from(&accounts[2], &accounts[0], &accounts[1], &1),
        allowance
    );
    assert_eq!(
        client.try_burn_from(&accounts[2], &accounts[0], &1),
        allowance
    );
    assert_invariants(expected_supply);

    // Step 4: Direct burn decreases supply consistently
    client.burn(&accounts[1], &70);
    expected_supply -= 70;
    assert_invariants(expected_supply);
}

#[test]
fn state_machine_invariants_hold_on_real_sac_v2() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 2_000);
    let issuer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let token_id = sac.address();
    let admin = StellarAssetClient::new(&env, &token_id);

    let accounts = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    admin.mint(&accounts[0], &1_000);
    // Pinned SAC host error codes for negative amount, balance and allowance.
    run_state_machine_invariants(&env, &token_id, &accounts, 1_000, [8, 10, 9]);
}

#[test]
fn state_machine_invariants_hold_on_reference_sep41_token() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 2_000);
    let token_id = env.register(ReferenceSep41Token, ());
    let accounts = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    ReferenceSep41TokenClient::new(&env, &token_id).mint(&accounts[0], &1_000);
    run_state_machine_invariants(
        &env,
        &token_id,
        &accounts,
        1_000,
        [
            FixtureError::NegativeAmount as u32,
            FixtureError::InsufficientBalance as u32,
            FixtureError::InsufficientAllowance as u32,
        ],
    );
}
