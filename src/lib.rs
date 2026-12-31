pub mod cli;
pub mod config;
pub mod error;
mod estimate;
pub mod input;
pub mod report;
pub mod stats;
pub mod surrogate;

pub use cli::{AnalyzeArgs, Cli, Command};
pub use config::{Config, Estimator, OutputFormat};
pub use error::CausonError;
pub use input::{Column, ColumnKind, Table, read_table};
pub use report::{Report, SCHEMA_VERSION, WindowBounds, WindowResult};

fn estimator_name(estimator: Estimator) -> &'static str {
    match estimator {
        Estimator::Discrete => "discrete",
        Estimator::Ordinal => "ordinal",
        Estimator::Kernel => "kernel",
        Estimator::Ksg => "ksg",
    }
}

pub(crate) fn validate_supported(config: &Config) -> Result<(), CausonError> {
    if config.estimator != Estimator::Discrete {
        return Err(CausonError::Usage(format!(
            "unsupported estimator '{}': only discrete is supported",
            estimator_name(config.estimator)
        )));
    }
    if config.format == OutputFormat::Table {
        return Err(CausonError::Usage(
            "unsupported format 'table': only jsonl is supported".to_string(),
        ));
    }
    if config.window.is_some() {
        return Err(CausonError::Usage(
            "rolling window analysis is not supported; omit window and hop".to_string(),
        ));
    }
    Ok(())
}

pub fn analyze(input: &Table, config: &Config) -> Result<Report, CausonError> {
    config.validate()?;
    validate_supported(config)?;
    let source_column = input
        .get(&config.source)
        .ok_or_else(|| CausonError::Data(format!("missing source column '{}'", config.source)))?;
    let target_column = input
        .get(&config.target)
        .ok_or_else(|| CausonError::Data(format!("missing target column '{}'", config.target)))?;
    let source_values = match source_column {
        Column::Discrete(values) => values,
        Column::Continuous(_) => {
            return Err(CausonError::Data(format!(
                "source column '{}' must be discrete",
                config.source
            )));
        }
    };
    let target_values = match target_column {
        Column::Discrete(values) => values,
        Column::Continuous(_) => {
            return Err(CausonError::Data(format!(
                "target column '{}' must be discrete",
                config.target
            )));
        }
    };
    if source_values.is_empty() || target_values.is_empty() {
        return Err(CausonError::Data(format!(
            "source column '{}' and target column '{}' must not be empty",
            config.source, config.target
        )));
    }
    if source_values.len() != target_values.len() {
        return Err(CausonError::Data(format!(
            "source column '{}' length {} does not match target column '{}' length {}",
            config.source,
            source_values.len(),
            config.target,
            target_values.len()
        )));
    }
    let estimate =
        crate::estimate::discrete_transfer_entropy(source_values, target_values, config.lags)?;
    let shift_indices = crate::surrogate::circular_shift_indices(
        source_values.len(),
        config.surrogates,
        config.seed,
    )?;
    let exceedances = shift_indices.into_iter().try_fold(0usize, |count, shift| {
        let shifted_source = crate::surrogate::circular_shift(source_values, shift);
        let surrogate_estimate = crate::estimate::discrete_transfer_entropy(
            &shifted_source,
            target_values,
            config.lags,
        )?;
        Ok::<usize, CausonError>(count + usize::from(surrogate_estimate >= estimate))
    })?;
    let p_value = crate::stats::empirical_p_value(exceedances, config.surrogates)?;
    let q_value = crate::stats::benjamini_hochberg(&[p_value])?[0];
    let rows = vec![WindowResult {
        v: SCHEMA_VERSION,
        window: WindowBounds {
            start: 0,
            end: source_values.len(),
        },
        source: config.source.clone(),
        target: config.target.clone(),
        measure: "transfer_entropy".to_string(),
        estimator: config.estimator,
        lags: config.lags,
        surrogates: config.surrogates,
        seed: config.seed,
        alpha: config.alpha,
        estimate,
        p_value,
        q_value,
    }];
    Ok(Report { rows })
}
