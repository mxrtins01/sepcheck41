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
    pub custom_token_expected: bool,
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
            "# SAC vs Custom SEP-41 Parity Matrix\n\n- **Total Scenarios:** {}\n- **Divergences Detected:** {}\n\n| Scenario | SAC OK | Custom Expected | Diverged | Detail |\n| :--- | :---: | :---: | :---: | :--- |\n",
            self.entries.len(),
            self.divergence_count()
        );
        for e in &self.entries {
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} |\n",
                e.scenario, e.sac_succeeded, e.custom_token_expected, e.diverged, e.detail
            ));
        }
        out
    }
}

/// Merged SAC vs. Custom SEP-41 Token integration parity harness.
/// Executes real Stellar Asset Contract v2 operations inside `soroban_sdk::Env`
/// to expose Stellar-specific behaviors (authorization flags, clawback, admin mint/burn)
/// that differ from standard custom SEP-41 WASM tokens.
pub struct SacParityRunner;

impl SacParityRunner {
    pub fn run_real_sac_parity_matrix() -> SacParityMatrix {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|l| l.sequence_number = 500);

        let issuer = Address::generate(&env);
        let sac: StellarAssetContract = env.register_stellar_asset_contract_v2(issuer);
        // Enable AUTH_REVOCABLE (0x2) and AUTH_CLAWBACK_ENABLED (0x8) on the SAC issuer
        sac.issuer().set_flag(soroban_sdk::testutils::IssuerFlags::RevocableFlag);
        sac.issuer().set_flag(soroban_sdk::testutils::IssuerFlags::ClawbackEnabledFlag);
        let token_id = sac.address();
        let client = TokenClient::new(&env, &token_id);
        let admin = StellarAssetClient::new(&env, &token_id);

        let user_a = Address::generate(&env);
        let user_b = Address::generate(&env);
        admin.mint(&user_a, &500);

        let mut entries = Vec::new();

        // 1. Standard transfer parity
        let tx_ok = client.try_transfer(&user_a, &user_b, &100).is_ok();
        entries.push(SacParityEntry {
            scenario: "standard_transfer".to_string(),
            sac_succeeded: tx_ok,
            custom_token_expected: true,
            diverged: tx_ok != true,
            detail: "basic SEP-41 transfer matches between SAC and custom WASM".to_string(),
        });

        // 2. SAC-specific authorization freeze (`set_authorized(false)`) blocks transfers
        admin.set_authorized(&user_a, &false);
        let deauth_tx_ok = client.try_transfer(&user_a, &user_b, &50).is_ok();
        entries.push(SacParityEntry {
            scenario: "deauthorized_trustline_transfer".to_string(),
            sac_succeeded: deauth_tx_ok,
            custom_token_expected: true,
            diverged: !deauth_tx_ok,
            detail: "SAC blocks transfer when issuer revokes trustline authorization; basic custom WASM tokens do not enforce Stellar trustline auth".to_string(),
        });

        // Re-authorize and test clawback
        admin.set_authorized(&user_a, &true);

        // 3. SAC-specific issuer clawback removes holder balance without holder auth
        let pre_claw = client.balance(&user_b);
        admin.clawback(&user_b, &40);
        let clawback_ok = client.balance(&user_b) == pre_claw - 40;
        entries.push(SacParityEntry {
            scenario: "issuer_clawback".to_string(),
            sac_succeeded: clawback_ok,
            custom_token_expected: false,
            diverged: clawback_ok,
            detail: "SAC supports issuer-initiated clawback; standard SEP-41 custom tokens do not implement clawback".to_string(),
        });

        SacParityMatrix { entries }
    }
}
