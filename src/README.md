# Causon Library Source

## Module Map

| Module | Responsibility | Details |
| --- | --- | --- |
| `config` | Typed analysis configuration, estimators, output formats, and validation | Fields, values, and validation rules below |
| `cli` | Command definition, argument parsing, and config validation | [cli/README.md](cli/README.md) |
| `error` | Typed errors and exit-code mapping | [error/README.md](error/README.md) |
| `report` | `WindowResult` records and `Report` JSONL serialization | [report/README.md](report/README.md) |

Public modules: `config`, `cli`, `error`, and `report`. Crate metadata: name `causon`, version `0.1.0`, edition `2024`, license Apache-2.0. Dependencies: `infomeasure = "=0.7.0"`, `clap` with derive, `serde` with derive, and `serde_json`. Runtime is Rust only and CPU only.

Analysis assumes stationary series. Results report directed information, not proof of causation.

## Config

`Config` is the typed input for analysis runs.

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `source` | `String` | Required | Source column name |
| `target` | `String` | Required | Target column name |
| `window` | `Option<usize>` | `None` | Window length in observations; `None` uses the full series |
| `hop` | `Option<usize>` | `None` | Hop length between windows; when omitted with a window, CLI hop equals the window |
| `estimator` | `Estimator` | `discrete` | Transfer entropy estimator |
| `lags` | `[usize; 2]` | `[1, 1]` | Two lag values |
| `surrogates` | `usize` | `199` | Number of seeded surrogates |
| `alpha` | `f64` | `0.05` | Significance threshold in `(0, 1)` |
| `seed` | `u64` | `0` | Surrogate seed |
| `format` | `OutputFormat` | `jsonl` | Output format |

### Estimator Values

`discrete`, `ordinal`, `kernel`, and `ksg`.

### OutputFormat Values

`jsonl` and `table`.

## Validation

`Config::validate` returns usage errors for:

- Empty `source` or `target`.
- Non-finite `alpha` or `alpha` outside `(0, 1)`.
- `window` equal to `Some(0)`.
- `hop` equal to `Some(0)`.
- `hop` set without `window`.
- Any zero lag value.
- Zero `surrogates`.

Usage errors map to exit code `2`. See [error/README.md](error/README.md) for variants and exit codes.

## Public Types

| Type | Module | Role |
| --- | --- | --- |
| `Config` | `config` | Validated analysis settings |
| `Estimator` | `config` | Estimator choice: `discrete`, `ordinal`, `kernel`, `ksg` |
| `OutputFormat` | `config` | Output choice: `jsonl`, `table` |
| `CausonError` | `error` | `Io(std::io::Error)`, `Data(String)`, `Usage(String)` |
| `WindowResult` | `report` | One window record in schema `v:1` |
| `Report` | `report` | Collection of `WindowResult` values with JSONL serialization |

## Related Documentation

- [Project README](../README.md)
- [CLI reference](cli/README.md)
- [Error reference](error/README.md)
- [Report reference](report/README.md)
- [License](../LICENSE)
