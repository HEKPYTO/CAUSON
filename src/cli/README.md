# cli

Command-line parser and runner for `causon analyze`. Implemented in [`mod.rs`](mod.rs).

## Command surface

```text
causon analyze <INPUT> --source COL --target COL [--window N] [--hop N] [--estimator discrete|ordinal|kernel|ksg] [--lags L,K] [--surrogates N] [--alpha 0.05] [--seed N] [--format jsonl|table] [--verbose]
causon help [analyze]
causon [-h|--help] [-V|--version]
```

`causon help` prints top-level help and `causon help analyze` prints help for `analyze`. `-h` and `--help` work at the top level and after `analyze`; `-V` and `--version` do too, and `causon analyze --version` prints `causon-analyze 0.1.0`.

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Options

| Option | Value | Default | Behavior |
| --- | --- | --- | --- |
| `<INPUT>` | Path | Required | Input data file in CSV or JSONL format. Paths are filesystem paths and may be non-UTF-8; non-seekable paths such as FIFOs and `/dev/stdin` work. Use `/dev/stdin` or a FIFO for piped input; `-` is a literal filename. |
| `--source COL` | Non-whitespace string | Required | Source column name, matched exactly against CSV headers or JSONL keys. Must contain at least one non-whitespace character. Must not contain any ASCII control character (including tab, carriage return, newline, vertical tab, form feed, and escape) or U+0085, U+2028, or U+2029 when `--format table`. |
| `--target COL` | Non-whitespace string | Required | Target column name, matched exactly against CSV headers or JSONL keys. Must contain at least one non-whitespace character. Must not contain any ASCII control character (including tab, carriage return, newline, vertical tab, form feed, and escape) or U+0085, U+2028, or U+2029 when `--format table`. |
| `--window N` | Positive integer | Unset (full series) | Rolling window length in observations. Bounds are half-open `[start, end)`. A window longer than the series is a data error with exit code `1`. |
| `--hop N` | Positive integer | Unset, equals `--window` when `--window` is set | Step between window starts. Requires `--window`. Trailing incomplete windows are dropped. |
| `--estimator` | `discrete`, `ordinal`, `kernel`, `ksg` | `discrete` | Transfer entropy estimator. All four values are supported. |
| `--lags L,K` | Exactly two positive integers | `1,1` | Source and target history lags recorded in every row. `discrete`, `ordinal`, and `kernel` apply configured lags; `kernel` requires each value from 1 through 8, and larger values are a usage error. For `ksg`, lags are fixed at `1,1`; any other pair is a usage error. |
| `--surrogates N` | Integer from 1 through 1,000,000 | `199` | Number of surrogate series computed per window. Zero or values above 1,000,000 are usage errors. |
| `--alpha` | Finite float in `(0, 1)` | `0.05` | Significance threshold recorded in each row only; it does not filter, flag, or gate rows. |
| `--seed N` | Unsigned integer from 0 through 9,007,199,254,740,991 | `0` | Seeds surrogate generation. Each window derives a base seed from this value and the window index. Values above 2^53 - 1 are usage errors so emitted JSON numbers remain exact in JavaScript consumers. Changing the seed can change surrogates for non-constant series. Constant series have identical surrogates for any seed. |
| `--format` | `jsonl`, `table` | `jsonl` | Output format: JSONL schema `v:1` or deterministic TSV. Table format rejects any ASCII control character (including tab, carriage return, newline, vertical tab, form feed, and escape) or U+0085, U+2028, or U+2029 in `--source` or `--target` with a usage error before input open; JSONL is unaffected and escapes these characters. |
| `--verbose` | Flag | Off | Prints per-window timing lines of the form `window 0..4: ...s` to stderr only before report output. Stdout is byte-identical to non-verbose output. Successful non-verbose runs have empty stderr and no wall-clock values. |
| `-h`, `--help` | Flag | Not applicable | Prints help and exits `0`. Works at the top level and after `analyze`; the long form includes all four estimator values, both output formats, circular-shift and IAAFT surrogate details, and the causation note. |
| `-V`, `--version` | Flag | Not applicable | Prints the version and exits `0`. Works at the top level and after `analyze`; after `analyze` it prints `causon-analyze 0.1.0`. |

## Behavior

- `AnalyzeArgs::into_config` parses `--lags`, builds a `Config`, and calls `Config::validate`. The command-line parser rejects missing required options, unknown flags, and invalid numeric or enum values with exit code `2`. `parse_lags` and `Config::validate` reject malformed `--lags`, whitespace-only `--source` and `--target`, zero `--window` or `--hop`, `--hop` without `--window`, zero lag values, kernel lags above 8, ksg lags other than 1,1, seeds above 9,007,199,254,740,991, zero or above-maximum `--surrogates`, table-format `--source` or `--target` containing ASCII control characters or U+0085, U+2028, or U+2029, and non-finite or out-of-range `--alpha`. Configuration failures return `CausonError::Usage` with exit code `2` before the input file is opened. The public `MAX_SURROGATES` constant is `1,000,000` and is re-exported from the crate root; `MAX_SEED` is public as `causon::config::MAX_SEED`.
- Input is read from any path, including non-UTF-8 paths and non-seekable paths such as FIFOs and `/dev/stdin`; format detection replays the sniffed prefix without seeking. Use `/dev/stdin` or a FIFO for piped input; `-` is a literal filename. A UTF-8 BOM is stripped for both formats before format detection. Format is detected by the first byte that is not ASCII whitespace: `{` means JSONL, and any other byte means CSV; at most 64 KiB (65,536 bytes) of leading ASCII whitespace is allowed during format detection, and more is a data error. Empty or whitespace-only input is a data error. CSV blank lines outside quoted fields are data errors; blank lines inside quoted multiline fields are valid, and a single normal trailing newline is accepted. JSONL blank lines, duplicate top-level object keys, and lines longer than 16 MiB (16,777,216 bytes) excluding the trailing line feed are data errors; there is no row-count or file-size cap. `discrete` reads discrete `i32` columns. `ordinal`, `kernel`, and `ksg` read continuous `f64` columns. Missing, wrong-kind, empty, mismatched-length, or too-short selected columns return a data error with exit code `1`. See [input/README.md](../input/README.md) and [estimate/README.md](../estimate/README.md).
- With `--window` set and `--hop` unset, hop equals the window length. With `--window` unset, one window covers the full series and `--hop` is not allowed. Bounds are half-open `[start, end)` with `end = start + window`. Starts are `0, hop, 2 * hop, ...`. Trailing incomplete windows are dropped. Window iteration is overflow-safe. A window longer than the series produces no complete window and returns a data error with exit code `1`.
- Estimator parameters are fixed as follows.

| Estimator | Column kind | Fixed parameters | Lags |
| --- | --- | --- | --- |
| `discrete` | `Discrete` (`i32`) | MLE transfer entropy through `infomeasure 0.7.0`, step `1` | `lags[0]` is source history and `lags[1]` is target history. Configured lags apply. |
| `ordinal` | `Continuous` (`f64`) | Order `3`, step `1`, stable `true` | Configured history lags apply. |
| `kernel` | `Continuous` (`f64`) | Box kernel with bandwidth `1.0`, step `1`, through `infomeasure 0.7.0` | Configured history lags apply for values 1 through 8. |
| `ksg` | `Continuous` (`f64`) | `k=3` and noise `0.0` through `infomeasure 0.7.0` | Lags are fixed at `1,1`; any other pair is a usage error. Ignores history and step. Output records `1,1`. |

For `ksg`, lags are fixed at `1,1` in `infomeasure 0.7.0`; any other configured pair is a usage error. A constant source or target column returns estimate `0.0` after the length guard; a shorter constant series still returns the length data error. With noise `0.0`, quantized or repeated values can create distance ties that KSG does not resolve.

- Series and window length must be at least `max(L, K) + 1` for `discrete`, `max(L, K) + 3` for `ordinal` and `kernel`, and `max(L, K) + 5` for `ksg`. Shorter series or windows return a data error with exit code `1`.
- Discrete analysis consumes lazy circular-shift offsets internally through the same seeded `StdRng` draw sequence as public `circular_shift_indices`, rotating the source left by each nonzero offset in `1..n`. Continuous estimators (`ordinal`, `kernel`, `ksg`) use IAAFT of the source, preserving the exact sample multiset with an approximate original FFT amplitude spectrum, at most 100 iterations, deterministic seeded shuffling, and finite values. `analyze` derives a per-window base seed from `--seed` and the zero-based window index. Continuous surrogate seeds are mixed through splitmix64. Non-finite surrogate estimates return a data error. The empirical p-value is `(1 + count(surrogate >= observed)) / (surrogates + 1)`, in `(0, 1]`. q-values use Benjamini-Hochberg FDR across the window family, so a full-series report has `q_value` equal to `p_value`.
- Same input, options, and seed produce byte-identical JSONL or TSV. Changing the seed can change surrogate series for non-constant series. Constant series have identical surrogates for any seed.
- Analysis loads the selected source and target columns and processes windows sequentially. Report rows are retained for Benjamini-Hochberg adjustment, and the CLI writes rows after adjustment through a buffered stdout writer without buffering the complete output string. Memory stays proportional to loaded columns and returned report rows; it is not bounded or streaming across the whole input.
- `--verbose` writes per-window timing lines of the form `window 0..4: ...s` to stderr only before report output, with seconds formatted to six decimal places. Stdout is byte-identical to non-verbose JSONL or TSV. Successful non-verbose runs have empty stderr and no wall-clock values.
- A valid run exits `0`. Successful non-verbose runs have empty stderr. For errors detected before output begins, the CLI emits no stdout and `main` writes one formatted stderr line and exits `1` or `2`. Argument parsing errors print a usage message to stderr and exit `2`. Output write failures, including a broken stdout pipe, exit `1` and can leave partial stdout; with `--verbose`, timing lines are written before report output and can remain on stderr alongside the error line. Data errors do not panic.

## Output

The CLI writes rows after Benjamini-Hochberg adjustment with `Report::write_jsonl` or `Report::write_table` through a buffered stdout writer, so it does not buffer the complete output string. JSONL uses schema `v:1` with one compact row per window and fields in this order: `v`, `window`, `source`, `target`, `measure`, `estimator`, `lags`, `surrogates`, `seed`, `alpha`, `estimate`, `p_value`, `q_value`. `window` has half-open indices `{"start": start, "end": end}`. `v` is `1`. `measure` is `transfer_entropy`. `estimator` is lowercase. `lags` is `[L, K]`. `p_value` and `q_value` are numeric JSON numbers. The full field contract is in [report/README.md](../report/README.md) and [causon-v1.schema.json](../../schema/causon-v1.schema.json).

`--format table` writes deterministic TSV with this header and one row per complete window:

```text
window_start	window_end	source	target	measure	estimator	lags	surrogates	seed	alpha	estimate	p_value	q_value
```

Table rows use `L,K` for `lags`, lowercase estimator names, and `Display` formatting for numeric fields, with `f64` values formatted by the standard `f64` `Display` implementation. The header and every data row end with a newline.

`--format table` rejects any ASCII control character (including tab, carriage return, newline, vertical tab, form feed, and escape) or U+0085, U+2028, or U+2029 in source or target column names as a usage error before input open. JSONL is unaffected and escapes these names as JSON string escapes.

## Examples

From the repository root, analyze an eight-row alternating series with default options:

```bash
cat > series.csv <<'EOF'
X,Y
0,0
1,1
0,0
1,1
0,0
1,1
0,0
1,1
EOF
cargo build --release --locked
./target/release/causon analyze series.csv --source X --target Y
```

Output:

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":1.0,"q_value":1.0}
```

For a 12-row CSV where every `X` value is `0` and every `Y` value is `1`, options `--window 4 --hop 4 --seed 7 --format table` produce:

```text
window_start	window_end	source	target	measure	estimator	lags	surrogates	seed	alpha	estimate	p_value	q_value
0	4	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
4	8	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
8	12	X	Y	transfer_entropy	discrete	1,1	199	7	0.05	0	1	1
```

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success, including `-h`, `--help`, `-V`, `--version`, and `help` |
| `1` | Data or I/O error |
| `2` | Usage error |

## Related documentation

- [Project README](../../README.md)
- [Source overview](../README.md)
- [Error reference](../error/README.md)
- [Input reference](../input/README.md)
- [Estimate reference](../estimate/README.md)
- [Window reference](../window/README.md)
- [Report reference](../report/README.md)
- [Surrogate reference](../surrogate/README.md)
- [Stats reference](../stats/README.md)
