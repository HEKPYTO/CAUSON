# Causon

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

## Overview

Causon is a CPU-only Rust CLI and library for directed information analysis of stationary multi-column series. It computes transfer entropy with discrete, ordinal, kernel, and KSG estimators, supports rolling windows, and reports estimates with seeded surrogate p-values and Benjamini-Hochberg q-values. Results report directed information, not proof of causation.

## Features

- Rust runtime only and CPU only.
- Crate `causon`, version `0.1.0`, edition `2024`, license Apache-2.0.
- Input formats: CSV and JSONL, detected by the first non-whitespace byte (`{` means JSONL, otherwise CSV). Empty input is a data error.
- Estimators: `discrete` with configured lags, `ordinal` with order 3, step 1, and stable true, `kernel` with box kernel bandwidth 1.0, and `ksg` with k=3 and noise 0.0 through `infomeasure 0.7.0`. KSG ignores configured lags, history, and step; output records configured lags and has no lag sensitivity.
- Rolling windows: `--window W --hop H` with half-open bounds `[start, end)`, hop defaults to the window length, and trailing incomplete windows are dropped. A window longer than the series is a data error.
- Output formats: JSONL schema `v:1` with fixed field order and numeric p and q values, and deterministic TSV through `--format table`.
- Verbose timing: `--verbose` prints per-window timing lines of the form `window 0..4: ...s` to stderr only. Stdout is byte-identical to non-verbose output, and non-verbose runs have empty stderr and no wall-clock values.
- Surrogate nulls: discrete analysis uses seeded nonzero circular-shift offsets in `1..n`; ordinal, kernel, and KSG analysis uses IAAFT of the source, preserving the exact sample multiset with an approximate original FFT amplitude spectrum, at most 100 iterations, deterministic seeded shuffling, and finite values. Continuous seeds mix with splitmix64.
- Statistics: empirical p-values use `(1 + count(surrogate >= observed)) / (surrogates + 1)`; Benjamini-Hochberg FDR is applied across the window family for multi-row reports.
- Public library APIs: `analyze`, `read_table`, `causon::window::WindowIter`, `Report::to_table`, `surrogate::iaaft_surrogate`, `surrogate::circular_shift_indices`, `surrogate::circular_shift`, `surrogate::block_shuffle`, `stats::empirical_p_value`, and `stats::benjamini_hochberg`.
- Reproducibility: same input, options, and seed produce byte-identical JSONL or TSV; changing the seed changes surrogate series for non-constant series; constant series have identical surrogates for any seed.
- Memory budget: peak RSS at or below 131072 KiB (128 MiB) for discrete single-window and rolling runs on 1,000,000 samples.
- Error contract: exit `0` on success, `1` for data or I/O errors, and `2` for usage errors. Data errors cover malformed input, missing, wrong-kind, empty, or mismatched columns, no complete window, short window or series, and non-finite estimates. Input and I/O failures print one stderr line, print no stdout, and do not panic.

## CLI

```text
causon analyze <INPUT> --source COL --target COL [--window N] [--hop N] [--estimator discrete|ordinal|kernel|ksg] [--lags L,K] [--surrogates N] [--alpha 0.05] [--seed N] [--format jsonl|table] [--verbose]
```

| Option | Values | Default |
| --- | --- | --- |
| `<INPUT>` | Path | Required |
| `--source COL` | Non-empty column name | Required |
| `--target COL` | Non-empty column name | Required |
| `--window N` | Positive integer | Unset (full series) |
| `--hop N` | Positive integer | Unset; equals `--window` when `--window` is set |
| `--estimator` | `discrete`, `ordinal`, `kernel`, `ksg` | `discrete` |
| `--lags L,K` | Exactly two positive integers | `1,1` |
| `--surrogates N` | Positive integer | `199` |
| `--alpha` | Finite float in `(0, 1)` | `0.05` |
| `--seed N` | Unsigned 64-bit integer | `0` |
| `--format` | `jsonl`, `table` | `jsonl` |
| `--verbose` | Flag | Off |
| `--help` | Flag | Not applicable |
| `--version` | Flag | Not applicable |

All four estimators, rolling windows, and both output formats are supported. `--help` and `--version` exit `0`. `analyze --help` lists every option and default, including `--verbose`, all four estimator values, both output formats (`jsonl` and `table`), states that p-values use seeded circular-shift and IAAFT surrogates and q-values use Benjamini-Hochberg FDR, and includes the directed-information-not-proof-of-causation disclaimer. Invalid values, missing required arguments, `--hop` without `--window`, zero window or hop, zero lags, zero surrogates, and invalid alpha values return usage errors with exit code `2` before the input file is opened. Rolling window bounds, output schemas, and full behavior are in [src/cli/README.md](src/cli/README.md).

## Prerequisites

- Stable Rust toolchain with edition 2024 support.
- CPU only; no GPU required.
- `cargo-deny` installed to run `cargo deny check`.
- GNU time to run the benchmark script described in [benches/README.md](benches/README.md).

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

Expected one-line JSONL output with default options (seed `0`, 199 surrogates):

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":1.0,"q_value":1.0}
```

## Results

Each report row records the transfer entropy estimate, empirical surrogate p-value, and Benjamini-Hochberg q-value. JSONL rows carry schema `v:1` with numeric `p_value` and `q_value`; table rows carry the deterministic TSV columns. Multi-window reports apply Benjamini-Hochberg across the window family.

### Null Calibration

Null calibration runs 100 independent trials per estimator at alpha `0.05` with fixed deterministic seeds and deterministic output. The binomial bound is at most 9 false positives per estimator.

| Estimator | Trials | Alpha | False positives | Bound |
| --- | --- | --- | --- | --- |
| `discrete` | 100 | 0.05 | 8 | <= 9 |
| `ordinal` | 100 | 0.05 | 5 | <= 9 |
| `kernel` | 100 | 0.05 | 2 | <= 9 |
| `ksg` | 100 | 0.05 | 1 | <= 9 |

Reproduce the calibration check from the repository root (about 29 s):

```bash
cargo test --locked --test calibration -- --nocapture
```

### Performance

See [benches/README.md](benches/README.md) for benchmark hardware, methodology, measured results, reproduction commands, regression checks, and the peak-RSS budget.

The calibration test takes about 29 s and the suite passes 123 tests. Results report directed information, not proof of causation.

## Development

Run from the repository root:

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --test-threads=1
cargo deny check
bash benches/bench.sh --check
```

## Documentation

- [src/README.md](src/README.md): module map, public API, types, and defaults.
- [src/cli/README.md](src/cli/README.md): command surface, options, behavior, determinism, and exit codes.
- [src/error/README.md](src/error/README.md): error variants, display format, and exit codes.
- [src/input/README.md](src/input/README.md): CSV and JSONL formats, column typing, errors, and API.
- [src/estimate/README.md](src/estimate/README.md): estimator parameters, adapters, guards, and verification tests.
- [src/window/README.md](src/window/README.md): rolling and full-series window bounds, iteration, and errors.
- [src/surrogate/README.md](src/surrogate/README.md): circular-shift, block shuffle, and IAAFT null generators.
- [src/stats/README.md](src/stats/README.md): empirical p-values, Benjamini-Hochberg adjustment, calibration, and examples.
- [src/report/README.md](src/report/README.md): report fields, JSONL and TSV formats, and schema examples.
- [benches/README.md](benches/README.md): benchmark methodology, hardware, results, reproduction, regression checks, and memory budget.

## License

Apache-2.0. See [LICENSE](LICENSE).
