# Causon

![license](https://img.shields.io/badge/license-Apache--2.0-blue)
![version](https://img.shields.io/badge/version-0.1.0-green)
![rust](https://img.shields.io/badge/rust-1.92%2B-orange)

Causon is a CPU-only Rust CLI and library for directed information analysis of stationary multi-column series. It estimates transfer entropy from a source column to a target column with discrete, ordinal, kernel, or KSG estimators, evaluates full-series or rolling windows, and reports each estimate with a seeded surrogate p-value and Benjamini-Hochberg q-value. Directed information is evidence, not proof of causation.

## What it does

- Reads CSV with a header row or JSONL objects, stripping an optional UTF-8 BOM before format detection. Supports non-seekable paths such as FIFOs and `/dev/stdin`.
- Computes transfer entropy with `discrete`, `ordinal`, `kernel`, or `ksg` estimators.
- Evaluates one full-series window by default or rolling windows with `--window` and optional `--hop`, which defaults to the window length.
- Generates seeded circular-shift or IAAFT surrogates with counts from 1 to 1,000,000 and reports empirical p-values with Benjamini-Hochberg q-values across rows.
- Writes JSONL schema `v:1` or deterministic TSV with `--format table`, and optional per-window timing to stderr with `--verbose`.
- Produces byte-identical output for the same input, options, and seed.

## Quick start

Prerequisites: Rust 1.92 or newer with edition 2024 support. The benchmark check needs GNU time and `taskset`. `cargo deny check` needs `cargo-deny`. Packaging needs `cargo-sbom`.

Run from the repository root:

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

`causon analyze` prints one JSONL row with default options (discrete estimator, lags `1,1`, 199 surrogates, seed `0`, alpha `0.05`, format `jsonl`):

```json
{"v":1,"window":{"start":0,"end":8},"source":"X","target":"Y","measure":"transfer_entropy","estimator":"discrete","lags":[1,1],"surrogates":199,"seed":0,"alpha":0.05,"estimate":0.0,"p_value":1.0,"q_value":1.0}
```

Exit codes are `0` for success, `1` for data or I/O errors, and `2` for usage errors.

Prebuilt release archives bundle `./causon` and `man/causon.1`. Extract an archive for your target, then run `./causon analyze ...` from the extracted directory or read the page with `man -l man/causon.1`. The source build above remains the development quick start.

## Trust and limits

Analysis assumes a stationary series and does not test stationarity or establish a causal mechanism.

- Estimator settings other than lags are fixed. Discrete, ordinal, and kernel apply configured lags. Ordinal uses order 3, step 1, and stable embedding. Kernel uses a box kernel, bandwidth 1.0, and step 1, so results depend on series scale; kernel lags must each be 1 through 8, and larger values are a usage error. KSG uses k=3 and noise 0.0 through `infomeasure 0.7.0`.
- KSG ignores configured lags, history, and step. Output rows record the configured lags without lag sensitivity. A constant source or target column returns `0.0` after the length check. With noise 0.0, quantized or repeated values can create distance ties that KSG does not resolve.
- Surrogate counts must be between 1 and 1,000,000 inclusive. Surrogate p-values use `(1 + count(surrogate >= observed)) / (surrogates + 1)`. Constant series produce identical surrogates for any seed.
- `--format table` rejects tab, carriage return, or newline in source or target names with a usage error before input open. JSONL permits these names and escapes them.
- CSV blank lines outside quoted fields and JSONL blank lines are data errors. Duplicate top-level keys in a JSONL object are data errors.
- Rolling windows are half-open `[start, end)`. Trailing incomplete windows are dropped. A window longer than the series is a data error.
- JSON Schema cannot express `window.end > window.start` or reject non-finite numbers. The CLI and window iterator enforce both.
- Peak RSS stays at or below 131072 KiB (128 MiB) for the two 1,000,000-sample discrete cases. See [benches/README.md](benches/README.md).

## Results

Null calibration passes for all four estimators at alpha `0.05` with fixed seeds.

| Estimator | Calibration |
| --- | --- |
| `discrete` | pass |
| `ordinal` | pass |
| `kernel` | pass |
| `ksg` | pass |

False-positive counts, the 9-per-estimator bound, and the reproduction command are in [src/stats/README.md](src/stats/README.md#calibration).

Benchmark hardware, methodology, measured results, reproduction commands, regression checks, and the peak-RSS budget are in [benches/README.md](benches/README.md).

## Development

Run the development checks from the repository root:

```bash
cargo build --locked --all-targets
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo deny check
cargo build --release --locked
bash benches/bench.sh --check
```

CI runs these checks with Rust 1.101.0 and runs a separate MSRV check on Rust 1.92.0.

## Packaging and release

`scripts/release.sh <target>` builds a locked release for `x86_64-unknown-linux-gnu` and writes three files under `dist/`:

- `causon-0.1.0-<target>.tar.gz`
- `causon-0.1.0-<target>.spdx.json` (SPDX 2.3 SBOM)
- `causon-0.1.0-<target>.SHA256SUMS`

The archive contains the `causon` binary, `README.md`, `LICENSE`, the man page, completions, schema, 14 nested README files under their repository paths, and an inner `SHA256SUMS` under `causon-0.1.0-<target>/`. Checksums use `sha256sum` or `shasum`. The script does not publish or upload artifacts.

`.github/workflows/release.yml` runs the script for tag `v0.1.0` or manual dispatch with read-only permissions, pinned actions, and Rust 1.101.0. It builds `x86_64-unknown-linux-gnu` on `ubuntu-24.04`, then uploads the three files as workflow artifacts without creating a release. See [scripts/README.md](scripts/README.md) for prerequisites, package layout, and workflow details.

## Documentation

- [src/README.md](src/README.md): module map, public API, types, and defaults.
- [src/cli/README.md](src/cli/README.md): command surface, options, behavior, determinism, and exit codes.
- [src/error/README.md](src/error/README.md): error variants, display format, and exit codes.
- [src/input/README.md](src/input/README.md): CSV and JSONL formats, column typing, errors, and API.
- [src/estimate/README.md](src/estimate/README.md): estimator parameters, adapters, guards, and errors.
- [src/window/README.md](src/window/README.md): full-series and rolling window bounds, iteration, and errors.
- [src/surrogate/README.md](src/surrogate/README.md): circular-shift, block shuffle, and IAAFT null generators.
- [src/stats/README.md](src/stats/README.md): empirical p-values, Benjamini-Hochberg adjustment, calibration, and examples.
- [src/report/README.md](src/report/README.md): report fields, JSONL and TSV formats, and schema examples.
- [benches/README.md](benches/README.md): benchmark script, synthetic input, hardware, measured results, and memory budget.
- [man/README.md](man/README.md): man page coverage, viewing, and installation.
- [completions/README.md](completions/README.md): Bash, Zsh, and Fish completion files and install paths.
- [schema/README.md](schema/README.md): JSON Schema v1 fields, constraints, validation, and limits.
- [scripts/README.md](scripts/README.md): release script usage, targets, package layout, artifacts, and workflow.

## License

Apache License 2.0. See [LICENSE](LICENSE).
