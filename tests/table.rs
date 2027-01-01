use causon::{
    CausonError, Config, Estimator, OutputFormat, Report, SCHEMA_VERSION, WindowBounds,
    WindowResult,
};

fn config(format: OutputFormat, source: &str, target: &str) -> Config {
    Config {
        source: source.to_string(),
        target: target.to_string(),
        window: None,
        hop: None,
        estimator: Estimator::Discrete,
        lags: [1, 1],
        surrogates: 199,
        alpha: 0.05,
        seed: 0,
        format,
    }
}

const HEADER: &str = "window_start\twindow_end\tsource\ttarget\tmeasure\testimator\tlags\tsurrogates\tseed\talpha\testimate\tp_value\tq_value\n";

fn row(
    window: (usize, usize),
    estimator: Estimator,
    lags: [usize; 2],
    surrogates: usize,
    seed: u64,
    alpha: f64,
    values: (f64, f64, f64),
) -> WindowResult {
    WindowResult {
        v: SCHEMA_VERSION,
        window: WindowBounds {
            start: window.0,
            end: window.1,
        },
        source: "X".to_string(),
        target: "Y".to_string(),
        measure: "transfer_entropy".to_string(),
        estimator,
        lags,
        surrogates,
        seed,
        alpha,
        estimate: values.0,
        p_value: values.1,
        q_value: values.2,
    }
}

#[test]
fn single_window_table_matches_exact_header_and_row() {
    let report = Report {
        rows: vec![row(
            (0, 8),
            Estimator::Discrete,
            [2, 3],
            199,
            7,
            0.05,
            (0.2772588722239781, 1.0, 1.0),
        )],
    };
    let expected = format!(
        "{HEADER}0\t8\tX\tY\ttransfer_entropy\tdiscrete\t2,3\t199\t7\t0.05\t0.2772588722239781\t1\t1\n"
    );
    assert_eq!(report.to_table(), expected);
}

#[test]
fn multiple_windows_include_lags_labels_and_trailing_newlines() {
    let report = Report {
        rows: vec![
            row(
                (0, 4),
                Estimator::Discrete,
                [1, 1],
                199,
                7,
                0.05,
                (0.0, 1.0, 1.0),
            ),
            row(
                (4, 8),
                Estimator::Ordinal,
                [2, 3],
                9,
                7,
                0.1,
                (0.5, 0.2, 0.4),
            ),
            row(
                (8, 12),
                Estimator::Kernel,
                [3, 1],
                19,
                11,
                0.01,
                (1.25, 0.05, 0.15),
            ),
            row(
                (12, 16),
                Estimator::Ksg,
                [1, 1],
                99,
                0,
                0.05,
                (2.0, 0.01, 0.04),
            ),
        ],
    };
    let expected = format!(
        "{HEADER}\
0\t4\tX\tY\ttransfer_entropy\tdiscrete\t1,1\t199\t7\t0.05\t0\t1\t1\n\
4\t8\tX\tY\ttransfer_entropy\tordinal\t2,3\t9\t7\t0.1\t0.5\t0.2\t0.4\n\
8\t12\tX\tY\ttransfer_entropy\tkernel\t3,1\t19\t11\t0.01\t1.25\t0.05\t0.15\n\
12\t16\tX\tY\ttransfer_entropy\tksg\t1,1\t99\t0\t0.05\t2\t0.01\t0.04\n"
    );
    assert_eq!(report.to_table(), expected);
}

#[test]
fn empty_report_table_is_empty_string() {
    let report = Report { rows: Vec::new() };
    assert_eq!(report.to_table(), "");
}

#[test]
fn table_format_rejects_control_characters_in_column_names() {
    for bad in ['\t', '\r', '\n'] {
        for (source, target) in [
            (format!("A{bad}B"), "Y".to_string()),
            ("X".to_string(), format!("A{bad}B")),
        ] {
            let result = config(OutputFormat::Table, &source, &target).validate();
            match result {
                Err(CausonError::Usage(message)) => {
                    assert!(message.contains("table"), "{message}");
                }
                other => panic!("expected usage error, got {other:?}"),
            }
        }
    }
}

#[test]
fn write_table_matches_to_table() {
    for report in [
        Report { rows: Vec::new() },
        Report {
            rows: vec![row(
                (0, 8),
                Estimator::Discrete,
                [2, 3],
                199,
                7,
                0.05,
                (0.2772588722239781, 1.0, 1.0),
            )],
        },
        Report {
            rows: vec![
                row(
                    (0, 4),
                    Estimator::Ordinal,
                    [1, 1],
                    19,
                    0,
                    0.1,
                    (0.5, 0.2, 0.4),
                ),
                row(
                    (4, 8),
                    Estimator::Kernel,
                    [3, 2],
                    9,
                    11,
                    0.05,
                    (1.25, 0.05, 0.15),
                ),
            ],
        },
    ] {
        let mut output = Vec::new();
        report.write_table(&mut output).expect("write table");
        assert_eq!(output, report.to_table().into_bytes());
    }
}

#[test]
fn write_table_handles_many_windows() {
    let count = 10_000;
    let rows = (0..count)
        .map(|index| {
            row(
                (index, index + 1),
                Estimator::Discrete,
                [1, 1],
                199,
                7,
                0.05,
                (0.0, 1.0, 1.0),
            )
        })
        .collect();
    let report = Report { rows };
    let mut output = Vec::new();
    report.write_table(&mut output).expect("write table");
    assert_eq!(output, report.to_table().into_bytes());
    assert_eq!(
        output.iter().filter(|&&byte| byte == b'\n').count(),
        count + 1
    );
}

#[test]
fn jsonl_format_allows_control_characters_in_column_names() {
    for bad in ['\t', '\r', '\n'] {
        for (source, target) in [
            (format!("A{bad}B"), "Y".to_string()),
            ("X".to_string(), format!("A{bad}B")),
        ] {
            config(OutputFormat::Jsonl, &source, &target)
                .validate()
                .expect("jsonl allows control characters");
        }
    }
}
