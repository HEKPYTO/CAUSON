# Causon CLI

## Command Surface

```text
causon analyze <INPUT> --source COL --target COL [--window N] [--hop N] [--estimator discrete|ordinal|kernel|ksg] [--lags L,K] [--surrogates N] [--alpha 0.05] [--seed N] [--format jsonl|table] [--verbose]
```

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Options

| Option | Value | Default | Behavior |
| --- | --- | --- | --- |
| `<INPUT>` | Path | Required | Input data file in CSV or JSONL format |
| `--source COL` | Non-empty string | Required | Source column name; matches headers or keys exactly |
| `--target COL` | Non-empty string | Required | Target column name; matches headers or keys exactly |
| `--window N` | Positive integer | Unset (full series) | Rolling window length in observations; bounds are half-open `[start, end)`; a window longer than the series is a data error (exit `1`) |
| `--hop N` | Positive integer | Unset; equals `--window` when `--window` is set | Step between window starts; requires `--window`; trailing incomplete windows are dropped |
| `--estimator` | `discrete`, `ordinal`, `kernel`, `ksg` | `discrete` | Transfer entropy estimator; all four values run |
| `--lags L,K` | Exactly two positive integers | `1,1` | Source and target history lags recorded in every row; `discrete`, `ordinal`, and `kernel` use the configured history lags; KSG ignores lags, history, and step |
| `--surrogates N` | Positive integer | `199` | Number of surrogate series computed per window; zero is a usage error |
| `--alpha` | Finite float in `(0, 1)` | `0.05` | Significance threshold recorded in output |
| `--seed N` | Unsigned 64-bit integer | `0` | Seeds surrogate generation; changing it changes surrogate series for non-constant series; constant series have identical surrogates for any seed |
| `--format` | `jsonl`, `table` | `jsonl` | Output format; JSONL schema `v:1` or deterministic TSV |
| `--verbose` | Flag | Off | Prints per-window timing lines of the form `window 0..4: ...s` to stderr only; stdout is byte-identical to non-verbose output; non-verbose runs have empty stderr and no wall-clock values |
| `--help` | Flag | Not applicable | Prints usage, options, defaults, all four estimators, both formats, circular-shift and IAAFT surrogates, Benjamini-Hochberg FDR, and the directed-information disclaimer, and exits `0` |
| `--version` | Flag | Not applicable | Prints version and exits `0` |

## Behavior

- `causon analyze` parses arguments into `Config`, calls `Config::validate`, and opens the input file only after validation passes.
- `--help` exits `0`. Help text lists every option and default, including `--verbose`, all four estimator values, both output formats (`jsonl` and `table`), states that p-values use seeded circular-shift and IAAFT surrogates and q-values use Benjamini-Hochberg FDR across the window family, and includes the directed-information-not-proof-of-causation disclaimer.
- `--version` exits `0`.
- Invalid values return usage errors with exit code `2` before the input file is opened. Invalid values include empty `--source` or `--target`, zero `--window` or `--hop`, zero lag values, zero `--surrogates`, non-finite `--alpha`, `--alpha` outside `(0, 1)`, malformed `--lags`, and `--hop` without `--window`.
- All estimator values, rolling windows, and both output formats are supported.
- With `--window` set and `--hop` unset, hop equals the window value. With `--window` unset, one window covers the full series and `--hop` is not allowed.
- Windows use half-open bounds `[start, end)` with `end = start + window`. Starts are `0, hop, 2 * hop, ...`; trailing incomplete windows are dropped. A window longer than the series produces no complete window and returns a data error with exit code `1`. Window iteration is overflow-safe.
- Format is auto-detected by the first non-whitespace byte: `{` means JSONL, otherwise CSV. Empty input is a data error.
- Column kind follows the estimator: `discrete` reads discrete columns; `ordinal`, `kernel`, and `ksg` read continuous columns. Missing, wrong-kind, empty, mismatched, or short selected columns return a data error with exit code `1`.
- Fixed estimator parameters: `discrete` uses MLE transfer entropy through `infomeasure 0.7.0` with configured lags and step `1`; `ordinal` uses order `3`, step `1`, stable `true`, and configured history lags; `kernel` uses box kernel bandwidth `1.0`, step `1`, and configured history lags; `ksg` uses `k=3` and noise `0.0` through `infomeasure 0.7.0` and ignores configured lags, history, and step, so KSG output records configured lags without lag sensitivity.
- Surrogate nulls: `discrete` rotates the source relative to the fixed target with seeded nonzero circular-shift offsets in `1..n` drawn with `StdRng`. Continuous estimators (`ordinal`, `kernel`, `ksg`) use IAAFT of the source, preserving the exact sample multiset with an approximate original FFT amplitude spectrum, at most 100 iterations, deterministic seeded shuffling, and finite values; continuous seeds mix with splitmix64. Non-finite surrogate estimates return a data error.
- Empirical p-value: `(1 + count(surrogate >= observed)) / (surrogates + 1)`, with p in `(0, 1]`. q-values use Benjamini-Hochberg FDR across the window family, including all rows of a multi-window report.
- Same input, options, and seed produce byte-identical JSONL or TSV. Changing the seed changes surrogate series for non-constant series; constant series have identical surrogates for any seed.
- `--verbose` writes per-window timing lines of the form `window 0..4: ...s` to stderr only. Stdout is byte-identical to non-verbose JSONL or TSV, and non-verbose runs have empty stderr and no wall-clock values.
- A valid run exits `0`. On failure, the CLI writes one stderr line, emits no stdout, and does not panic.

## Output

JSONL uses schema `v:1` with one compact row per window and fields in this order: `v`, `window`, `source`, `target`, `measure`, `estimator`, `lags`, `surrogates`, `seed`, `alpha`, `estimate`, `p_value`, `q_value`. `window` has half-open indices `{"start": start, "end": end}`; `v` is `1`; `measure` is `transfer_entropy`; `estimator` is lowercase; `lags` is `[L, K]`; `p_value` and `q_value` are numeric JSON numbers.

`--format table` writes deterministic TSV with this header and one trailing newline per row:

```text
window_start	window_end	source	target	measure	estimator	lags	surrogates	seed	alpha	estimate	p_value	q_value
```

Table rows use `L,K` for `lags`, lowercase estimator names, and `Display` formatting for numeric fields, with `f64` values formatted by the standard `f64` `Display` implementation.

Example JSONL output for an eight-row series with default options:

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":1.0,"q_value":1.0}
```

Example TSV output for a deterministic alternating X/Y CSV with 12 rows and options `--window 4 --hop 4 --seed 7 --format table`:

```text
window_start	window_end	source	target	measure	estimator	lags	surrogates	seed	alpha	estimate	p_value	q_value
0	4	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
4	8	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
8	12	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
```

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Success, including `--help` and `--version` |
| `1` | Data or I/O error |
| `2` | Usage error |

See [error/README.md](../error/README.md) for error variants, [input/README.md](../input/README.md) for input formats, [estimate/README.md](../estimate/README.md) for estimator parameters, [window/README.md](../window/README.md) for window bounds, [report/README.md](../report/README.md) for report schemas, [surrogate/README.md](../surrogate/README.md) for null generators, and [stats/README.md](../stats/README.md) for p-values and q-values.
