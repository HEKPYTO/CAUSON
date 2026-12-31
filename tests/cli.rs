use causon::{Cli, Command, Config, Estimator, OutputFormat};
use clap::Parser;

fn parse_config(args: &[&str]) -> Config {
    let cli = Cli::try_parse_from(args).expect("valid cli");
    match cli.command {
        Command::Analyze(args) => args.into_config().expect("valid config"),
    }
}

fn run(args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_causon"))
        .args(args)
        .output()
        .expect("run causon")
}

fn assert_version_output(args: &[&str]) {
    let version = run(args);
    assert_eq!(version.status.code(), Some(0));
    let stdout = String::from_utf8(version.stdout).expect("utf8 version");
    assert!(stdout.contains(env!("CARGO_PKG_VERSION")), "{stdout}");
}

fn assert_usage_exit(args: &[&str]) {
    let output = run(args);
    assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.trim().is_empty(), "args: {args:?}");
    assert!(!stderr.contains("panicked"), "args: {args:?}: {stderr}");
}

fn assert_analyze_usage(extra: &[&str]) {
    let mut args = vec!["analyze", "input.csv", "--source", "X", "--target", "Y"];
    args.extend_from_slice(extra);
    assert_usage_exit(&args);
}

fn assert_analyze_usage_contains(extra: &[&str], needle: &str) {
    let mut args = vec!["analyze", "input.csv", "--source", "X", "--target", "Y"];
    args.extend_from_slice(extra);
    let output = run(&args);
    assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(needle), "args: {args:?}: {stderr}");
    assert!(!stderr.contains("panicked"), "args: {args:?}: {stderr}");
}

#[test]
fn analyze_help_lists_options_enums_defaults_and_disclaimer() {
    let output = run(&["analyze", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("utf8 help");
    for expected in [
        "--source",
        "--target",
        "--window",
        "--hop",
        "--estimator",
        "discrete",
        "ordinal",
        "kernel",
        "ksg",
        "--lags",
        "1,1",
        "--surrogates",
        "199",
        "--alpha",
        "0.05",
        "--seed",
        "[default: 0]",
        "--format",
        "jsonl",
        "table",
        "Input data file",
        "Source column name",
        "Target column name",
        "Rolling window length in samples",
        "Step size between windows; defaults to the window length",
        "Estimator to use",
        "Two comma-separated positive lag values",
        "Number of surrogate series",
        "Significance threshold between 0 and 1",
        "Random seed",
        "Output format",
        "default: discrete",
        "default: 1,1",
        "default: 199",
        "default: 0.05",
        "default: jsonl",
        "directed information",
        "not proof of causation",
    ] {
        assert!(
            stdout.contains(expected),
            "help missing {expected}:\n{stdout}"
        );
    }
}

#[test]
fn top_level_help_and_version_exit_zero() {
    let help = run(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    let stdout = String::from_utf8(help.stdout).expect("utf8 help");
    assert!(stdout.contains("analyze"));
    assert!(stdout.contains("Analyze directed information between source and target columns"));

    assert_version_output(&["--version"]);
}

#[test]
fn analyze_version_exits_zero() {
    assert_version_output(&["analyze", "--version"]);
}

#[test]
fn cli_defaults_map_to_config_defaults() {
    let config = parse_config(&[
        "causon",
        "analyze",
        "input.csv",
        "--source",
        "X",
        "--target",
        "Y",
    ]);
    assert_eq!(config.source, "X");
    assert_eq!(config.target, "Y");
    assert_eq!(config.window, None);
    assert_eq!(config.hop, None);
    assert_eq!(config.estimator, Estimator::Discrete);
    assert_eq!(config.lags, [1, 1]);
    assert_eq!(config.surrogates, 199);
    assert_eq!(config.alpha, 0.05);
    assert_eq!(config.seed, 0);
    assert_eq!(config.format, OutputFormat::Jsonl);
}

#[test]
fn window_only_defaults_hop_to_window() {
    let config = parse_config(&[
        "causon",
        "analyze",
        "input.csv",
        "--source",
        "X",
        "--target",
        "Y",
        "--window",
        "500",
    ]);
    assert_eq!(config.window, Some(500));
    assert_eq!(config.hop, Some(500));
}

#[test]
fn cli_overrides_map_to_config() {
    let config = parse_config(&[
        "causon",
        "analyze",
        "data.csv",
        "--source",
        "A",
        "--target",
        "B",
        "--window",
        "500",
        "--hop",
        "250",
        "--estimator",
        "ksg",
        "--lags",
        "3,2",
        "--surrogates",
        "99",
        "--alpha",
        "0.1",
        "--seed",
        "42",
        "--format",
        "table",
    ]);
    assert_eq!(config.source, "A");
    assert_eq!(config.target, "B");
    assert_eq!(config.window, Some(500));
    assert_eq!(config.hop, Some(250));
    assert_eq!(config.estimator, Estimator::Ksg);
    assert_eq!(config.lags, [3, 2]);
    assert_eq!(config.surrogates, 99);
    assert_eq!(config.alpha, 0.1);
    assert_eq!(config.seed, 42);
    assert_eq!(config.format, OutputFormat::Table);
}

fn parse_with_value(flag: &str, value: &str) -> Config {
    parse_config(&[
        "causon",
        "analyze",
        "input.csv",
        "--source",
        "X",
        "--target",
        "Y",
        flag,
        value,
    ])
}

#[test]
fn all_estimator_values_parse() {
    assert_eq!(
        parse_with_value("--estimator", "discrete").estimator,
        Estimator::Discrete
    );
    assert_eq!(
        parse_with_value("--estimator", "ordinal").estimator,
        Estimator::Ordinal
    );
    assert_eq!(
        parse_with_value("--estimator", "kernel").estimator,
        Estimator::Kernel
    );
    assert_eq!(
        parse_with_value("--estimator", "ksg").estimator,
        Estimator::Ksg
    );
}

#[test]
fn all_format_values_parse() {
    assert_eq!(
        parse_with_value("--format", "jsonl").format,
        OutputFormat::Jsonl
    );
    assert_eq!(
        parse_with_value("--format", "table").format,
        OutputFormat::Table
    );
}

#[test]
fn invalid_alpha_exits_two() {
    assert_analyze_usage(&["--alpha", "NaN"]);
    assert_analyze_usage(&["--alpha", "inf"]);
    assert_analyze_usage(&["--alpha", "-inf"]);
    assert_analyze_usage(&["--alpha", "0"]);
    assert_analyze_usage(&["--alpha", "1"]);
    assert_analyze_usage(&["--alpha", "1.5"]);
    assert_analyze_usage_contains(&["--alpha", "-0.1"], "alpha");
    assert_analyze_usage(&["--alpha", "1.1"]);
}

#[test]
fn invalid_lags_exit_two() {
    assert_analyze_usage(&["--lags", "1"]);
    assert_analyze_usage(&["--lags", "1,2,3"]);
    assert_analyze_usage(&["--lags", "a,b"]);
    assert_analyze_usage(&["--lags", "1,x"]);
    assert_analyze_usage(&["--lags", ""]);
    assert_analyze_usage(&["--lags", "1,"]);
    assert_analyze_usage(&["--lags", ",1"]);
    assert_analyze_usage(&["--lags", "0,1"]);
    assert_analyze_usage(&["--lags", "1,0"]);
}

#[test]
fn zero_window_hop_and_surrogates_exit_two() {
    assert_analyze_usage(&["--window", "0"]);
    assert_analyze_usage(&["--window", "10", "--hop", "0"]);
    assert_analyze_usage(&["--surrogates", "0"]);
}

#[test]
fn hop_without_window_exits_two() {
    assert_analyze_usage(&["--hop", "10"]);
}

#[test]
fn empty_source_or_target_exits_two() {
    assert_usage_exit(&["analyze", "input.csv", "--source", "", "--target", "Y"]);
    assert_usage_exit(&["analyze", "input.csv", "--source", "X", "--target", ""]);
    assert_usage_exit(&["analyze", "input.csv", "--source", "   ", "--target", "Y"]);
    assert_usage_exit(&["analyze", "input.csv", "--source", "X", "--target", "   "]);
}

#[test]
fn missing_required_options_exit_two() {
    assert_usage_exit(&["analyze", "input.csv", "--target", "Y"]);
    assert_usage_exit(&["analyze", "input.csv", "--source", "X"]);
    assert_usage_exit(&[
        "analyze",
        "input.csv",
        "--source",
        "X",
        "--target",
        "Y",
        "--unknown",
    ]);
}

#[test]
fn valid_analyze_exits_one_with_data_error() {
    let output = run(&["analyze", "input.csv", "--source", "X", "--target", "Y"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("estimator pipeline"), "stderr: {stderr}");
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
    assert!(output.stdout.is_empty());
}
