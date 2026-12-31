use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

use crate::error::CausonError;

pub fn circular_shift_indices(
    len: usize,
    count: usize,
    seed: u64,
) -> Result<Vec<usize>, CausonError> {
    if len < 2 {
        return Err(CausonError::Data(
            "circular shift requires series length of at least 2".to_string(),
        ));
    }
    if count == 0 {
        return Ok(Vec::new());
    }
    let mut rng = StdRng::seed_from_u64(seed);
    Ok((0..count).map(|_| rng.gen_range(1..len)).collect())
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
