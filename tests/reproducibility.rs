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
fn valid_analyze_output_is_reproducible() {
    assert_same_run(
        &["analyze", "input.csv", "--source", "X", "--target", "Y"],
        Some(1),
    );
}
