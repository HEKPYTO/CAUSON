# surrogate

Seeded null generators for discrete and continuous analysis. Implemented in [`mod.rs`](mod.rs).

## Null generators

| Function | Used by | Role |
| --- | --- | --- |
| `circular_shift_indices(len, count, seed)` | Public helper; `analyze` uses the same sequence | Draws seeded nonzero offsets in `1..len` |
| `circular_shift(values, shift)` | `analyze` with `discrete` | Left-rotates `i32` values by `shift % len` |
| `block_shuffle(values, block_len, seed)` | Library use only | Shuffles contiguous blocks with `StdRng` seeded by `seed` |
| `iaaft_surrogate(values, seed)` | `analyze` with `ordinal`, `kernel`, `ksg` | Generates a deterministic finite IAAFT surrogate preserving the sample multiset |

`block_shuffle` is available in the public library and is not the default `analyze` null for any estimator. `circular_shift_indices` remains public; discrete `analyze` consumes lazy shift offsets from the same `StdRng` draw sequence internally without changing RNG draw order.

## Seeding in analysis

`analyze` assigns each window a zero-based index in emission order. The window base seed is `seed + window_index * 0x9E3779B97F4A7C15` using wrapping `u64` arithmetic. The first window therefore uses the configured `seed` unchanged. `Config::validate` limits the configured seed to `0` through `9,007,199,254,740,991` (2^53 - 1, `MAX_SEED`), while per-window base seed arithmetic remains wrapping `u64`. Report rows record the configured `seed`, not the per-window base seed.

- `discrete`: consumes lazy shift offsets internally with the same `StdRng` draw sequence as `circular_shift_indices(window_len, surrogates, base_seed)` and uses them in offset order.
- `ordinal`, `kernel`, and `ksg`: surrogate index `i` uses seed `splitmix64(base_seed ^ ((i + 1) * 0xBF58476D1CE4E5B9))` with wrapping arithmetic, passed to `iaaft_surrogate`. All three estimators use the same IAAFT null generator.

Surrogate counts are limited to 1 through 1,000,000 inclusive by `Config::validate`. The public constant `MAX_SURROGATES` (`1_000_000`) is re-exported from the crate root. The functions in this module do not enforce that upper bound directly.

## Discrete circular shift

`circular_shift_indices(len: usize, count: usize, seed: u64) -> Result<Vec<usize>, CausonError>`

- Rejects `len < 2` with `CausonError::Data` before checking `count`. With `len >= 2` and `count == 0`, returns an empty vector.
- Returns `count` offsets drawn uniformly from `1..len` using `StdRng` seeded with `seed`. Every offset is nonzero and less than `len`.
- Same `len`, `count`, and `seed` produce the same offsets. A different seed can change the offsets when `count > 0` and `len > 2`. With `len == 2`, the only possible offset is `1` for every seed.

`circular_shift(values: &[i32], shift: usize) -> Vec<i32>`

- Returns a left rotation by `shift % values.len()`.
- An empty input returns an empty vector. No error is returned.

Examples:

| Call | Result |
| --- | --- |
| `circular_shift(&[1, 2, 3, 4], 1)` | `[2, 3, 4, 1]` |
| `circular_shift(&[1, 2, 3, 4], 4)` | `[1, 2, 3, 4]` |
| `circular_shift(&[], 3)` | `[]` |

Default discrete `analyze` consumes lazy circular-shift offsets internally with the same seeded sequence as `circular_shift_indices`. It rotates the source relative to the fixed target, computes one surrogate estimate at a time, and counts estimates greater than or equal to the observed estimate. No surrogate series are stored together.

## Continuous IAAFT surrogate

`iaaft_surrogate(values: &[f64], seed: u64) -> Result<Vec<f64>, CausonError>`

- Generates a deterministic IAAFT (iterative amplitude adjusted Fourier transform) surrogate for the `ordinal`, `kernel`, and `ksg` estimators.
- Preserves the exact sample multiset of the input values.
- Approximates the original FFT amplitude spectrum. In each iteration, spectrum bins are rescaled to the original amplitude, keeping the existing complex angle where the magnitude is nonzero. Inverse FFT yields real values, rank-mapping assigns the sorted input values, and forward FFT recomputes the spectrum.
- Runs at most 100 iterations. The loop stops when the largest amplitude deviation is at most `1e-8 * max(max_original_amplitude, 1.0)`.
- Initializes the ordering with a deterministic shuffle using `StdRng` seeded by `seed`. Different seeds can change the surrogate for non-constant series. Constant series, including all-zero and single-element series, return a copy unchanged for every seed.
- Empty input or any non-finite input value returns `CausonError::Data`. Output values are finite.
- Same input and seed produce the same output.

Continuous analysis computes one IAAFT surrogate of the source for each surrogate index, estimates it against the fixed target, and rejects a non-finite surrogate estimate with `CausonError::Data`.

## Block shuffle

`block_shuffle(values: &[i32], block_len: usize, seed: u64) -> Result<Vec<i32>, CausonError>`

- Splits `values` into contiguous blocks of `block_len` elements, including a final partial block when the length is not divisible by `block_len`.
- Shuffles the blocks with `StdRng` seeded with `seed`.
- Returns `CausonError::Data` when `block_len == 0`, before checking for empty input.
- Returns an empty vector for empty input when `block_len > 0`.
- Repeated calls with the same input, `block_len`, and `seed` return the same result.
- A block length that covers the whole series leaves the series unchanged because there is one block.
- This generator is not used by `analyze`.

## Errors

| Function | Condition | Variant | Exit code |
| --- | --- | --- | --- |
| `circular_shift_indices` | `len < 2` | `Data` | `1` |
| `block_shuffle` | `block_len == 0` | `Data` | `1` |
| `iaaft_surrogate` | Empty input or non-finite input value | `Data` | `1` |

`circular_shift` returns no error.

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

## Related documentation

- [Project README](../../README.md)
- [Source overview](../README.md)
- [Error reference](../error/README.md)
- [Estimate reference](../estimate/README.md)
- [Stats reference](../stats/README.md)
- [CLI reference](../cli/README.md)
