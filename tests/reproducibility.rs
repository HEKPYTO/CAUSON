mod common;

use common::TempFile;

fn run(args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_causon"))
        .args(args)
        .output()
        .expect("run causon")
}

fn assert_same_run(args: &[&str], expected_code: Option<i32>) {
    let first = run(args);
    let second = run(args);
    assert_eq!(first.status.code(), expected_code, "args: {args:?}");
    assert_eq!(second.status.code(), expected_code, "args: {args:?}");
    assert_eq!(first.stdout, second.stdout, "args: {args:?}");
    assert_eq!(first.stderr, second.stderr, "args: {args:?}");
}

#[test]
fn help_output_is_reproducible() {
    assert_same_run(&["--help"], Some(0));
    assert_same_run(&["analyze", "--help"], Some(0));
}

#[test]
fn usage_error_output_is_reproducible() {
    assert_same_run(
        &[
            "analyze",
            "input.csv",
            "--source",
            "X",
            "--target",
            "Y",
            "--alpha",
            "1.5",
        ],
        Some(2),
    );
    assert_same_run(
        &["analyze", "input.csv", "--source", "", "--target", "Y"],
        Some(2),
    );
}

#[test]
fn valid_analyze_output_is_byte_identical_across_runs() {
    let file = TempFile::new("valid.csv", "X,Y\n0,1\n1,2\n2,3\n3,0\n0,2\n1,3\n2,0\n3,1\n");
    let path = file.path().to_string_lossy().into_owned();
    let args = [
        "analyze",
        path.as_str(),
        "--source",
        "X",
        "--target",
        "Y",
        "--lags",
        "2,3",
        "--seed",
        "7",
    ];
    let first = run(&args);
    let second = run(&args);
    assert_eq!(first.status.code(), Some(0));
    assert_eq!(second.status.code(), Some(0));
    assert!(!first.stdout.is_empty());
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(first.stderr, second.stderr);
    let stdout = String::from_utf8(first.stdout).expect("utf8 stdout");
    let expected = "{\"v\":1,\"window\":{\"start\":0,\"end\":8},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[2,3],\"surrogates\":199,\"seed\":7,\"alpha\":0.05,\"estimate\":0.2772588722239781,\"p_value\":1.0,\"q_value\":1.0}\n";
    assert_eq!(stdout, expected);
}
