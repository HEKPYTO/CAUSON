use causon::{Column, Config, Estimator, OutputFormat, Table, analyze};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

#[test]
fn independent_null_trials_respect_false_positive_bound() {
    let reports = (0..100u64)
        .map(|index| {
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
        })
        .collect::<Vec<_>>();
    let false_positives = reports
        .iter()
        .filter(|report| report.rows[0].p_value <= 0.05)
        .count();
    assert!(false_positives <= 9, "false positives: {false_positives}");
}
