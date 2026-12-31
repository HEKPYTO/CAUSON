mod common;

use causon::input::{Column, ColumnKind, Table, read_table};
use causon::{CausonError, Config, Estimator, OutputFormat, WindowBounds, analyze};
use common::TempFile;
use infomeasure::estimators::traits::GlobalValue;
use infomeasure::estimators::transfer_entropy::TransferEntropy;
use ndarray::Array1;

fn base_config() -> Config {
    Config {
        source: "X".to_string(),
        target: "Y".to_string(),
        window: None,
        hop: None,
        estimator: Estimator::Discrete,
        lags: [1, 1],
        surrogates: 199,
        alpha: 0.05,
        seed: 7,
        format: OutputFormat::Jsonl,
    }
}

fn expect_data<T: std::fmt::Debug>(result: Result<T, CausonError>) -> String {
    match result {
        Err(CausonError::Data(message)) => message,
        other => panic!("expected data error, got {other:?}"),
    }
}

fn expect_usage<T: std::fmt::Debug>(result: Result<T, CausonError>) -> String {
    match result {
        Err(CausonError::Usage(message)) => message,
        other => panic!("expected usage error, got {other:?}"),
    }
}

#[test]
fn single_window_constant_series_matches_schema_snapshot() {
    let input = Table::from([
        ("X".to_string(), Column::Discrete(vec![0; 8])),
        ("Y".to_string(), Column::Discrete(vec![1; 8])),
    ]);
    let report = analyze(&input, &base_config()).expect("analyze");
    let expected = "{\"v\":1,\"window\":{\"start\":0,\"end\":8},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":199,\"seed\":7,\"alpha\":0.05,\"estimate\":0.0,\"p_value\":null,\"q_value\":null}\n";
    assert_eq!(report.to_jsonl(), expected);
}

#[test]
fn config_metadata_is_copied_to_the_single_row() {
    let input = Table::from([
        ("X".to_string(), Column::Discrete(vec![0; 10])),
        ("Y".to_string(), Column::Discrete(vec![1; 10])),
    ]);
    let mut config = base_config();
    config.lags = [2, 3];
    config.surrogates = 99;
    config.alpha = 0.1;
    config.seed = 42;
    let report = analyze(&input, &config).expect("analyze");
    assert_eq!(report.rows.len(), 1);
    let row = &report.rows[0];
    assert_eq!(row.window, WindowBounds { start: 0, end: 10 });
    assert_eq!(row.lags, [2, 3]);
    assert_eq!(row.surrogates, 99);
    assert_eq!(row.alpha, 0.1);
    assert_eq!(row.seed, 42);
    assert!(row.estimate.is_finite());
    assert_eq!(row.p_value, None);
    assert_eq!(row.q_value, None);
}

#[test]
fn missing_columns_are_data_errors() {
    let source_only = Table::from([("X".to_string(), Column::Discrete(vec![0, 1]))]);
    let message = expect_data(analyze(&source_only, &base_config()));
    assert!(message.contains("missing target column"), "{message}");
    assert!(message.contains("Y"), "{message}");

    let target_only = Table::from([("Y".to_string(), Column::Discrete(vec![0, 1]))]);
    let message = expect_data(analyze(&target_only, &base_config()));
    assert!(message.contains("missing source column"), "{message}");
    assert!(message.contains("X"), "{message}");
}

#[test]
fn wrong_column_kind_is_a_data_error() {
    let continuous_source = Table::from([
        ("X".to_string(), Column::Continuous(vec![0.0, 1.0])),
        ("Y".to_string(), Column::Discrete(vec![0, 1])),
    ]);
    let message = expect_data(analyze(&continuous_source, &base_config()));
    assert!(message.contains("X"), "{message}");
    assert!(message.contains("discrete"), "{message}");

    let continuous_target = Table::from([
        ("X".to_string(), Column::Discrete(vec![0, 1])),
        ("Y".to_string(), Column::Continuous(vec![0.0, 1.0])),
    ]);
    let message = expect_data(analyze(&continuous_target, &base_config()));
    assert!(message.contains("Y"), "{message}");
    assert!(message.contains("discrete"), "{message}");
}

#[test]
fn mismatched_and_empty_columns_are_data_errors() {
    let mismatched = Table::from([
        ("X".to_string(), Column::Discrete(vec![0, 1, 2])),
        ("Y".to_string(), Column::Discrete(vec![0, 1])),
    ]);
    let message = expect_data(analyze(&mismatched, &base_config()));
    assert!(message.contains("length"), "{message}");

    let empty = Table::from([
        ("X".to_string(), Column::Discrete(Vec::new())),
        ("Y".to_string(), Column::Discrete(Vec::new())),
    ]);
    let message = expect_data(analyze(&empty, &base_config()));
    assert!(message.contains("empty"), "{message}");

    let one_empty = Table::from([
        ("X".to_string(), Column::Discrete(vec![0, 1])),
        ("Y".to_string(), Column::Discrete(Vec::new())),
    ]);
    expect_data(analyze(&one_empty, &base_config()));
}

#[test]
fn short_series_guard_rejects_no_embedding_rows() {
    let short = Table::from([
        ("X".to_string(), Column::Discrete(vec![0])),
        ("Y".to_string(), Column::Discrete(vec![0])),
    ]);
    let message = expect_data(analyze(&short, &base_config()));
    assert!(message.contains("length"), "{message}");

    let three = Table::from([
        ("X".to_string(), Column::Discrete(vec![0, 1, 2])),
        ("Y".to_string(), Column::Discrete(vec![1, 0, 2])),
    ]);
    let mut config = base_config();
    config.lags = [2, 3];
    let message = expect_data(analyze(&three, &config));
    assert!(message.contains("length"), "{message}");
}

fn assert_estimator_usage(estimator: Estimator) {
    let empty = Table::new();
    let mut config = base_config();
    config.estimator = estimator;
    let message = expect_usage(analyze(&empty, &config));
    assert!(message.contains("estimator"), "{message}");
}

#[test]
fn unsupported_config_is_a_usage_error_before_table_checks() {
    assert_estimator_usage(Estimator::Ordinal);
    assert_estimator_usage(Estimator::Kernel);
    assert_estimator_usage(Estimator::Ksg);

    let empty = Table::new();
    let mut config = base_config();
    config.format = OutputFormat::Table;
    let message = expect_usage(analyze(&empty, &config));
    assert!(message.contains("table"), "{message}");

    let mut config = base_config();
    config.window = Some(10);
    config.hop = Some(5);
    let message = expect_usage(analyze(&empty, &config));
    assert!(message.contains("window"), "{message}");

    let mut config = base_config();
    config.hop = Some(5);
    let message = expect_usage(analyze(&empty, &config));
    assert!(message.contains("hop"), "{message}");

    let mut config = base_config();
    config.alpha = 1.5;
    let message = expect_usage(analyze(&empty, &config));
    assert!(message.contains("alpha"), "{message}");
}

#[test]
fn estimator_parity_holds_for_asymmetric_lags() {
    let x: Vec<i32> = (0..200).map(|i| i % 4).collect();
    let y: Vec<i32> = (0..200)
        .map(|i| {
            if i == 0 || i % 5 == 0 {
                0
            } else {
                (x[i - 1] + 1) % 4
            }
        })
        .collect();
    assert_estimator_parity(&x, &y, [2, 3]);
    assert_estimator_parity(&x, &y, [3, 1]);
}

fn assert_estimator_parity(x: &[i32], y: &[i32], lags: [usize; 2]) {
    let input = Table::from([
        ("X".to_string(), Column::Discrete(x.to_vec())),
        ("Y".to_string(), Column::Discrete(y.to_vec())),
    ]);
    let mut config = base_config();
    config.lags = lags;
    let report = analyze(&input, &config).expect("analyze");
    let source = Array1::from(x.to_vec());
    let target = Array1::from(y.to_vec());
    let expected =
        TransferEntropy::new_discrete_mle(&source, &target, lags[0], lags[1], 1).global_value();
    assert!(expected.is_finite());
    assert_ne!(expected, 0.0);
    assert_eq!(report.rows[0].estimate, expected);
}

#[test]
fn file_sniffed_csv_and_jsonl_produce_equal_tables() {
    let csv_content = "X,Y\n0,1\n1,2\n2,3\n3,0\n0,2\n1,3\n2,0\n3,1\n";
    let jsonl_content = "{\"X\":0,\"Y\":1}\n{\"X\":1,\"Y\":2}\n{\"X\":2,\"Y\":3}\n{\"X\":3,\"Y\":0}\n{\"X\":0,\"Y\":2}\n{\"X\":1,\"Y\":3}\n{\"X\":2,\"Y\":0}\n{\"X\":3,\"Y\":1}\n";
    let csv = TempFile::new("equiv.csv", csv_content);
    let jsonl = TempFile::new("equiv.jsonl", jsonl_content);
    let columns = [("X", ColumnKind::Discrete), ("Y", ColumnKind::Discrete)];
    let csv_table = read_table(csv.path(), &columns).expect("read csv");
    let jsonl_table = read_table(jsonl.path(), &columns).expect("read jsonl");
    assert_eq!(csv_table, jsonl_table);
}
