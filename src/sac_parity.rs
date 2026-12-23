use crate::fixture_tokens::{
    DefectiveSep41Token, DefectiveSep41TokenClient, ReferenceSep41Token, ReferenceSep41TokenClient,
};
use crate::sep41_events::{contract_events_for, validate_clawback_event};
use serde::{Deserialize, Serialize};
use soroban_sdk::{
    testutils::{Address as _, Events, Ledger, StellarAssetContract},
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env,
};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ParityExecutionOutcome {
    Succeeded,
    Rejected(String),
    ExpiredAllowanceSpent {
        expiration_ledger: u32,
        spend_ledger: u32,
        reported_allowance: i128,
        amount: i128,
        sender_before: i128,
        sender_after: i128,
        recipient_before: i128,
        recipient_after: i128,
    },
    Missing,
    ExecutionError(String),
}

impl ParityExecutionOutcome {
    pub fn is_succeeded(&self) -> bool {
        matches!(self, Self::Succeeded)
    }

    pub fn is_rejected(&self) -> bool {
        matches!(self, Self::Rejected(_))
    }

    /// Returns true when the execution outcome is missing.
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }

    /// Returns true when the execution encountered an error.
    pub fn is_execution_error(&self) -> bool {
        matches!(self, Self::ExecutionError(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ParityExpectation {
    MustMatchBothSucceed,
    MustMatchBothReject,
    /// SAC rejects (e.g., deauthorized trustline), custom SEP-41 without trustline freeze succeeds.
    ExpectedSacRejectsCustomSucceeds,
    /// SAC succeeds (e.g., issuer clawback), custom SEP-41 without clawback entrypoint rejects.
    ExpectedSacSucceedsCustomRejects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ParityStatus {
    Match,
    ExpectedDivergence,
    UnexpectedDivergence,
    Incomplete,
    ExecutionError,
}

impl fmt::Display for ParityExpectation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MustMatchBothSucceed => "MUST_MATCH_BOTH_SUCCEED",
            Self::MustMatchBothReject => "MUST_MATCH_BOTH_REJECT",
            Self::ExpectedSacRejectsCustomSucceeds => "EXPECTED_SAC_REJECTS_CUSTOM_SUCCEEDS",
            Self::ExpectedSacSucceedsCustomRejects => "EXPECTED_SAC_SUCCEEDS_CUSTOM_REJECTS",
        })
    }
}

impl fmt::Display for ParityStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Match => "MATCH",
            Self::ExpectedDivergence => "EXPECTED_DIVERGENCE",
            Self::UnexpectedDivergence => "UNEXPECTED_DIVERGENCE",
            Self::Incomplete => "INCOMPLETE",
            Self::ExecutionError => "EXECUTION_ERROR",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SacParityEntry {
    pub scenario: String,
    pub sac_outcome: ParityExecutionOutcome,
    pub custom_outcome: ParityExecutionOutcome,
    pub sac_succeeded: bool,
    pub custom_token_succeeded: bool,
    pub diverged: bool,
    pub expectation: ParityExpectation,
    pub status: ParityStatus,
    pub detail: String,
}

impl SacParityEntry {
    pub fn evaluate(
        scenario: impl Into<String>,
        sac_outcome: ParityExecutionOutcome,
        custom_outcome: ParityExecutionOutcome,
        expectation: ParityExpectation,
        detail: impl Into<String>,
    ) -> Self {
        let sac_succeeded = sac_outcome.is_succeeded();
        let custom_token_succeeded = custom_outcome.is_succeeded();
        let diverged = sac_succeeded != custom_token_succeeded;
        let status = classify_parity_entry(&sac_outcome, &custom_outcome, expectation);
        Self {
            scenario: scenario.into(),
            sac_outcome,
            custom_outcome,
            sac_succeeded,
            custom_token_succeeded,
            diverged,
            expectation,
            status,
            detail: detail.into(),
        }
    }
}

pub fn classify_parity_entry(
    sac: &ParityExecutionOutcome,
    custom: &ParityExecutionOutcome,
    expectation: ParityExpectation,
) -> ParityStatus {
    if matches!(sac, ParityExecutionOutcome::ExecutionError(_))
        || matches!(custom, ParityExecutionOutcome::ExecutionError(_))
    {
        return ParityStatus::ExecutionError;
    }
    if matches!(sac, ParityExecutionOutcome::Missing)
        || matches!(custom, ParityExecutionOutcome::Missing)
    {
        return ParityStatus::Incomplete;
    }
    match expectation {
        ParityExpectation::MustMatchBothSucceed => {
            if sac.is_succeeded() && custom.is_succeeded() {
                ParityStatus::Match
            } else {
                ParityStatus::UnexpectedDivergence
            }
        }
        ParityExpectation::MustMatchBothReject => {
            if sac.is_rejected() && sac == custom {
                ParityStatus::Match
            } else {
                ParityStatus::UnexpectedDivergence
            }
        }
        ParityExpectation::ExpectedSacRejectsCustomSucceeds => {
            if sac.is_rejected() && custom.is_succeeded() {
                ParityStatus::ExpectedDivergence
            } else {
                ParityStatus::UnexpectedDivergence
            }
        }
        ParityExpectation::ExpectedSacSucceedsCustomRejects => {
            if sac.is_succeeded() && custom.is_rejected() {
                ParityStatus::ExpectedDivergence
            } else {
                ParityStatus::UnexpectedDivergence
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SacParityMatrix {
    pub custom_target: String,
    pub entries: Vec<SacParityEntry>,
}

impl SacParityMatrix {
    pub fn match_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.status == ParityStatus::Match)
            .count()
    }

    pub fn expected_divergence_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.status == ParityStatus::ExpectedDivergence)
            .count()
    }

    pub fn divergence_count(&self) -> usize {
        self.entries.iter().filter(|e| e.diverged).count()
    }


    /// Returns the first parity entry matching the given scenario name.
    pub fn scenario(&self, name: &str) -> Option<&SacParityEntry> {
        self.entries
            .iter()
            .find(|entry| entry.scenario == name)
    }

    /// Returns the number of unexpected parity failures.
    ///
    /// Includes unexpected divergences, incomplete results,
    /// and execution errors.
    pub fn unexpected_failure_count(&self) -> usize {
        self.unexpected_failures().len()
    }
    
    pub fn unexpected_failures(&self) -> Vec<&SacParityEntry> {
        self.entries
            .iter()
            .filter(|e| {
                !matches!(
                    e.status,
                    ParityStatus::Match | ParityStatus::ExpectedDivergence
                )
            })
            .collect()
    }

    /// Returns true ONLY if at least one scenario ran and EVERY scenario either matched
    /// or exhibited a documented expected protocol divergence. Missing results, execution
    /// errors, or unexpected divergences MUST fail this assertion.
    pub fn all_assertions_passed(&self) -> bool {
        !self.entries.is_empty() && self.unexpected_failures().is_empty()
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Export unexpected parity outcomes as SARIF 2.1.0 findings.
    pub fn to_sarif(&self) -> Result<String, serde_json::Error> {
        let mut rules = std::collections::BTreeMap::new();
        for entry in &self.entries {
            let id = format!("SEP41-PARITY-{}", entry.scenario);
            rules.entry(id.clone()).or_insert_with(|| {
                serde_json::json!({
                    "id": id,
                    "shortDescription": { "text": format!("SAC parity: {}", entry.scenario) }
                })
            });
        }
        let results = self
            .unexpected_failures()
            .iter()
            .map(|entry| {
                serde_json::json!({
                    "ruleId": format!("SEP41-PARITY-{}", entry.scenario),
                    "level": "error",
                    "message": { "text": format!("{} [{:?}]: {}", self.custom_target, entry.status, entry.detail) }
                })
            })
            .collect();
        crate::sarif::render(rules.into_values().collect(), results)
    }

    pub fn to_markdown(&self) -> String {
        let verdict = if self.all_assertions_passed() {
            "PASS"
        } else {
            "FAIL"
        };
        let mut out = format!(
            "# SAC vs Custom SEP-41 Dual-Execution Parity Matrix\n\n- **Custom Target:** {}\n- **Verdict:** {}\n- **Total Scenarios:** {}\n- **Divergences Detected:** {}\n- **Unexpected Failures:** {}\n\n| Scenario | SAC v2 | Custom SEP-41 | Status | Detail |\n| :--- | :---: | :---: | :---: | :--- |\n",
            self.custom_target,
            verdict,
            self.entries.len(),
            self.divergence_count(),
            self.unexpected_failures().len()
        );
        for e in &self.entries {
            out.push_str(&format!(
                "| `{}` | `{:?}` | `{:?}` | `{:?}` | {} |\n",
                e.scenario, e.sac_outcome, e.custom_outcome, e.status, e.detail
            ));
        }
        out
    }
}

/// True dual-execution SAC vs. Custom SEP-41 Token integration parity harness.
/// Deploys BOTH a real Stellar Asset Contract v2 (`register_stellar_asset_contract_v2`)
/// AND a real custom SEP-41 contract inside `soroban_sdk::Env`, executing identical
/// scenarios against both sides, preserving raw outcomes, and asserting expected vs.
/// unexpected divergences.
pub struct SacParityRunner;

const SAC_ALLOWANCE_ERROR: u32 = 9;
const SAC_BALANCE_DEAUTHORIZED: u32 = 11;

impl SacParityRunner {
    /// Run the parity matrix against SAC v2 and the conforming `ReferenceSep41Token`.
    pub fn run_real_sac_parity_matrix() -> SacParityMatrix {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|l| l.sequence_number = 500);

        let user_a = Address::generate(&env);
        let custom_id = env.register(ReferenceSep41Token, ());
        ReferenceSep41TokenClient::new(&env, &custom_id).mint(&user_a, &500);

        Self::run_against_custom_contract(&env, "ReferenceSep41Token", &custom_id, &user_a)
    }

    /// Run the identical parity matrix against SAC v2 and the defective `DefectiveSep41Token`
    /// (expected to FAIL `all_assertions_passed()` due to unexpected allowance-expiry divergence).
    pub fn run_sac_parity_against_defective() -> SacParityMatrix {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|l| l.sequence_number = 500);

        let user_a = Address::generate(&env);
        let custom_id = env.register(DefectiveSep41Token, ());
        DefectiveSep41TokenClient::new(&env, &custom_id).mint(&user_a, &500);

        Self::run_against_custom_contract(&env, "DefectiveSep41Token", &custom_id, &user_a)
    }

    pub fn run_against_custom_contract(
        env: &Env,
        custom_target: &str,
        custom_id: &Address,
        user_a: &Address,
    ) -> SacParityMatrix {
        #[allow(deprecated)]
        let protocol = env.ledger().protocol_version();
        let ledger = env.ledger().sequence();
        if protocol < 29 || !(1..=u32::MAX - 21).contains(&ledger) {
            return SacParityMatrix {
                custom_target: custom_target.to_string(),
                entries: vec![SacParityEntry::evaluate(
                    "setup",
                    ParityExecutionOutcome::Succeeded,
                    ParityExecutionOutcome::ExecutionError(format!(
                        "setup: need protocol >= 29 and room to advance from ledger {ledger}; got protocol {protocol}"
                    )),
                    ParityExpectation::MustMatchBothSucceed,
                    "caller parity preconditions not satisfied",
                )],
            };
        }

        let issuer = Address::generate(env);
        let sac: StellarAssetContract = env.register_stellar_asset_contract_v2(issuer);
        sac.issuer()
            .set_flag(soroban_sdk::testutils::IssuerFlags::RevocableFlag);
        sac.issuer()
            .set_flag(soroban_sdk::testutils::IssuerFlags::ClawbackEnabledFlag);
        let sac_id = sac.address();
        let sac_token = TokenClient::new(env, &sac_id);
        let sac_admin = StellarAssetClient::new(env, &sac_id);

        let custom_token = TokenClient::new(env, custom_id);
        let custom_as_sac_admin = StellarAssetClient::new(env, custom_id);

        let initial_custom_a = match custom_token.try_balance(user_a) {
            Ok(Ok(bal)) if bal >= 500 => bal,
            Ok(Ok(bal)) => {
                return SacParityMatrix {
                    custom_target: custom_target.to_string(),
                    entries: vec![SacParityEntry::evaluate(
                        "setup",
                        ParityExecutionOutcome::Succeeded,
                        ParityExecutionOutcome::ExecutionError(format!(
                            "setup: need owner balance >= 500; got {bal}"
                        )),
                        ParityExpectation::MustMatchBothSucceed,
                        "caller parity preconditions not satisfied",
                    )],
                };
            }
            other => {
                return SacParityMatrix {
                    custom_target: custom_target.to_string(),
                    entries: vec![SacParityEntry::evaluate(
                        "setup",
                        ParityExecutionOutcome::Succeeded,
                        ParityExecutionOutcome::ExecutionError(format!(
                            "setup: balance(owner) failed: {other:?}"
                        )),
                        ParityExpectation::MustMatchBothSucceed,
                        "caller parity preconditions not satisfied",
                    )],
                };
            }
        };

        let user_b = Address::generate(env);
        let spender = Address::generate(env);

        sac_admin.mint(user_a, &500);

        let mut entries = Vec::new();

        // 1. Standard SEP-41 transfer executed on BOTH SAC and Custom token
        let sac_tx = match sac_token.try_transfer(user_a, &user_b, &100) {
            Ok(Ok(())) if sac_token.balance(user_a) == 400 && sac_token.balance(&user_b) == 100 => {
                ParityExecutionOutcome::Succeeded
            }
            Ok(_) => ParityExecutionOutcome::Rejected("unexpected post-transfer balance".into()),
            Err(e) => ParityExecutionOutcome::Rejected(format!("{e:?}")),
        };
        let pre_custom_b = match custom_token.try_balance(&user_b) {
            Ok(Ok(bal)) => bal,
            other => {
                return SacParityMatrix {
                    custom_target: custom_target.to_string(),
                    entries: vec![SacParityEntry::evaluate(
                        "setup",
                        ParityExecutionOutcome::Succeeded,
                        ParityExecutionOutcome::ExecutionError(format!(
                            "setup: balance(recipient) failed: {other:?}"
                        )),
                        ParityExpectation::MustMatchBothSucceed,
                        "caller parity preconditions not satisfied",
                    )],
                };
            }
        };
        let custom_tx = match custom_token.try_transfer(user_a, &user_b, &100) {
            Ok(Ok(()))
                if custom_token.try_balance(user_a) == Ok(Ok(initial_custom_a - 100))
                    && custom_token.try_balance(&user_b) == Ok(Ok(pre_custom_b + 100)) =>
            {
                ParityExecutionOutcome::Succeeded
            }
            Ok(_) => ParityExecutionOutcome::Rejected("unexpected post-transfer balance".into()),
            Err(e) => ParityExecutionOutcome::Rejected(format!("{e:?}")),
        };
        entries.push(SacParityEntry::evaluate(
            "standard_transfer",
            sac_tx,
            custom_tx,
            ParityExpectation::MustMatchBothSucceed,
            "identical SEP-41 transfer executed against both SAC v2 and custom token",
        ));

        // 2. Trustline deauthorization: SAC revokes user_a trustline; custom SEP-41 has no trustline freeze
        sac_admin.set_authorized(user_a, &false);
        let sac_deauth = match sac_token.try_transfer(user_a, &user_b, &50) {
            Err(Ok(error))
                if error == soroban_sdk::Error::from_contract_error(SAC_BALANCE_DEAUTHORIZED)
                    && !sac_admin.authorized(user_a)
                    && sac_token.balance(user_a) == 400
                    && sac_token.balance(&user_b) == 100 =>
            {
                ParityExecutionOutcome::Rejected(format!("{error:?}"))
            }
            result => ParityExecutionOutcome::ExecutionError(format!(
                "unexpected deauthorization result or balances: {result:?}"
            )),
        };
        let deauth_pre_a = custom_token.try_balance(user_a);
        let deauth_pre_b = custom_token.try_balance(&user_b);
        let custom_deauth = match (
            deauth_pre_a,
            deauth_pre_b,
            custom_token.try_transfer(user_a, &user_b, &50),
        ) {
            (Ok(Ok(pre_a)), Ok(Ok(pre_b)), Ok(Ok(())))
                if custom_token.try_balance(user_a) == Ok(Ok(pre_a - 50))
                    && custom_token.try_balance(&user_b) == Ok(Ok(pre_b + 50)) =>
            {
                ParityExecutionOutcome::Succeeded
            }
            (_, _, result) => ParityExecutionOutcome::ExecutionError(format!(
                "unexpected custom transfer result or balances: {result:?}"
            )),
        };
        entries.push(SacParityEntry::evaluate(
            "deauthorized_trustline_transfer",
            sac_deauth,
            custom_deauth,
            ParityExpectation::ExpectedSacRejectsCustomSucceeds,
            "SAC blocks transfer after issuer set_authorized(false); custom SEP-41 token has no Stellar trustline freeze",
        ));
        sac_admin.set_authorized(user_a, &true);

        // 3. Issuer clawback: SAC executes clawback and emits SEP-41 clawback event without burn/transfer
        let pre_sac_b = sac_token.balance(&user_b);
        let sac_claw = match sac_admin.try_clawback(&user_b, &40) {
            Ok(Ok(())) => {
                let events = contract_events_for(env, env.events().all().events(), &sac_id);
                if sac_token.balance(&user_b) != pre_sac_b - 40 {
                    ParityExecutionOutcome::Rejected("clawback balance mismatch".into())
                } else {
                    match validate_clawback_event(env, &events, &user_b, 40) {
                        Ok(_) => ParityExecutionOutcome::Succeeded,
                        Err(reason) => ParityExecutionOutcome::Rejected(reason.to_string()),
                    }
                }
            }
            result => ParityExecutionOutcome::ExecutionError(format!(
                "unexpected SAC clawback result: {result:?}"
            )),
        };
        let pre_claw_b = custom_token.try_balance(&user_b);
        let custom_claw = match (pre_claw_b, custom_as_sac_admin.try_clawback(&user_b, &40)) {
            (Ok(Ok(expected_b)), Err(Ok(error)))
                if error
                    == soroban_sdk::Error::from_type_and_code(
                        soroban_sdk::xdr::ScErrorType::Context,
                        soroban_sdk::xdr::ScErrorCode::InvalidAction,
                    )
                    && custom_token.try_balance(&user_b) == Ok(Ok(expected_b)) =>
            {
                ParityExecutionOutcome::Rejected(format!("{error:?}"))
            }
            (_, result) => ParityExecutionOutcome::ExecutionError(format!(
                "unexpected custom clawback result or balance: {result:?}"
            )),
        };
        entries.push(SacParityEntry::evaluate(
            "issuer_clawback",
            sac_claw,
            custom_claw,
            ParityExpectation::ExpectedSacSucceedsCustomRejects,
            "SAC executes issuer clawback + valid SEP-41 clawback event; custom SEP-41 contract rejects missing clawback entrypoint",
        ));

        // 4. Allowance expiration enforcement executed on BOTH
        let [sac_exp, custom_exp] =
            expiry_outcomes(env, [&sac_token, &custom_token], user_a, &user_b, &spender);
        entries.push(SacParityEntry::evaluate(
            "allowance_expiry_enforcement",
            sac_exp,
            custom_exp,
            ParityExpectation::MustMatchBothSucceed,
            "Allowance must be 100 through the expiration ledger and zero on the next ledger. Rejected spending must preserve balances.",
        ));

        SacParityMatrix {
            custom_target: custom_target.to_string(),
            entries,
        }
    }
}

fn expiry_outcomes(
    env: &Env,
    tokens: [&TokenClient; 2],
    user_a: &Address,
    user_b: &Address,
    spender: &Address,
) -> [ParityExecutionOutcome; 2] {
    let exp = env.ledger().sequence() + 20;
    let approvals = tokens.map(|token| token.try_approve(user_a, spender, &100, &exp));
    let initial = tokens.map(|token| token.try_allowance(user_a, spender));
    let balances = |token: &TokenClient| (token.balance(user_a), token.balance(user_b));

    env.ledger().with_mut(|ledger| ledger.sequence_number = exp);
    let boundary = tokens.map(|token| {
        let allowance = token.try_allowance(user_a, spender);
        let before = balances(token);
        let spend = token.try_transfer_from(spender, user_a, user_b, &10);
        let after = balances(token);
        let remaining = token.try_allowance(user_a, spender);
        (allowance, before, spend, after, remaining)
    });

    env.ledger()
        .with_mut(|ledger| ledger.sequence_number = exp + 1);
    [0, 1].map(|index| {
        let token = tokens[index];
        let expired = token.try_allowance(user_a, spender);
        let before = balances(token);
        let spend = token.try_transfer_from(spender, user_a, user_b, &10);
        let after = balances(token);
        let (allowance, live_before, live_spend, live_after, remaining) = &boundary[index];
        let spent_at_boundary = matches!(allowance, Ok(Ok(100)))
            && matches!(live_spend, Ok(Ok(())))
            && live_before.0.checked_sub(10) == Some(live_after.0)
            && live_before.1.checked_add(10) == Some(live_after.1)
            && matches!(remaining, Ok(Ok(90)));
        let rejected_as_expected = if index == 0 {
            matches!(
                &spend,
                Err(Ok(error)) if *error == soroban_sdk::Error::from_contract_error(SAC_ALLOWANCE_ERROR)
            )
        } else {
            crate::host_runner::contract_rejected(&spend)
        };
        let rejected_after_boundary = matches!(expired, Ok(Ok(0)))
            && rejected_as_expected
            && before == after
            && matches!(token.try_allowance(user_a, spender), Ok(Ok(0)));
        let boundary_verified = matches!(approvals[index], Ok(Ok(())))
            && matches!(initial[index], Ok(Ok(100)))
            && spent_at_boundary;
        if boundary_verified && rejected_after_boundary {
            ParityExecutionOutcome::Succeeded
        } else if let (true, Ok(Ok(reported_allowance)), Ok(Ok(()))) =
            (boundary_verified, expired, &spend)
        {
            ParityExecutionOutcome::ExpiredAllowanceSpent {
                expiration_ledger: exp,
                spend_ledger: exp + 1,
                reported_allowance,
                amount: 10,
                sender_before: before.0,
                sender_after: after.0,
                recipient_before: before.1,
                recipient_after: after.1,
            }
        } else {
            ParityExecutionOutcome::Rejected(format!(
                "approval={:?}, initial={:?}, boundary={:?}, expired={expired:?}, spend={spend:?}, balances={before:?}->{after:?}",
                approvals[index], initial[index], boundary[index]
            ))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parity_status_display_matches_json_representation() {
        for (status, expected) in [
            (ParityStatus::Match, "MATCH"),
            (ParityStatus::ExpectedDivergence, "EXPECTED_DIVERGENCE"),
            (ParityStatus::UnexpectedDivergence, "UNEXPECTED_DIVERGENCE"),
            (ParityStatus::Incomplete, "INCOMPLETE"),
            (ParityStatus::ExecutionError, "EXECUTION_ERROR"),
        ] {
            assert_eq!(status.to_string(), expected);
            assert_eq!(
                serde_json::to_value(status).unwrap(),
                serde_json::Value::String(expected.to_string())
            );
        }
    }

    #[test]
    fn parity_expectation_display_matches_json_representation() {
        for (expectation, expected) in [
            (
                ParityExpectation::MustMatchBothSucceed,
                "MUST_MATCH_BOTH_SUCCEED",
            ),
            (
                ParityExpectation::MustMatchBothReject,
                "MUST_MATCH_BOTH_REJECT",
            ),
            (
                ParityExpectation::ExpectedSacRejectsCustomSucceeds,
                "EXPECTED_SAC_REJECTS_CUSTOM_SUCCEEDS",
            ),
            (
                ParityExpectation::ExpectedSacSucceedsCustomRejects,
                "EXPECTED_SAC_SUCCEEDS_CUSTOM_REJECTS",
            ),
        ] {
            assert_eq!(expectation.to_string(), expected);
            assert_eq!(
                serde_json::to_value(expectation).unwrap(),
                serde_json::Value::String(expected.to_string())
            );
        }
    }

    fn entry_with_status(scenario: &str, status: ParityStatus) -> SacParityEntry {
        SacParityEntry {
            scenario: scenario.to_string(),
            sac_outcome: ParityExecutionOutcome::Succeeded,
            custom_outcome: ParityExecutionOutcome::Succeeded,
            sac_succeeded: true,
            custom_token_succeeded: true,
            diverged: status == ParityStatus::ExpectedDivergence,
            expectation: ParityExpectation::MustMatchBothSucceed,
            status,
            detail: String::new(),
        }
    }

    #[test]
    fn match_and_expected_divergence_counts_cover_empty_and_mixed() {
        let empty = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries: vec![],
        };
        assert_eq!(empty.match_count(), 0);
        assert_eq!(empty.expected_divergence_count(), 0);

        let mixed = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries: vec![
                entry_with_status("match-1", ParityStatus::Match),
                entry_with_status("match-2", ParityStatus::Match),
                entry_with_status("expected", ParityStatus::ExpectedDivergence),
                entry_with_status("unexpected", ParityStatus::UnexpectedDivergence),
                entry_with_status("incomplete", ParityStatus::Incomplete),
                entry_with_status("error", ParityStatus::ExecutionError),
            ],
        };
        assert_eq!(mixed.match_count(), 2);
        assert_eq!(mixed.expected_divergence_count(), 1);
    }

    #[test]
    fn match_and_expected_divergence_counts_match_real_matrix() {
        let matrix = SacParityRunner::run_real_sac_parity_matrix();
        assert_eq!(
            matrix.match_count(),
            matrix
                .entries
                .iter()
                .filter(|e| e.status == ParityStatus::Match)
                .count()
        );
        assert_eq!(
            matrix.expected_divergence_count(),
            matrix
                .entries
                .iter()
                .filter(|e| e.status == ParityStatus::ExpectedDivergence)
                .count()
        );
        assert_eq!(
            matrix.match_count() + matrix.expected_divergence_count(),
            matrix.entries.len() - matrix.unexpected_failures().len()
        );
    }

    #[test]
    fn empty_matrix_fails_with_zero_divergences() {
        let matrix = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries: vec![],
        };
        assert!(!matrix.all_assertions_passed());
        assert_eq!(matrix.divergence_count(), 0);
        assert!(matrix.unexpected_failures().is_empty());
        assert!(matrix.to_markdown().contains("**Verdict:** FAIL"));
    }

    #[test]
    fn matrix_reports_matches_and_expected_divergences() {
        let entries = vec![
            SacParityEntry::evaluate(
                "match",
                ParityExecutionOutcome::Succeeded,
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::MustMatchBothSucceed,
                "both succeed",
            ),
            SacParityEntry::evaluate(
                "expected",
                ParityExecutionOutcome::Rejected("sac".to_string()),
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::ExpectedSacRejectsCustomSucceeds,
                "documented divergence",
            ),
        ];
        let matrix = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries,
        };
        assert!(matrix.all_assertions_passed());
        assert_eq!(matrix.divergence_count(), 1);
        let markdown = matrix.to_markdown();
        assert!(markdown.contains("**Verdict:** PASS"));
        assert!(markdown.contains("match"));
        assert!(markdown.contains("expected"));
    }

    #[test]
    fn unexpected_incomplete_and_execution_entries_fail() {
        let entries = vec![
            SacParityEntry::evaluate(
                "unexpected",
                ParityExecutionOutcome::Succeeded,
                ParityExecutionOutcome::Rejected("custom".to_string()),
                ParityExpectation::MustMatchBothSucceed,
                "unexpected",
            ),
            SacParityEntry::evaluate(
                "incomplete",
                ParityExecutionOutcome::Missing,
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::MustMatchBothSucceed,
                "missing",
            ),
            SacParityEntry::evaluate(
                "execution-error",
                ParityExecutionOutcome::ExecutionError("failed".to_string()),
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::MustMatchBothSucceed,
                "error",
            ),
        ];
        let matrix = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries,
        };
        assert!(!matrix.all_assertions_passed());
        assert_eq!(matrix.unexpected_failures().len(), 3);
        assert!(matrix.to_markdown().contains("**Verdict:** FAIL"));
    }

    #[test]
    fn rejected_approvals_cannot_prove_expiration_even_if_both_spends_fail() {
        let env = Env::default();
        let issuer = Address::generate(&env);
        let owner = Address::generate(&env);
        let recipient = Address::generate(&env);
        let spender = Address::generate(&env);
        let id = env.register_stellar_asset_contract_v2(issuer).address();
        env.mock_all_auths();
        StellarAssetClient::new(&env, &id).mint(&owner, &500);
        env.set_auths(&[]);
        let token = TokenClient::new(&env, &id);
        for result in expiry_outcomes(&env, [&token, &token], &owner, &recipient, &spender) {
            assert!(
                matches!(result, ParityExecutionOutcome::Rejected(reason) if reason.contains("approval=Err"))
            );
        }
    }

    #[test]
    fn parity_execution_outcome_helpers_match_only_their_variants() {
        let succeeded = ParityExecutionOutcome::Succeeded;
        let rejected = ParityExecutionOutcome::Rejected("contract error".to_string());
        let expired = ParityExecutionOutcome::ExpiredAllowanceSpent {
            expiration_ledger: 520,
            spend_ledger: 521,
            reported_allowance: 90,
            amount: 10,
            sender_before: 400,
            sender_after: 390,
            recipient_before: 100,
            recipient_after: 110,
        };
        let missing = ParityExecutionOutcome::Missing;
        let execution_error = ParityExecutionOutcome::ExecutionError("setup failed".to_string());

        assert!(succeeded.is_succeeded());
        assert!(!rejected.is_succeeded());
        assert!(!expired.is_succeeded());
        assert!(!missing.is_succeeded());
        assert!(!execution_error.is_succeeded());

        assert!(!succeeded.is_rejected());
        assert!(rejected.is_rejected());
        assert!(!expired.is_rejected());
        assert!(!missing.is_rejected());
        assert!(!execution_error.is_rejected());
    }

    #[test]
    fn parity_execution_outcome_json_round_trip_uses_screaming_snake_case_tags() {
        let cases = [
            (ParityExecutionOutcome::Succeeded, "SUCCEEDED", true),
            (ParityExecutionOutcome::Missing, "MISSING", true),
            (
                ParityExecutionOutcome::Rejected("insufficient balance".to_string()),
                "REJECTED",
                false,
            ),
            (
                ParityExecutionOutcome::ExpiredAllowanceSpent {
                    expiration_ledger: 520,
                    spend_ledger: 521,
                    reported_allowance: 90,
                    amount: 10,
                    sender_before: 400,
                    sender_after: 390,
                    recipient_before: 100,
                    recipient_after: 110,
                },
                "EXPIRED_ALLOWANCE_SPENT",
                false,
            ),
            (
                ParityExecutionOutcome::ExecutionError("host panic".to_string()),
                "EXECUTION_ERROR",
                false,
            ),
        ];

        for (outcome, expected_tag, is_unit_variant) in cases {
            let json = serde_json::to_string(&outcome).expect("serialize ParityExecutionOutcome");
            let parsed_value: serde_json::Value =
                serde_json::from_str(&json).expect("parse serialized JSON");

            if is_unit_variant {
                assert_eq!(parsed_value, serde_json::Value::String(expected_tag.into()));
            } else {
                let obj = parsed_value
                    .as_object()
                    .expect("non-unit variant should serialize as JSON object");
                assert_eq!(obj.len(), 1);
                assert!(
                    obj.contains_key(expected_tag),
                    "expected tag {expected_tag} in {json}"
                );
            }

            let round_tripped: ParityExecutionOutcome =
                serde_json::from_str(&json).expect("deserialize ParityExecutionOutcome");
            assert_eq!(round_tripped, outcome);
        }
    }

    #[test]
    fn evaluate_derives_fields_for_matching_expected_and_unexpected_outcomes() {
        let cases = [
            (
                "matching-success",
                ParityExecutionOutcome::Succeeded,
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::MustMatchBothSucceed,
                true,
                true,
                false,
                ParityStatus::Match,
            ),
            (
                "matching-rejection",
                ParityExecutionOutcome::Rejected("same error".to_string()),
                ParityExecutionOutcome::Rejected("same error".to_string()),
                ParityExpectation::MustMatchBothReject,
                false,
                false,
                false,
                ParityStatus::Match,
            ),
            (
                "expected-sac-rejects",
                ParityExecutionOutcome::Rejected("sac rejected".to_string()),
                ParityExecutionOutcome::Succeeded,
                ParityExpectation::ExpectedSacRejectsCustomSucceeds,
                false,
                true,
                true,
                ParityStatus::ExpectedDivergence,
            ),
            (
                "expected-custom-rejects",
                ParityExecutionOutcome::Succeeded,
                ParityExecutionOutcome::Rejected("custom rejected".to_string()),
                ParityExpectation::ExpectedSacSucceedsCustomRejects,
                true,
                false,
                true,
                ParityStatus::ExpectedDivergence,
            ),
            (
                "unexpected-divergence",
                ParityExecutionOutcome::Succeeded,
                ParityExecutionOutcome::Rejected("custom rejected".to_string()),
                ParityExpectation::MustMatchBothSucceed,
                true,
                false,
                true,
                ParityStatus::UnexpectedDivergence,
            ),
        ];

        for (scenario, sac, custom, expectation, sac_succeeded, custom_succeeded, diverged, status) in
            cases
        {
            let entry = SacParityEntry::evaluate(
                scenario,
                sac,
                custom,
                expectation,
                "derived fields",
            );
            assert_eq!(entry.sac_succeeded, sac_succeeded, "{scenario}");
            assert_eq!(entry.custom_token_succeeded, custom_succeeded, "{scenario}");
            assert_eq!(entry.diverged, diverged, "{scenario}");
            assert_eq!(entry.status, status, "{scenario}");
        }
    }

    #[test]
    fn evaluate_derives_fields_for_incomplete_and_execution_error_outcomes() {
        let incomplete = SacParityEntry::evaluate(
            "incomplete",
            ParityExecutionOutcome::Missing,
            ParityExecutionOutcome::Succeeded,
            ParityExpectation::MustMatchBothSucceed,
            "missing result",
        );
        assert!(!incomplete.sac_succeeded);
        assert!(incomplete.custom_token_succeeded);
        assert!(incomplete.diverged);
        assert_eq!(incomplete.status, ParityStatus::Incomplete);

        let execution_error = SacParityEntry::evaluate(
            "execution-error",
            ParityExecutionOutcome::ExecutionError("host failed".to_string()),
            ParityExecutionOutcome::Succeeded,
            ParityExpectation::MustMatchBothSucceed,
            "host failed",
        );
        assert!(!execution_error.sac_succeeded);
        assert!(execution_error.custom_token_succeeded);
        assert!(execution_error.diverged);
        assert_eq!(execution_error.status, ParityStatus::ExecutionError);
    }

        #[test]
    fn parity_execution_outcome_helpers_cover_all_variants() {
        let cases = [
            (
                ParityExecutionOutcome::Succeeded,
                true,
                false,
                false,
                false,
            ),
            (
                ParityExecutionOutcome::Rejected("rejected".to_string()),
                false,
                true,
                false,
                false,
            ),
            (
                ParityExecutionOutcome::ExpiredAllowanceSpent {
                    expiration_ledger: 100,
                    spend_ledger: 101,
                    reported_allowance: 0,
                    amount: 50,
                    sender_before: 100,
                    sender_after: 50,
                    recipient_before: 0,
                    recipient_after: 50,
                },
                false,
                false,
                false,
                false,
            ),
            (
                ParityExecutionOutcome::Missing,
                false,
                false,
                true,
                false,
            ),
            (
                ParityExecutionOutcome::ExecutionError(
                    "host execution failed".to_string(),
                ),
                false,
                false,
                false,
                true,
            ),
        ];

        for (outcome, succeeded, rejected, missing, execution_error) in cases {
            assert_eq!(outcome.is_succeeded(), succeeded);
            assert_eq!(outcome.is_rejected(), rejected);
            assert_eq!(outcome.is_missing(), missing);
            assert_eq!(outcome.is_execution_error(), execution_error);
        }
    }

    #[test]
    fn parity_matrix_scenario_lookup_handles_empty_and_populated_matrices() {
        let empty = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries: vec![],
        };

        assert!(empty.scenario("standard_transfer").is_none());

        let entry = SacParityEntry::evaluate(
            "standard_transfer",
            ParityExecutionOutcome::Succeeded,
            ParityExecutionOutcome::Succeeded,
            ParityExpectation::MustMatchBothSucceed,
            "Both implementations completed successfully",
        );

        let matrix = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries: vec![entry],
        };

        let found = matrix.scenario("standard_transfer");

        assert!(found.is_some());

        let found = found.unwrap();

        assert_eq!(found.scenario, "standard_transfer");
        assert_eq!(found.status, ParityStatus::Match);

        assert!(matrix.scenario("unknown_scenario").is_none());
    }

    #[test]
    fn unexpected_failure_count_handles_empty_and_populated_matrices() {
        let empty = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries: vec![],
        };

        assert_eq!(empty.unexpected_failure_count(), 0);

        let matrix = SacParityMatrix {
            custom_target: "ReferenceSep41Token".to_string(),
            entries: vec![
                SacParityEntry::evaluate(
                    "matching",
                    ParityExecutionOutcome::Succeeded,
                    ParityExecutionOutcome::Succeeded,
                    ParityExpectation::MustMatchBothSucceed,
                    "Both succeeded",
                ),
                SacParityEntry::evaluate(
                    "expected-divergence",
                    ParityExecutionOutcome::Rejected("rejected".to_string()),
                    ParityExecutionOutcome::Succeeded,
                    ParityExpectation::ExpectedSacRejectsCustomSucceeds,
                    "Expected protocol divergence",
                ),
                SacParityEntry::evaluate(
                    "unexpected-divergence",
                    ParityExecutionOutcome::Succeeded,
                    ParityExecutionOutcome::Rejected("rejected".to_string()),
                    ParityExpectation::MustMatchBothSucceed,
                    "Unexpected divergence",
                ),
                SacParityEntry::evaluate(
                    "missing",
                    ParityExecutionOutcome::Missing,
                    ParityExecutionOutcome::Succeeded,
                    ParityExpectation::MustMatchBothSucceed,
                    "Missing outcome",
                ),
                SacParityEntry::evaluate(
                    "execution-error",
                    ParityExecutionOutcome::ExecutionError(
                        "host execution failed".to_string(),
                    ),
                    ParityExecutionOutcome::Succeeded,
                    ParityExpectation::MustMatchBothSucceed,
                    "Execution error",
                ),
            ],
        };

        assert_eq!(matrix.unexpected_failure_count(), 3);

        assert_eq!(
            matrix.unexpected_failure_count(),
            matrix.unexpected_failures().len()
        );
    }
}
