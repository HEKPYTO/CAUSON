mod common;

use causon::input::{Column, ColumnKind, Table, read_table};
use causon::{CausonError, Config, Estimator, OutputFormat, analyze};
use common::TempFile;
use infomeasure::estimators::traits::GlobalValue;
use infomeasure::estimators::transfer_entropy::TransferEntropy;
use ndarray::Array1;

fn config(estimator: Estimator, lags: [usize; 2], surrogates: usize, seed: u64) -> Config {
    Config {
        source: "X".to_string(),
        target: "Y".to_string(),
        window: None,
        hop: None,
        estimator,
        lags,
        surrogates,
        alpha: 0.05,
        seed,
        format: OutputFormat::Jsonl,
    }
}

fn continuous_table(x: Vec<f64>, y: Vec<f64>) -> Table {
    Table::from([
        ("X".to_string(), Column::Continuous(x)),
        ("Y".to_string(), Column::Continuous(y)),
    ])
}

fn discrete_table(x: Vec<i32>, y: Vec<i32>) -> Table {
    Table::from([
        ("X".to_string(), Column::Discrete(x)),
        ("Y".to_string(), Column::Discrete(y)),
    ])
}

fn continuous_data(len: usize) -> (Vec<f64>, Vec<f64>) {
    let source: Vec<f64> = (0..len)
        .map(|i| (((i * 37 + 11) % 101) as f64 - 50.0) / 4.0)
        .collect();
    let target: Vec<f64> = (0..len)
        .map(|i| 0.5 * source[i.saturating_sub(1)] + (((i * 29 + 5) % 17) as f64 - 8.0) / 4.0)
        .collect();
    (source, target)
}

fn discrete_data(len: usize) -> (Vec<i32>, Vec<i32>) {
    let source: Vec<i32> = (0..len).map(|i| ((i * 7 + i / 3 + 1) % 4) as i32).collect();
    let target: Vec<i32> = (0..len).map(|i| ((i * 5 + i / 2 + 2) % 4) as i32).collect();
    (source, target)
}

fn assert_parity(
    estimator: Estimator,
    lags: [usize; 2],
    expected: impl FnOnce(&Array1<f64>, &Array1<f64>, [usize; 2]) -> f64,
) {
    let (x, y) = continuous_data(240);
    let table = continuous_table(x.clone(), y.clone());
    let report = analyze(&table, &config(estimator, lags, 1, 7)).expect("parity analyze");
    let source = Array1::from(x);
    let target = Array1::from(y);
    let expected = expected(&source, &target, lags);
    assert!(expected.is_finite());
    assert_ne!(expected, 0.0);
    assert_eq!(report.rows[0].estimate, expected);
}

#[test]
fn ordinal_matches_infomeasure_with_asymmetric_lags() {
    assert_parity(Estimator::Ordinal, [2, 3], |source, target, lags| {
        TransferEntropy::new_ordinal(source, target, 3, lags[0], lags[1], 1, true).global_value()
    });
    assert_parity(Estimator::Ordinal, [3, 1], |source, target, lags| {
        TransferEntropy::new_ordinal(source, target, 3, lags[0], lags[1], 1, true).global_value()
    });
}

#[test]
fn kernel_matches_infomeasure_with_asymmetric_lags() {
    assert_parity(Estimator::Kernel, [2, 3], |source, target, lags| {
        TransferEntropy::new_kernel(source, target, lags[0], lags[1], 1, 1.0).global_value()
    });
    assert_parity(Estimator::Kernel, [3, 1], |source, target, lags| {
        TransferEntropy::new_kernel(source, target, lags[0], lags[1], 1, 1.0).global_value()
    });
}

#[test]
fn ksg_matches_infomeasure_at_fixed_lags() {
    assert_parity(Estimator::Ksg, [1, 1], |source, target, lags| {
        TransferEntropy::new_ksg(source, target, lags[0], lags[1], 1, 3, 0.0).global_value()
    });
}

#[test]
fn ksg_repeated_rows_are_deterministic() {
    let (x, y) = continuous_data(64);
    let table = continuous_table(x, y);
    let settings = config(Estimator::Ksg, [1, 1], 9, 7);
    let first = analyze(&table, &settings).expect("first ksg analyze");
    let second = analyze(&table, &settings).expect("second ksg analyze");
    assert_eq!(first, second);
    assert!(first.rows[0].estimate.is_finite());
}

fn assert_discrete_boundary(lags: [usize; 2]) {
    let min_len = lags[0].max(lags[1]) + 1;
    let settings = config(Estimator::Discrete, lags, 1, 7);
    (0..min_len - 1)
        .map(|len| {
            let (x, y) = discrete_data(len);
            analyze(&discrete_table(x, y), &settings)
        })
        .for_each(|result| assert!(matches!(result, Err(CausonError::Data(_)))));
    let (short_x, short_y) = discrete_data(min_len - 1);
    let message = match analyze(&discrete_table(short_x, short_y), &settings) {
        Err(CausonError::Data(message)) => message,
        other => panic!("expected data error, got {other:?}"),
    };
    assert!(message.contains("length"), "{message}");
    (min_len..=min_len + 1)
        .map(|len| {
            let (x, y) = discrete_data(len);
            analyze(&discrete_table(x, y), &settings).expect("boundary discrete analyze")
        })
        .for_each(|report| assert!(report.rows[0].estimate.is_finite()));
}

fn assert_continuous_boundary(estimator: Estimator, extra: usize, lags: [usize; 2]) {
    let min_len = lags[0].max(lags[1]) + extra;
    let settings = config(estimator, lags, 1, 7);
    (0..min_len - 1)
        .map(|len| {
            let (x, y) = continuous_data(len);
            analyze(&continuous_table(x, y), &settings)
        })
        .for_each(|result| assert!(matches!(result, Err(CausonError::Data(_)))));
    let (short_x, short_y) = continuous_data(min_len - 1);
    let message = match analyze(&continuous_table(short_x, short_y), &settings) {
        Err(CausonError::Data(message)) => message,
        other => panic!("expected data error, got {other:?}"),
    };
    assert!(message.contains("length"), "{message}");
    (min_len..=min_len + 1)
        .map(|len| {
            let (x, y) = continuous_data(len);
            analyze(&continuous_table(x, y), &settings).expect("boundary continuous analyze")
        })
        .for_each(|report| assert!(report.rows[0].estimate.is_finite()));
}

#[test]
fn discrete_length_guards_match_minimum_formula() {
    assert_discrete_boundary([1, 1]);
    assert_discrete_boundary([1, 3]);
    assert_discrete_boundary([3, 1]);
}

#[test]
fn ordinal_length_guards_match_minimum_formula() {
    assert_continuous_boundary(Estimator::Ordinal, 3, [1, 1]);
    assert_continuous_boundary(Estimator::Ordinal, 3, [1, 3]);
    assert_continuous_boundary(Estimator::Ordinal, 3, [3, 1]);
}

#[test]
fn kernel_length_guards_match_minimum_formula() {
    assert_continuous_boundary(Estimator::Kernel, 3, [1, 1]);
    assert_continuous_boundary(Estimator::Kernel, 3, [1, 3]);
    assert_continuous_boundary(Estimator::Kernel, 3, [3, 1]);
}

#[test]
fn ksg_length_guards_match_minimum_formula() {
    assert_continuous_boundary(Estimator::Ksg, 5, [1, 1]);
    assert_continuous_boundary(Estimator::Ksg, 5, [1, 3]);
    assert_continuous_boundary(Estimator::Ksg, 5, [3, 1]);
}

fn continuous_csv() -> String {
    let (x, y) = continuous_data(24);
    let rows: String = x
        .iter()
        .zip(&y)
        .map(|(left, right)| format!("{left},{right}\n"))
        .collect();
    format!("X,Y\n{rows}")
}

fn continuous_jsonl() -> String {
    let (x, y) = continuous_data(24);
    x.iter()
        .zip(&y)
        .map(|(left, right)| format!("{{\"X\":{left},\"Y\":{right}}}\n"))
        .collect()
}

fn assert_continuous_input(estimator: Estimator) {
    let csv = TempFile::new("estimators.csv", &continuous_csv());
    let jsonl = TempFile::new("estimators.jsonl", &continuous_jsonl());
    let columns = [("X", ColumnKind::Continuous), ("Y", ColumnKind::Continuous)];
    let csv_table = read_table(csv.path(), &columns).expect("read csv");
    let jsonl_table = read_table(jsonl.path(), &columns).expect("read jsonl");
    let settings = config(estimator, [1, 1], 1, 7);
    let csv_report = analyze(&csv_table, &settings).expect("csv analyze");
    let jsonl_report = analyze(&jsonl_table, &settings).expect("jsonl analyze");
    assert_eq!(csv_report, jsonl_report);
    let row = &csv_report.rows[0];
    assert_eq!(row.estimator, estimator);
    assert!(row.estimate.is_finite());
    assert!(row.p_value > 0.0 && row.p_value <= 1.0);
    assert!(row.q_value > 0.0 && row.q_value <= 1.0);
}

#[test]
fn continuous_csv_and_jsonl_tables_match() {
    let csv = TempFile::new("estimators-tables.csv", &continuous_csv());
    let jsonl = TempFile::new("estimators-tables.jsonl", &continuous_jsonl());
    let columns = [("X", ColumnKind::Continuous), ("Y", ColumnKind::Continuous)];
    let csv_table = read_table(csv.path(), &columns).expect("read csv");
    let jsonl_table = read_table(jsonl.path(), &columns).expect("read jsonl");
    assert_eq!(csv_table, jsonl_table);
}

#[test]
fn continuous_csv_and_jsonl_feed_ordinal() {
    assert_continuous_input(Estimator::Ordinal);
}

#[test]
fn continuous_csv_and_jsonl_feed_kernel() {
    assert_continuous_input(Estimator::Kernel);
}

#[test]
fn continuous_csv_and_jsonl_feed_ksg() {
    assert_continuous_input(Estimator::Ksg);
}

fn assert_window_errors(estimator: Estimator, min_len: usize) {
    let (x, y) = continuous_data(20);
    let table = continuous_table(x, y);
    let mut settings = config(estimator, [1, 1], 1, 7);
    settings.window = Some(min_len - 1);
    settings.hop = Some(min_len - 1);
    assert!(matches!(
        analyze(&table, &settings),
        Err(CausonError::Data(_))
    ));
    settings.window = Some(21);
    settings.hop = Some(21);
    assert!(matches!(
        analyze(&table, &settings),
        Err(CausonError::Data(_))
    ));
}

#[test]
fn short_and_oversized_windows_are_data_errors() {
    assert_window_errors(Estimator::Ordinal, 4);
    assert_window_errors(Estimator::Kernel, 4);
    assert_window_errors(Estimator::Ksg, 6);
    let (x, y) = discrete_data(20);
    let table = discrete_table(x, y);
    let mut settings = config(Estimator::Discrete, [1, 1], 1, 7);
    settings.window = Some(1);
    settings.hop = Some(1);
    assert!(matches!(
        analyze(&table, &settings),
        Err(CausonError::Data(_))
    ));
    settings.window = Some(21);
    settings.hop = Some(21);
    assert!(matches!(
        analyze(&table, &settings),
        Err(CausonError::Data(_))
    ));
}
