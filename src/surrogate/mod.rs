use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

use crate::error::CausonError;

pub(crate) fn circular_shift_offsets(
    len: usize,
    count: usize,
    seed: u64,
) -> Result<impl Iterator<Item = usize>, CausonError> {
    if len < 2 {
        return Err(CausonError::Data(
            "circular shift requires series length of at least 2".to_string(),
        ));
    }
    let mut rng = StdRng::seed_from_u64(seed);
    Ok((0..count).map(move |_| rng.gen_range(1..len)))
}

pub fn circular_shift_indices(
    len: usize,
    count: usize,
    seed: u64,
) -> Result<Vec<usize>, CausonError> {
    Ok(circular_shift_offsets(len, count, seed)?.collect())
}

pub fn circular_shift(values: &[i32], shift: usize) -> Vec<i32> {
    if values.is_empty() {
        return Vec::new();
    }
    let offset = shift % values.len();
    values
        .iter()
        .cycle()
        .skip(offset)
        .take(values.len())
        .copied()
        .collect()
}

pub fn block_shuffle(values: &[i32], block_len: usize, seed: u64) -> Result<Vec<i32>, CausonError> {
    if block_len == 0 {
        return Err(CausonError::Data(
            "block length must be greater than zero".to_string(),
        ));
    }
    if values.is_empty() {
        return Ok(Vec::new());
    }
    let mut blocks: Vec<&[i32]> = values.chunks(block_len).collect();
    let mut rng = StdRng::seed_from_u64(seed);
    blocks.shuffle(&mut rng);
    Ok(blocks.concat())
}

fn splitmix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

pub(crate) fn mix_seed(base: u64, index: u64) -> u64 {
    splitmix64(base ^ index.wrapping_add(1).wrapping_mul(0xBF58_476D_1CE4_E5B9))
}

pub fn iaaft_surrogate(values: &[f64], seed: u64) -> Result<Vec<f64>, CausonError> {
    if values.is_empty() {
        return Err(CausonError::Data(
            "IAAFT surrogate requires a nonempty series".to_string(),
        ));
    }
    if let Some(value) = values.iter().copied().find(|value| !value.is_finite()) {
        return Err(CausonError::Data(format!(
            "IAAFT surrogate requires finite values: {value}"
        )));
    }
    let len = values.len();
    if values.iter().all(|value| *value == values[0]) {
        return Ok(values.to_vec());
    }
    let max_abs = values
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let normalized: Vec<f64> = values.iter().map(|value| value / max_abs).collect();
    let mut planner = FftPlanner::<f64>::new();
    let forward = planner.plan_fft_forward(len);
    let inverse = planner.plan_fft_inverse(len);
    let mut original_buffer: Vec<Complex<f64>> = normalized
        .iter()
        .map(|value| Complex::new(*value, 0.0))
        .collect();
    forward.process(&mut original_buffer);
    let original_amplitude: Vec<f64> = original_buffer.iter().map(|value| value.norm()).collect();
    let max_amplitude = original_amplitude.iter().copied().fold(0.0_f64, f64::max);
    let tolerance = 1e-8 * max_amplitude;
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.total_cmp(right));
    let mut sorted_normalized = normalized.clone();
    sorted_normalized.sort_by(|left, right| left.total_cmp(right));
    let mut shuffled = normalized;
    let mut rng = StdRng::seed_from_u64(seed);
    shuffled.shuffle(&mut rng);
    let mut spectrum: Vec<Complex<f64>> = shuffled
        .iter()
        .map(|value| Complex::new(*value, 0.0))
        .collect();
    forward.process(&mut spectrum);
    let mut inverse_buffer: Vec<Complex<f64>> = vec![Complex::new(0.0, 0.0); len];
    let mut mapped: Vec<f64> = vec![0.0; len];
    let mut output: Vec<f64> = vec![0.0; len];
    let mut keyed: Vec<(f64, usize)> = Vec::with_capacity(len);
    for _ in 0..100 {
        for (index, slot) in inverse_buffer.iter_mut().enumerate() {
            let amplitude = original_amplitude[index];
            let current = spectrum[index];
            let magnitude = current.norm();
            *slot = if magnitude == 0.0 {
                Complex::new(amplitude, 0.0)
            } else {
                let factor = amplitude / magnitude;
                Complex::new(current.re * factor, current.im * factor)
            };
        }
        inverse.process(&mut inverse_buffer);
        keyed.clear();
        for (index, value) in inverse_buffer.iter().enumerate() {
            keyed.push((value.re, index));
        }
        keyed.sort_unstable_by(|left, right| left.0.total_cmp(&right.0).then(left.1.cmp(&right.1)));
        for (rank, &(_, index)) in keyed.iter().enumerate() {
            mapped[index] = sorted_normalized[rank];
            output[index] = sorted[rank];
        }
        for (value, slot) in mapped.iter().zip(spectrum.iter_mut()) {
            *slot = Complex::new(*value, 0.0);
        }
        forward.process(&mut spectrum);
        let deviation = spectrum
            .iter()
            .zip(&original_amplitude)
            .map(|(value, amplitude)| (value.norm() - amplitude).abs())
            .fold(0.0_f64, f64::max);
        if deviation <= tolerance {
            break;
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_offsets_match_golden_draw_vectors() {
        let first: Vec<usize> = circular_shift_offsets(8, 5, 7)
            .expect("first offsets")
            .collect();
        let second: Vec<usize> = circular_shift_offsets(3, 9, 42)
            .expect("second offsets")
            .collect();
        let third: Vec<usize> = circular_shift_offsets(16, 5, 7)
            .expect("third offsets")
            .collect();
        assert_eq!(first, vec![1, 3, 4, 7, 2]);
        assert_eq!(second, vec![2, 2, 2, 1, 2, 1, 1, 2, 1]);
        assert_eq!(third, vec![1, 5, 3, 9, 5]);
    }

    #[test]
    fn shift_offsets_lazy_iterator_consumes_in_order_and_range() {
        let mut offsets = circular_shift_offsets(5, 4, 99).expect("lazy offsets");
        assert_eq!(offsets.next(), Some(4));
        assert_eq!(offsets.next(), Some(2));
        assert_eq!(offsets.next(), Some(4));
        assert_eq!(offsets.next(), Some(1));
        assert_eq!(offsets.next(), None);

        let collected: Vec<usize> = circular_shift_offsets(5, 4, 99)
            .expect("collected offsets")
            .collect();
        assert_eq!(collected, vec![4, 2, 4, 1]);
        assert_eq!(collected.len(), 4);
        assert!(collected.iter().all(|&offset| (1..5).contains(&offset)));

        let repeat: Vec<usize> = circular_shift_offsets(5, 4, 99)
            .expect("repeat offsets")
            .collect();
        assert_eq!(collected, repeat);
    }
}
