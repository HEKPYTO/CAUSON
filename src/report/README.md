# Causon Reports

## WindowResult Schema

`WindowResult` is one window record in JSONL schema `v:1`. Fields serialize in this order:

| Field | Type | Value |
| --- | --- | --- |
| `v` | integer | Schema version, `1` |
| `window` | object | Half-open `[start, end)` observation indices |
| `source` | string | Source column name |
| `target` | string | Target column name |
| `measure` | string | `transfer_entropy` |
| `estimator` | string | `discrete`, `ordinal`, `kernel`, or `ksg` |
| `lags` | array of two integers | Configured source history lag and target history lag |
| `surrogates` | integer | Configured surrogate count |
| `seed` | integer | Configured seed |
| `alpha` | number | Significance threshold |
| `estimate` | number | Transfer entropy estimate for the window |
| `p_value` | number | Numeric `f64` empirical surrogate p-value |
| `q_value` | number | Numeric `f64` Benjamini-Hochberg adjusted value |

`window` has fields `start` and `end`. Bounds are half-open: the window covers observation indices `start..end`. For a full-series analysis, `window` is `{"start":0,"end":n}` where `n` is the selected column length. Rolling analysis emits one row per complete window in increasing start order; trailing incomplete windows are omitted. A window longer than the series is a data error.

`lags` records the configured source and target history lag pair for every estimator. For `ksg`, the estimator ignores configured lags, history, and step; output records the configured lags and shows no lag sensitivity.

## Numeric p and q Values

`p_value` and `q_value` are numeric `f64` fields serialized as JSON numbers. Valid `analyze` output always populates both.

- `p_value` is `(1 + count(surrogate >= observed)) / (surrogates + 1)`, computed from seeded surrogate estimates, with p in `(0, 1]`.
- `q_value` is adjusted with Benjamini-Hochberg FDR across the window family. A full-series report has one row, so `q_value` equals `p_value`; a multi-window report applies the adjustment across all rows.

See [stats/README.md](../stats/README.md) for the adjustment formula and examples and [surrogate/README.md](../surrogate/README.md) for the null generators.

## JSONL

`Report::to_jsonl()` produces one compact JSON object per line in field order above. For non-empty reports, output ends with a newline. An empty report serializes to an empty string.

Schema `v:1` example with numeric `p_value` and `q_value`:

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":1.0,"q_value":1.0}
```

## Table

`Report::to_table()` produces deterministic TSV with this header followed by one row per complete window:

```text
window_start	window_end	source	target	measure	estimator	lags	surrogates	seed	alpha	estimate	p_value	q_value
```

- `window_start` and `window_end` are half-open window indices.
- `lags` use `L,K` format.
- `estimator` is lowercase.
- Numeric fields use `Display` formatting, with `f64` values formatted by the standard `f64` `Display` implementation.
- The header and every data row end with a trailing newline.

Example TSV output for a deterministic alternating X/Y CSV with 12 rows and options `--window 4 --hop 4 --seed 7 --format table`:

```text
window_start	window_end	source	target	measure	estimator	lags	surrogates	seed	alpha	estimate	p_value	q_value
0	4	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
4	8	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
8	12	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
```

## Report

`Report` holds `Vec<WindowResult>`. `Report::to_jsonl()` emits schema `v:1` JSONL and `Report::to_table()` emits the deterministic TSV format. Valid `causon analyze` output contains one row per complete window, with `estimate` from the selected estimator, `p_value` from seeded surrogates, and `q_value` from Benjamini-Hochberg FDR across the window family. Analysis assumes stationary series. Results report directed information, not proof of causation.

## Related Documentation

- [Project README](../../README.md)
- [Library source overview](../README.md)
- [CLI reference](../cli/README.md)
- [Error reference](../error/README.md)
- [Input reference](../input/README.md)
- [Estimate reference](../estimate/README.md)
- [Window reference](../window/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Stats reference](../stats/README.md)
