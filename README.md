# Causon

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

## Overview

Causon is a CPU-only Rust CLI and library for streaming directed information analysis. It windows multi-column series, computes transfer entropy and related information-theoretic measures with infomeasure, and reports seeded surrogate p-values with Benjamini-Hochberg false-discovery control. Analysis assumes stationary series. Results report directed information, not proof of causation.

## Features

- Rust runtime only and CPU only.
- Crate `causon`, version `0.1.0`, edition `2024`.
- Dependencies: `infomeasure = "=0.7.0"`, `clap` with derive, `serde` with derive, and `serde_json`.
- Typed `Config`: `source`, `target`, `window`, `hop`, `estimator`, `lags`, `surrogates`, `alpha`, `seed`, and `format`.
- Estimators: `discrete`, `ordinal`, `kernel`, and `ksg`.
- Output formats: `jsonl` and `table`.
- JSONL schema `v:1` report model with transfer entropy estimates, seeded surrogate p-values, and Benjamini-Hochberg `q_value` control.
- Error and exit-code contract: `0` for success, `1` for data or I/O errors, and `2` for usage errors.
- Current CLI behavior: valid `analyze` arguments parse and validate `Config`, then exit `1` with a data error because no estimator pipeline is attached.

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

`--help` and `--version` exit `0`. Invalid values and `--hop` without `--window` exit `2`. `--help` states that results report directed information, not proof of causation. Full behavior is in [src/cli/README.md](src/cli/README.md).

## Prerequisites

- Rust toolchain with edition 2024 support.
- CPU only, no GPU required.
- `cargo-deny` installed to run `cargo deny check`.

## Quick Start

```bash
cargo build --release
cargo run --release -- analyze --help
```

`causon analyze` parses arguments into `Config` and validates them. Current behavior with valid arguments is exit `1` and a data error because no estimator pipeline is attached. No estimate output is produced.

## Results

No benchmark results are recorded in a table. The report model and JSONL schema are documented in [src/report/README.md](src/report/README.md).

## Development

Run from the repository root:

```bash
cargo build --release
cargo run --release -- analyze --help
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --test reproducibility
cargo deny check
git config core.hooksPath .githooks
```

The pre-commit hook runs `cargo fmt` and `cargo clippy` only.

## Documentation

- [src/README.md](src/README.md): module map, shared types, and defaults.
- [src/cli/README.md](src/cli/README.md): command options and behavior.
- [src/error/README.md](src/error/README.md): error variants and exit codes.
- [src/report/README.md](src/report/README.md): report model and JSONL schema.

## License

Apache-2.0. See [LICENSE](LICENSE).
