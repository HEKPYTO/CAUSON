# Causon Reports

## WindowResult Schema

`WindowResult` is one window record in JSONL schema `v:1`. Fields appear in this order:

| Field | Type | Value |
| --- | --- | --- |
| `v` | integer | Schema version, `1` |
| `window` | object | `start` and `end` observation indices |
| `source` | string | Source column name |
| `target` | string | Target column name |
| `measure` | string | `transfer_entropy` |
| `estimator` | string | `discrete`, `ordinal`, `kernel`, or `ksg` |
| `lags` | array of two integers | Lag pair |
| `surrogates` | integer | Surrogate count |
| `seed` | integer | Surrogate seed |
| `alpha` | number | Significance threshold |
| `estimate` | number | Transfer entropy estimate |
| `p_value` | number | Seeded surrogate p-value |
| `q_value` | number | Benjamini-Hochberg adjusted value |

## Report

`Report` holds `Vec<WindowResult>`. `Report::to_jsonl()` returns compact JSONL with one record per line. For non-empty reports, output ends with a trailing newline.

## Schema Example

```json
{"v":1,"window":{"start":0,"end":500},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":7,"alpha":0.05,"estimate":1.038657,"p_value":0.01,"q_value":0.02}
```

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Current CLI Output

The report model and `Report::to_jsonl()` are defined in this module. The current `causon analyze` command validates configuration and exits `1` with a data error because no estimator pipeline is attached, so it does not emit report rows.

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [CLI reference](../cli/README.md)
