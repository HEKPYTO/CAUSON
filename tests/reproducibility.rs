mod common;

use common::TempFile;

fn assert_same_run(args: &[&str], expected_code: Option<i32>) {
    let first = common::run(args);
    let second = common::run(args);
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
    assert_same_run(&args, Some(0));
    let output = common::run(&args);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let expected = "{\"v\":1,\"window\":{\"start\":0,\"end\":8},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[2,3],\"surrogates\":199,\"seed\":7,\"alpha\":0.05,\"estimate\":0.2772588722239781,\"p_value\":1.0,\"q_value\":1.0}\n";
    assert_eq!(stdout, expected);
}

#[test]
fn rolling_window_output_is_byte_identical_across_runs() {
    let file = TempFile::new(
        "rolling-repro.csv",
        "X,Y\n0,1\n1,2\n2,3\n3,0\n0,0\n1,0\n2,0\n3,0\n0,0\n1,3\n2,2\n3,1\n",
    );
    let path = file.path().to_string_lossy().into_owned();
    assert_same_run(
        &[
            "analyze",
            path.as_str(),
            "--source",
            "X",
            "--target",
            "Y",
            "--window",
            "4",
            "--hop",
            "4",
            "--surrogates",
            "9",
            "--seed",
            "7",
        ],
        Some(0),
    );
    assert_same_run(
        &[
            "analyze",
            path.as_str(),
            "--source",
            "X",
            "--target",
            "Y",
            "--window",
            "4",
            "--hop",
            "4",
            "--surrogates",
            "9",
            "--seed",
            "7",
            "--format",
            "table",
        ],
        Some(0),
    );
}

#[test]
fn continuous_estimator_output_is_byte_identical_across_runs() {
    let file = TempFile::new("continuous-repro.csv", &common::continuous_csv(24));
    let path = file.path().to_string_lossy().into_owned();
    let base = [
        "analyze",
        path.as_str(),
        "--source",
        "X",
        "--target",
        "Y",
        "--estimator",
    ];
    let ordinal = base
        .iter()
        .copied()
        .chain(["ordinal", "--surrogates", "3", "--seed", "7"])
        .collect::<Vec<_>>();
    assert_same_run(&ordinal, Some(0));
    let kernel = base
        .iter()
        .copied()
        .chain(["kernel", "--surrogates", "3", "--seed", "7"])
        .collect::<Vec<_>>();
    assert_same_run(&kernel, Some(0));
    let ksg = base
        .iter()
        .copied()
        .chain(["ksg", "--surrogates", "3", "--seed", "7"])
        .collect::<Vec<_>>();
    assert_same_run(&ksg, Some(0));
}
