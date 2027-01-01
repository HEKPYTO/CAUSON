# Causon Surrogate

Seeded null generators for discrete and continuous analysis. `circular_shift_indices` and `circular_shift` implement the discrete circular-shift null. `block_shuffle` is an additional seeded library null generator. `iaaft_surrogate` implements the continuous IAAFT null used by the ordinal, kernel, and KSG estimators.

## Discrete Circular Shift

`circular_shift_indices(len: usize, count: usize, seed: u64) -> Result<Vec<usize>, CausonError>`

- Returns `count` nonzero offsets drawn uniformly from `1..len`.
- Random offsets use `StdRng` seeded with `seed`; the same `len`, `count`, and `seed` produce the same offsets, and a different seed can change the offsets when `count > 0` and `len > 2` (`len` 2 forces offset 1 for every seed).
- Returns `CausonError::Data` when `len < 2`.
- Returns an empty vector when `count == 0`.
- Every returned offset is nonzero and less than `len`.

Default discrete `analyze` calls this function with the configured surrogate count and seed per window. It rotates the source relative to the fixed target, one surrogate series at a time, with none stored together.

### Rotation

`circular_shift(values: &[i32], shift: usize) -> Vec<i32>`

- Returns a left rotation of `values` by `shift % values.len()`.
- An empty input returns an empty vector.
- Shift values are reduced modulo the length.
- No error is returned.

Examples:

| Call | Result |
| --- | --- |
| `circular_shift(&[1, 2, 3, 4], 1)` | `[2, 3, 4, 1]` |
| `circular_shift(&[1, 2, 3, 4], 4)` | `[1, 2, 3, 4]` |
| `circular_shift(&[], 3)` | `[]` |

## Continuous IAAFT Surrogate

`iaaft_surrogate(values: &[f64], seed: u64) -> Result<Vec<f64>, CausonError>`

- Generates a deterministic IAAFT (iterative amplitude adjusted Fourier transform) surrogate of the source series for the `ordinal`, `kernel`, and `ksg` estimators.
- Preserves the exact sample multiset of the input values.
- Approximates the original FFT amplitude spectrum.
- Runs at most 100 iterations.
- Uses deterministic seeded shuffling derived from `seed`, with continuous seed mixing through splitmix64.
- Produces finite values; failed generation or a non-finite value returns `CausonError::Data`.
- Same input and seed produce the same surrogate; changing the seed changes the surrogate for non-constant series; constant series produce identical surrogates for any seed.

Continuous analysis computes IAAFT surrogates of the source for each window and rejects a non-finite surrogate estimate with `CausonError::Data`.

## Block Shuffle

`block_shuffle(values: &[i32], block_len: usize, seed: u64) -> Result<Vec<i32>, CausonError>`

- Splits `values` into contiguous blocks of `block_len` elements, including a final partial block when the length is not divisible by `block_len`.
- Shuffles the blocks with `StdRng` seeded with `seed`.
- Returns `CausonError::Data` when `block_len == 0`.
- Returns an empty vector for empty input.
- Repeated calls with the same input, `block_len`, and `seed` return the same result.

This generator is available in the library and is not the default `analyze` null.

## Errors

| Function | Condition | Variant | Exit code |
| --- | --- | --- | --- |
| `circular_shift_indices` | `len < 2` | `Data` | `1` |
| `block_shuffle` | `block_len == 0` | `Data` | `1` |
| `iaaft_surrogate` | Failed generation or non-finite value | `Data` | `1` |

## Example

```rust
use causon::surrogate::{block_shuffle, circular_shift, circular_shift_indices, iaaft_surrogate};

let shifts = circular_shift_indices(5, 3, 7).expect("valid length");
assert_eq!(shifts.len(), 3);
assert!(shifts.iter().all(|shift| (1..5).contains(shift)));

let rotated = circular_shift(&[1, 2, 3, 4], 1);
assert_eq!(rotated, vec![2, 3, 4, 1]);

let shuffled = block_shuffle(&[1, 2, 3, 4, 5], 2, 7).expect("valid block length");
assert_eq!(shuffled.len(), 5);

let surrogate = iaaft_surrogate(&[0.5, 1.25, 0.75, 2.0], 7).expect("valid input");
assert_eq!(surrogate.len(), 4);
```

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Error reference](../error/README.md)
- [Estimate reference](../estimate/README.md)
- [Window reference](../window/README.md)
- [Stats reference](../stats/README.md)
- [Report reference](../report/README.md)
