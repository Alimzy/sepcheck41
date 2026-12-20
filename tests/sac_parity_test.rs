use sepcheck41::{
    classify_parity_entry, ParityExecutionOutcome, ParityExpectation, ParityStatus, SacParityEntry,
    SacParityMatrix, SacParityRunner,
};

#[test]
fn sac_parity_schema_is_valid_and_live_reports_have_required_fields() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../schemas/sac-parity-matrix.schema.json")).unwrap();
    assert_eq!(schema["type"], "object");
    for matrix in [
        SacParityRunner::run_real_sac_parity_matrix(),
        SacParityRunner::run_sac_parity_against_defective(),
    ] {
        let json = serde_json::to_value(matrix).unwrap();
        assert!(json.get("custom_target").is_some());
        assert!(json.get("entries").is_some());
        for entry in json["entries"].as_array().unwrap() {
            for field in [
                "scenario",
                "sac_outcome",
                "custom_outcome",
                "sac_succeeded",
                "custom_token_succeeded",
                "diverged",
                "expectation",
                "status",
                "detail",
            ] {
                assert!(entry.get(field).is_some(), "missing {field}");
            }
        }
    }
}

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

#[test]
fn classify_parity_entry_covers_all_expectations_and_outcome_precedence() {
    use sepcheck41::{
        classify_parity_entry, ParityExecutionOutcome, ParityExpectation, ParityStatus,
    };

    let rejected_a = ParityExecutionOutcome::Rejected("reason-a".into());
    let rejected_b = ParityExecutionOutcome::Rejected("reason-b".into());

    let cases = [
        (
            ParityExecutionOutcome::Succeeded,
            ParityExecutionOutcome::Succeeded,
            ParityExpectation::MustMatchBothSucceed,
            ParityStatus::Match,
        ),
        (
            ParityExecutionOutcome::Rejected("sac".into()),
            ParityExecutionOutcome::Succeeded,
            ParityExpectation::MustMatchBothSucceed,
            ParityStatus::UnexpectedDivergence,
        ),
        (
            rejected_a.clone(),
            rejected_a.clone(),
            ParityExpectation::MustMatchBothReject,
            ParityStatus::Match,
        ),
        (
            rejected_a.clone(),
            rejected_b,
            ParityExpectation::MustMatchBothReject,
            ParityStatus::UnexpectedDivergence,
        ),
        (
            ParityExecutionOutcome::Rejected("sac rejected".into()),
            ParityExecutionOutcome::Succeeded,
            ParityExpectation::ExpectedSacRejectsCustomSucceeds,
            ParityStatus::ExpectedDivergence,
        ),
        (
            ParityExecutionOutcome::Succeeded,
            ParityExecutionOutcome::Rejected("custom rejected".into()),
            ParityExpectation::ExpectedSacRejectsCustomSucceeds,
            ParityStatus::UnexpectedDivergence,
        ),
        (
            ParityExecutionOutcome::Succeeded,
            ParityExecutionOutcome::Rejected("custom rejected".into()),
            ParityExpectation::ExpectedSacSucceedsCustomRejects,
            ParityStatus::ExpectedDivergence,
        ),
        (
            ParityExecutionOutcome::Rejected("sac rejected".into()),
            ParityExecutionOutcome::Succeeded,
            ParityExpectation::ExpectedSacSucceedsCustomRejects,
            ParityStatus::UnexpectedDivergence,
        ),
    ];

    for (sac, custom, expectation, expected) in cases {
        assert_eq!(
            classify_parity_entry(&sac, &custom, expectation),
            expected,
            "unexpected classification for {expectation:?}: sac={sac:?}, custom={custom:?}"
        );
    }

    assert_eq!(
        classify_parity_entry(
            &ParityExecutionOutcome::ExecutionError("sac trap".into()),
            &ParityExecutionOutcome::Missing,
            ParityExpectation::MustMatchBothSucceed,
        ),
        ParityStatus::ExecutionError,
        "ExecutionError must take precedence over Missing"
    );
    assert_eq!(
        classify_parity_entry(
            &ParityExecutionOutcome::Missing,
            &ParityExecutionOutcome::ExecutionError("custom trap".into()),
            ParityExpectation::MustMatchBothSucceed,
        ),
        ParityStatus::ExecutionError,
        "ExecutionError must take precedence over Missing"
    );

    let expired = ParityExecutionOutcome::ExpiredAllowanceSpent {
        expiration_ledger: 100,
        spend_ledger: 101,
        reported_allowance: 100,
        amount: 20,
        sender_before: 500,
        sender_after: 480,
        recipient_before: 0,
        recipient_after: 20,
    };
    assert_eq!(
        classify_parity_entry(
            &expired,
            &ParityExecutionOutcome::Succeeded,
            ParityExpectation::MustMatchBothSucceed,
        ),
        ParityStatus::UnexpectedDivergence
    );
}

#[test]
fn caller_custom_contract_rejects_ledger_sequence_outside_supported_bounds() {
    use sepcheck41::{ReferenceSep41Token, ReferenceSep41TokenClient, SacParityRunner};
    use soroban_sdk::{
        testutils::{Address as _, Ledger as _},
        Address, Env,
    };

    let ledger = u32::MAX - 5;
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 1000);
    let owner = Address::generate(&env);
    let id = env.register(ReferenceSep41Token, ());
    ReferenceSep41TokenClient::new(&env, &id).mint(&owner, &1_000);
    env.ledger().with_mut(|l| l.sequence_number = ledger);

    let matrix = SacParityRunner::run_against_custom_contract(&env, "LedgerBounds", &id, &owner);
    assert_eq!(matrix.entries.len(), 1);
    assert_eq!(
        matrix.entries[0].status,
        sepcheck41::ParityStatus::ExecutionError
    );
    assert!(matrix.entries[0]
        .detail
        .contains("caller parity preconditions"));
}

#[test]
fn sac_parity_matrix_json_round_trips_rejected_and_expired_allowance_outcomes() {
    let matrix = SacParityMatrix {
        custom_target: "RoundTripToken".into(),
        entries: vec![
            SacParityEntry::evaluate(
                "expired_allowance",
                ParityExecutionOutcome::ExpiredAllowanceSpent {
                    expiration_ledger: 100,
                    spend_ledger: 101,
                    reported_allowance: 90,
                    amount: 10,
                    sender_before: 500,
                    sender_after: 490,
                    recipient_before: 0,
                    recipient_after: 10,
                },
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::MustMatchBothSucceed,
                "expired allowance was spent",
            ),
            SacParityEntry::evaluate(
                "rejected_operation",
                ParityExecutionOutcome::Rejected("insufficient balance".into()),
                ParityExecutionOutcome::Rejected("insufficient balance".into()),
                ParityExpectation::MustMatchBothReject,
                "both implementations rejected the operation",
            ),
        ],
    };

    let json = matrix.to_json().unwrap();
    let round_tripped: SacParityMatrix = serde_json::from_str(&json).unwrap();
    assert_eq!(round_tripped, matrix);
}

#[test]
fn parity_sarif_reports_only_unexpected_outcomes() {
    let control = SacParityRunner::run_real_sac_parity_matrix();
    let defective = SacParityRunner::run_sac_parity_against_defective();
    for (matrix, expected) in [(control, 0), (defective, 1)] {
        let sarif: serde_json::Value = serde_json::from_str(&matrix.to_sarif().unwrap()).unwrap();
        assert_eq!(sarif["version"], "2.1.0");
        assert!(sarif["$schema"].is_string());
        let run = &sarif["runs"][0];
        assert_eq!(run["tool"]["driver"]["name"], "sepcheck41");
        let rules = run["tool"]["driver"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 4);
        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), expected);
        if expected == 1 {
            assert_eq!(
                results[0]["ruleId"],
                "SEP41-PARITY-allowance_expiry_enforcement"
            );
            assert!(rules.iter().any(|rule| rule["id"] == results[0]["ruleId"]));
            assert_eq!(results[0]["level"], "error");
        }
    }
}

#[test]
fn parity_sarif_reports_incomplete_and_execution_error() {
    let matrix = SacParityMatrix {
        custom_target: "test".into(),
        entries: vec![
            SacParityEntry::evaluate(
                "incomplete",
                ParityExecutionOutcome::Missing,
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::MustMatchBothSucceed,
                "missing result",
            ),
            SacParityEntry::evaluate(
                "execution_error",
                ParityExecutionOutcome::ExecutionError("trap".into()),
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::MustMatchBothSucceed,
                "host trap",
            ),
        ],
    };
    let sarif: serde_json::Value = serde_json::from_str(&matrix.to_sarif().unwrap()).unwrap();
    let results = sarif["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["ruleId"], "SEP41-PARITY-incomplete");
    assert_eq!(results[1]["ruleId"], "SEP41-PARITY-execution_error");
}
