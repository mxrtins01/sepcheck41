use crate::fixture_tokens::{ReferenceSep41Token, ReferenceSep41TokenClient};
use serde::{Deserialize, Serialize};
use soroban_sdk::{
    testutils::{Address as _, Ledger, StellarAssetContract},
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SacParityEntry {
    pub scenario: String,
    pub sac_succeeded: bool,
    pub custom_token_succeeded: bool,
    pub diverged: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SacParityMatrix {
    pub entries: Vec<SacParityEntry>,
}

impl SacParityMatrix {
    pub fn divergence_count(&self) -> usize {
        self.entries.iter().filter(|e| e.diverged).count()
    }

    pub fn to_markdown(&self) -> String {
        let mut out = format!(
            "# SAC vs Custom SEP-41 Dual-Execution Parity Matrix\n\n- **Total Scenarios:** {}\n- **Divergences Detected:** {}\n\n| Scenario | SAC v2 Result | Custom SEP-41 Result | Diverged | Detail |\n| :--- | :---: | :---: | :---: | :--- |\n",
            self.entries.len(),
            self.divergence_count()
        );
        for e in &self.entries {
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} |\n",
                e.scenario, e.sac_succeeded, e.custom_token_succeeded, e.diverged, e.detail
            ));
        }
        out
    }
}

/// True dual-execution SAC vs. Custom SEP-41 Token integration parity harness.
/// Deploys BOTH a real Stellar Asset Contract v2 (`register_stellar_asset_contract_v2`)
/// AND a real custom SEP-41 contract (`ReferenceSep41Token`) inside `soroban_sdk::Env`,
/// executing identical scenarios against both sides and comparing observed host outcomes.
pub struct SacParityRunner;

impl SacParityRunner {
    pub fn run_real_sac_parity_matrix() -> SacParityMatrix {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|l| l.sequence_number = 500);

        // Side A: Real Stellar Asset Contract v2 with AUTH_REVOCABLE + AUTH_CLAWBACK_ENABLED
        let issuer = Address::generate(&env);
        let sac: StellarAssetContract = env.register_stellar_asset_contract_v2(issuer);
        sac.issuer()
            .set_flag(soroban_sdk::testutils::IssuerFlags::RevocableFlag);
        sac.issuer()
            .set_flag(soroban_sdk::testutils::IssuerFlags::ClawbackEnabledFlag);
        let sac_id = sac.address();
        let sac_token = TokenClient::new(&env, &sac_id);
        let sac_admin = StellarAssetClient::new(&env, &sac_id);

        // Side B: Real Custom SEP-41 Token Contract deployed in the same Soroban host
        let custom_id = env.register(ReferenceSep41Token, ());
        let custom_token = TokenClient::new(&env, &custom_id);
        let custom_ref = ReferenceSep41TokenClient::new(&env, &custom_id);
        let custom_as_sac_admin = StellarAssetClient::new(&env, &custom_id);

        let user_a = Address::generate(&env);
        let user_b = Address::generate(&env);
        let spender = Address::generate(&env);

        sac_admin.mint(&user_a, &500);
        custom_ref.mint(&user_a, &500);

        let mut entries = Vec::new();

        // 1. Standard SEP-41 transfer executed on BOTH SAC and Custom token
        let sac_tx_ok = sac_token.try_transfer(&user_a, &user_b, &100).is_ok()
            && sac_token.balance(&user_b) == 100;
        let custom_tx_ok = custom_token.try_transfer(&user_a, &user_b, &100).is_ok()
            && custom_token.balance(&user_b) == 100;
        entries.push(SacParityEntry {
            scenario: "standard_transfer".to_string(),
            sac_succeeded: sac_tx_ok,
            custom_token_succeeded: custom_tx_ok,
            diverged: sac_tx_ok != custom_tx_ok,
            detail: "identical SEP-41 transfer executed against both SAC v2 and custom ReferenceSep41Token".to_string(),
        });

        // 2. Trustline deauthorization: SAC revokes user_a trustline; custom SEP-41 has no trustline auth flag
        sac_admin.set_authorized(&user_a, &false);
        let sac_deauth_ok = sac_token.try_transfer(&user_a, &user_b, &50).is_ok();
        let custom_deauth_ok = custom_token.try_transfer(&user_a, &user_b, &50).is_ok();
        entries.push(SacParityEntry {
            scenario: "deauthorized_trustline_transfer".to_string(),
            sac_succeeded: sac_deauth_ok,
            custom_token_succeeded: custom_deauth_ok,
            diverged: sac_deauth_ok != custom_deauth_ok,
            detail: "SAC blocks transfer after issuer set_authorized(false); custom SEP-41 token has no Stellar trustline auth freeze and succeeds".to_string(),
        });

        sac_admin.set_authorized(&user_a, &true);

        // 3. Issuer clawback: executed on BOTH via StellarAssetClient::try_clawback
        let pre_sac_b = sac_token.balance(&user_b);
        let sac_claw_ok = sac_admin.try_clawback(&user_b, &40).is_ok()
            && sac_token.balance(&user_b) == pre_sac_b - 40;
        let custom_claw_ok = custom_as_sac_admin.try_clawback(&user_b, &40).is_ok();
        entries.push(SacParityEntry {
            scenario: "issuer_clawback".to_string(),
            sac_succeeded: sac_claw_ok,
            custom_token_succeeded: custom_claw_ok,
            diverged: sac_claw_ok != custom_claw_ok,
            detail: "SAC executes issuer-initiated clawback; custom SEP-41 contract rejects clawback (missing entrypoint)".to_string(),
        });

        // 4. Allowance expiration enforcement executed on BOTH
        let exp = env.ledger().sequence() + 20;
        sac_token.approve(&user_a, &spender, &100, &exp);
        custom_token.approve(&user_a, &spender, &100, &exp);
        env.ledger().with_mut(|l| l.sequence_number = exp + 1);
        let sac_exp_ok = sac_token.allowance(&user_a, &spender) == 0;
        let custom_exp_ok = custom_token.allowance(&user_a, &spender) == 0;
        entries.push(SacParityEntry {
            scenario: "allowance_expiry_enforcement".to_string(),
            sac_succeeded: sac_exp_ok,
            custom_token_succeeded: custom_exp_ok,
            diverged: sac_exp_ok != custom_exp_ok,
            detail: "both SAC v2 and custom SEP-41 token return 0 allowance after expiration ledger".to_string(),
        });

        SacParityMatrix { entries }
    }
}
