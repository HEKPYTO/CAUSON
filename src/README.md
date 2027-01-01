# Causon Library Source

## Module Map

| Module | Responsibility | Details |
| --- | --- | --- |
| `config` | Typed analysis configuration, estimators, output formats, and validation | Fields, values, and validation rules below |
| `cli` | Command definition, argument parsing, and config validation | [cli/README.md](cli/README.md) |
| `error` | Typed errors and exit-code mapping | [error/README.md](error/README.md) |
| `input` | CSV and JSONL readers, `Table`, `Column`, `ColumnKind`, and `read_table` | [input/README.md](input/README.md) |
| `estimate` | Transfer entropy adapters for discrete, ordinal, kernel, and KSG estimators | [estimate/README.md](estimate/README.md) |
| `window` | Half-open rolling and full-series window iteration through `WindowIter` | [window/README.md](window/README.md) |
| `surrogate` | Seeded circular-shift, block shuffle, and IAAFT null generators | [surrogate/README.md](surrogate/README.md) |
| `stats` | Empirical p-values and Benjamini-Hochberg FDR adjustment | [stats/README.md](stats/README.md) |
| `report` | `WindowResult` records and `Report` JSONL and TSV serialization | [report/README.md](report/README.md) |

Crate metadata: name `causon`, version `0.1.0`, edition `2024`, license Apache-2.0. Runtime is Rust only and CPU only. Seeded random number generation uses `StdRng`; continuous surrogate seed mixing uses splitmix64.

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Public API

| Item | Kind | Role |
| --- | --- | --- |
| `analyze(input: &Table, config: &Config) -> Result<Report, CausonError>` | Function | Runs configured analysis and returns a `Report` with one row per complete window |
| `read_table(path, &[(name, ColumnKind)])` | Function | Reads named columns from CSV or JSONL into a typed `Table` |
| `Table` | Type | Tabular input passed to `analyze` |
| `Column` | Enum | `Column::Discrete(Vec<i32>)` or `Column::Continuous(Vec<f64>)` |
| `ColumnKind` | Enum | `ColumnKind::Discrete` or `ColumnKind::Continuous` |
| `Config` | Struct | Analysis settings |
| `Estimator` | Enum | `Discrete`, `Ordinal`, `Kernel`, `Ksg` |
| `OutputFormat` | Enum | `Jsonl`, `Table` |
| `CausonError` | Enum | `Io(std::io::Error)`, `Data(String)`, `Usage(String)` |
| `window::WindowIter` | Iterator | Yields half-open `[start, end)` window bounds for full-series or rolling analysis |
| `WindowBounds` | Struct | `start` and `end` window indices |
| `WindowResult` | Struct | One window record in schema `v:1` with numeric `p_value` and `q_value` |
| `Report` | Struct | Collection of `WindowResult` values with JSONL and TSV serialization |
| `Report::to_jsonl()` | Method | Emits compact schema `v:1` JSONL, one row per line |
| `Report::to_table()` | Method | Emits deterministic TSV with the fixed 13-column header |
| `surrogate::circular_shift_indices(len, count, seed)` | Function | Returns `count` seeded nonzero circular-shift offsets in `1..len` |
| `surrogate::circular_shift(values, shift)` | Function | Left-rotates `i32` values by `shift % len` |
| `surrogate::block_shuffle(values, block_len, seed)` | Function | Shuffles contiguous blocks with `StdRng` seeded by `seed` |
| `surrogate::iaaft_surrogate(values: &[f64], seed: u64) -> Result<Vec<f64>, CausonError>` | Function | Generates a deterministic finite IAAFT surrogate preserving the sample multiset |
| `stats::empirical_p_value(exceedances, surrogates)` | Function | Computes `(1 + exceedances) / (surrogates + 1)` |
| `stats::benjamini_hochberg(p_values)` | Function | Computes Benjamini-Hochberg FDR adjusted q-values |

## Analyze Behavior

`analyze` performs these steps:

1. Validates `config` with `Config::validate`; failures return `Usage`.
2. Selects the source and target columns using the kind required by the estimator: `discrete` requires discrete `i32` columns; `ordinal`, `kernel`, and `ksg` require continuous `f64` columns. Missing, wrong-kind, empty, mismatched, or short columns return `Data`.
3. Builds complete half-open windows. With `window: None`, one window covers the full series. With `window: Some(W)` and `hop: Some(H)`, windows start at `0, H, 2H, ...` and end at `start + W`; trailing incomplete windows are dropped. When `window` is set and `hop` is unset, hop equals the window. Window bound iteration is overflow-safe. When no complete window exists, including when the window is longer than the series, analysis returns `Data`.
4. Computes one transfer entropy estimate per window:
   - `discrete`: MLE transfer entropy through `infomeasure 0.7.0` with `lags[0]` as source history, `lags[1]` as target history, and step `1`.
   - `ordinal`: order `3`, step `1`, and stable `true`, with configured history lags.
   - `kernel`: box kernel with bandwidth `1.0`, step `1`, and configured history lags.
   - `ksg`: `k=3` and noise `0.0` through `infomeasure 0.7.0`. KSG ignores configured lags, history, and step; output records configured lags and has no lag sensitivity.
   A non-finite estimate returns `Data` and `-0.0` is normalized to `0.0`.
5. Computes seeded surrogate nulls per window. Discrete analysis circularly shifts the source relative to the fixed target using nonzero offsets drawn uniformly from `1..n` with `StdRng` seeded from `seed`; one surrogate series is computed at a time and none are stored together. Continuous estimators use IAAFT of the source, preserving the exact sample multiset with an approximate original FFT amplitude spectrum, at most 100 iterations, deterministic seeded shuffling, and finite values; continuous seeds are mixed with splitmix64. A non-finite surrogate estimate returns `Data`.
6. Computes each window's `p_value` as `(1 + count(surrogate >= observed)) / (surrogates + 1)`, which lies in `(0, 1]`.
7. Computes `q_value` with Benjamini-Hochberg FDR across the report's window family, covering all rows of a multi-window report.
8. Returns `Report` rows in window order with half-open `window` bounds `{start, end}`, numeric `p_value` and `q_value`, and schema `v:1` JSONL or deterministic TSV through `Report::to_jsonl()` or `Report::to_table()`. Same input, options, and seed produce byte-identical output; changing the seed changes surrogate series for non-constant series; constant series have identical surrogates for any seed.
9. With `--verbose`, the CLI prints per-window timing lines of the form `window 0..4: ...s` to stderr only. Stdout is byte-identical to non-verbose JSONL or TSV, and non-verbose runs have empty stderr and no wall-clock values.

All estimators, rolling windows, and both output formats are supported. Invalid configuration values return `Usage` before the input file is opened; data and I/O failures return `Data` or `Io`.

## Config

`Config` is the typed input for analysis runs.

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `source` | `String` | Required | Source column name |
| `target` | `String` | Required | Target column name |
| `window` | `Option<usize>` | `None` | Window length in observations; `None` uses the full series |
| `hop` | `Option<usize>` | `None` | Hop length between windows; equals the window when unset; requires `window` |
| `estimator` | `Estimator` | `discrete` | Transfer entropy estimator |
| `lags` | `[usize; 2]` | `[1, 1]` | Source history lag and target history lag, recorded in every row |
| `surrogates` | `usize` | `199` | Number of surrogate series computed and recorded in the report |
| `alpha` | `f64` | `0.05` | Significance threshold in `(0, 1)`, recorded in the report |
| `seed` | `u64` | `0` | Seed for surrogate generation and library null functions |
| `format` | `OutputFormat` | `jsonl` | Output format |

`Estimator` values: `discrete`, `ordinal`, `kernel`, and `ksg`.

`OutputFormat` values: `jsonl` and `table`.

CLI parsing leaves `window` and `hop` unset for full-series analysis. When `--window` is provided without `--hop`, hop equals the window. The library treats `window: None` as the full series and rejects `hop` without `window`.

### Validation

`Config::validate` returns `CausonError::Usage` for:

- Empty `source` or `target`.
- Non-finite `alpha` or `alpha` outside `(0, 1)`.
- `window` equal to `Some(0)`.
- `hop` equal to `Some(0)`.
- `hop` set without `window`.
- Any zero lag value.
- Zero `surrogates`.

Usage errors map to exit code `2`. Data and I/O errors map to exit code `1`. See [error/README.md](error/README.md) for variants and display format.

## Error Mapping

| Source | Variant | Exit code |
| --- | --- | --- |
| CLI parsing, `Config::validate` | `Usage` | `2` |
| Malformed input; missing, wrong-kind, empty, mismatched, or short selected columns; no complete window; window longer than the series; non-finite estimate or surrogate estimate | `Data` | `1` |
| `window::WindowIter` invalid window or hop construction; surrogate or stats library guards failing | `Data` | `1` |
| Input file open or read failure | `Io` | `1` |

The CLI writes one error line to stderr and emits no stdout on failure. User data errors do not panic. Window guards cover zero window or hop and hop without window. Surrogate guards cover `len < 2` for circular shifts, `block_len == 0` for block shuffle, and non-finite IAAFT output. Stats guards cover zero surrogate counts, excess exceedances, and p-values that are non-finite or outside `(0, 1]`. See [window/README.md](window/README.md) for window bounds and errors.

## Related Documentation

- [Project README](../README.md)
- [CLI reference](cli/README.md)
- [Error reference](error/README.md)
- [Input reference](input/README.md)
- [Estimate reference](estimate/README.md)
- [Window reference](window/README.md)
- [Surrogate reference](surrogate/README.md)
- [Stats reference](stats/README.md)
- [Report reference](report/README.md)
- [Benchmark reference](../benches/README.md)
- [License](../LICENSE)
