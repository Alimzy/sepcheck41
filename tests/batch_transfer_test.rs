use sepcheck41::{EmittedTokenEvent, MockTokenState, TokenError, TokenEventType, TokenRunner};

#[test]
fn test_batch_transfer_atomicity() {
    let mut state = MockTokenState::new("Native", "NTK", 7);
    state.mint("ALICE", 1_000_000);

    // 1st transfer valid, 2nd transfer fails (Bob only has 0, asks 500k)
    let batch = vec![
        ("ALICE", "BOB", 100_000),
        ("BOB", "CHARLIE", 500_000), // FAILS!
    ];

    let res = TokenRunner::batch_transfer(&mut state, &batch, true);
    assert!(res.is_err());

    // Verify state was completely rolled back
    assert_eq!(*state.balances.get("ALICE").unwrap(), 1_000_000);
    assert_eq!(state.balances.get("BOB").copied().unwrap_or(0), 0);
}

#[test]
fn test_batch_transfer_multi_hop_happy_path() {
    let mut state = MockTokenState::new("Native", "NTK", 7);
    state.current_ledger = 42;
    state.mint("ALICE", 1_000_000);
    let supply_before = state.total_supply;

    let batch = vec![("ALICE", "BOB", 300_000), ("BOB", "CHARLIE", 120_000)];
    TokenRunner::batch_transfer(&mut state, &batch, true).expect("multi-hop batch should succeed");

    assert_eq!(state.balances.get("ALICE").copied(), Some(700_000));
    assert_eq!(state.balances.get("BOB").copied(), Some(180_000));
    assert_eq!(state.balances.get("CHARLIE").copied(), Some(120_000));
    assert_eq!(state.total_supply, supply_before);
    assert_eq!(
        state.emitted_events,
        vec![
            EmittedTokenEvent {
                ledger: 42,
                event: TokenEventType::Transfer {
                    from: "ALICE".to_string(),
                    to: "BOB".to_string(),
                    amount: 300_000,
                },
            },
            EmittedTokenEvent {
                ledger: 42,
                event: TokenEventType::Transfer {
                    from: "BOB".to_string(),
                    to: "CHARLIE".to_string(),
                    amount: 120_000,
                },
            },
        ]
    );
}

#[test]
fn test_batch_transfer_empty_batch_is_noop() {
    let mut state = MockTokenState::new("Native", "NTK", 7);
    state.mint("ALICE", 1_000_000);
    let balances_before = state.balances.clone();

    TokenRunner::batch_transfer(&mut state, &[], true)
        .expect("empty batch should succeed as a no-op");

    assert_eq!(state.balances, balances_before);
    assert!(state.emitted_events.is_empty());
}

#[test]
fn test_batch_transfer_unauthorized_leaves_state_unchanged() {
    let mut state = MockTokenState::new("Native", "NTK", 7);
    state.mint("ALICE", 1_000_000);
    let balances_before = state.balances.clone();

    let batch = vec![("ALICE", "BOB", 100_000)];
    let res = TokenRunner::batch_transfer(&mut state, &batch, false);

    assert_eq!(res, Err(TokenError::Unauthorized("ALICE".to_string())));
    assert_eq!(state.balances, balances_before);
    assert!(state.emitted_events.is_empty());
}

#[test]
fn test_batch_transfer_negative_amount_rolls_back_earlier_transfers() {
    let mut state = MockTokenState::new("Native", "NTK", 7);
    state.mint("ALICE", 1_000_000);
    let balances_before = state.balances.clone();

    let batch = vec![("ALICE", "BOB", 100_000), ("BOB", "CHARLIE", -1)];
    let res = TokenRunner::batch_transfer(&mut state, &batch, true);

    assert_eq!(res, Err(TokenError::NegativeAmount(-1)));
    assert_eq!(state.balances, balances_before);
    assert!(state.emitted_events.is_empty());
}
