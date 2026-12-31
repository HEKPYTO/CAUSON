use serde::Serialize;

use crate::config::Estimator;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct WindowBounds {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WindowResult {
    pub v: u32,
    pub window: WindowBounds,
    pub source: String,
    pub target: String,
    pub measure: String,
    pub estimator: Estimator,
    pub lags: [usize; 2],
    pub surrogates: usize,
    pub seed: u64,
    pub alpha: f64,
    pub estimate: f64,
    pub p_value: Option<f64>,
    pub q_value: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub rows: Vec<WindowResult>,
}

impl Report {
    pub fn to_jsonl(&self) -> String {
        let mut output = String::new();
        for row in &self.rows {
            let line = serde_json::to_string(row).expect("serializing window result cannot fail");
            output.push_str(&line);
            output.push('\n');
        }
        output
    }
}
