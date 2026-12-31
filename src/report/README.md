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
| `p_value` | number or `null` | Seeded surrogate p-value; `null` when absent |
| `q_value` | number or `null` | Benjamini-Hochberg adjusted value; `null` when absent |

`window` has fields `start` and `end`. For the full-series window, `window` is `{"start":0,"end":n}` where `n` is the selected column length.

## Optional p and q Values

`p_value` and `q_value` are `Option<f64>` fields:

- When surrogate results are absent, both serialize as JSON `null`.
- When surrogate results are present, both serialize as JSON numbers.

Current `causon analyze` output performs no surrogate computation. Both fields serialize as `null`, and `surrogates` records the configured count.

## Schema Examples

Schema `v:1` with numeric `p_value` and `q_value`:

```json
{"v":1,"window":{"start":0,"end":500},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":7,"alpha":0.05,"estimate":1.038657,"p_value":0.01,"q_value":0.02}
```

Current `causon analyze` output with `null` values:

```json
{"v":1,"window":{"start":0,"end":500},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":7,"alpha":0.05,"estimate":1.038657,"p_value":null,"q_value":null}
```

## Report

`Report` holds `Vec<WindowResult>`. `Report::to_jsonl()` produces one compact JSON object per line in field order above. For non-empty reports, output ends with a newline.

Current `causon analyze` output is one full-series `WindowResult` row with `estimate` from `infomeasure` MLE transfer entropy and `p_value` and `q_value` equal to `null`.

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Error reference](../error/README.md)
- [Input reference](../input/README.md)
- [Estimate reference](../estimate/README.md)
