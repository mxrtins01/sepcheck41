use serde::{Deserialize, Serialize};
use soroban_sdk::{
    testutils::{Address as _, Events, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostCheckOutcome {
    pub requirement_id: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostConformanceReport {
    pub target_name: String,
    pub checks: Vec<HostCheckOutcome>,
    pub emitted_host_events: usize,
}

impl HostConformanceReport {
    pub fn all_passed(&self) -> bool {
        !self.checks.is_empty() && self.checks.iter().all(|c| c.passed)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn to_markdown(&self) -> String {
        let status = if self.all_passed() { "PASS" } else { "FAIL" };
        let mut out = format!(
            "# SEP-41 Host Conformance Report: {}\n\n- **Status:** {}\n- **Host Events Emitted:** {}\n\n| Requirement | Status | Detail |\n| :--- | :---: | :--- |\n",
            self.target_name, status, self.emitted_host_events
        );
        for c in &self.checks {
            let icon = if c.passed { "PASS" } else { "FAIL" };
            out.push_str(&format!("| `{}` | {} | {} |\n", c.requirement_id, icon, c.detail));
        }
        out
    }

    pub fn to_sarif(&self) -> Result<String, serde_json::Error> {
        let results: Vec<serde_json::Value> = self
            .checks
            .iter()
            .filter(|c| !c.passed)
            .map(|c| {
                serde_json::json!({
                    "ruleId": c.requirement_id,
                    "level": "error",
                    "message": { "text": c.detail }
                })
            })
            .collect();
        let rules: Vec<serde_json::Value> = self
            .checks
            .iter()
            .map(|c| {
                serde_json::json!({
                    "id": c.requirement_id,
                    "shortDescription": { "text": c.detail }
                })
            })
            .collect();
        let sarif = serde_json::json!({
            "$schema": "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json",
            "version": "2.1.0",
            "runs": [{
                "tool": {
                    "driver": {
                        "name": "sepcheck41",
                        "version": env!("CARGO_PKG_VERSION"),
                        "rules": rules
                    }
                },
                "results": results
            }]
        });
        serde_json::to_string_pretty(&sarif)
    }
}

/// Real Soroban host behavioral conformance runner for SEP-41 tokens.
/// Executes live contract invocations inside `soroban_sdk::Env` and inspects
/// actual host state mutations, allowance expiry, and emitted events.
pub struct SorobanHostRunner;

impl SorobanHostRunner {
    /// Run core SEP-41 behavioral conformance suite against a real deployed token contract address.
    pub fn run_behavioral_suite(
        env: &Env,
        target_name: &str,
        token_id: &Address,
        alice: &Address,
        bob: &Address,
        spender: &Address,
    ) -> HostConformanceReport {
        let client = TokenClient::new(env, token_id);
        let mut checks = Vec::new();
        let mut emitted_host_events: usize = 0;

        // SEP41-01: Direct transfer mutates balances accurately
        let start_alice = client.balance(alice);
        let start_bob = client.balance(bob);
        client.transfer(alice, bob, &100);
        emitted_host_events += env.events().all().events().len();
        let transfer_ok =
            client.balance(alice) == start_alice - 100 && client.balance(bob) == start_bob + 100;
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-TRANSFER-01".to_string(),
            passed: transfer_ok,
            detail: "direct transfer updates sender and recipient balances".to_string(),
        });

        // SEP41-02: Zero-amount transfer succeeds without mutating balances
        let pre_zero = client.balance(alice);
        client.transfer(alice, bob, &0);
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-TRANSFER-ZERO-02".to_string(),
            passed: client.balance(alice) == pre_zero,
            detail: "zero-amount transfer succeeds with unchanged balance".to_string(),
        });

        // SEP41-03: Approve & allowance query
        let exp_ledger = env.ledger().sequence() + 50;
        client.approve(alice, spender, &250, &exp_ledger);
        let allowed = client.allowance(alice, spender);
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-APPROVE-03".to_string(),
            passed: allowed == 250,
            detail: format!("approve recorded allowance={allowed} until ledger {exp_ledger}"),
        });

        // SEP41-04: transfer_from deducts both balance and allowance
        let pre_tf_bob = client.balance(bob);
        client.transfer_from(spender, alice, bob, &150);
        let tf_ok =
            client.balance(bob) == pre_tf_bob + 150 && client.allowance(alice, spender) == 100;
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-TRANSFER-FROM-04".to_string(),
            passed: tf_ok,
            detail: "transfer_from updates recipient balance and decrements allowance".to_string(),
        });

        // SEP41-05: Expired allowance returns 0
        env.ledger().with_mut(|l| l.sequence_number = exp_ledger + 1);
        let expired_allowed = client.allowance(alice, spender);
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-ALLOWANCE-EXPIRY-05".to_string(),
            passed: expired_allowed == 0,
            detail: format!("allowance after expiration ledger returned {expired_allowed}"),
        });

        // SEP41-06: Burn reduces holder balance
        let pre_burn = client.balance(bob);
        client.burn(bob, &50);
        emitted_host_events += env.events().all().events().len();
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-BURN-06".to_string(),
            passed: client.balance(bob) == pre_burn - 50,
            detail: "burn decrements holder balance".to_string(),
        });

        // SEP41-07: Negative transfer amount must be rejected
        let neg_rejected = client.try_transfer(alice, bob, &-1).is_err();
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-NEGATIVE-AMOUNT-07".to_string(),
            passed: neg_rejected,
            detail: "negative transfer amount is rejected by host contract".to_string(),
        });

        // SEP41-08: Transfer exceeding holder balance must be rejected
        let over_amount = client.balance(alice) + 1;
        let over_rejected = client.try_transfer(alice, bob, &over_amount).is_err();
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-INSUFFICIENT-BALANCE-08".to_string(),
            passed: over_rejected,
            detail: "transfer exceeding sender balance is rejected".to_string(),
        });

        // SEP41-09: burn_from deducts both holder balance and spender allowance
        let burn_exp = env.ledger().sequence() + 25;
        client.approve(alice, spender, &40, &burn_exp);
        let pre_bf_alice = client.balance(alice);
        let bf_ok = client.try_burn_from(spender, alice, &25).is_ok()
            && client.balance(alice) == pre_bf_alice - 25
            && client.allowance(alice, spender) == 15;
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-BURN-FROM-09".to_string(),
            passed: bf_ok,
            detail: "burn_from decrements holder balance and spender allowance".to_string(),
        });

        // SEP41-10: Token metadata queries (decimals, name, symbol) succeed
        let meta_ok = client.try_decimals().is_ok()
            && client.try_name().map(|r| r.map(|s| !s.is_empty()).unwrap_or(false)).unwrap_or(false)
            && client.try_symbol().map(|r| r.map(|s| !s.is_empty()).unwrap_or(false)).unwrap_or(false);
        checks.push(HostCheckOutcome {
            requirement_id: "SEP41-METADATA-10".to_string(),
            passed: meta_ok,
            detail: "decimals, name, and symbol return valid non-empty metadata".to_string(),
        });

        HostConformanceReport {
            target_name: target_name.to_string(),
            checks,
            emitted_host_events,
        }
    }

    /// Convenience entrypoint that instantiates a real Stellar Asset Contract (SAC) in `Env`,
    /// provisions balances, and runs the full SEP-41 host conformance suite against it.
    pub fn run_against_real_sac() -> HostConformanceReport {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|l| l.sequence_number = 1000);

        let issuer = Address::generate(&env);
        let sac = env.register_stellar_asset_contract_v2(issuer);
        let token_id = sac.address();
        let admin_client = StellarAssetClient::new(&env, &token_id);

        let alice = Address::generate(&env);
        let bob = Address::generate(&env);
        let spender = Address::generate(&env);
        admin_client.mint(&alice, &1_000);

        Self::run_behavioral_suite(&env, "StellarAssetContract-v2", &token_id, &alice, &bob, &spender)
    }

    /// Execute both the conforming `ReferenceSep41Token` and intentionally defective `DefectiveSep41Token`
    /// in a single Soroban host run to prove falsifiable behavioral detection.
    pub fn run_comparative_reference_vs_defective() -> (HostConformanceReport, HostConformanceReport) {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|l| l.sequence_number = 1000);

        let alice = Address::generate(&env);
        let bob = Address::generate(&env);
        let spender = Address::generate(&env);

        let ref_id = env.register(crate::fixture_tokens::ReferenceSep41Token, ());
        crate::fixture_tokens::ReferenceSep41TokenClient::new(&env, &ref_id).mint(&alice, &1_000);
        let ref_rep = Self::run_behavioral_suite(
            &env,
            "ReferenceSep41Token",
            &ref_id,
            &alice,
            &bob,
            &spender,
        );

        let bug_id = env.register(crate::fixture_tokens::DefectiveSep41Token, ());
        crate::fixture_tokens::DefectiveSep41TokenClient::new(&env, &bug_id).mint(&alice, &1_000);
        let bug_rep = Self::run_behavioral_suite(
            &env,
            "DefectiveSep41Token",
            &bug_id,
            &alice,
            &bob,
            &spender,
        );
        (ref_rep, bug_rep)
    }
}
