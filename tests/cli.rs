mod common;

use std::path::Path;

use causon::{Cli, Command, Config, Estimator, MAX_SURROGATES, OutputFormat};
use clap::Parser;
use common::TempFile;

fn parse_config(args: &[&str]) -> Config {
    let cli = Cli::try_parse_from(args).expect("valid cli");
    match cli.command {
        Command::Analyze(args) => args.into_config().expect("valid config"),
    }
}

fn assert_version_output(args: &[&str]) {
    let version = common::run(args);
    assert_eq!(version.status.code(), Some(0));
    let stdout = String::from_utf8(version.stdout).expect("utf8 version");
    assert!(stdout.contains(env!("CARGO_PKG_VERSION")), "{stdout}");
}

fn assert_usage_exit(args: &[&str]) {
    let output = common::run(args);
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
    let output = common::run(&args);
    assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(needle), "args: {args:?}: {stderr}");
    assert!(!stderr.contains("panicked"), "args: {args:?}: {stderr}");
}

#[test]
fn analyze_help_lists_options_enums_defaults_and_disclaimer() {
    let output = common::run(&["analyze", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("utf8 help");
    let expected = [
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
        "--verbose",
        "Print per-window timing to stderr",
        "Input data file",
        "Source column name",
        "Target column name",
        "Rolling window length in samples",
        "Step size between windows; defaults to the window length",
        "Estimator to use",
        "Two comma-separated positive lag values",
        "Number of surrogate series",
        "Alpha recorded only; does not filter or flag rows",
        "Random seed (maximum 9007199254740991)",
        "Two comma-separated positive lag values (ksg fixed at 1,1)",
        "Output format",
        "default: discrete",
        "default: 1,1",
        "default: 199",
        "default: 0.05",
        "default: jsonl",
        "IAAFT",
        "circular-shift",
        "Benjamini-Hochberg",
        "FDR",
        "directed information",
        "not proof of causation",
        "trailing",
    ];
    let missing: Vec<&str> = expected
        .iter()
        .copied()
        .filter(|needle| !stdout.contains(needle))
        .collect();
    assert!(missing.is_empty(), "help missing {missing:?}:\n{stdout}");
}

#[test]
fn top_level_help_and_version_exit_zero() {
    let help = common::run(&["--help"]);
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
fn window_only_leaves_hop_for_window_iter() {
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
    assert_eq!(config.hop, None);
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
        "kernel",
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
    assert_eq!(config.estimator, Estimator::Kernel);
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
fn surrogate_limit_boundary_parses_and_rejects_above_max() {
    let max = MAX_SURROGATES.to_string();
    let above = (MAX_SURROGATES + 1).to_string();
    let config = parse_with_value("--surrogates", &max);
    assert_eq!(config.surrogates, MAX_SURROGATES);
    assert_analyze_usage(&["--surrogates", &above]);
}

#[test]
fn kernel_lags_accept_supported_range_and_reject_outside() {
    for (lags, expected) in [("1,1", [1, 1]), ("8,8", [8, 8]), ("3,1", [3, 1])] {
        let config = parse_config(&[
            "causon",
            "analyze",
            "input.csv",
            "--source",
            "X",
            "--target",
            "Y",
            "--estimator",
            "kernel",
            "--lags",
            lags,
        ]);
        assert_eq!(config.lags, expected);
    }
    assert_analyze_usage_contains(&["--estimator", "kernel", "--lags", "9,1"], "lags");
    assert_analyze_usage_contains(&["--estimator", "kernel", "--lags", "1,9"], "lags");
    assert_analyze_usage_contains(&["--estimator", "kernel", "--lags", "0,1"], "lags");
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
    assert_usage_exit(&[
        "analyze",
        "input.csv",
        "--source",
        "\u{feff}",
        "--target",
        "Y",
    ]);
    assert_usage_exit(&[
        "analyze",
        "input.csv",
        "--source",
        "X",
        "--target",
        "\u{feff} ",
    ]);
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

fn run_analyze(path: &Path, extra: &[&str]) -> std::process::Output {
    let path = path.to_string_lossy();
    let mut args = vec!["analyze", path.as_ref(), "--source", "X", "--target", "Y"];
    args.extend_from_slice(extra);
    common::run(&args)
}

fn assert_error_exit(path: &Path, extra: &[&str], code: i32, needle: &str) {
    let output = run_analyze(path, extra);
    assert_eq!(output.status.code(), Some(code), "path: {}", path.display());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.trim().is_empty(), "path: {}", path.display());
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
    assert!(stderr.contains(needle), "stderr: {stderr}");
    assert!(output.stdout.is_empty(), "path: {}", path.display());
}

fn assert_usage_before_open(path: &Path, extra: &[&str]) {
    assert_error_exit(path, extra, 2, "usage error");
}

fn assert_success_snapshot(path: &Path) {
    let output = run_analyze(path, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let expected = "{\"v\":1,\"window\":{\"start\":0,\"end\":6},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":199,\"seed\":0,\"alpha\":0.05,\"estimate\":0.0,\"p_value\":1.0,\"q_value\":1.0}\n";
    assert_eq!(
        String::from_utf8(output.stdout).expect("utf8 stdout"),
        expected
    );
}

#[test]
fn csv_success_emits_schema_snapshot() {
    let file = TempFile::new("success.csv", "X,Y\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n");
    assert_success_snapshot(file.path());
}

#[test]
fn jsonl_success_emits_schema_snapshot() {
    let file = TempFile::new(
        "success.jsonl",
        "{\"X\":0,\"Y\":1}\n{\"X\":0,\"Y\":1}\n{\"X\":0,\"Y\":1}\n{\"X\":0,\"Y\":1}\n{\"X\":0,\"Y\":1}\n{\"X\":0,\"Y\":1}\n",
    );
    assert_success_snapshot(file.path());
}

#[test]
fn invalid_config_exits_two_before_opening_missing_or_malformed_input() {
    let missing =
        std::env::temp_dir().join(format!("causon-cli-{}-missing.csv", std::process::id()));
    let malformed = TempFile::new("malformed-config.jsonl", "{not json\n");
    assert_usage_before_open(&missing, &["--alpha", "1.5"]);
    assert_usage_before_open(malformed.path(), &["--window", "0"]);
    assert_usage_before_open(&missing, &["--hop", "10"]);
    assert_usage_before_open(malformed.path(), &["--surrogates", "0"]);
    let above = (MAX_SURROGATES + 1).to_string();
    assert_usage_before_open(&missing, &["--lags", "0,1"]);
    assert_usage_before_open(&missing, &["--surrogates", &above]);
    assert_usage_before_open(&missing, &["--estimator", "kernel", "--lags", "9,1"]);
}

#[test]
fn table_format_rejects_control_characters_before_opening_input() {
    let missing = std::env::temp_dir().join(format!(
        "causon-cli-{}-control-table.csv",
        std::process::id()
    ));
    let path = missing.to_string_lossy();
    for (source, target) in [("X\tZ", "Y"), ("X", "Y\tZ"), ("X\nZ", "Y"), ("X", "Y\rZ")] {
        let output = common::run(&[
            "analyze",
            path.as_ref(),
            "--source",
            source,
            "--target",
            target,
            "--format",
            "table",
        ]);
        assert_eq!(output.status.code(), Some(2));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("usage error"), "{stderr}");
        assert!(stderr.contains("table"), "{stderr}");
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn jsonl_format_accepts_control_characters_in_column_names() {
    let rows = "{\"X\\tZ\":0,\"Y\\nW\":1}\n".repeat(6);
    let file = TempFile::new("control-names.jsonl", &rows);
    let path = file.path().to_string_lossy();
    let output = common::run(&[
        "analyze",
        path.as_ref(),
        "--source",
        "X\tZ",
        "--target",
        "Y\nW",
        "--format",
        "jsonl",
        "--surrogates",
        "1",
    ]);
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.is_empty(), "{stderr}");
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let row: serde_json::Value = serde_json::from_str(stdout.trim()).expect("json row");
    assert_eq!(row["source"], "X\tZ");
    assert_eq!(row["target"], "Y\nW");
    assert!(stdout.contains("\\t"));
    assert!(stdout.contains("\\n"));
}

#[test]
fn malformed_inputs_exit_one_without_panic() {
    let wrong_fields = TempFile::new("wrong-fields.csv", "X,Y\n1\n");
    assert_error_exit(wrong_fields.path(), &[], 1, "data error");

    let malformed_json = TempFile::new("malformed.jsonl", "{\"X\":1,\"Y\":2}\n{\"X\":\n");
    assert_error_exit(malformed_json.path(), &[], 1, "data error");

    let bad_number = TempFile::new("bad-number.csv", "X,Y\n1.5,2\n2,3\n");
    assert_error_exit(bad_number.path(), &[], 1, "data error");

    let short = TempFile::new("short.csv", "X,Y\n1,2\n");
    assert_error_exit(short.path(), &[], 1, "data error");

    let missing = std::env::temp_dir().join(format!(
        "causon-cli-{}-does-not-exist.csv",
        std::process::id()
    ));
    assert_error_exit(&missing, &[], 1, "io error");
}

#[test]
fn discrete_rejects_continuous_values_as_data_error() {
    let file = TempFile::new(
        "continuous-values.jsonl",
        "{\"X\":1.5,\"Y\":2.0}\n{\"X\":2.5,\"Y\":3.0}\n",
    );
    assert_error_exit(file.path(), &[], 1, "data error");
}

#[test]
fn rolling_window_jsonl_snapshot_matches_bounds() {
    let file = TempFile::new(
        "rolling.csv",
        "X,Y\n0,1\n1,2\n2,3\n3,0\n0,0\n1,0\n2,0\n3,0\n0,0\n1,3\n2,2\n3,1\n",
    );
    let output = run_analyze(
        file.path(),
        &[
            "--window",
            "4",
            "--hop",
            "4",
            "--surrogates",
            "19",
            "--seed",
            "7",
        ],
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let expected = "\
{\"v\":1,\"window\":{\"start\":0,\"end\":4},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":19,\"seed\":7,\"alpha\":0.05,\"estimate\":0.0,\"p_value\":1.0,\"q_value\":1.0}\n\
{\"v\":1,\"window\":{\"start\":4,\"end\":8},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":19,\"seed\":7,\"alpha\":0.05,\"estimate\":0.0,\"p_value\":1.0,\"q_value\":1.0}\n\
{\"v\":1,\"window\":{\"start\":8,\"end\":12},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":19,\"seed\":7,\"alpha\":0.05,\"estimate\":0.0,\"p_value\":1.0,\"q_value\":1.0}\n";
    assert_eq!(stdout, expected);
}

#[test]
fn table_format_emits_exact_header_and_rows() {
    let file = TempFile::new(
        "table.csv",
        "X,Y\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n",
    );
    let output = run_analyze(
        file.path(),
        &[
            "--window", "4", "--hop", "4", "--seed", "7", "--format", "table",
        ],
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let expected = format!(
        "{}\
0\t4\tX\tY\ttransfer_entropy\tdiscrete\t1,1\t199\t7\t0.05\t0\t1\t1\n\
4\t8\tX\tY\ttransfer_entropy\tdiscrete\t1,1\t199\t7\t0.05\t0\t1\t1\n\
8\t12\tX\tY\ttransfer_entropy\tdiscrete\t1,1\t199\t7\t0.05\t0\t1\t1\n",
        "window_start\twindow_end\tsource\ttarget\tmeasure\testimator\tlags\tsurrogates\tseed\talpha\testimate\tp_value\tq_value\n"
    );
    assert_eq!(
        String::from_utf8(output.stdout).expect("utf8 stdout"),
        expected
    );
}

#[test]
fn verbose_prints_window_timing_to_stderr_and_keeps_stdout_identical() {
    let file = TempFile::new(
        "verbose.csv",
        "X,Y\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n",
    );
    let plain = run_analyze(file.path(), &["--window", "4", "--hop", "4", "--seed", "7"]);
    let verbose = run_analyze(
        file.path(),
        &["--window", "4", "--hop", "4", "--seed", "7", "--verbose"],
    );
    assert_eq!(plain.status.code(), Some(0));
    assert_eq!(verbose.status.code(), Some(0));
    assert!(plain.stderr.is_empty());
    assert_eq!(plain.stdout, verbose.stdout);
    let stderr = String::from_utf8(verbose.stderr).expect("utf8 stderr");
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(
        lines
            .iter()
            .all(|line| line.starts_with("window ") && line.ends_with('s'))
    );
    assert!(lines[0].starts_with("window 0..4: "));
    assert!(lines[1].starts_with("window 4..8: "));
    assert!(lines[2].starts_with("window 8..12: "));
}

fn assert_continuous_cli(estimator: &str, path: &str) {
    let output = common::run(&[
        "analyze",
        path,
        "--source",
        "X",
        "--target",
        "Y",
        "--estimator",
        estimator,
        "--surrogates",
        "1",
        "--seed",
        "7",
    ]);
    assert_eq!(output.status.code(), Some(0), "estimator {estimator}");
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let value: serde_json::Value = serde_json::from_str(stdout.trim()).expect("json row");
    assert_eq!(value["v"], 1);
    assert_eq!(value["estimator"], estimator);
    assert!(value["estimate"].as_f64().is_some_and(f64::is_finite));
    assert!(
        value["p_value"]
            .as_f64()
            .is_some_and(|p| p > 0.0 && p <= 1.0)
    );
    assert!(
        value["q_value"]
            .as_f64()
            .is_some_and(|q| q > 0.0 && q <= 1.0)
    );
}

#[test]
fn continuous_estimators_run_from_cli() {
    let file = TempFile::new("continuous-cli.csv", &common::continuous_csv(24));
    let path = file.path().to_string_lossy().into_owned();
    assert_continuous_cli("ordinal", &path);
    assert_continuous_cli("kernel", &path);
    assert_continuous_cli("ksg", &path);
}

#[test]
fn cli_streams_many_windows() {
    let content = format!("X,Y\n{}", "0,1\n".repeat(4004));
    let file = TempFile::new("many-windows.csv", &content);
    let output = run_analyze(
        file.path(),
        &["--window", "4", "--hop", "4", "--surrogates", "1"],
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert_eq!(stdout.lines().count(), 1001);
}

#[cfg(unix)]
#[test]
fn non_utf8_input_path_is_accepted() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    struct TempPath {
        path: std::path::PathBuf,
    }

    impl Drop for TempPath {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    let mut filename = format!("causon-{}-non-utf8-", std::process::id()).into_bytes();
    filename.push(0xff);
    filename.extend_from_slice(b".csv");
    let path = std::env::temp_dir().join(OsStr::from_bytes(&filename));
    std::fs::write(&path, "X,Y\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n").expect("write temp file");
    let _temp = TempPath { path: path.clone() };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_causon"))
        .arg("analyze")
        .arg(&path)
        .args(["--source", "X", "--target", "Y", "--surrogates", "1"])
        .output()
        .expect("run causon");
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert!(stdout.contains("\"source\":\"X\""));
    assert!(stdout.contains("\"target\":\"Y\""));
}

#[cfg(unix)]
#[test]
fn closed_stderr_error_exits_one_without_panic() {
    let missing = std::env::temp_dir().join(format!(
        "causon-cli-{}-closed-stderr-missing.csv",
        std::process::id()
    ));
    let missing = missing.to_string_lossy().into_owned();
    let (reader, writer) = std::io::pipe().expect("pipe");
    drop(reader);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_causon"))
        .args([
            "analyze",
            missing.as_str(),
            "--source",
            "X",
            "--target",
            "Y",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::from(writer))
        .output()
        .expect("run causon");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn stdout_broken_pipe_exits_one_with_single_error_line() {
    let file = TempFile::new("broken-stdout.csv", "X,Y\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n");
    let (reader, writer) = std::io::pipe().expect("pipe");
    drop(reader);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_causon"))
        .arg("analyze")
        .arg(file.path())
        .args(["--source", "X", "--target", "Y", "--surrogates", "1"])
        .stdout(std::process::Stdio::from(writer))
        .stderr(std::process::Stdio::piped())
        .output()
        .expect("run causon");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.contains("io error"), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(output.stdout.is_empty());
}

#[cfg(unix)]
#[test]
fn verbose_timing_with_closed_stderr_exits_one_without_panic() {
    let file = TempFile::new(
        "closed-stderr-verbose.csv",
        "X,Y\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n0,1\n",
    );
    let (reader, writer) = std::io::pipe().expect("pipe");
    drop(reader);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_causon"))
        .arg("analyze")
        .arg(file.path())
        .args([
            "--source",
            "X",
            "--target",
            "Y",
            "--window",
            "4",
            "--hop",
            "4",
            "--surrogates",
            "1",
            "--verbose",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::from(writer))
        .output()
        .expect("run causon");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}
