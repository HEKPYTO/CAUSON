use std::cmp::Ordering;

use causon::CausonError;
use causon::surrogate::iaaft_surrogate;
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

fn sample_series() -> Vec<f64> {
    vec![
        0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 0.15, 0.35, 0.55, 0.75, 0.95, 0.25,
    ]
}

fn magnitudes(values: &[f64]) -> Vec<f64> {
    let mut buffer: Vec<Complex<f64>> = values
        .iter()
        .map(|value| Complex::new(*value, 0.0))
        .collect();
    let mut planner = FftPlanner::<f64>::new();
    planner.plan_fft_forward(values.len()).process(&mut buffer);
    buffer.iter().map(|value| value.norm()).collect()
}

fn data_message<T: std::fmt::Debug>(result: Result<T, CausonError>) -> String {
    match result {
        Err(CausonError::Data(message)) => message,
        other => panic!("expected data error, got {other:?}"),
    }
}

fn rank_sequence(values: &[f64]) -> Vec<usize> {
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.total_cmp(right));
    values
        .iter()
        .map(|value| {
            sorted
                .iter()
                .position(|candidate| candidate.total_cmp(value) == Ordering::Equal)
                .expect("rank")
        })
        .collect()
}

fn relative_spectrum_deviation(input: &[f64], output: &[f64]) -> f64 {
    let max_abs = input
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let original: Vec<f64> = input.iter().map(|value| value / max_abs).collect();
    let surrogate: Vec<f64> = output.iter().map(|value| value / max_abs).collect();
    let original_spectrum = magnitudes(&original);
    let surrogate_spectrum = magnitudes(&surrogate);
    let max_original = original_spectrum.iter().copied().fold(0.0_f64, f64::max);
    let max_deviation = original_spectrum
        .iter()
        .zip(&surrogate_spectrum)
        .map(|(left, right)| (left - right).abs())
        .fold(0.0_f64, f64::max);
    max_deviation / max_original
}

#[test]
fn fixed_seed_output_is_deterministic() {
    let input = sample_series();
    let first = iaaft_surrogate(&input, 42).expect("first surrogate");
    let second = iaaft_surrogate(&input, 42).expect("second surrogate");
    assert_eq!(first, second);
    assert_ne!(iaaft_surrogate(&input, 43).expect("other seed"), first);
}

#[test]
fn fixed_seed_matches_pinned_vector() {
    let output = iaaft_surrogate(&sample_series(), 7).expect("pinned surrogate");
    assert_eq!(
        output,
        vec![
            0.2, 0.75, 0.8, 1.0, 0.7, 0.3, 0.6, 0.4, 0.95, 0.9, 0.55, 0.25, 0.15, 0.5, 0.35, 0.1
        ]
    );
}

#[test]
fn output_preserves_exact_sample_multiset() {
    let input = vec![0.7, -1.2, 3.4, 0.0, 5.5, -1.2, 2.2, 4.4, 0.7, -3.3];
    let output = iaaft_surrogate(&input, 99).expect("surrogate");
    let mut sorted_input = input.clone();
    sorted_input.sort_by(|left, right| left.total_cmp(right));
    let mut sorted_output = output.clone();
    sorted_output.sort_by(|left, right| left.total_cmp(right));
    assert_eq!(output.len(), input.len());
    assert_eq!(sorted_output, sorted_input);
    assert!(output.iter().all(|value| value.is_finite()));
}

#[test]
fn frequency_magnitude_and_marginal_stay_close_to_original() {
    let input = sample_series();
    let output = iaaft_surrogate(&input, 11).expect("surrogate");
    let original_spectrum = magnitudes(&input);
    let surrogate_spectrum = magnitudes(&output);
    let max_original = original_spectrum.iter().copied().fold(0.0_f64, f64::max);
    let max_deviation = original_spectrum
        .iter()
        .zip(&surrogate_spectrum)
        .map(|(left, right)| (left - right).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        max_deviation <= 0.05 * max_original.max(1.0),
        "deviation {max_deviation} original max {max_original}"
    );
    let input_sum = input.iter().sum::<f64>();
    let output_sum = output.iter().sum::<f64>();
    assert!((input_sum - output_sum).abs() <= 1e-12);
}

#[test]
fn extreme_scales_preserve_ranks_multiset_and_determinism() {
    let base = sample_series();
    let scales = [1e-300_f64, 1e-100, 1.0, 1e100, 1e300, 1e307];
    let mut reference_ranks: Option<Vec<usize>> = None;
    for scale in scales {
        let input: Vec<f64> = base.iter().map(|value| value * scale).collect();
        let first = iaaft_surrogate(&input, 42).expect("scaled surrogate");
        let second = iaaft_surrogate(&input, 42).expect("repeat scaled surrogate");
        assert_eq!(first, second, "scale {scale:e}");
        assert!(
            first.iter().all(|value| value.is_finite()),
            "scale {scale:e}"
        );
        let mut sorted_input = input.clone();
        sorted_input.sort_by(|left, right| left.total_cmp(right));
        let mut sorted_output = first.clone();
        sorted_output.sort_by(|left, right| left.total_cmp(right));
        assert_eq!(sorted_output, sorted_input, "scale {scale:e}");
        let current_ranks = rank_sequence(&first);
        match &reference_ranks {
            Some(reference) => assert_eq!(current_ranks, *reference, "scale {scale:e}"),
            None => reference_ranks = Some(current_ranks),
        }
        let deviation = relative_spectrum_deviation(&input, &first);
        assert!(deviation <= 0.05, "scale {scale:e} deviation {deviation}");
    }
}

#[test]
fn constant_and_zero_series_return_copies() {
    let constant = vec![2.5; 16];
    assert_eq!(iaaft_surrogate(&constant, 7).expect("constant"), constant);
    let zeros = vec![0.0; 16];
    assert_eq!(iaaft_surrogate(&zeros, 7).expect("zeros"), zeros);
    let single = vec![3.25];
    assert_eq!(iaaft_surrogate(&single, 7).expect("single"), single);
}

#[test]
fn empty_and_non_finite_inputs_are_data_errors() {
    let empty = data_message(iaaft_surrogate(&[], 7));
    assert!(empty.contains("empty"), "{empty}");
    let nan = data_message(iaaft_surrogate(&[0.0, f64::NAN, 1.0], 7));
    assert!(nan.contains("finite"), "{nan}");
    let infinity = data_message(iaaft_surrogate(&[0.0, f64::INFINITY], 7));
    assert!(infinity.contains("finite"), "{infinity}");
    let negative = data_message(iaaft_surrogate(&[0.0, f64::NEG_INFINITY], 7));
    assert!(negative.contains("finite"), "{negative}");
}
