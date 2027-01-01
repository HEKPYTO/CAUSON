use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, Parser, Subcommand};

use crate::WindowBounds;
use crate::config::{Config, Estimator, OutputFormat};
use crate::error::CausonError;
use crate::input::read_table;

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
    long_about = "Analyze directed information between source and target columns.\n\nEstimators: discrete (discrete MLE with circular-shift surrogates), ordinal (order 3, step 1, stable, with IAAFT surrogates), kernel (box kernel, bandwidth 1.0, with IAAFT surrogates), and ksg (k=3, noise 0.0, lags fixed at 1,1, with IAAFT surrogates).\n\nRolling windows use --window with optional --hop; hop defaults to the window length and incomplete trailing windows are dropped.\n\nOutputs: jsonl (schema v1) and table (tab-separated text with header). --verbose prints per-window timing to stderr only.\n\nq-values use Benjamini-Hochberg FDR across rows.\n\nResults report directed information, not proof of causation."
)]
pub struct AnalyzeArgs {
    #[arg(value_name = "INPUT", help = "Input data file")]
    pub input: PathBuf,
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
        help = "Two comma-separated positive lag values (ksg fixed at 1,1)"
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
        help = "Alpha recorded only; does not filter or flag rows"
    )]
    pub alpha: f64,
    #[arg(
        long,
        value_name = "N",
        default_value_t = 0,
        help = "Random seed (maximum 9007199254740991)"
    )]
    pub seed: u64,
    #[arg(long, value_enum, default_value = "jsonl", help = "Output format")]
    pub format: OutputFormat,
    #[arg(long, help = "Print per-window timing to stderr")]
    pub verbose: bool,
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
            hop: self.hop,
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

fn write_report(report: &crate::Report, format: OutputFormat) -> Result<(), CausonError> {
    let stdout = std::io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    match format {
        OutputFormat::Jsonl => report.write_jsonl(&mut writer)?,
        OutputFormat::Table => report.write_table(&mut writer)?,
    }
    writer.flush()?;
    Ok(())
}

fn write_timings(timings: &[(WindowBounds, Duration)]) -> Result<(), CausonError> {
    let mut stderr = std::io::stderr().lock();
    for (bounds, duration) in timings {
        writeln!(
            stderr,
            "window {}..{}: {:.6}s",
            bounds.start,
            bounds.end,
            duration.as_secs_f64()
        )
        .map_err(CausonError::Io)?;
    }
    stderr.flush().map_err(CausonError::Io)?;
    Ok(())
}

impl Cli {
    pub fn run(self) -> Result<(), CausonError> {
        match self.command {
            Command::Analyze(args) => {
                let verbose = args.verbose;
                let input = args.input.clone();
                let config = args.into_config()?;
                let kind = crate::required_column_kind(config.estimator);
                let columns = [
                    (config.source.as_str(), kind),
                    (config.target.as_str(), kind),
                ];
                let table = read_table(&input, &columns)?;
                let report = if verbose {
                    let (report, timings) = crate::analyze_timed(&table, &config)?;
                    write_timings(&timings)?;
                    report
                } else {
                    crate::analyze(&table, &config)?
                };
                write_report(&report, config.format)
            }
        }
    }
}
