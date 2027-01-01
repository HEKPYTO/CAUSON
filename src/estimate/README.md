# Causon Estimate

## Adapters

The `estimate` module adapts transfer entropy estimators from `infomeasure =0.7.0` with `ndarray 0.17`. All four estimators are supported with fixed parameters.

| Estimator | Column kind | Parameters | Notes |
| --- | --- | --- | --- |
| `discrete` | `ColumnKind::Discrete` (`i32`) | `TransferEntropy::new_discrete_mle` with `lags[0]` as source history, `lags[1]` as target history, step `1` | MLE transfer entropy; configured lags apply |
| `ordinal` | `ColumnKind::Continuous` (`f64`) | Order `3`, step `1`, stable `true`, configured history lags | Ordinal transfer entropy |
| `kernel` | `ColumnKind::Continuous` (`f64`) | Box kernel with bandwidth `1.0`, step `1`, configured history lags | Kernel transfer entropy |
| `ksg` | `ColumnKind::Continuous` (`f64`) | `k=3`, noise `0.0`, `infomeasure 0.7.0` | Ignores configured lags, history, and step; output records configured lags; no lag sensitivity |

For `discrete`, `lags[0]` is the source history lag and `lags[1]` is the target history lag. Every report row records the configured lag pair `[L, K]`. The KSG estimator ignores configured lags, history, and step, so KSG output records configured lags but does not vary with them.

Each estimator returns one point estimate per window and records it in `WindowResult::estimate`.

## Guards and Normalization

- A series too short to form embedding rows for the selected estimator or lags returns a `Data` error.
- A column whose kind does not match the estimator returns a `Data` error.
- A non-finite estimate returns a `Data` error.
- A resulting `-0.0` is normalized to `0.0`.
- No surrogate computation runs in the estimator; the estimate is a single point value per window.

## Verification

- A parity test covers asymmetric lags.
- A fixed-seed direction test uses 50,000 samples and asserts `TE(X->Y) > 5 * TE(Y->X)`.
- Null calibration covers 100 independent trials per estimator at alpha `0.05`, with false positives bounded at 9 or fewer.

## Error Mapping

| Condition | Variant | Exit code |
| --- | --- | --- |
| Short series or no embedding rows | `Data` | `1` |
| Wrong column kind for the estimator | `Data` | `1` |
| Non-finite estimate | `Data` | `1` |

See [error/README.md](../error/README.md) for display format and exit codes, [input/README.md](../input/README.md) for column kinds, [window/README.md](../window/README.md) for per-window evaluation, and [report/README.md](../report/README.md) for report fields.

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [Input reference](../input/README.md)
- [CLI reference](../cli/README.md)
- [Window reference](../window/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Stats reference](../stats/README.md)
