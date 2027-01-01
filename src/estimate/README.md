# estimate

Transfer entropy adapters over `infomeasure =0.7.0` and `ndarray 0.17` for the four supported estimators.

The module is internal to the crate and is not re-exported. `analyze` calls it through `estimate_series` after selecting columns with the required kind. Implementation is in [`mod.rs`](mod.rs).

## Adapters

| Estimator | Column kind | Fixed parameters | Lags | Minimum length |
| --- | --- | --- | --- | --- |
| `discrete` | `ColumnKind::Discrete` (`i32`) | `TransferEntropy::new_discrete_mle` with step `1` | `lags[0]` is source history and `lags[1]` is target history. Configured lags apply. | `max(L, K) + 1` |
| `ordinal` | `ColumnKind::Continuous` (`f64`) | Order `3`, step `1`, stable `true` | Configured history lags apply. | `max(L, K) + 3` |
| `kernel` | `ColumnKind::Continuous` (`f64`) | Box kernel with bandwidth `1.0`, step `1` | Configured history lags apply. | `max(L, K) + 3` |
| `ksg` | `ColumnKind::Continuous` (`f64`) | `k=3`, noise `0.0`, `infomeasure 0.7.0` | Ignores configured lags, history, and step. Output records configured lags and has no lag sensitivity. | `max(L, K) + 5` |

For `discrete`, `lags[0]` is the source history lag and `lags[1]` is the target history lag. Every report row records the configured lag pair `[L, K]`. For `ksg`, the estimator output records configured lags but does not vary with them. The shared length guard still uses `max(L, K) + 5`.

Each estimator returns one point estimate per window in `WindowResult::estimate`. No surrogate computation runs in this module. Each window estimate is a single point value.

## Guards and normalization

- Source and target slices must have equal length. A mismatch returns `CausonError::Data`.
- The adapter's length guard rejects zero lags with `CausonError::Data`. Public `analyze` calls `Config::validate` first, which rejects zero lags with `CausonError::Usage`.
- The series length must be at least `max(L, K) + extra`, where `extra` is `1` for `discrete`, `3` for `ordinal` and `kernel`, and `5` for `ksg`. Shorter series or windows return `CausonError::Data` with the series length and configured lags in the message.
- At the `analyze` boundary, a column whose kind does not match the estimator returns `CausonError::Data`.
- A non-finite estimate returns `CausonError::Data`. Any zero result, including `-0.0`, is normalized to `0.0`.

## Tests

Parity tests compare the adapters with `infomeasure 0.7.0` at asymmetric lags where supported and at fixed lags for `ksg`. Length-guard tests check each estimator's minimum length formula.

A fixed-seed `discrete` direction test uses 50,000 samples and asserts `TE(X->Y) > 5 * TE(Y->X)` and `TE(X->Y) > 0.05`.

Null calibration covers 100 independent trials per estimator at alpha `0.05` with fixed deterministic seeds and bounds false positives at 9 or fewer per estimator. Measured counts are in [stats/README.md](../stats/README.md).

## Error mapping

| Condition | Variant | Exit code |
| --- | --- | --- |
| Series shorter than the estimator minimum length | `Data` | `1` |
| Source and target lengths differ | `Data` | `1` |
| Wrong column kind for the estimator at the `analyze` boundary | `Data` | `1` |
| Non-finite estimate | `Data` | `1` |

See [error/README.md](../error/README.md) for display format and exit codes, [input/README.md](../input/README.md) for column kinds, [window/README.md](../window/README.md) for per-window evaluation, and [report/README.md](../report/README.md) for report fields.

## Related documentation

- [Project README](../../README.md)
- [Source overview](../README.md)
- [Input reference](../input/README.md)
- [CLI reference](../cli/README.md)
- [Window reference](../window/README.md)
- [Stats reference](../stats/README.md)
- [Surrogate reference](../surrogate/README.md)
