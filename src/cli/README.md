# Causon CLI

## Command Surface

```text
causon analyze <INPUT> --source COL --target COL [--window N] [--hop N] [--estimator discrete|ordinal|kernel|ksg] [--lags L,K] [--surrogates N] [--alpha 0.05] [--seed N] [--format jsonl|table]
```

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Options

| Option | Value | Default | Behavior |
| --- | --- | --- | --- |
| `<INPUT>` | Path | Required | Input data file in CSV or JSONL format |
| `--source COL` | Non-empty string | Required | Source column name; matches headers or keys exactly |
| `--target COL` | Non-empty string | Required | Target column name; matches headers or keys exactly |
| `--window N` | Positive integer | Unset | Parser accepts; setting it returns a usage error (exit `2`) before the input file is opened |
| `--hop N` | Positive integer | Unset; equals `--window` when `--window` is set | Requires `--window`; parser accepts; setting it returns a usage error (exit `2`) before the input file is opened |
| `--estimator` | `discrete`, `ordinal`, `kernel`, `ksg` | `discrete` | `discrete` runs; other values are parsed and return a usage error (exit `2`) before the input file is opened |
| `--lags L,K` | Exactly two positive integers | `1,1` | Comma-separated lag pair; zero values are usage errors |
| `--surrogates N` | Positive integer | `199` | Configured count recorded in output; no surrogate computation runs |
| `--alpha` | Finite float in `(0, 1)` | `0.05` | Significance threshold recorded in output |
| `--seed N` | Unsigned 64-bit integer | `0` | Seed recorded in output |
| `--format` | `jsonl`, `table` | `jsonl` | `jsonl` runs; `table` is parsed and returns a usage error (exit `2`) before the input file is opened |
| `--help` | Flag | Not applicable | Prints usage, including the directed-information disclaimer, and exits `0` |
| `--version` | Flag | Not applicable | Prints version and exits `0` |

## Behavior

- `causon analyze` parses arguments into `Config`, calls `Config::validate`, and opens the input file only for a supported run.
- `--help` exits `0`. Help text lists every option and enum value and states that results report directed information, not proof of causation.
- `--version` exits `0`.
- Invalid values return usage errors with exit code `2`. Invalid values include empty `--source` or `--target`, zero `--window` or `--hop`, zero lag values, zero `--surrogates`, non-finite `--alpha`, `--alpha` outside `(0, 1)`, malformed `--lags`, and `--hop` without `--window`.
- The parser accepts `ordinal`, `kernel`, and `ksg` estimators, `--window`, `--hop`, and `--format table`. Each returns a usage error with exit code `2` before the input file is opened.
- With `--window` set and `--hop` unset, hop equals the window value. With `--window` unset, analysis covers the full series and `--hop` is not allowed.
- Supported runs use the `discrete` estimator on a single full-series window with `format: jsonl`, CSV or JSONL input, and columns named by `--source` and `--target`.
- Format is auto-detected by the first non-whitespace byte: `{` means JSONL, otherwise CSV. Empty input is a data error.
- A valid discrete run exits `0` and prints exactly one JSONL row with fields in this order: `v`, `window`, `source`, `target`, `measure`, `estimator`, `lags`, `surrogates`, `seed`, `alpha`, `estimate`, `p_value`, `q_value`.
- Output values: `v` is `1`; `window` is `{"start":0,"end":n}` where `n` is the column length; `source` and `target` come from options; `measure` is `transfer_entropy`; `estimator` is `discrete`; `lags`, `surrogates`, `seed`, and `alpha` come from `Config`; `estimate` is the `infomeasure` MLE transfer entropy.
- No surrogate computation runs. `p_value` and `q_value` serialize as `null`; `surrogates` records the configured count.
- Malformed input or an I/O error exits `1` with one stderr line and no stdout. Input and I/O errors do not panic.

## Output Example

Current output for a full-series window of `n` observations:

```json
{"v":1,"window":{"start":0,"end":500},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":7,"alpha":0.05,"estimate":1.038657,"p_value":null,"q_value":null}
```

When surrogate results are present, schema `v:1` carries numeric `p_value` and `q_value`:

```json
{"v":1,"window":{"start":0,"end":500},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":7,"alpha":0.05,"estimate":1.038657,"p_value":0.01,"q_value":0.02}
```

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Success, including `--help` and `--version` |
| `1` | Data or I/O error |
| `2` | Usage error |

See [error/README.md](../error/README.md) for error variants, [input/README.md](../input/README.md) for input formats, and [report/README.md](../report/README.md) for the report schema.
