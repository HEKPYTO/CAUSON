mod common;

use causon::config::MAX_SEED;
use causon::input::{Column, ColumnKind, Table, read_table};
use causon::{CausonError, Config, Estimator, MAX_SURROGATES, OutputFormat, WindowBounds, analyze};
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

fn assert_config_usage(mutate: impl FnOnce(&mut Config), needle: &str) {
    let mut config = base_config();
    mutate(&mut config);
    let message = expect_usage(analyze(&Table::new(), &config));
    assert!(message.contains(needle), "{message}");
}

#[test]
fn single_window_constant_series_matches_schema_snapshot() {
    let input = Table::from([
        ("X".to_string(), Column::Discrete(vec![0; 8])),
        ("Y".to_string(), Column::Discrete(vec![1; 8])),
    ]);
    let report = analyze(&input, &base_config()).expect("analyze");
    let expected = "{\"v\":1,\"window\":{\"start\":0,\"end\":8},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":199,\"seed\":7,\"alpha\":0.05,\"estimate\":0.0,\"p_value\":1.0,\"q_value\":1.0}\n";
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
    assert_eq!(row.p_value, 1.0);
    assert_eq!(row.q_value, 1.0);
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

#[test]
fn config_validation_is_a_usage_error_before_table_checks() {
    assert_config_usage(|config| config.alpha = 1.5, "alpha");
    assert_config_usage(|config| config.window = Some(0), "window");
    assert_config_usage(
        |config| {
            config.window = Some(10);
            config.hop = Some(0);
        },
        "hop",
    );
    assert_config_usage(|config| config.hop = Some(5), "hop");
    assert_config_usage(|config| config.lags = [0, 1], "lags");
    assert_config_usage(|config| config.surrogates = 0, "surrogates");
    assert_config_usage(|config| config.source = " ".to_string(), "source");
    assert_config_usage(|config| config.target = " ".to_string(), "target");
}
#[test]
fn table_format_rejects_control_characters_and_line_separators() {
    let mut bad_characters: Vec<char> = (0u8..=0x1f).map(char::from).collect();
    bad_characters.push('\u{007f}');
    bad_characters.extend(['\u{0085}', '\u{2028}', '\u{2029}']);
    for bad in bad_characters {
        let mut config = base_config();
        config.format = OutputFormat::Table;
        config.source = format!("A{bad}B");
        let message = expect_usage(config.validate());
        assert!(message.contains("source"), "{message:?}");
        assert!(message.contains("table"), "{message:?}");
        config.source = "X".to_string();
        config.target = format!("A{bad}B");
        let message = expect_usage(config.validate());
        assert!(message.contains("target"), "{message:?}");
        assert!(message.contains("table"), "{message:?}");
    }
    let mut config = base_config();
    config.format = OutputFormat::Table;
    config.source = "A\u{00a0}B".to_string();
    config.target = "Y".to_string();
    config
        .validate()
        .expect("non-control unicode label accepted");
}

#[test]
fn kernel_lags_are_limited_to_supported_range() {
    let mut config = base_config();
    config.estimator = Estimator::Kernel;
    config.lags = [8, 8];
    config.validate().expect("maximum kernel lags");
    for lags in [[9, 1], [1, 9], [0, 1], [1, 0]] {
        config.lags = lags;
        let message = expect_usage(config.validate());
        assert!(message.contains("lags"), "{message}");
    }
    config.lags = [9, 1];
    let message = expect_usage(config.validate());
    assert!(message.contains("8"), "{message}");
    config.estimator = Estimator::Discrete;
    config.lags = [9, 1];
    config.validate().expect("non-kernel lags remain positive");
}

#[test]
fn surrogate_limit_boundary_is_enforced() {
    let mut config = base_config();
    config.surrogates = MAX_SURROGATES;
    config.validate().expect("maximum surrogates accepted");
    config.surrogates = MAX_SURROGATES + 1;
    let message = expect_usage(config.validate());
    assert!(message.contains("surrogates"), "{message}");
    assert!(message.contains("1000000"), "{message}");
}

#[test]
fn seed_limit_boundary_is_enforced() {
    let mut config = base_config();
    config.seed = MAX_SEED;
    config.validate().expect("maximum seed accepted");
    for seed in [MAX_SEED + 1, u64::MAX] {
        config.seed = seed;
        let message = expect_usage(config.validate());
        assert!(message.contains("seed"), "{message}");
        assert!(message.contains("9007199254740991"), "{message}");
    }
}

#[test]
fn estimator_parity_holds_for_asymmetric_lags() {
    let x: Vec<i32> = (0..200).map(|i| i % 4).collect();
    let y: Vec<i32> = (0..200usize)
        .map(|i| {
            let prev = x[i.saturating_sub(1)];
            let coupled = (prev + 1) % 4;
            let indicator = i32::from(i == 0 || i % 5 == 0);
            coupled * (1 - indicator)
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

#[test]
fn rolling_windows_follow_window_iter_and_bh_q_values() {
    let input = Table::from([
        (
            "X".to_string(),
            Column::Discrete(vec![
                0, 0, 1, 2, 3, 1, 1, 2, 2, 1, 0, 3, 2, 3, 3, 0, 1, 0, 1, 0, 3, 1, 3, 0,
            ]),
        ),
        (
            "Y".to_string(),
            Column::Discrete(vec![
                2, 1, 1, 2, 3, 1, 2, 2, 3, 3, 3, 1, 3, 2, 1, 0, 3, 2, 1, 0, 3, 2, 1, 0,
            ]),
        ),
    ]);
    let mut config = base_config();
    config.window = Some(8);
    config.hop = Some(7);
    config.surrogates = 9;
    let report = analyze(&input, &config).expect("rolling analyze");
    assert_eq!(
        report.rows.iter().map(|row| row.window).collect::<Vec<_>>(),
        vec![
            WindowBounds { start: 0, end: 8 },
            WindowBounds { start: 7, end: 15 },
            WindowBounds { start: 14, end: 22 },
        ]
    );
    let p_values: Vec<f64> = report.rows.iter().map(|row| row.p_value).collect();
    assert_eq!(p_values, vec![0.2, 0.7, 1.0]);
    let q_values: Vec<f64> = report.rows.iter().map(|row| row.q_value).collect();
    assert_eq!(q_values, vec![0.6000000000000001, 1.0, 1.0]);
    assert!(
        p_values
            .iter()
            .all(|p| p.is_finite() && *p > 0.0 && *p <= 1.0)
    );
    assert!(report.rows.iter().all(|row| row.seed == 7));
    assert!(
        report
            .rows
            .iter()
            .all(|row| row.window.end - row.window.start == 8)
    );
}

#[test]
fn window_longer_than_series_is_a_data_error() {
    let input = Table::from([
        (
            "X".to_string(),
            Column::Discrete((0..10).map(|i| i % 4).collect()),
        ),
        (
            "Y".to_string(),
            Column::Discrete((0..10).map(|i| (i + 1) % 4).collect()),
        ),
    ]);
    let mut config = base_config();
    config.window = Some(11);
    let message = expect_data(analyze(&input, &config));
    assert!(message.contains("window"), "{message}");
}

fn continuous_input(length: usize) -> Table {
    let (source, target) = common::continuous_data(length);
    Table::from([
        ("X".to_string(), Column::Continuous(source)),
        ("Y".to_string(), Column::Continuous(target)),
    ])
}

fn assert_continuous_row(estimator: Estimator) {
    let input = continuous_input(32);
    let mut config = base_config();
    config.estimator = estimator;
    config.surrogates = 3;
    let first = analyze(&input, &config).expect("continuous analyze");
    let second = analyze(&input, &config).expect("repeat continuous analyze");
    assert_eq!(first, second);
    assert_eq!(first.rows.len(), 1);
    let row = &first.rows[0];
    assert_eq!(row.estimator, estimator);
    assert_eq!(row.window, WindowBounds { start: 0, end: 32 });
    assert!(row.estimate.is_finite());
    assert!(row.p_value.is_finite() && row.p_value > 0.0 && row.p_value <= 1.0);
    assert!(row.q_value.is_finite() && row.q_value > 0.0 && row.q_value <= 1.0);
}

#[test]
fn continuous_estimators_produce_numeric_rows() {
    assert_continuous_row(Estimator::Ordinal);
    assert_continuous_row(Estimator::Kernel);
    assert_continuous_row(Estimator::Ksg);
}

#[test]
fn same_seed_discrete_analysis_is_deterministic() {
    let input = Table::from([
        (
            "X".to_string(),
            Column::Discrete((0..40).map(|i| (i * 3 + 1) % 4).collect()),
        ),
        (
            "Y".to_string(),
            Column::Discrete((0..40).map(|i| (i * 5 + 2) % 4).collect()),
        ),
    ]);
    let mut config = base_config();
    config.window = Some(16);
    config.hop = Some(8);
    config.surrogates = 9;
    let first = analyze(&input, &config).expect("first analyze");
    let second = analyze(&input, &config).expect("second analyze");
    assert_eq!(first, second);
}
