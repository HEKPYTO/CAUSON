# Causon Library Source

## Module Map

| Module | Responsibility | Details |
| --- | --- | --- |
| `config` | Typed analysis configuration, estimators, output formats, and validation | Fields, values, and validation rules below |
| `cli` | Command definition, argument parsing, and config validation | [cli/README.md](cli/README.md) |
| `error` | Typed errors and exit-code mapping | [error/README.md](error/README.md) |
| `input` | CSV and JSONL readers, `Table`, `Column`, `ColumnKind`, and `read_table` | [input/README.md](input/README.md) |
| `estimate` | Transfer entropy adapter over `infomeasure` | [estimate/README.md](estimate/README.md) |
| `report` | `WindowResult` records and `Report` JSONL serialization | [report/README.md](report/README.md) |

Crate metadata: name `causon`, version `0.1.0`, edition `2024`, license Apache-2.0. Dependencies: `csv 1`, `ndarray 0.17`, `infomeasure =0.7.0`, `clap` with derive, `serde` with derive, and `serde_json`. Dev dependency: `rand 0.8`. Runtime is Rust only and CPU only.

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Public API

| Item | Kind | Role |
| --- | --- | --- |
| `analyze(input: &Table, config: &Config) -> Result<Report, CausonError>` | Function | Runs configured analysis and returns a `Report` with one `WindowResult` |
| `read_table(path, &[(name, ColumnKind)])` | Function | Reads named columns from CSV or JSONL into a typed `Table` |
| `Table` | Type | Tabular input passed to `analyze` |
| `Column` | Enum | `Column::Discrete(Vec<i32>)` or `Column::Continuous(Vec<f64>)` |
| `ColumnKind` | Enum | `ColumnKind::Discrete` or `ColumnKind::Continuous` |
| `Config` | Struct | Analysis settings |
| `Estimator` | Enum | `Discrete`, `Ordinal`, `Kernel`, `Ksg` |
| `OutputFormat` | Enum | `Jsonl`, `Table` |
| `CausonError` | Enum | `Io(std::io::Error)`, `Data(String)`, `Usage(String)` |
| `WindowResult` | Struct | One window record in schema `v:1` |
| `Report` | Struct | Collection of `WindowResult` values with JSONL serialization |

## Analyze Behavior

`analyze` performs these steps:

1. Validates `config` with `Config::validate`; failures return `Usage`.
2. Rejects an estimator other than `discrete`, `format: table`, or a set `window`/`hop` with `Usage`.
3. Rejects missing, wrong-kind, mismatched, empty, or short selected columns with `Data`.
4. Computes discrete MLE transfer entropy through `infomeasure 0.7.0` with `lags[0]` as the source history, `lags[1]` as the target history, and step `1`.
5. Rejects a non-finite estimate with `Data`, normalizes `-0.0` to `0.0`, and returns one full-series `WindowResult` with window `{start: 0, end: n}`.

Current support is the `discrete` estimator on a single full-series window. No surrogate computation runs; `p_value` and `q_value` serialize as `null`.

## Config

`Config` is the typed input for analysis runs.

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `source` | `String` | Required | Source column name |
| `target` | `String` | Required | Target column name |
| `window` | `Option<usize>` | `None` | Window length in observations; `None` uses the full series |
| `hop` | `Option<usize>` | `None` | Hop length between windows; requires `window` |
| `estimator` | `Estimator` | `discrete` | Transfer entropy estimator |
| `lags` | `[usize; 2]` | `[1, 1]` | Source history lag and target history lag |
| `surrogates` | `usize` | `199` | Configured surrogate count, recorded in the report |
| `alpha` | `f64` | `0.05` | Significance threshold in `(0, 1)` |
| `seed` | `u64` | `0` | Seed recorded in the report |
| `format` | `OutputFormat` | `jsonl` | Output format |

`Estimator` values: `discrete`, `ordinal`, `kernel`, and `ksg`.

`OutputFormat` values: `jsonl` and `table`.

CLI parsing sets `hop` equal to `window` when `--window` is provided without `--hop`. The library default leaves `window` and `hop` unset.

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
| CLI parsing, `Config::validate`, unsupported estimator, `format: table`, or set `window`/`hop` | `Usage` | `2` |
| Missing, wrong-kind, mismatched, empty, or short selected columns; malformed input; non-finite estimate | `Data` | `1` |
| Input file open or read failure | `Io` | `1` |

The CLI writes one error line to stderr and emits no stdout on failure. User data errors do not panic.

## Related Documentation

- [Project README](../README.md)
- [CLI reference](cli/README.md)
- [Error reference](error/README.md)
- [Input reference](input/README.md)
- [Estimate reference](estimate/README.md)
- [Report reference](report/README.md)
- [License](../LICENSE)
