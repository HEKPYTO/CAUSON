use causon::{Column, Config, Estimator, OutputFormat, Table, analyze};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

fn base_config(source: &str, target: &str) -> Config {
    Config {
        source: source.to_string(),
        target: target.to_string(),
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

#[test]
fn forward_transfer_entropy_dominates_reverse_by_more_than_five_times() {
    let n = 50_000;
    let mut rng = StdRng::seed_from_u64(7);
    let mut x: Vec<i32> = Vec::with_capacity(n);
    let mut y: Vec<i32> = Vec::with_capacity(n);
    let mut prev_x: i32 = 0;
    let mut prev_y: i32 = 0;
    for _ in 0..n {
        let xv: i32 = rng.gen_range(0..4);
        let yv: i32 = if rng.gen_bool(0.85) {
            (prev_x + 1) % 4
        } else {
            prev_y
        };
        x.push(xv);
        y.push(yv);
        prev_x = xv;
        prev_y = yv;
    }
    let input = Table::from([
        ("X".to_string(), Column::Discrete(x)),
        ("Y".to_string(), Column::Discrete(y)),
    ]);
    let forward_config = base_config("X", "Y");
    let reverse_config = base_config("Y", "X");
    let forward = analyze(&input, &forward_config).expect("forward analyze");
    let reverse = analyze(&input, &reverse_config).expect("reverse analyze");
    let forward_estimate = forward.rows[0].estimate;
    let reverse_estimate = reverse.rows[0].estimate;
    assert!(
        forward_estimate > 5.0 * reverse_estimate,
        "forward {forward_estimate} reverse {reverse_estimate}"
    );
    assert!(forward_estimate > 0.05, "{forward_estimate}");
}
