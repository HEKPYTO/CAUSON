use std::fmt::Write as _;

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
    pub p_value: f64,
    pub q_value: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub rows: Vec<WindowResult>,
}

fn estimator_label(estimator: Estimator) -> &'static str {
    match estimator {
        Estimator::Discrete => "discrete",
        Estimator::Ordinal => "ordinal",
        Estimator::Kernel => "kernel",
        Estimator::Ksg => "ksg",
    }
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

    pub fn to_table(&self) -> String {
        if self.rows.is_empty() {
            return String::new();
        }
        let mut output = String::from(
            "window_start\twindow_end\tsource\ttarget\tmeasure\testimator\tlags\tsurrogates\tseed\talpha\testimate\tp_value\tq_value\n",
        );
        for row in &self.rows {
            writeln!(
                output,
                "{}\t{}\t{}\t{}\t{}\t{}\t{},{}\t{}\t{}\t{}\t{}\t{}\t{}",
                row.window.start,
                row.window.end,
                row.source,
                row.target,
                row.measure,
                estimator_label(row.estimator),
                row.lags[0],
                row.lags[1],
                row.surrogates,
                row.seed,
                row.alpha,
                row.estimate,
                row.p_value,
                row.q_value
            )
            .expect("writing to a String cannot fail");
        }
        output
    }
}
