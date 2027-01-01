# src

Crate root, module map, public API, configuration, and analysis flow for the `causon` library. Implemented in [`lib.rs`](lib.rs) and [`config.rs`](config.rs).

## Crate

| Metadata | Value |
| --- | --- |
| Name | `causon` |
| Version | `0.1.0` |
| Edition | `2024` |
| Minimum Rust | `1.92` |
| License | Apache-2.0 |
| Runtime | Rust only, CPU only |

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Module map

| Module | Visibility | Responsibility | Reference |
| --- | --- | --- | --- |
| `config` | Public | `Config`, `Estimator`, `OutputFormat`, `MAX_SURROGATES`, `MAX_SEED`, and validation rules | [config.rs](config.rs) |
| `cli` | Public | `causon analyze` command definition, argument parsing, `help` and version handling, and output writing | [cli/README.md](cli/README.md) |
| `error` | Public | `CausonError` variants, display format, and exit codes | [error/README.md](error/README.md) |
| `input` | Public | CSV and JSONL readers, `Table`, `Column`, `ColumnKind`, and `read_table` | [input/README.md](input/README.md) |
| `estimate` | Internal | `infomeasure` transfer entropy adapters for the four estimators | [estimate/README.md](estimate/README.md) |
| `window` | Public | Half-open full-series and rolling window iteration | [window/README.md](window/README.md) |
| `surrogate` | Public | Seeded circular-shift, block-shuffle, and IAAFT null generators | [surrogate/README.md](surrogate/README.md) |
| `stats` | Public | Empirical p-values and Benjamini-Hochberg adjustment | [stats/README.md](stats/README.md) |
| `report` | Public | `WindowResult`, `Report`, JSONL schema `v:1`, and TSV output | [report/README.md](report/README.md) |

Seeded random generation uses `StdRng`. Continuous surrogate seed mixing uses splitmix64.

## Public API

| Item | Kind | Role |
| --- | --- | --- |
| `analyze(input: &Table, config: &Config) -> Result<Report, CausonError>` | Function | Run analysis and return one `WindowResult` per complete window |
| `read_table(path: &Path, columns: &[(&str, ColumnKind)]) -> Result<Table, CausonError>` | Function | Read named columns from a CSV or JSONL file |
| `Table` | Type alias | `BTreeMap<String, Column>` |
| `Column` | Enum | `Column::Discrete(Vec<i32>)` or `Column::Continuous(Vec<f64>)` |
| `ColumnKind` | Enum | `ColumnKind::Discrete` or `ColumnKind::Continuous` |
| `Config` | Struct | Source, target, window, estimator, lags, surrogates, alpha, seed, and format |
| `Estimator` | Enum | `Discrete`, `Ordinal`, `Kernel`, `Ksg` |
| `OutputFormat` | Enum | `Jsonl`, `Table` |
| `CausonError` | Enum | `Io(std::io::Error)`, `Data(String)`, `Usage(String)` |
| `Cli`, `Command`, `AnalyzeArgs` | Types | Command-line parser and subcommand definitions |
| `Report` | Struct | `rows: Vec<WindowResult>` |
| `Report::write_jsonl<W: Write>(&self, writer: &mut W)` | Method | Writes compact schema `v:1` JSONL rows to a writer, one row per line |
| `Report::write_table<W: Write>(&self, writer: &mut W)` | Method | Writes deterministic TSV with the fixed 13-column header to a writer |
| `Report::to_jsonl()` | Method | Returns compact schema `v:1` JSONL as a `String`, one row per line |
| `Report::to_table()` | Method | Returns deterministic TSV with the fixed 13-column header as a `String` |
| `WindowBounds` | Struct | Half-open `start` and `end` indices |
| `WindowResult` | Struct | One window record in schema `v:1` with numeric `p_value` and `q_value` |
| `SCHEMA_VERSION` | Constant | Schema version `1` |
| `MAX_SURROGATES` | Constant | Maximum surrogate count accepted by `Config::validate` (`1_000_000`) |
| `config::MAX_SEED` | Constant | Maximum seed accepted by `Config::validate` (`9_007_199_254_740_991`, 2^53 - 1) |
| `input::MAX_LEADING_PREFIX_BYTES` | Constant | Maximum leading ASCII whitespace bytes allowed during format detection (`65_536`) |
| `input::MAX_JSONL_LINE_BYTES` | Constant | Maximum JSONL record line length in bytes, excluding the trailing line feed (`16_777_216`) |
| `window::WindowIter` | Iterator | Yields complete half-open `[start, end)` windows |
| `surrogate::circular_shift_indices(len, count, seed)` | Function | Returns `count` seeded nonzero offsets in `1..len` |
| `surrogate::circular_shift(values, shift)` | Function | Left-rotates `i32` values by `shift % len` |
| `surrogate::block_shuffle(values, block_len, seed)` | Function | Shuffles contiguous blocks with `StdRng` seeded by `seed` |
| `surrogate::iaaft_surrogate(values, seed)` | Function | Generates a deterministic finite IAAFT surrogate preserving the sample multiset |
| `stats::empirical_p_value(exceedances, surrogates)` | Function | Computes `(1 + exceedances) / (surrogates + 1)` |
| `stats::benjamini_hochberg(p_values)` | Function | Computes Benjamini-Hochberg FDR q-values |

`Config::validate` is public and returns `CausonError::Usage` for invalid settings, including kernel lag bounds, ksg lags other than 1,1, surrogate bounds, the seed bound, and any ASCII control character or U+0085, U+2028, or U+2029 in table column names.

## Configuration

`Config` is the typed input for `analyze`. Direct library callers set every field. CLI parsing supplies the defaults listed.

| Field | Type | CLI default | Meaning |
| --- | --- | --- | --- |
| `source` | `String` | Required | Source column name. Must contain at least one non-whitespace character. Must not contain any ASCII control character or U+0085, U+2028, or U+2029 when `format` is `table`. |
| `target` | `String` | Required | Target column name. Must contain at least one non-whitespace character. Must not contain any ASCII control character or U+0085, U+2028, or U+2029 when `format` is `table`. |
| `window` | `Option<usize>` | `None` | Window length in observations. `None` uses the full series. `Some(0)` is invalid. |
| `hop` | `Option<usize>` | `None` | Hop between window starts. Equals `window` when unset. Requires `window`. `Some(0)` is invalid. |
| `estimator` | `Estimator` | `discrete` | Transfer entropy estimator: `discrete`, `ordinal`, `kernel`, or `ksg`. |
| `lags` | `[usize; 2]` | `[1, 1]` | Source and target history lags, recorded in every row. Both values must be positive. For `kernel`, each value must be 1 through 8 inclusive. For `ksg`, the pair must be `[1, 1]`. |
| `surrogates` | `usize` | `199` | Number of surrogate series per window. Must be 1 through 1,000,000 inclusive (`MAX_SURROGATES`). |
| `alpha` | `f64` | `0.05` | Significance threshold recorded in each row only; does not filter or flag rows. Finite and inside `(0, 1)`. |
| `seed` | `u64` | `0` | Seed for surrogate generation. Must not exceed 9,007,199,254,740,991 (`MAX_SEED`, 2^53 - 1). |
| `format` | `OutputFormat` | `jsonl` | Output format: `jsonl` or `table`. |

`Config::validate` returns `CausonError::Usage` for:

- `source` or `target` empty or whitespace-only.
- Non-finite `alpha` or `alpha` outside `(0, 1)`.
- `window` equal to `Some(0)`.
- `hop` equal to `Some(0)`.
- `hop` set while `window` is `None`.
- Either lag equal to zero.
- Either lag greater than 8 when `estimator` is `Kernel`.
- Lag pair other than `1,1` when `estimator` is `Ksg`.
- `seed` greater than `MAX_SEED` (9,007,199,254,740,991).
- `surrogates` equal to zero.
- `surrogates` greater than `MAX_SURROGATES` (1,000,000).
- `source` or `target` contains any ASCII control character or U+0085, U+2028, or U+2029 when `format` is `Table`.

## Analysis flow

`analyze` runs these steps:

1. Validate `config` with `Config::validate`. Failures return `Usage`.
2. Resolve `source` and `target` columns from `Table`. `discrete` requires `ColumnKind::Discrete` columns. `ordinal`, `kernel`, and `ksg` require `ColumnKind::Continuous` columns. Missing, wrong-kind, empty, or mismatched-length columns return `Data`.
3. Build complete windows through `window::WindowIter`. With `window: None`, one window covers the full series when the columns are non-empty. With `window: Some(W)`, `hop: Some(H)` starts windows at `0, H, 2 * H, ...` with `end = start + W`. When `window` is set and `hop` is unset, `H = W`. Trailing incomplete windows are dropped. Bound arithmetic is overflow-safe. No complete window returns `Data`.
4. Compute one transfer entropy estimate per window through `estimate`. Non-finite estimates return `Data`. Series or windows shorter than the estimator minimum length return `Data`: `max(L, K) + 1` for `discrete`, `max(L, K) + 3` for `ordinal` and `kernel`, and `max(L, K) + 5` for `ksg`. KSG returns `0.0` for constant source or target columns after the length guard. Any zero estimate, including `-0.0`, is normalized to `0.0`. Estimator parameters and minimum length guards are in [estimate/README.md](estimate/README.md).
5. Compute seeded surrogate nulls per window. Each window derives a base seed from `seed` and the zero-based window index. Discrete analysis consumes lazy circular-shift offsets internally through the same seeded `StdRng` draw sequence as public `circular_shift_indices`, rotates the source left by each offset against the fixed target, and counts surrogate estimates greater than or equal to the observed estimate; `circular_shift_indices` remains available. Continuous analysis calls `iaaft_surrogate` on the source with a per-surrogate seed mixed through splitmix64, preserves the exact sample multiset, approximates the original FFT amplitude spectrum, runs at most 100 iterations, and counts surrogate estimates greater than or equal to the observed estimate. One surrogate series is computed at a time and none are stored together. Non-finite surrogate estimates return `Data`. Generator details are in [surrogate/README.md](surrogate/README.md).
6. Compute each `p_value` with `stats::empirical_p_value` as `(1 + count(surrogate >= observed)) / (surrogates + 1)`. The value lies in `(0, 1]`.
7. Compute `q_value` with `stats::benjamini_hochberg` across the report's window family, covering all rows of a multi-window report. A single-window report has `q_value` equal to `p_value`.
8. Build `Report` rows in window order with half-open `window` bounds `{start, end}`, numeric `p_value` and `q_value`, configured metadata, and schema version `1`. `Report::to_jsonl()` emits schema `v:1` JSONL and `Report::to_table()` emits deterministic TSV. Same input, options, and seed produce byte-identical output. Changing the seed can change surrogates for non-constant series. Constant series have identical surrogates for any seed.
9. With `--verbose`, the CLI writes per-window timing lines of the form `window 0..4: ...s` to stderr only before writing report rows. Stdout is byte-identical to non-verbose output. Successful non-verbose runs have empty stderr and no wall-clock values.

`analyze` loads the selected source and target columns and processes windows sequentially. It returns a `Report` holding one row per complete window. The CLI writes rows after Benjamini-Hochberg adjustment through `Report::write_jsonl` or `Report::write_table` without buffering the complete output string; memory stays proportional to the loaded columns and returned report rows.

## Errors and exit codes

| Source | Variant | Exit code |
| --- | --- | --- |
| `Config::validate`, `AnalyzeArgs::into_config` | `Usage` | `2` |
| Input file open or read failure, output write failure | `Io` | `1` |
| Input format, column checks, window guards, estimator, surrogate, and stats guards | `Data` | `1` |

Argument parsing errors exit `2` with the parser's usage message. For errors detected before output begins, the CLI emits no stdout and `main` prints the formatted error as one stderr line and exits with `exit_code`. Output write errors, including a broken pipe, exit `1` and can leave partial stdout. With `--verbose`, timing lines are written to stderr before output, so a later output failure can leave timing lines plus the error line on stderr. Data errors do not panic. See [error/README.md](error/README.md) for display details and exit codes.

## Related documentation

- [Project README](../README.md)
- [CLI reference](cli/README.md)
- [JSON Schema reference](../schema/README.md)
- [Benchmark reference](../benches/README.md)
- [License](../LICENSE)
