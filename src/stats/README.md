# stats

Empirical surrogate p-values and Benjamini-Hochberg false discovery rate adjustment. Implemented in [`mod.rs`](mod.rs).

## Empirical p-value

`empirical_p_value(exceedances: usize, surrogates: usize) -> Result<f64, CausonError>` computes:

`(1 + exceedances) / (surrogates + 1)`

- `exceedances` is the count of surrogate estimates greater than or equal to the observed estimate.
- `surrogates` is the configured surrogate count.
- The result lies in `(0, 1]`.
- Returns `CausonError::Data` when `surrogates == 0` or `exceedances > surrogates`.

Examples:

| Call | Result |
| --- | --- |
| `empirical_p_value(0, 3)` | `0.25` |
| `empirical_p_value(3, 3)` | `1.0` |
| `empirical_p_value(4, 3)` | `Data` error |
| `empirical_p_value(0, 0)` | `Data` error |

## Benjamini-Hochberg adjustment

`benjamini_hochberg(p_values: &[f64]) -> Result<Vec<f64>, CausonError>` adjusts p-values across a family.

- An empty slice returns an empty vector.
- Each p-value must be finite and lie in `(0, 1]`. Any non-finite or out-of-range value returns `CausonError::Data`.
- Values are sorted in stable ascending order. Ties keep their input order.
- For `m` p-values sorted as `p_1 <= ... <= p_m`, adjusted values are `q_i = min(1.0, min_{j >= i} (m * p_j) / j)`, computed step-up from the largest index.
- The returned vector preserves the original input order.

Examples:

| Input `p_values` | Result |
| --- | --- |
| `[0.0625, 0.125, 0.25, 0.5]` | `[0.25, 0.25, 0.3333333333333333, 0.5]` |
| `[0.5, 0.0625, 0.25, 0.125]` | `[0.5, 0.25, 0.3333333333333333, 0.25]` |

## Usage in analysis

`analyze` computes one empirical p-value per window from seeded surrogates. `discrete` uses circular-shift surrogates. `ordinal`, `kernel`, and `ksg` use IAAFT surrogates. Exceedances count surrogate estimates greater than or equal to the observed estimate.

Benjamini-Hochberg adjustment is applied across the report's window family. A single full-series window yields `q_value` equal to `p_value`. A rolling report with multiple rows adjusts across all rows.

## Calibration

Null calibration runs 100 independent trials per estimator at alpha `0.05` with fixed deterministic seeds and deterministic output. False positives are rows with `p_value <= 0.05`. Each estimator is bounded at 9 or fewer false positives (binomial bound).

| Estimator | Trials | Alpha | False positives | Bound |
| --- | --- | --- | --- | --- |
| `discrete` | 100 | 0.05 | 8 | <= 9 |
| `ordinal` | 100 | 0.05 | 5 | <= 9 |
| `kernel` | 100 | 0.05 | 2 | <= 9 |
| `ksg` | 100 | 0.05 | 1 | <= 9 |

Run the calibration check from the repository root (tens of seconds depending on hardware):

```bash
cargo test --locked --test calibration -- --nocapture
```

## Errors

| Function | Condition | Variant | Exit code |
| --- | --- | --- | --- |
| `empirical_p_value` | `surrogates == 0` | `Data` | `1` |
| `empirical_p_value` | `exceedances > surrogates` | `Data` | `1` |
| `benjamini_hochberg` | Any p-value non-finite or outside `(0, 1]` | `Data` | `1` |

## Example

```rust
use causon::stats::{benjamini_hochberg, empirical_p_value};

let p = empirical_p_value(0, 3).expect("valid counts");
assert_eq!(p, 0.25);

let q = benjamini_hochberg(&[0.0625, 0.125, 0.25, 0.5]).expect("valid p-values");
assert_eq!(q, vec![0.25, 0.25, 0.3333333333333333, 0.5]);
```

## Related documentation

- [Project README](../../README.md)
- [Source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Error reference](../error/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Window reference](../window/README.md)
- [Report reference](../report/README.md)
