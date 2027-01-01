use causon::{Column, Config, Estimator, OutputFormat, Report, Table, analyze};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

fn assert_calibration(label: &str, reports: &[Report]) {
    let false_positives = reports
        .iter()
        .filter(|report| report.rows[0].p_value <= 0.05)
        .count();
    println!(
        "calibration estimator={label} trials=100 false_positives={false_positives} alpha=0.05 bound=9"
    );
    assert!(
        false_positives <= 9,
        "calibration {label}: false positives {false_positives} exceed bound 9"
    );
}

fn discrete_trial(index: u64) -> Report {
    let mut rng = StdRng::seed_from_u64(9000 + index);
    let source: Vec<i32> = (0..200).map(|_| rng.gen_range(0..4)).collect();
    let target: Vec<i32> = (0..200).map(|_| rng.gen_range(0..4)).collect();
    let table = Table::from([
        ("X".to_string(), Column::Discrete(source)),
        ("Y".to_string(), Column::Discrete(target)),
    ]);
    let config = Config {
        source: "X".to_string(),
        target: "Y".to_string(),
        window: None,
        hop: None,
        estimator: Estimator::Discrete,
        lags: [1, 1],
        surrogates: 199,
        alpha: 0.05,
        seed: 10000 + index,
        format: OutputFormat::Jsonl,
    };
    analyze(&table, &config).expect("null analyze")
}

fn continuous_trial(estimator: Estimator, index: u64) -> Report {
    let mut rng = StdRng::seed_from_u64(30000 + index);
    let source: Vec<f64> = (0..100)
        .map(|_| (0..12).map(|_| rng.r#gen::<f64>()).sum::<f64>() - 6.0)
        .collect();
    let target: Vec<f64> = (0..100)
        .map(|_| (0..12).map(|_| rng.r#gen::<f64>()).sum::<f64>() - 6.0)
        .collect();
    let table = Table::from([
        ("X".to_string(), Column::Continuous(source)),
        ("Y".to_string(), Column::Continuous(target)),
    ]);
    let config = Config {
        source: "X".to_string(),
        target: "Y".to_string(),
        window: None,
        hop: None,
        estimator,
        lags: [1, 1],
        surrogates: 99,
        alpha: 0.05,
        seed: 31000 + index,
        format: OutputFormat::Jsonl,
    };
    analyze(&table, &config).expect("null analyze")
}

#[test]
fn independent_null_trials_respect_false_positive_bound_for_discrete() {
    let reports: Vec<Report> = (0..100u64).map(discrete_trial).collect();
    assert_calibration("discrete", &reports);
}

#[test]
fn independent_null_trials_respect_false_positive_bound_for_ordinal() {
    let reports: Vec<Report> = (0..100u64)
        .map(|index| continuous_trial(Estimator::Ordinal, index))
        .collect();
    assert_calibration("ordinal", &reports);
}

#[test]
fn independent_null_trials_respect_false_positive_bound_for_kernel() {
    let reports: Vec<Report> = (0..100u64)
        .map(|index| continuous_trial(Estimator::Kernel, index))
        .collect();
    assert_calibration("kernel", &reports);
}

#[test]
fn independent_null_trials_respect_false_positive_bound_for_ksg() {
    let reports: Vec<Report> = (0..100u64)
        .map(|index| continuous_trial(Estimator::Ksg, index))
        .collect();
    assert_calibration("ksg", &reports);
}
