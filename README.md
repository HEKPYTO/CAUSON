# Causon

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

## Overview

Causon is a CPU-only Rust CLI and library for streaming directed information analysis. Analysis assumes stationary series. Results report directed information, not proof of causation.

## Features

- Rust runtime only and CPU only.
- Crate `causon`, version `0.1.0`, edition `2024`, license Apache-2.0.
- Dependencies: `csv 1`, `ndarray 0.17`, `infomeasure =0.7.0`, `clap` with derive, `serde` with derive, and `serde_json`; dev dependency `rand 0.8`.
- Input formats: CSV and JSONL, auto-detected by the first non-whitespace byte (`{` means JSONL, otherwise CSV). Empty input is a data error.
- Typed `Config`, `Estimator`, `OutputFormat`, `Table`, `Column`, and `ColumnKind` types, plus `read_table(path, &[(name, ColumnKind)])`.
- Public `analyze(input: &Table, config: &Config) -> Result<Report, CausonError>`.
- Current `causon analyze` runs use the `discrete` estimator on a single full-series window for CSV or JSONL input.
- `ordinal`, `kernel`, and `ksg` estimators, `--window`, `--hop`, and `--format table` are accepted by the CLI parser and return usage errors with exit code `2` before the input file is opened.
- Valid discrete `analyze` runs exit `0` and print exactly one JSONL row with schema `v:1`: `v`, `window`, `source`, `target`, `measure`, `estimator`, `lags`, `surrogates`, `seed`, `alpha`, `estimate`, `p_value`, `q_value`.
- For the single full-series window, `window` is `{"start":0,"end":n}` where `n` is the selected column length, `measure` is `transfer_entropy`, `estimator` is `discrete`, and `estimate` is the `infomeasure` MLE transfer entropy.
- No surrogate computation runs. `surrogates` records the configured count, and `p_value` and `q_value` serialize as `null`.
- Error and exit-code contract: `0` success, `1` data or I/O error, `2` usage error. Malformed input or an I/O failure prints one stderr line, prints no stdout, and does not panic.

## CLI

```text
causon analyze <INPUT> --source COL --target COL [--window N] [--hop N] [--estimator discrete|ordinal|kernel|ksg] [--lags L,K] [--surrogates N] [--alpha 0.05] [--seed N] [--format jsonl|table]
```

| Option | Values | Default |
| --- | --- | --- |
| `<INPUT>` | Path | Required |
| `--source COL` | Non-empty column name | Required |
| `--target COL` | Non-empty column name | Required |
| `--window N` | Positive integer | Unset (full series) |
| `--hop N` | Positive integer | Unset; window value when `--window` is set |
| `--estimator` | `discrete`, `ordinal`, `kernel`, `ksg` | `discrete` |
| `--lags L,K` | Exactly two positive integers | `1,1` |
| `--surrogates N` | Positive integer | `199` |
| `--alpha` | Finite float in `(0, 1)` | `0.05` |
| `--seed N` | Unsigned 64-bit integer | `0` |
| `--format` | `jsonl`, `table` | `jsonl` |
| `--help` | Flag | Not applicable |
| `--version` | Flag | Not applicable |

`--help` and `--version` exit `0`, and `--help` includes the directed-information disclaimer. Invalid values, missing required arguments, `--hop` without `--window`, non-discrete estimators, `--format table`, and `--window` or `--hop` produce usage errors with exit code `2`. Full behavior is in [src/cli/README.md](src/cli/README.md).

## Prerequisites

- Stable Rust toolchain with edition 2024 support.
- CPU only; no GPU required.
- `cargo-deny` installed to run `cargo deny check`.

## Quick Start

Copy and run:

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
cargo build --release
./target/release/causon analyze series.csv --source X --target Y
```

Expected one-line JSONL output:

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":null,"q_value":null}
```

## Results

No benchmark results are recorded. The report model and JSONL schema are documented in [src/report/README.md](src/report/README.md).

## Development

Run from the repository root:

```bash
cargo build --release
cargo test
cargo test --test reproducibility
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo deny check
cargo run --release -- analyze --help
git config core.hooksPath .githooks
```

## Documentation

- [src/README.md](src/README.md): module map, public API, types, and defaults.
- [src/cli/README.md](src/cli/README.md): command surface, options, behavior, and exit codes.
- [src/error/README.md](src/error/README.md): error variants, display format, and exit codes.
- [src/input/README.md](src/input/README.md): CSV and JSONL formats, column typing, errors, and API.
- [src/estimate/README.md](src/estimate/README.md): transfer entropy adapter, lags, guards, and verification tests.
- [src/report/README.md](src/report/README.md): report fields, `null` and numeric values, and schema examples.

## License

Apache-2.0. See [LICENSE](LICENSE).
