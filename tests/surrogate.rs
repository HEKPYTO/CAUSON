use causon::CausonError;
use causon::surrogate::{block_shuffle, circular_shift, circular_shift_indices};

#[test]
fn circular_shift_indices_match_frozen_vector() {
    assert_eq!(
        circular_shift_indices(8, 5, 7).expect("circular shift indices"),
        vec![1, 3, 4, 7, 2]
    );
}

#[test]
fn circular_shift_indices_are_seed_deterministic_and_seed_sensitive() {
    let first = circular_shift_indices(8, 5, 7).expect("first indices");
    let repeat = circular_shift_indices(8, 5, 7).expect("repeat indices");
    let other = circular_shift_indices(8, 5, 8).expect("other indices");
    assert_eq!(first, repeat);
    assert_ne!(first, other);
}

#[test]
fn circular_shift_indices_zero_count_returns_empty() {
    assert_eq!(
        circular_shift_indices(8, 0, 7).expect("empty indices"),
        Vec::<usize>::new()
    );
}

#[test]
fn circular_shift_indices_reject_short_series() {
    assert!(matches!(
        circular_shift_indices(0, 1, 7),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        circular_shift_indices(1, 1, 7),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        circular_shift_indices(1, 0, 7),
        Err(CausonError::Data(_))
    ));
}

#[test]
fn circular_shift_rotates_left_and_wraps() {
    assert_eq!(circular_shift(&[1, 2, 3, 4], 0), vec![1, 2, 3, 4]);
    assert_eq!(circular_shift(&[1, 2, 3, 4], 1), vec![2, 3, 4, 1]);
    assert_eq!(circular_shift(&[1, 2, 3, 4], 3), vec![4, 1, 2, 3]);
    assert_eq!(circular_shift(&[1, 2, 3, 4], 4), vec![1, 2, 3, 4]);
    assert_eq!(circular_shift(&[1, 2, 3, 4], 5), vec![2, 3, 4, 1]);
    assert_eq!(circular_shift(&[1, 2, 3, 4], 13), vec![2, 3, 4, 1]);
}

#[test]
fn circular_shift_preserves_empty_input() {
    assert_eq!(circular_shift(&[], 0), Vec::<i32>::new());
    assert_eq!(circular_shift(&[], 7), Vec::<i32>::new());
}

#[test]
fn block_shuffle_matches_frozen_vector() {
    let values: Vec<i32> = (0..8).collect();
    assert_eq!(
        block_shuffle(&values, 3, 11).expect("block shuffle"),
        vec![6, 7, 3, 4, 5, 0, 1, 2]
    );
}

#[test]
fn block_shuffle_is_deterministic_and_permutes_values() {
    let values: Vec<i32> = (0..8).collect();
    let first = block_shuffle(&values, 3, 11).expect("first shuffle");
    let repeat = block_shuffle(&values, 3, 11).expect("repeat shuffle");
    let mut sorted = first.clone();
    sorted.sort_unstable();
    assert_eq!(first, repeat);
    assert_eq!(sorted, values);
}

#[test]
fn block_shuffle_preserves_series_when_block_covers_series() {
    assert_eq!(
        block_shuffle(&[4, 5, 6], 3, 9).expect("full block"),
        vec![4, 5, 6]
    );
    assert_eq!(
        block_shuffle(&[4, 5, 6], 10, 9).expect("oversized block"),
        vec![4, 5, 6]
    );
}

#[test]
fn block_shuffle_handles_empty_input_and_rejects_zero_block_len() {
    assert_eq!(
        block_shuffle(&[], 2, 9).expect("empty series"),
        Vec::<i32>::new()
    );
    assert!(matches!(
        block_shuffle(&[], 0, 9),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        block_shuffle(&[1, 2, 3], 0, 9),
        Err(CausonError::Data(_))
    ));
}
