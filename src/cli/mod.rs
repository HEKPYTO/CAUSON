use clap::{Args, Parser, Subcommand};

use crate::config::{Config, Estimator, OutputFormat};
use crate::error::CausonError;

#[derive(Debug, Parser)]
#[command(
    name = "causon",
    version,
    propagate_version = true,
    about = "Directed information analysis for multi-column series"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(about = "Analyze directed information between source and target columns")]
    Analyze(AnalyzeArgs),
}

#[derive(Debug, Clone, Args)]
#[command(
    about = "Analyze directed information between source and target columns",
    long_about = "Analyze directed information between source and target columns.\n\nResults report directed information, not proof of causation."
)]
pub struct AnalyzeArgs {
    #[arg(value_name = "INPUT", help = "Input data file")]
    pub input: String,
    #[arg(long, value_name = "COL", help = "Source column name")]
    pub source: String,
    #[arg(long, value_name = "COL", help = "Target column name")]
    pub target: String,
    #[arg(long, value_name = "N", help = "Rolling window length in samples")]
    pub window: Option<usize>,
    #[arg(
        long,
        value_name = "N",
        help = "Step size between windows; defaults to the window length"
    )]
    pub hop: Option<usize>,
    #[arg(
        long,
        value_enum,
        default_value = "discrete",
        help = "Estimator to use"
    )]
    pub estimator: Estimator,
    #[arg(
        long,
        value_name = "L,K",
        default_value = "1,1",
        help = "Two comma-separated positive lag values"
    )]
    pub lags: String,
    #[arg(
        long,
        value_name = "N",
        default_value_t = 199,
        help = "Number of surrogate series"
    )]
    pub surrogates: usize,
    #[arg(
        long,
        value_name = "F",
        default_value_t = 0.05,
        allow_negative_numbers = true,
        help = "Significance threshold between 0 and 1"
    )]
    pub alpha: f64,
    #[arg(long, value_name = "N", default_value_t = 0, help = "Random seed")]
    pub seed: u64,
    #[arg(long, value_enum, default_value = "jsonl", help = "Output format")]
    pub format: OutputFormat,
}

fn invalid_lags(raw: &str) -> CausonError {
    CausonError::Usage(format!(
        "invalid lags '{raw}': expected exactly two positive integers"
    ))
}

fn parse_lags(raw: &str) -> Result<[usize; 2], CausonError> {
    let values = raw
        .split(',')
        .map(|part| part.parse::<usize>())
        .collect::<Result<Vec<usize>, _>>()
        .map_err(|_| invalid_lags(raw))?;
    let [first, second] = values.as_slice() else {
        return Err(invalid_lags(raw));
    };
    Ok([*first, *second])
}

impl AnalyzeArgs {
    pub fn into_config(self) -> Result<Config, CausonError> {
        let config = Config {
            source: self.source,
            target: self.target,
            window: self.window,
            hop: self.hop.or(self.window),
            estimator: self.estimator,
            lags: parse_lags(&self.lags)?,
            surrogates: self.surrogates,
            alpha: self.alpha,
            seed: self.seed,
            format: self.format,
        };
        config.validate()?;
        Ok(config)
    }
}

impl Cli {
    pub fn run(self) -> Result<(), CausonError> {
        match self.command {
            Command::Analyze(args) => {
                let _config = args.into_config()?;
                Err(CausonError::Data(
                    "analysis failed: estimator pipeline is not available".to_string(),
                ))
            }
        }
    }
}
