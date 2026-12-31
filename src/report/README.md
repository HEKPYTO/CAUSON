# Causon Reports

## WindowResult Schema

`WindowResult` is one window record in JSONL schema `v:1`. Fields serialize in this order:

| Field | Type | Value |
| --- | --- | --- |
| `v` | integer | Schema version, `1` |
| `window` | object | `start` and `end` observation indices |
| `source` | string | Source column name |
| `target` | string | Target column name |
| `measure` | string | `transfer_entropy` |
| `estimator` | string | `discrete`, `ordinal`, `kernel`, or `ksg` |
| `lags` | array of two integers | Source history lag and target history lag |
| `surrogates` | integer | Configured surrogate count |
| `seed` | integer | Configured seed |
| `alpha` | number | Significance threshold |
| `estimate` | number | MLE transfer entropy estimate |
| `p_value` | number | Numeric `f64` empirical surrogate p-value |
| `q_value` | number | Numeric `f64` Benjamini-Hochberg adjusted value |

`window` has fields `start` and `end`. For the full-series window, `window` is `{"start":0,"end":n}` where `n` is the selected column length.

## Numeric p and q Values

`p_value` and `q_value` are numeric `f64` fields serialized as JSON numbers. Valid `analyze` output always populates both.

- `p_value` is `(1 + count(surrogate >= observed)) / (surrogates + 1)`, computed from default circular-shift surrogate estimates, with p in `(0, 1]`.
- `q_value` is adjusted with Benjamini-Hochberg FDR across the window family. Currently one full-series window is produced, so `q_value` equals `p_value` for the row.

See [stats/README.md](../stats/README.md) for the adjustment formula and examples and [surrogate/README.md](../surrogate/README.md) for the null generators.

## Schema Example

Schema `v:1` with numeric `p_value` and `q_value`:

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":1.0,"q_value":1.0}
```

## Report

`Report` holds `Vec<WindowResult>`. `Report::to_jsonl()` produces one compact JSON object per line in field order above. For non-empty reports, output ends with a newline. An empty report serializes to an empty string.

Valid `causon analyze` output is one full-series `WindowResult` row with `estimate` from `infomeasure` MLE transfer entropy, `p_value` from the default circular-shift surrogates, and `q_value` from Benjamini-Hochberg FDR. Analysis assumes stationary series. Results report directed information, not proof of causation.

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Error reference](../error/README.md)
- [Input reference](../input/README.md)
- [Estimate reference](../estimate/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Stats reference](../stats/README.md)
