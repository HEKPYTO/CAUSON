pub mod cli;
pub mod config;
pub mod error;
mod estimate;
pub mod input;
pub mod report;
pub mod stats;
pub mod surrogate;
pub mod window;

pub use cli::{AnalyzeArgs, Cli, Command};
pub use config::{Config, Estimator, MAX_SURROGATES, OutputFormat};
pub use error::CausonError;
pub use input::{Column, ColumnKind, Table, read_table};
pub use report::{Report, SCHEMA_VERSION, WindowBounds, WindowResult};

use std::time::{Duration, Instant};

use window::WindowIter;

#[derive(Clone, Copy)]
enum Series<'a> {
    Discrete(&'a [i32]),
    Continuous(&'a [f64]),
}

impl<'a> Series<'a> {
    fn len(self) -> usize {
        match self {
            Self::Discrete(values) => values.len(),
            Self::Continuous(values) => values.len(),
        }
    }

    fn slice(self, start: usize, end: usize) -> Self {
        match self {
            Self::Discrete(values) => Self::Discrete(&values[start..end]),
            Self::Continuous(values) => Self::Continuous(&values[start..end]),
        }
    }
}

pub(crate) fn required_column_kind(estimator: Estimator) -> ColumnKind {
    match estimator {
        Estimator::Discrete => ColumnKind::Discrete,
        Estimator::Ordinal | Estimator::Kernel | Estimator::Ksg => ColumnKind::Continuous,
    }
}

fn resolve_column<'a>(
    input: &'a Table,
    name: &str,
    role: &str,
    kind: ColumnKind,
) -> Result<Series<'a>, CausonError> {
    let column = input
        .get(name)
        .ok_or_else(|| CausonError::Data(format!("missing {role} column '{name}'")))?;
    match (column, kind) {
        (Column::Discrete(values), ColumnKind::Discrete) => Ok(Series::Discrete(values)),
        (Column::Continuous(values), ColumnKind::Continuous) => Ok(Series::Continuous(values)),
        (Column::Discrete(_), ColumnKind::Continuous) => Err(CausonError::Data(format!(
            "{role} column '{name}' must be continuous"
        ))),
        (Column::Continuous(_), ColumnKind::Discrete) => Err(CausonError::Data(format!(
            "{role} column '{name}' must be discrete"
        ))),
    }
}

fn estimate_series(
    source: Series<'_>,
    target: Series<'_>,
    estimator: Estimator,
    lags: [usize; 2],
) -> Result<f64, CausonError> {
    match (source, target) {
        (Series::Discrete(source), Series::Discrete(target)) => match estimator {
            Estimator::Discrete => estimate::discrete_transfer_entropy(source, target, lags),
            Estimator::Ordinal | Estimator::Kernel | Estimator::Ksg => Err(CausonError::Data(
                "continuous estimator requires continuous columns".to_string(),
            )),
        },
        (Series::Continuous(source), Series::Continuous(target)) => {
            estimate::continuous_transfer_entropy(source, target, estimator, lags)
        }
        _ => Err(CausonError::Data(
            "source and target column kinds must match".to_string(),
        )),
    }
}

fn count_exceedances(
    source: Series<'_>,
    target: Series<'_>,
    estimator: Estimator,
    config: &Config,
    base_seed: u64,
    observed: f64,
) -> Result<usize, CausonError> {
    match source {
        Series::Discrete(values) => {
            let mut shifts =
                surrogate::circular_shift_offsets(values.len(), config.surrogates, base_seed)?;
            shifts.try_fold(0usize, |count, shift| {
                let shifted = surrogate::circular_shift(values, shift);
                let estimate =
                    estimate_series(Series::Discrete(&shifted), target, estimator, config.lags)?;
                Ok(count + usize::from(estimate >= observed))
            })
        }
        Series::Continuous(values) => (0..config.surrogates).try_fold(0usize, |count, index| {
            let surrogate_seed = surrogate::mix_seed(base_seed, index as u64);
            let shuffled = surrogate::iaaft_surrogate(values, surrogate_seed)?;
            let estimate = estimate_series(
                Series::Continuous(&shuffled),
                target,
                estimator,
                config.lags,
            )?;
            Ok(count + usize::from(estimate >= observed))
        }),
    }
}

fn run_analysis(
    input: &Table,
    config: &Config,
    timed: bool,
) -> Result<(Report, Vec<(WindowBounds, Duration)>), CausonError> {
    config.validate()?;
    let kind = required_column_kind(config.estimator);
    let source = resolve_column(input, &config.source, "source", kind)?;
    let target = resolve_column(input, &config.target, "target", kind)?;
    if source.len() == 0 || target.len() == 0 {
        return Err(CausonError::Data(format!(
            "source column '{}' and target column '{}' must not be empty",
            config.source, config.target
        )));
    }
    if source.len() != target.len() {
        return Err(CausonError::Data(format!(
            "source column '{}' length {} does not match target column '{}' length {}",
            config.source,
            source.len(),
            config.target,
            target.len()
        )));
    }
    let bounds: Vec<WindowBounds> =
        WindowIter::new(source.len(), config.window, config.hop)?.collect();
    if bounds.is_empty() {
        return Err(CausonError::Data(format!(
            "no complete window fits series length {}",
            source.len()
        )));
    }
    let mut rows = Vec::with_capacity(bounds.len());
    let mut timings = Vec::new();
    for (window_index, window) in bounds.iter().copied().enumerate() {
        let started = timed.then(Instant::now);
        let source_window = source.slice(window.start, window.end);
        let target_window = target.slice(window.start, window.end);
        let observed =
            estimate_series(source_window, target_window, config.estimator, config.lags)?;
        let base_seed = config
            .seed
            .wrapping_add((window_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let exceedances = count_exceedances(
            source_window,
            target_window,
            config.estimator,
            config,
            base_seed,
            observed,
        )?;
        let p_value = stats::empirical_p_value(exceedances, config.surrogates)?;
        if let Some(start) = started {
            timings.push((window, start.elapsed()));
        }
        rows.push(WindowResult {
            v: SCHEMA_VERSION,
            window,
            source: config.source.clone(),
            target: config.target.clone(),
            measure: "transfer_entropy".to_string(),
            estimator: config.estimator,
            lags: config.lags,
            surrogates: config.surrogates,
            seed: config.seed,
            alpha: config.alpha,
            estimate: observed,
            p_value,
            q_value: 0.0,
        });
    }
    let p_values: Vec<f64> = rows.iter().map(|row| row.p_value).collect();
    let q_values = stats::benjamini_hochberg(&p_values)?;
    for (row, q_value) in rows.iter_mut().zip(q_values) {
        row.q_value = q_value;
    }
    Ok((Report { rows }, timings))
}

pub fn analyze(input: &Table, config: &Config) -> Result<Report, CausonError> {
    run_analysis(input, config, false).map(|(report, _)| report)
}

pub(crate) fn analyze_timed(
    input: &Table,
    config: &Config,
) -> Result<(Report, Vec<(WindowBounds, Duration)>), CausonError> {
    run_analysis(input, config, true)
}
