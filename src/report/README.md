# report

Window result records and deterministic JSONL and TSV serialization. Implemented in [`mod.rs`](mod.rs).

## Schema v1

`WindowResult` is one window record in JSONL schema `v:1`. Fields serialize in this order. The machine-readable contract is [causon-v1.schema.json](../../schema/causon-v1.schema.json), a JSON Schema draft 2020-12 document with `$id` `urn:causon:schema:v1`. The schema lists the 13 required fields in output order, sets `additionalProperties` to `false`, and constrains values as shown. `SCHEMA_VERSION` is `1`.

| Field | Type | Value and schema constraint |
| --- | --- | --- |
| `v` | integer | Schema version `1` |
| `window` | object | Half-open `[start, end)` observation indices. Requires `start` and `end` integers `>= 0` and no additional properties. |
| `source` | string | Source column name, non-empty |
| `target` | string | Target column name, non-empty |
| `measure` | string | `transfer_entropy` |
| `estimator` | string | `discrete`, `ordinal`, `kernel`, or `ksg` |
| `lags` | array of two integers | Configured source history lag and target history lag. Each value `>= 1`. |
| `surrogates` | integer | Configured surrogate count `>= 1` |
| `seed` | integer | Configured seed `>= 0` |
| `alpha` | number | Significance threshold in `(0, 1)`. Finite in CLI validation. |
| `estimate` | number | Transfer entropy estimate for the window. Finite for valid `analyze` output. |
| `p_value` | number | Numeric `f64` empirical surrogate p-value in `(0, 1]` |
| `q_value` | number | Numeric `f64` Benjamini-Hochberg adjusted value in `(0, 1]` |

`window` has fields `start` and `end`. Bounds are half-open: a window covers observation indices `start..end`. For full-series analysis, `window` is `{"start":0,"end":n}` where `n` is the selected column length. Rolling analysis emits one row per complete window in increasing start order and omits trailing incomplete windows. A window longer than the series is a data error. Valid reports satisfy `window.end > window.start`. JSON Schema cannot express that inequality or exclude non-finite numbers.

`lags` records the configured source and target history lag pair for every estimator. Kernel applies configured lags for values 1 through 8. For `ksg`, the estimator ignores configured lags, history, and step. Output records the configured lags and shows no lag sensitivity.

The schema constrains `surrogates` to `>= 1`; `Config::validate` further limits it to 1,000,000 inclusive (`MAX_SURROGATES`).

## Numeric p and q values

`p_value` and `q_value` are numeric `f64` fields serialized as JSON numbers. Valid `analyze` output always populates both.

- `p_value` is `(1 + count(surrogate >= observed)) / (surrogates + 1)`, computed from seeded surrogate estimates, with `p_value` in `(0, 1]`.
- `q_value` is adjusted with Benjamini-Hochberg FDR across the window family. A full-series report has one row, so `q_value` equals `p_value`. A multi-window report applies the adjustment across all rows.

See [stats/README.md](../stats/README.md) for the adjustment formula and examples and [surrogate/README.md](../surrogate/README.md) for the null generators.

## JSONL

`Report::to_jsonl()` produces one compact JSON object per line in the field order above. Non-empty output ends with a newline. An empty report serializes to an empty string. Column names containing tab, carriage return, or newline are escaped in JSON strings.

Schema `v:1` example with numeric `p_value` and `q_value`:

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":1.0,"q_value":1.0}
```

## Table

`Report::to_table()` produces deterministic TSV with this header and one row per complete window. An empty report returns an empty string.

```text
window_start	window_end	source	target	measure	estimator	lags	surrogates	seed	alpha	estimate	p_value	q_value
```

- `window_start` and `window_end` are half-open window indices.
- `lags` use `L,K` format.
- `estimator` is lowercase.
- Numeric fields use `Display` formatting. `f64` values use the standard `f64` `Display` implementation.
- Table format requires source and target column names without tab, carriage return, or newline; `Config::validate` returns a usage error otherwise.
- The header and every data row end with a trailing newline.

Example output for a 12-row input where every `X` value is `0` and every `Y` value is `1`, analyzed with `--window 4 --hop 4 --seed 7 --format table`:

```text
window_start	window_end	source	target	measure	estimator	lags	surrogates	seed	alpha	estimate	p_value	q_value
0	4	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
4	8	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
8	12	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
```

## Report

`Report` holds `Vec<WindowResult>` in `rows`. Valid `causon analyze` output contains one row per complete window, with `estimate` from the selected estimator, `p_value` from seeded surrogates, and `q_value` from Benjamini-Hochberg FDR across the window family. Analysis assumes stationary series. Directed information is evidence, not proof of causation.

## Related documentation

- [Project README](../../README.md)
- [Source overview](../README.md)
- [Schema reference](../../schema/README.md)
- [CLI reference](../cli/README.md)
- [Error reference](../error/README.md)
- [Stats reference](../stats/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Window reference](../window/README.md)
