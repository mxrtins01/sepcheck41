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
    pub fn divergence_count(&self) -> usize {
        self.entries.iter().filter(|e| e.diverged).count()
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
}
