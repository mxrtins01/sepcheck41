pub struct TokenScorecard {
    pub token_symbol: String,
    pub total_tests: usize,
    pub passed_tests: usize,
    pub failed_tests: usize,
    pub conformance_rate_pct: f64,
}

impl TokenScorecard {
    pub fn new(
        token_symbol: impl Into<String>,
        total: usize,
        passed: usize,
        failed: usize,
    ) -> Self {
        let rate = if total == 0 {
            0.0
        } else {
            (passed as f64 / total as f64) * 100.0
        };
        Self {
            token_symbol: token_symbol.into(),
            total_tests: total,
            passed_tests: passed,
            failed_tests: failed,
            conformance_rate_pct: rate,
        }
    }

    pub fn to_csv(&self) -> String {
        format!(
            "symbol,total,passed,failed,conformance_rate_pct\n{},{},{},{},{:.2}\n",
            self.token_symbol,
            self.total_tests,
            self.passed_tests,
            self.failed_tests,
            self.conformance_rate_pct
        )
    }

    pub fn to_badge_markdown(&self) -> String {
        let status = if self.failed_tests == 0 {
            "passing"
        } else {
            "failing"
        };
        let color = if self.failed_tests == 0 {
            "brightgreen"
        } else {
            "red"
        };
        format!(
            "[![SEP-41 Conformance](https://img.shields.io/badge/SEP--41-{}-{})](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0041.md)",
            status, color
        )
    }
}
