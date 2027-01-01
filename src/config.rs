use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::error::CausonError;

pub const MAX_SURROGATES: usize = 1_000_000;
pub const MAX_SEED: u64 = 9_007_199_254_740_991;
pub(crate) const MAX_KERNEL_LAG: usize = 8;

fn table_name_has_disallowed_character(name: &str) -> bool {
    name.chars().any(|character| {
        character.is_ascii_control() || matches!(character, '\u{0085}' | '\u{2028}' | '\u{2029}')
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Estimator {
    Discrete,
    Ordinal,
    Kernel,
    Ksg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Jsonl,
    Table,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub source: String,
    pub target: String,
    pub window: Option<usize>,
    pub hop: Option<usize>,
    pub estimator: Estimator,
    pub lags: [usize; 2],
    pub surrogates: usize,
    pub alpha: f64,
    pub seed: u64,
    pub format: OutputFormat,
}

impl Config {
    pub fn validate(&self) -> Result<(), CausonError> {
        if self
            .source
            .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
            .is_empty()
        {
            return Err(CausonError::Usage(
                "source column must not be empty".to_string(),
            ));
        }
        if self
            .target
            .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
            .is_empty()
        {
            return Err(CausonError::Usage(
                "target column must not be empty".to_string(),
            ));
        }
        if !self.alpha.is_finite() || !(0.0 < self.alpha && self.alpha < 1.0) {
            return Err(CausonError::Usage(
                "alpha must be finite and between 0 and 1".to_string(),
            ));
        }
        if self.seed > MAX_SEED {
            return Err(CausonError::Usage(format!(
                "seed must not exceed {MAX_SEED}"
            )));
        }
        if self.window == Some(0) {
            return Err(CausonError::Usage(
                "window must be greater than zero".to_string(),
            ));
        }
        if self.hop == Some(0) {
            return Err(CausonError::Usage(
                "hop must be greater than zero".to_string(),
            ));
        }
        if self.hop.is_some() && self.window.is_none() {
            return Err(CausonError::Usage(
                "hop requires window to be set".to_string(),
            ));
        }
        if self.lags[0] == 0 || self.lags[1] == 0 {
            return Err(CausonError::Usage(
                "lags must be positive integers".to_string(),
            ));
        }
        if self.estimator == Estimator::Kernel
            && (self.lags[0] > MAX_KERNEL_LAG || self.lags[1] > MAX_KERNEL_LAG)
        {
            return Err(CausonError::Usage(
                "kernel lags must be between 1 and 8".to_string(),
            ));
        }
        if self.estimator == Estimator::Ksg && self.lags != [1, 1] {
            return Err(CausonError::Usage(
                "ksg lags are fixed at 1,1 in infomeasure 0.7.0".to_string(),
            ));
        }
        if self.format == OutputFormat::Table {
            if table_name_has_disallowed_character(&self.source) {
                return Err(CausonError::Usage(
                    "source column must not contain control characters or line separators in table format"
                        .to_string(),
                ));
            }
            if table_name_has_disallowed_character(&self.target) {
                return Err(CausonError::Usage(
                    "target column must not contain control characters or line separators in table format"
                        .to_string(),
                ));
            }
        }
        if self.surrogates == 0 {
            return Err(CausonError::Usage(
                "surrogates must be greater than zero".to_string(),
            ));
        }
        if self.surrogates > MAX_SURROGATES {
            return Err(CausonError::Usage(
                "surrogates must not exceed 1000000".to_string(),
            ));
        }
        Ok(())
    }
}
