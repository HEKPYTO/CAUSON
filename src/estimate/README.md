# Causon Estimate

## Adapter

The `estimate` module adapts discrete transfer entropy from `infomeasure =0.7.0` with `ndarray 0.17`.

- The adapter calls `TransferEntropy::new_discrete_mle`.
- `lags[0]` is the source history lag and `lags[1]` is the target history lag.
- Step size is `1`.
- The result is the MLE transfer entropy estimate recorded in `WindowResult::estimate`.

Only the `discrete` estimator is supported. `analyze` rejects `ordinal`, `kernel`, and `ksg` with a usage error before estimation.

## Guards and Normalization

- A series too short to form any embedding rows returns a `Data` error.
- A non-finite estimate returns a `Data` error.
- A resulting `-0.0` is normalized to `0.0`.
- No surrogate computation runs; the estimate is a single point value.

## Verification

- A parity test covers asymmetric lags.
- A fixed-seed direction test uses 50,000 samples and asserts `TE(X->Y) > 5 * TE(Y->X)`.

## Error Mapping

| Condition | Variant | Exit code |
| --- | --- | --- |
| No embedding rows from a short series | `Data` | `1` |
| Non-finite estimate | `Data` | `1` |
| Unsupported estimator | `Usage` | `2` |

See [error/README.md](../error/README.md) for display format and exit codes and [report/README.md](../report/README.md) for report fields.

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [Input reference](../input/README.md)
- [CLI reference](../cli/README.md)
