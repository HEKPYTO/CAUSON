mod common;

use causon::input::{Column, ColumnKind, Table, read_table};
use causon::{CausonError, Config, Estimator, OutputFormat, analyze};
use common::TempFile;
use infomeasure::estimators::traits::GlobalValue;
use infomeasure::estimators::transfer_entropy::TransferEntropy;
use ndarray::{Array1, Axis};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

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

fn coupled_data(length: usize) -> (Vec<f64>, Vec<f64>) {
    let mut rng = StdRng::seed_from_u64(2027);
    let source: Vec<f64> = (0..length).map(|_| rng.r#gen::<f64>()).collect();
    let target: Vec<f64> = (0..length)
        .map(|index| {
            let previous = if index == 0 { 0.5 } else { source[index - 1] };
            previous + 0.02 * (rng.r#gen::<f64>() - 0.5)
        })
        .collect();
    (source, target)
}

fn weak_periodic_data(length: usize, period: usize) -> (Vec<f64>, Vec<f64>) {
    let mut rng = StdRng::seed_from_u64(4049);
    let source_cycle: Vec<f64> = (0..period).map(|_| rng.r#gen::<f64>()).collect();
    let target_cycle: Vec<f64> = (0..period).map(|_| rng.r#gen::<f64>()).collect();
    let source = (0..length)
        .map(|index| source_cycle[index % period])
        .collect();
    let target = (0..length)
        .map(|index| target_cycle[index % period])
        .collect();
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

macro_rules! assert_kernel_parity {
    ($src_lag:literal, $dst_lag:literal) => {
        assert_parity(
            Estimator::Kernel,
            [$src_lag, $dst_lag],
            |source, target, _lags| {
                let source = source.clone().insert_axis(Axis(1));
                let target = target.clone().insert_axis(Axis(1));
                infomeasure::new_kernel_te!(
                    &source,
                    &target,
                    $src_lag,
                    $dst_lag,
                    1,
                    1,
                    1,
                    "box".to_string(),
                    1.0
                )
                .global_value()
            },
        );
    };
}

macro_rules! kernel_parity_for_source {
    ($src_lag:literal, [$($dst_lag:literal),+]) => {
        $(
            assert_kernel_parity!($src_lag, $dst_lag);
        )+
    };
}

#[test]
fn kernel_matches_infomeasure_with_configured_lags() {
    macro_rules! kernel_parity_grid {
        ($($src_lag:literal),+ ; $dst_lags:tt) => {
            $(
                {
                    kernel_parity_for_source!($src_lag, $dst_lags);
                }
            )+
        };
    }
    kernel_parity_grid!(1, 2, 3, 4, 5, 6, 7, 8; [1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn kernel_lags_change_estimate() {
    let (x, y) = continuous_data(240);
    let table = continuous_table(x, y);
    let first = analyze(&table, &config(Estimator::Kernel, [1, 1], 1, 7)).expect("first kernel");
    let second = analyze(&table, &config(Estimator::Kernel, [3, 1], 1, 7)).expect("second kernel");
    let first_estimate = first.rows[0].estimate;
    let second_estimate = second.rows[0].estimate;
    assert!(first_estimate.is_finite(), "{first_estimate}");
    assert!(second_estimate.is_finite(), "{second_estimate}");
    assert_ne!(first_estimate, second_estimate);
}

#[test]
fn ksg_matches_infomeasure_at_fixed_lags() {
    assert_parity(Estimator::Ksg, [1, 1], |source, target, lags| {
        TransferEntropy::new_ksg(source, target, lags[0], lags[1], 1, 3, 0.0).global_value()
    });
}

#[test]
fn ksg_constant_columns_return_zero_estimate() {
    let (x, y) = continuous_data(32);
    let flat = vec![1.25; 32];
    let cases = [
        ("constant source", flat.clone(), y.clone()),
        ("constant target", x.clone(), flat.clone()),
        ("both constant", flat, vec![-2.5; 32]),
    ];
    for (label, source, target) in cases {
        let table = continuous_table(source, target);
        let report = analyze(&table, &config(Estimator::Ksg, [1, 1], 3, 7))
            .unwrap_or_else(|error| panic!("{label}: {error}"));
        let row = &report.rows[0];
        assert_eq!(row.estimate, 0.0, "{label}");
        assert_eq!(row.p_value, 1.0, "{label}");
        assert_eq!(row.q_value, 1.0, "{label}");
    }
}

#[test]
fn ksg_constant_rolling_windows_return_zero_estimate() {
    let source = vec![3.0; 24];
    let target: Vec<f64> = (0..24).map(|i| ((i * 5 + i % 3) as f64) * 0.25).collect();
    let table = continuous_table(source, target);
    let mut settings = config(Estimator::Ksg, [1, 1], 2, 7);
    settings.window = Some(8);
    settings.hop = Some(4);
    let report = analyze(&table, &settings).expect("rolling ksg");
    assert_eq!(report.rows.len(), 5);
    for row in &report.rows {
        assert_eq!(row.estimate, 0.0);
        assert_eq!(row.p_value, 1.0);
    }
}

#[test]
fn ksg_constant_series_preserves_length_guard() {
    let short = continuous_table(vec![2.0; 5], vec![1.0; 5]);
    let message = match analyze(&short, &config(Estimator::Ksg, [1, 1], 1, 7)) {
        Err(CausonError::Data(message)) => message,
        other => panic!("expected data error, got {other:?}"),
    };
    assert!(message.contains("length"), "{message}");
    let minimum = continuous_table(vec![2.0; 6], vec![1.0; 6]);
    let report = analyze(&minimum, &config(Estimator::Ksg, [1, 1], 1, 7)).expect("minimum length");
    assert_eq!(report.rows[0].estimate, 0.0);
    let lagged = continuous_table(vec![2.0; 7], vec![1.0; 7]);
    let message = match analyze(&lagged, &config(Estimator::Ksg, [3, 1], 1, 7)) {
        Err(CausonError::Usage(message)) => message,
        other => panic!("expected usage error, got {other:?}"),
    };
    assert!(message.contains("1,1"), "{message}");
}

#[test]
fn ksg_rejects_configured_lags_other_than_one_one() {
    let (x, y) = continuous_data(16);
    let table = continuous_table(x, y);
    for lags in [[2, 1], [1, 2], [2, 2], [5, 5], [8, 8], [9, 1]] {
        let message = match analyze(&table, &config(Estimator::Ksg, lags, 1, 7)) {
            Err(CausonError::Usage(message)) => message,
            other => panic!("expected usage error for lags {lags:?}, got {other:?}"),
        };
        assert!(message.contains("ksg"), "{message}");
        assert!(message.contains("1,1"), "{message}");
        assert!(message.contains("infomeasure 0.7.0"), "{message}");
    }
    let report = analyze(&table, &config(Estimator::Ksg, [1, 1], 1, 7)).expect("ksg at 1,1");
    assert!(report.rows[0].estimate.is_finite());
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
    let csv = TempFile::new(&format!("estimators-{estimator:?}.csv"), &continuous_csv());
    let jsonl = TempFile::new(
        &format!("estimators-{estimator:?}.jsonl"),
        &continuous_jsonl(),
    );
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
fn continuous_row_matches_schema_snapshot() {
    let (source, target) = continuous_data(24);
    let table = continuous_table(source, target);
    let report =
        analyze(&table, &config(Estimator::Ordinal, [1, 1], 3, 7)).expect("continuous snapshot");
    let expected = "{\"v\":1,\"window\":{\"start\":0,\"end\":24},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"ordinal\",\"lags\":[1,1],\"surrogates\":3,\"seed\":7,\"alpha\":0.05,\"estimate\":0.19942319619508572,\"p_value\":0.5,\"q_value\":0.5}\n";
    assert_eq!(report.to_jsonl(), expected);
}

#[test]
fn continuous_estimators_detect_coupled_fixture() {
    let (source, target) = coupled_data(96);
    let table = continuous_table(source, target);
    for estimator in [Estimator::Ordinal, Estimator::Kernel, Estimator::Ksg] {
        let report = analyze(&table, &config(estimator, [1, 1], 39, 7))
            .unwrap_or_else(|error| panic!("{estimator:?}: {error}"));
        let row = &report.rows[0];
        assert!(row.estimate.is_finite(), "{estimator:?}");
        assert!(row.estimate > 0.0, "{estimator:?} {}", row.estimate);
        assert!(
            row.p_value <= 0.05,
            "{estimator:?} p={} estimate={}",
            row.p_value,
            row.estimate
        );
        assert!(row.q_value <= 0.05, "{estimator:?} q={}", row.q_value);
    }
}

#[test]
fn continuous_rolling_windows_are_deterministic_and_seed_sensitive() {
    let (source, target) = coupled_data(96);
    let table = continuous_table(source, target);
    let mut settings = config(Estimator::Ordinal, [1, 1], 19, 7);
    settings.window = Some(32);
    settings.hop = Some(16);
    let first = analyze(&table, &settings).expect("rolling ordinal");
    let repeat = analyze(&table, &settings).expect("repeat rolling ordinal");
    assert_eq!(first, repeat);
    assert_eq!(first.rows.len(), 5);
    for row in &first.rows {
        assert_eq!(row.seed, 7);
        assert!(row.estimate.is_finite());
        assert!(row.estimate > 0.0, "{}", row.estimate);
        assert!(row.p_value > 0.0 && row.p_value <= 0.05, "{}", row.p_value);
        assert!(row.q_value > 0.0 && row.q_value <= 0.05, "{}", row.q_value);
    }
    let (weak_source, weak_target) = weak_periodic_data(48, 12);
    let weak_table = continuous_table(weak_source, weak_target);
    let mut weak_settings = config(Estimator::Ordinal, [1, 1], 19, 7);
    weak_settings.window = Some(24);
    weak_settings.hop = Some(12);
    let weak_first = analyze(&weak_table, &weak_settings).expect("weak rolling ordinal");
    let weak_repeat = analyze(&weak_table, &weak_settings).expect("weak repeat rolling ordinal");
    assert_eq!(weak_first, weak_repeat);
    assert_eq!(weak_first.rows.len(), 3);
    let p_values: Vec<f64> = weak_first.rows.iter().map(|row| row.p_value).collect();
    assert!(
        p_values.iter().any(|&p| p != p_values[0]),
        "window seeds must mix with window index: {p_values:?}"
    );
    let mut other_seed = weak_settings.clone();
    other_seed.seed = 8;
    let weak_other = analyze(&weak_table, &other_seed).expect("weak other seed");
    let other_p_values: Vec<f64> = weak_other.rows.iter().map(|row| row.p_value).collect();
    assert_ne!(
        p_values, other_p_values,
        "base seed change must alter window p-values"
    );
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
