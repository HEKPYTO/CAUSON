use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::error::CausonError;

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
        if self.source.trim().is_empty() {
            return Err(CausonError::Usage(
                "source column must not be empty".to_string(),
            ));
        }
        if self.target.trim().is_empty() {
            return Err(CausonError::Usage(
                "target column must not be empty".to_string(),
            ));
        }
        if !self.alpha.is_finite() || !(0.0 < self.alpha && self.alpha < 1.0) {
            return Err(CausonError::Usage(
                "alpha must be finite and between 0 and 1".to_string(),
            ));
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
        if self.surrogates == 0 {
            return Err(CausonError::Usage(
                "surrogates must be greater than zero".to_string(),
            ));
        }
        Ok(())
    }
}
