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

#[cfg(test)]
mod tests {
    use super::TokenScorecard;

    #[test]
    fn zero_total_rate_is_zero_and_csv_is_zero_percent() {
        let scorecard = TokenScorecard::new("EMPTY", 0, 0, 0);
        assert_eq!(scorecard.conformance_rate_pct, 0.0);
        assert!(scorecard.to_csv().ends_with("EMPTY,0,0,0,0.00\n"));
    }

    #[test]
    fn fractional_failure_rate_is_formatted_and_badge_is_failing() {
        let scorecard = TokenScorecard::new("PARTIAL", 3, 1, 2);
        assert_eq!(format!("{:.2}", scorecard.conformance_rate_pct), "33.33");
        assert!(scorecard.to_csv().contains("PARTIAL,3,1,2,33.33"));
        let badge = scorecard.to_badge_markdown();
        assert!(badge.contains("SEP--41-failing-red"));
    }

    #[test]
    fn perfect_rate_is_formatted_and_badge_is_passing() {
        let scorecard = TokenScorecard::new("FULL", 3, 3, 0);
        assert_eq!(format!("{:.2}", scorecard.conformance_rate_pct), "100.00");
        assert!(scorecard.to_csv().contains("FULL,3,3,0,100.00"));
        let badge = scorecard.to_badge_markdown();
        assert!(badge.contains("SEP--41-passing-brightgreen"));
    }
}
