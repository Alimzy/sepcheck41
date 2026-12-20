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

// Pre-existing helper not yet wired into a #[test]; kept for the boundary
// coverage it encodes. Allow dead_code so clippy -D warnings passes.
#[allow(dead_code)]
fn run_burn_from_boundaries(
    env: &Env,
    token_id: &Address,
    accounts: &[Address; 3],
    allowance_error: u32,
    balance_error: u32,
) {
    let client = TokenClient::new(env, token_id);
    let holder = &accounts[0];
    let spender = &accounts[2];
    let exp = env.ledger().sequence() + 10;
    client.approve(holder, spender, &300, &exp);
    client.burn_from(spender, holder, &80);
    assert_eq!(client.allowance(holder, spender), 220);
    client.burn_from(spender, holder, &120);
    assert_eq!(client.allowance(holder, spender), 100);

    let balances = accounts
        .iter()
        .map(|account| client.balance(account))
        .collect::<Vec<_>>();
    let supply = accounts
        .iter()
        .map(|account| client.balance(account))
        .sum::<i128>();
    assert_eq!(
        client.try_burn_from(spender, holder, &101),
        Err(Ok(Error::from_contract_error(allowance_error)))
    );
    assert_eq!(
        accounts
            .iter()
            .map(|account| client.balance(account))
            .collect::<Vec<_>>(),
        balances
    );
    assert_eq!(client.allowance(holder, spender), 100);
    assert_eq!(
        accounts
            .iter()
            .map(|account| client.balance(account))
            .sum::<i128>(),
        supply
    );

    env.ledger().with_mut(|l| l.sequence_number = exp);
    assert_eq!(client.allowance(holder, spender), 100);
    client.burn_from(spender, holder, &100);
    assert_eq!(client.allowance(holder, spender), 0);
    env.ledger().with_mut(|l| l.sequence_number = exp + 1);
    assert_eq!(client.allowance(holder, spender), 0);
    assert_eq!(
        client.try_burn_from(spender, holder, &1),
        Err(Ok(Error::from_contract_error(allowance_error)))
    );

    client.transfer(holder, &accounts[1], &600);
    assert_eq!(client.balance(holder), 100);
    let balance_exp = env.ledger().sequence() + 10;
    client.approve(holder, spender, &300, &balance_exp);
    let snapshot_allowance = client.allowance(holder, spender);
    let snapshot_supply = accounts
        .iter()
        .map(|account| client.balance(account))
        .sum::<i128>();
    assert_eq!(
        client.try_burn_from(spender, holder, &101),
        Err(Ok(Error::from_contract_error(balance_error)))
    );
    assert_eq!(client.balance(holder), 100);
    assert_eq!(client.allowance(holder, spender), snapshot_allowance);
    assert_eq!(
        accounts
            .iter()
            .map(|account| client.balance(account))
            .sum::<i128>(),
        snapshot_supply
    );
    client.burn_from(spender, holder, &100);
    assert_eq!(client.allowance(holder, spender), 200);
    assert_eq!(
        accounts
            .iter()
            .map(|account| client.balance(account))
            .sum::<i128>(),
        snapshot_supply - 100
    );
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

fn run_zero_amount_and_expiry_overwrite_checks(
    env: &Env,
    token_id: &Address,
    accounts: &[Address; 3],
    initial_supply: i128,
) {
    let client = TokenClient::new(env, token_id);
    let spender = &accounts[2];
    let owner = &accounts[0];
    let recipient = &accounts[1];

    let snap_balances = || {
        [
            client.balance(&accounts[0]),
            client.balance(&accounts[1]),
            client.balance(&accounts[2]),
        ]
    };
    let assert_supply_and_balances = |expected_supply: i128, expected_balances: &[i128; 3]| {
        let mut sum = 0i128;
        for (i, acc) in accounts.iter().enumerate() {
            let b = client.balance(acc);
            assert_eq!(b, expected_balances[i], "balance[{i}] changed unexpectedly");
            sum += b;
        }
        assert_eq!(
            sum, expected_supply,
            "total supply changed unexpectedly: got {sum}, expected {expected_supply}"
        );
    };

    let base_exp = env.ledger().sequence() + 20;
    client.approve(owner, spender, &250, &base_exp);
    assert_eq!(client.allowance(owner, spender), 250);

    // 1. Zero-amount delegated transfer_from and burn preserve balances, allowance, and supply.
    let before_zero = snap_balances();
    client.transfer_from(spender, owner, recipient, &0);
    assert_eq!(client.allowance(owner, spender), 250);
    assert_supply_and_balances(initial_supply, &before_zero);

    client.burn(recipient, &0);
    assert_eq!(client.allowance(owner, spender), 250);
    assert_supply_and_balances(initial_supply, &before_zero);

    // 2. Overwrite approval with a shorter live_until_ledger -> drops to 0 right after new expiry.
    let shorter_exp = env.ledger().sequence() + 5;
    client.approve(owner, spender, &200, &shorter_exp);
    assert_eq!(client.allowance(owner, spender), 200);

    env.ledger().with_mut(|l| l.sequence_number = shorter_exp);
    assert_eq!(client.allowance(owner, spender), 200);

    env.ledger()
        .with_mut(|l| l.sequence_number = shorter_exp + 1);
    assert_eq!(client.allowance(owner, spender), 0);
    assert_supply_and_balances(initial_supply, &before_zero);

    // 3. Overwrite approval with a longer live_until_ledger -> spendable past previous expiry.
    let longer_exp = shorter_exp + 25;
    client.approve(owner, spender, &150, &longer_exp);
    assert_eq!(client.allowance(owner, spender), 150);

    env.ledger()
        .with_mut(|l| l.sequence_number = shorter_exp + 1);
    assert_eq!(client.allowance(owner, spender), 150);

    env.ledger()
        .with_mut(|l| l.sequence_number = shorter_exp + 10);
    assert_eq!(client.allowance(owner, spender), 150);
    client.transfer_from(spender, owner, recipient, &50);
    assert_eq!(client.allowance(owner, spender), 100);

    let after_spend = snap_balances();
    assert_eq!(after_spend[0], before_zero[0] - 50);
    assert_eq!(after_spend[1], before_zero[1] + 50);
    assert_supply_and_balances(initial_supply, &after_spend);

    // Confirm expiry past the new longer_exp still clears allowance and preserves supply.
    env.ledger()
        .with_mut(|l| l.sequence_number = longer_exp + 1);
    assert_eq!(client.allowance(owner, spender), 0);
    assert_supply_and_balances(initial_supply, &after_spend);
}

#[test]
fn zero_amount_and_expiry_overwrites_hold_on_real_sac_v2() {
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
    run_zero_amount_and_expiry_overwrite_checks(&env, &token_id, &accounts, 1_000);
}

#[test]
fn zero_amount_and_expiry_overwrites_hold_on_reference_sep41_token() {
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
    run_zero_amount_and_expiry_overwrite_checks(&env, &token_id, &accounts, 1_000);
}

#[derive(Clone, Copy)]
enum I128MaxTokenKind {
    Sac,
    Reference,
}

fn run_i128_max_boundary_checks(
    env: &Env,
    token_id: &Address,
    accounts: &[Address; 3],
    kind: I128MaxTokenKind,
) {
    let client = TokenClient::new(env, token_id);
    let owner = &accounts[0];
    let recipient = &accounts[1];
    let spender = &accounts[2];
    let max = i128::MAX;
    let mint_max = |to: &Address| match kind {
        I128MaxTokenKind::Sac => {
            StellarAssetClient::new(env, token_id).mint(to, &max);
        }
        I128MaxTokenKind::Reference => {
            ReferenceSep41TokenClient::new(env, token_id).mint(to, &max);
        }
    };

    client.transfer(owner, recipient, &max);
    assert_eq!(client.balance(owner), 0);
    assert_eq!(client.balance(recipient), max);

    client.burn(recipient, &max);
    assert_eq!(client.balance(recipient), 0);

    mint_max(owner);
    assert_eq!(client.balance(owner), max);
    let exp = env.ledger().sequence() + 25;
    client.approve(owner, spender, &max, &exp);
    client.transfer_from(spender, owner, recipient, &max);
    assert_eq!(client.allowance(owner, spender), 0);
    assert_eq!(client.balance(owner), 0);
    assert_eq!(client.balance(recipient), max);

    client.burn(recipient, &max);
    assert_eq!(client.balance(recipient), 0);

    mint_max(owner);
    assert_eq!(client.balance(owner), max);
    let half = max / 2;
    client.approve(owner, spender, &max, &exp);
    client.transfer_from(spender, owner, recipient, &half);
    let remaining = client.allowance(owner, spender);
    assert_eq!(remaining, max - half);

    let before = [
        client.balance(owner),
        client.balance(recipient),
        client.balance(spender),
    ];
    assert!(!matches!(
        client.try_transfer_from(spender, owner, recipient, &(remaining + 1)),
        Ok(Ok(()))
    ));
    assert!(!matches!(
        client.try_transfer(owner, recipient, &(before[0] + 1)),
        Ok(Ok(()))
    ));

    assert_eq!(client.balance(owner), before[0]);
    assert_eq!(client.balance(recipient), before[1]);
    assert_eq!(client.balance(spender), before[2]);
    assert_eq!(client.allowance(owner, spender), remaining);
    assert_eq!(
        client.balance(owner) + client.balance(recipient) + client.balance(spender),
        max
    );
}

#[test]
fn i128_max_boundaries_hold_on_real_sac_v2() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 2_000);
    let issuer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let token_id = sac.address();
    let accounts = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    StellarAssetClient::new(&env, &token_id).mint(&accounts[0], &i128::MAX);
    run_i128_max_boundary_checks(&env, &token_id, &accounts, I128MaxTokenKind::Sac);
}

#[test]
fn i128_max_boundaries_hold_on_reference_sep41_token() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 2_000);
    let token_id = env.register(ReferenceSep41Token, ());
    let accounts = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    ReferenceSep41TokenClient::new(&env, &token_id).mint(&accounts[0], &i128::MAX);
    run_i128_max_boundary_checks(&env, &token_id, &accounts, I128MaxTokenKind::Reference);
}
